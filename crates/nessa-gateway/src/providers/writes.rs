use super::board::{Job, Scope};
use super::mcp::{validator, Client, Failure};
use super::{McpSource, Probe, ProbeError};
use futures_util::future::BoxFuture;
use nessa_agent_ports::clock::Clock as McpClock;
use nessa_auth::{application::ports::Clock, application::session::AuthenticatedSession};
use nessa_issues::application::{
    Journaled, MirrorBinding, ProviderWriteJournal, WriteAct, WriteKey, WriteReceipt, WriteSettled,
};
use serde_json::{json, Value};
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use uuid::Uuid;

pub const COMMENT_LIMIT: usize = 64 * 1024;
const WITHDRAWN: &str = "withdrawn";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderWrite {
    pub binding: MirrorBinding,
    pub scope: String,
    pub handle: String,
    pub version: String,
    pub intent: String,
    pub act: WriteAct,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteDecision {
    pub permitted: bool,
    pub policies: Vec<String>,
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
    writer: String,
    at: i64,
    decided_by: Arc<Mutex<Vec<String>>>,
    journaling: bool,
    journaled: bool,
    settled: Option<WriteSettled>,
    outcome: Option<WriteOutcome>,
    unsettled: Option<Unsettled>,
}

struct Unsettled {
    journal: Arc<dyn ProviderWriteJournal>,
    clock: Arc<dyn McpClock>,
    binding: MirrorBinding,
    own: WriteKey,
    settled: WriteSettled,
    armed: bool,
}

const SETTLE_RETRIES: u32 = 6;
const SETTLE_BACKOFF: Duration = Duration::from_millis(200);

impl Drop for Unsettled {
    fn drop(&mut self) {
        if !self.armed {
            return;
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let journal = self.journal.clone();
        let clock = self.clock.clone();
        let binding = self.binding.clone();
        let own = self.own.clone();
        let settled = self.settled.clone();
        drop(runtime.spawn(async move {
            let mut wait = SETTLE_BACKOFF;
            for _ in 0..SETTLE_RETRIES {
                let at = i64::try_from(clock.unix_ms_at(clock.now())).unwrap_or(i64::MAX);
                if journal
                    .settle_write(binding.clone(), own.clone(), settled.clone(), at)
                    .await
                    .is_ok()
                {
                    return;
                }
                clock.sleep_until(clock.now() + wait).await;
                wait *= 2;
            }
        }));
    }
}

impl WriteJob {
    pub(crate) fn new(request: ProviderWrite, writer: String, at: i64) -> Self {
        Self {
            request,
            writer,
            at,
            decided_by: Arc::default(),
            journaling: false,
            journaled: false,
            settled: None,
            outcome: None,
            unsettled: None,
        }
    }

    pub(crate) fn decided_by(&self) -> Arc<Mutex<Vec<String>>> {
        self.decided_by.clone()
    }

    pub(crate) async fn finish(
        &mut self,
        journal: &dyn ProviderWriteJournal,
        run: &str,
        stopped: Option<WriteOutcome>,
        at: i64,
    ) -> WriteOutcome {
        let (outcome, durable) = self.settle(journal, run, stopped, at).await;
        let known = self.settled.clone().unwrap_or(WriteSettled::Unknown);
        if let Some(unsettled) = &mut self.unsettled {
            unsettled.armed = !durable;
            unsettled.settled = known;
        }
        outcome
    }

    async fn settle(
        &self,
        journal: &dyn ProviderWriteJournal,
        run: &str,
        stopped: Option<WriteOutcome>,
        at: i64,
    ) -> (WriteOutcome, bool) {
        let binding = self.request.binding.clone();
        let own = WriteKey {
            intent: self.request.intent.clone(),
            run: run.to_owned(),
            sent_at: self.at,
        };
        if let Some(settled) = &self.settled {
            return match journal
                .settle_write(binding, own, settled.clone(), at)
                .await
            {
                Ok(true) => (self.outcome.clone().unwrap_or(WriteOutcome::Unknown), true),
                Ok(false) => (WriteOutcome::Unknown, true),
                Err(_) => (WriteOutcome::Unknown, false),
            };
        }
        if let (Some(outcome), false) = (&self.outcome, self.journaled) {
            if !self.journaling {
                return (outcome.clone(), true);
            }
            let lost = journal
                .settle_write(binding, own, WriteSettled::Unknown, at)
                .await;
            return match lost {
                Ok(true) => (WriteOutcome::Unknown, true),
                Ok(false) => (outcome.clone(), true),
                Err(_) => (WriteOutcome::Unknown, false),
            };
        }
        if !self.journaling {
            let refused = WriteOutcome::Refused(WriteRefusal::Unavailable);
            return (stopped.unwrap_or(refused), true);
        }
        let lost = journal
            .settle_write(binding, own, WriteSettled::Unknown, at)
            .await;
        let outcome = if self.journaled || !matches!(lost, Ok(false)) {
            WriteOutcome::Unknown
        } else {
            stopped.unwrap_or(WriteOutcome::Refused(WriteRefusal::Unavailable))
        };
        (outcome, lost.is_ok())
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
        decide: &'a (dyn Fn() -> BoxFuture<'a, WriteDecision> + Sync),
    ) -> WriteOutcome {
        let Some(source) = &self.mcp else {
            return WriteOutcome::Refused(WriteRefusal::Unsupported);
        };
        let job = WriteJob::new(
            request,
            session.context().principal_id().as_str().to_owned(),
            millis(clock),
        );
        let decided_by = job.decided_by();
        let mut job = Job::Write(Box::new(job));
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
                    admitted: &|| {
                        let decided_by = decided_by.clone();
                        Box::pin(async move {
                            let decision = decide().await;
                            *decided_by.lock().unwrap_or_else(PoisonError::into_inner) =
                                decision.policies;
                            decision.permitted
                        })
                    },
                }),
            )
            .await;
        let Job::Write(mut write) = job else {
            return WriteOutcome::Refused(WriteRefusal::Unavailable);
        };
        let stopped = matches!(ran, Err(ProbeError::Busy)).then_some(WriteOutcome::Busy);
        write
            .finish(source.journal.as_ref(), &source.run, stopped, millis(clock))
            .await
    }
}

