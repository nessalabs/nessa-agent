mod infrastructure;

use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::protocol::unique_value;
use nessa_sdk::application::agent_execution::providers::{HarnessControl, HarnessProcess};
use nessa_timer::clock::timeout;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Mutex;

const FRAME_LIMIT: u64 = 1 << 20;

pub struct Probe {
    organization: String,
    principal: String,
    scope: String,
    slot: Mutex<Slot>,
    replies: jsonschema::Validator,
    host: Arc<dyn Host>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Unavailable;

trait Host: Send + Sync {
    fn start(&self) -> Result<HarnessProcess, Unavailable>;
    fn record(&self, evidence: Evidence) -> Result<(), Unavailable>;
}

#[derive(serde::Serialize)]
struct Evidence {
    operation: String,
    credential_id: String,
    organization: String,
    principal: String,
    phase: Phase,
    at: u64,
}

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
enum Phase {
    Started,
    NotLaunched,
    StartFailed,
    Ran {
        exchange: Exchange,
        cleanup: Cleanup,
    },
    Retry {
        original: String,
        cleanup: Cleanup,
    },
}

#[derive(serde::Serialize, Copy, Clone, Debug, PartialEq)]
enum Exchange {
    Readable,
    Unavailable,
    TimedOut,
}

#[derive(serde::Serialize, Copy, Clone, Debug, PartialEq)]
enum Cleanup {
    Confirmed { forced: bool },
    Uncertain,
}

impl Phase {
    fn readable(self) -> bool {
        matches!(
            self,
            Self::Ran {
                exchange: Exchange::Readable,
                cleanup: Cleanup::Confirmed { .. }
            }
        )
    }
}

enum Slot {
    Idle,
    Opening,
    Running(uuid::Uuid, Box<dyn HarnessControl>),
}

impl Slot {
    async fn release(&mut self) -> Cleanup {
        let Self::Running(_, control) = self else {
            return Cleanup::Uncertain;
        };
        match control
            .cleanup(Duration::from_millis(250), Duration::from_secs(1))
            .await
        {
            Ok(outcome) => {
                *self = Self::Idle;
                Cleanup::Confirmed {
                    forced: outcome.forced,
                }
            }
            Err(_) => Cleanup::Uncertain,
        }
    }
}

pub(crate) enum ProbeError {
    Busy,
    Audit,
}

impl Probe {
    pub fn local(
        executable: PathBuf,
        scope: String,
        organization: String,
        principal: String,
        audit: PathBuf,
    ) -> Option<Self> {
        if !cfg!(unix)
            || !executable.is_absolute()
            || organization.is_empty()
            || principal.is_empty()
            || !validator("#/$defs/key")?.is_valid(&json!(scope))
        {
            return None;
        }
        Some(Self {
            organization,
            principal,
            scope,
            slot: Mutex::new(Slot::Idle),
            replies: validator("#/$defs/reply")?,
            host: Arc::new(infrastructure::Local { executable, audit }),
        })
    }

    pub(crate) fn matches(&self, session: &AuthenticatedSession) -> bool {
        let context = session.context();
        context.organization_id().as_str() == self.organization
            && context.principal_id().as_str() == self.principal
    }

    pub(crate) async fn attempt(
        &self,
        session: &AuthenticatedSession,
        clock: &dyn nessa_auth::application::ports::Clock,
        admission: impl std::future::Future<Output = Option<AuthenticatedSession>>,
    ) -> Result<bool, ProbeError> {
        let mut slot = self.slot.try_lock().map_err(|_| ProbeError::Busy)?;
        if matches!(*slot, Slot::Opening) || !self.matches(session) {
            return Err(ProbeError::Busy);
        }
        let operation = uuid::Uuid::new_v4();
        let record = |phase| self.record(operation, session, phase, clock.unix_milliseconds());
        let intent = record(Phase::Started).await;
        if intent.is_err() && !matches!(*slot, Slot::Running(..)) {
            return Err(ProbeError::Audit);
        }
        let phase = if admission.await.is_some_and(|caller| self.matches(&caller)) {
            self.check(&mut slot, operation).await
        } else {
            Phase::NotLaunched
        };
        record(phase.clone()).await.map_err(|_| ProbeError::Audit)?;
        intent.map_err(|_| ProbeError::Audit)?;
        Ok(phase.readable())
    }

