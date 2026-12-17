use super::board::{Job, Scope};
use super::mcp::{Client, Failure};
use super::{McpSource, Probe, ProbeError};
use futures_util::future::BoxFuture;
use nessa_auth::application::{ports::Clock, session::AuthenticatedSession};
use nessa_issues::application::{Journaled, MirrorBinding, WriteAct, WriteReceipt, WriteSettled};
use serde_json::{json, Value};
use std::future::Future;
use uuid::Uuid;

pub const COMMENT_LIMIT: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderWrite {
    pub binding: MirrorBinding,
    pub scope: String,
    pub handle: String,
    pub version: String,
    pub writer: String,
    pub act: WriteAct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteRefusal {
    Invalid,
    NotShared,
    Unsupported,
    LocalOnly,
    Revoked,
    Gone,
    Conflict,
    RateLimited,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteOutcome {
    Applied { comment: Option<String> },
    Unknown,
    Denied,
    Busy,
    Refused(WriteRefusal),
}

pub(crate) struct WriteJob {
    request: ProviderWrite,
    intent: String,
    at: i64,
    journaled: bool,
    outcome: Option<WriteOutcome>,
}

impl WriteJob {
    pub(crate) fn new(request: ProviderWrite, intent: String, at: i64) -> Self {
        Self {
            request,
            intent,
            at,
            journaled: false,
            outcome: None,
        }
    }

    pub(crate) fn outcome(&self) -> Option<&WriteOutcome> {
        self.outcome.as_ref()
    }
}

impl Probe {
    pub async fn write<'a>(
        &'a self,
        session: &AuthenticatedSession,
        clock: &dyn Clock,
        launch: impl Future<Output = Option<AuthenticatedSession>>,
        cleanup: impl Future<Output = Option<AuthenticatedSession>>,
        request: ProviderWrite,
        permitted: &'a (dyn Fn() -> BoxFuture<'a, bool> + Sync),
    ) -> WriteOutcome {
        let Some(source) = &self.mcp else {
            return WriteOutcome::Refused(WriteRefusal::Unsupported);
        };
        let binding = request.binding.clone();
        let mut job = Job::Write(Box::new(WriteJob::new(
            request,
            Uuid::new_v4().to_string(),
            i64::try_from(clock.unix_milliseconds()).unwrap_or(i64::MAX),
        )));
        let ran = self
            .run(
                session,
                clock,
                launch,
                cleanup,
                &mut job,
                Some(Scope {
                    operation: Uuid::new_v4(),
                    fence: &no_fence,
                    admitted: permitted,
                }),
            )
            .await;
        let Job::Write(write) = job else {
            return WriteOutcome::Refused(WriteRefusal::Unavailable);
        };
        if let Some(outcome) = write.outcome() {
            return outcome.clone();
        }
        if !write.journaled {
            return match ran {
                Err(ProbeError::Busy) => WriteOutcome::Busy,
                _ => WriteOutcome::Refused(WriteRefusal::Unavailable),
            };
        }
        let at = i64::try_from(clock.unix_milliseconds()).unwrap_or(i64::MAX);
        let _ = source
            .journal
            .settle_write(binding, write.intent, WriteSettled::Unknown, at)
            .await;
        WriteOutcome::Unknown
    }
}

fn no_fence<'a, T: Send + 'a>(_: bool) -> BoxFuture<'a, Option<T>> {
    Box::pin(async { None })
}

fn refusal(failure: Failure) -> WriteRefusal {
    match failure {
        Failure::Revoked => WriteRefusal::Revoked,
        Failure::Gone => WriteRefusal::Gone,
        Failure::Conflict => WriteRefusal::Conflict,
        Failure::RateLimited => WriteRefusal::RateLimited,
        Failure::Unsupported => WriteRefusal::Unsupported,
        _ => WriteRefusal::Unavailable,
    }
}