fn millis(clock: &dyn Clock) -> i64 {
    i64::try_from(clock.unix_milliseconds()).unwrap_or(i64::MAX)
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

fn arguments(request: &ProviderWrite) -> Option<(&'static str, &'static str, Value)> {
    let mut arguments = json!({
        "scope": request.scope,
        "handle": request.handle,
        "version": request.version,
        "intent": request.intent,
    });
    let (tool, capability) = match &request.act {
        WriteAct::Comment { body } => {
            if body.len() > COMMENT_LIMIT {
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
            arguments["target"] = match target {
                Some(comment) => json!({ "kind": "comment", "comment": comment }),
                None => json!({ "kind": "issue" }),
            };
            arguments["reaction"] = json!(reaction);
            arguments["on"] = json!(on);
            ("provider_react", "react")
        }
    };
    validator(&format!("{tool}.input"))?
        .is_valid(&arguments)
        .then_some((tool, capability, arguments))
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

async fn replayed(write: &WriteJob, source: &McpSource) -> WriteOutcome {
    let row = source
        .journal
        .read_write(
            write.request.binding.clone(),
            write.request.intent.clone(),
            source.run.clone(),
        )
        .await;
    match row {
        Ok(Some(row)) => match row.state.as_str() {
            "applied" => WriteOutcome::Applied {
                comment: row.outcome,
            },
            "denied" => WriteOutcome::Denied,
            "failed" => WriteOutcome::Refused(refusal(Failure::parse(
                row.outcome.as_deref().unwrap_or_default(),
            ))),
            _ => WriteOutcome::Unknown,
        },
        _ => WriteOutcome::Unknown,
    }
}

async fn send(
    client: &Client,
    write: &mut WriteJob,
    source: &McpSource,
    scope: Option<Scope<'_>>,
) -> WriteOutcome {
    let refused = WriteOutcome::Refused;
    let request = write.request.clone();
    let Some((tool, capability, arguments)) = arguments(&request) else {
        return refused(WriteRefusal::Invalid);
    };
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
    let permitted = match &scope {
        Some(scope) => (scope.admitted)().await,
        None => false,
    };
    let decided_by = write
        .decided_by
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let receipt = WriteReceipt {
        intent: request.intent.clone(),
        run: source.run.clone(),
        scope: request.scope.clone(),
        handle: request.handle.clone(),
        version: request.version.clone(),
        writer: write.writer.clone(),
        act: request.act.clone(),
        permitted,
        decided_by,
        at: write.at,
    };
    write.journaling = true;
    write.unsettled = Some(Unsettled {
        journal: source.journal.clone(),
        clock: source.connections.clock.clone(),
        binding: request.binding.clone(),
        own: WriteKey {
            intent: request.intent.clone(),
            run: source.run.clone(),
            sent_at: write.at,
        },
        settled: WriteSettled::Unknown,
        armed: true,
    });
    match source
        .journal
        .journal_write(request.binding.clone(), receipt)
        .await
    {
        Ok(Journaled::Send) => write.journaled = true,
        Ok(Journaled::Denied) => return WriteOutcome::Denied,
        Ok(Journaled::Busy) => return WriteOutcome::Busy,
        Ok(Journaled::Replayed) => return replayed(write, source).await,
        Err(_) => return refused(WriteRefusal::Unavailable),
    }
    let still = match &scope {
        Some(scope) => (scope.admitted)().await,
        None => false,
    };
    if !still {
        write.settled = Some(WriteSettled::Failed {
            code: WITHDRAWN.to_owned(),
        });
        return WriteOutcome::Denied;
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
        Err(Failure::Uncertain | Failure::Lost | Failure::Broken | Failure::Malformed) => {
            (WriteSettled::Unknown, WriteOutcome::Unknown)
        }
        Err(failure) => (
            WriteSettled::Failed {
                code: failure.code().to_owned(),
            },
            refused(refusal(failure)),
        ),
    };
    write.settled = Some(settled);
    outcome
}