    async fn record(
        &self,
        operation: uuid::Uuid,
        session: &AuthenticatedSession,
        phase: Phase,
        at: u64,
    ) -> Result<(), Unavailable> {
        let evidence = Evidence {
            operation: operation.to_string(),
            credential_id: session.context().credential_id().as_str().to_owned(),
            organization: self.organization.clone(),
            principal: self.principal.clone(),
            phase,
            at,
        };
        let host = self.host.clone();
        tokio::task::spawn_blocking(move || host.record(evidence))
            .await
            .map_err(|_| Unavailable)?
    }

    async fn check(&self, slot: &mut Slot, operation: uuid::Uuid) -> Phase {
        match slot {
            Slot::Running(original, _) => {
                return Phase::Retry {
                    original: original.to_string(),
                    cleanup: slot.release().await,
                }
            }
            Slot::Opening => return Phase::NotLaunched,
            Slot::Idle => *slot = Slot::Opening,
        }
        let Ok(HarnessProcess {
            input,
            output,
            control,
        }) = self.host.start()
        else {
            *slot = Slot::Idle;
            return Phase::StartFailed;
        };
        *slot = Slot::Running(operation, control);
        let exchange = match timeout(
            Duration::from_secs(3),
            exchange(input, output, &self.scope, &self.replies),
        )
        .await
        {
            Ok(Ok(())) => Exchange::Readable,
            Ok(Err(_)) => Exchange::Unavailable,
            Err(_) => Exchange::TimedOut,
        };
        Phase::Ran {
            exchange,
            cleanup: slot.release().await,
        }
    }
}

fn validator(reference: &str) -> Option<jsonschema::Validator> {
    let schema: Value =
        serde_json::from_str(include_str!("../../../../protocol/providers/v1.json")).ok()?;
    let selected = json!({"$defs":schema["$defs"], "$ref":reference});
    let product: Value =
        serde_json::from_str(include_str!("../../../../protocol/product/v1.json")).ok()?;
    let id = product["$id"].as_str()?.to_owned();
    let registry = jsonschema::Registry::new()
        .add(&id, jsonschema::Resource::from_contents(product))
        .ok()?
        .prepare()
        .ok()?;
    jsonschema::options()
        .offline()
        .with_registry(&registry)
        .build(&selected)
        .ok()
}

async fn exchange(
    mut input: impl tokio::io::AsyncWrite + Unpin,
    output: impl tokio::io::AsyncRead + Unpin,
    scope: &str,
    replies: &jsonschema::Validator,
) -> Result<(), Unavailable> {
    let id = uuid::Uuid::new_v4().to_string();
    let request = serde_json::json!({
        "v": 1, "direction": "request", "op": "open", "id": id, "body": { "scope": scope }
    });
    let mut line = request.to_string().into_bytes();
    line.push(b'\n');
    input.write_all(&line).await.map_err(|_| Unavailable)?;
    drop(input);
    let mut bytes = Vec::new();
    output
        .take(FRAME_LIMIT + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| Unavailable)?;
    if bytes.len() as u64 > FRAME_LIMIT || bytes.pop() != Some(b'\n') || bytes.contains(&b'\n') {
        return Err(Unavailable);
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| Unavailable)?;
    let reply = unique_value(text).map_err(|_| Unavailable)?;
    if !replies.is_valid(&reply)
        || reply["op"] != "open"
        || reply["id"] != id
        || reply["classification"] != "shareable"
        || !reply["body"]["capabilities"]
            .as_array()
            .is_some_and(|caps| caps.iter().any(|cap| cap == "read"))
    {
        return Err(Unavailable);
    }
    Ok(())
}

#[cfg(all(test, unix))]
#[path = "../../tests/providers/cleanup.rs"]
mod cleanup;