fn arguments(write: &WriteJob) -> Option<(&'static str, &'static str, Value)> {
    let request = &write.request;
    let mut arguments = json!({
        "scope": request.scope,
        "handle": request.handle,
        "version": request.version,
        "intent": write.intent,
    });
    let (tool, capability) = match &request.act {
        WriteAct::Comment { body } => {
            if body.is_empty() || body.len() > COMMENT_LIMIT {
                return None;
            }
            arguments["body"] = json!(body);
            ("provider_comment", "comment")
        }
        WriteAct::React {
            target,
            reaction,
            on,
        } => {
            let valid = (1..=32).contains(&reaction.len())
                && reaction
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_+-".contains(&b));
            if !valid || target.as_deref().is_some_and(str::is_empty) {
                return None;
            }
            arguments["target"] = match target {
                Some(comment) => json!({ "kind": "comment", "comment": comment }),
                None => json!({ "kind": "issue" }),
            };
            arguments["reaction"] = json!(reaction);
            arguments["on"] = json!(on);
            ("provider_react", "react")
        }
    };
    Some((tool, capability, arguments))
}

pub(crate) async fn exchange(
    client: &Client,
    write: &mut WriteJob,
    source: &McpSource,
    scope: Option<Scope<'_>>,
) {
    let outcome = send(client, write, source, scope).await;
    write.outcome = Some(outcome);
}

async fn send(
    client: &Client,
    write: &mut WriteJob,
    source: &McpSource,
    scope: Option<Scope<'_>>,
) -> WriteOutcome {
    let refused = WriteOutcome::Refused;
    let Some((tool, capability, arguments)) = arguments(write) else {
        return refused(WriteRefusal::Invalid);
    };
    let request = write.request.clone();
    let linked = source
        .mirrors
        .mirror_links(request.binding.clone(), vec![request.handle.clone()])
        .await;
    if !linked.is_ok_and(|links| {
        links
            .iter()
            .any(|link| link.shared && link.scope == request.scope)
    }) {
        return refused(WriteRefusal::NotShared);
    }
    match client.open_scope(&request.scope).await {
        Ok(caps) if caps.iter().any(|cap| cap == capability) => {}
        Ok(_) => return refused(WriteRefusal::Unsupported),
        Err(failure) => return refused(refusal(failure)),
    }
    let visible = client
        .call(
            "provider_visible",
            json!({ "scope": request.scope, "handle": request.handle, "version": request.version }),
        )
        .await;
    match visible {
        Ok(answer) if answer["classification"] == "shareable" => {}
        Ok(_) => return refused(WriteRefusal::LocalOnly),
        Err(failure) => return refused(refusal(failure)),
    }
    let permitted = match scope {
        Some(scope) => (scope.admitted)().await,
        None => false,
    };
    let receipt = WriteReceipt {
        intent: write.intent.clone(),
        run: source.run.clone(),
        scope: request.scope.clone(),
        handle: request.handle.clone(),
        version: request.version.clone(),
        writer: request.writer.clone(),
        act: request.act.clone(),
        permitted,
        at: write.at,
    };
    match source
        .journal
        .journal_write(request.binding.clone(), receipt)
        .await
    {
        Ok(Journaled::Send) => write.journaled = true,
        Ok(Journaled::Denied) => return WriteOutcome::Denied,
        Ok(Journaled::Busy) => return WriteOutcome::Busy,
        Ok(Journaled::Replayed) | Err(_) => return refused(WriteRefusal::Unavailable),
    }
    let (settled, outcome) = match client.call(tool, arguments).await {
        Ok(answer) => {
            let comment = answer["comment"].as_str().map(str::to_owned);
            (
                WriteSettled::Applied {
                    comment: comment.clone(),
                },
                WriteOutcome::Applied { comment },
            )
        }
        Err(Failure::Uncertain | Failure::Lost | Failure::Broken) => {
            (WriteSettled::Unknown, WriteOutcome::Unknown)
        }
        Err(failure) => (
            WriteSettled::Failed {
                code: failure.code().to_owned(),
            },
            refused(refusal(failure)),
        ),
    };
    match source
        .journal
        .settle_write(request.binding, write.intent.clone(), settled, write.at)
        .await
    {
        Ok(true) => outcome,
        _ => WriteOutcome::Unknown,
    }
}
