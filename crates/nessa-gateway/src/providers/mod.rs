mod infrastructure;

use nessa_auth::application::session::AuthenticatedSession;
use nessa_sdk::application::agent_execution::providers::HarnessProcess;
use nessa_timer::clock::timeout;
use serde::Deserialize;
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::Semaphore;

const FRAME_LIMIT: u64 = 1 << 20;

pub struct Probe {
    organization: String,
    principal: String,
    scope: String,
    slot: Semaphore,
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

#[derive(serde::Serialize, Copy, Clone)]
pub(crate) enum Phase {
    Started,
    Unavailable,
    Readable,
}

impl Probe {
    pub fn local(
        executable: PathBuf,
        scope: String,
        organization: String,
        principal: String,
        audit: PathBuf,
    ) -> Option<Self> {
        if !executable.is_absolute()
            || organization.is_empty()
            || principal.is_empty()
            || !(1..=2048).contains(&scope.chars().count())
        {
            return None;
        }
        Some(Self {
            organization,
            principal,
            scope,
            slot: Semaphore::new(1),
            host: Arc::new(infrastructure::Local { executable, audit }),
        })
    }

    pub(crate) fn matches(&self, session: &AuthenticatedSession) -> bool {
        let context = session.context();
        context.organization_id().as_str() == self.organization
            && context.principal_id().as_str() == self.principal
    }

    pub(crate) fn reserve(&self) -> Option<tokio::sync::SemaphorePermit<'_>> {
        self.slot.try_acquire().ok()
    }

    pub(crate) async fn record(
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

    pub(crate) async fn check(&self) -> Result<(), Unavailable> {
        let HarnessProcess {
            input,
            output,
            mut control,
        } = self.host.start()?;
        let result = timeout(Duration::from_secs(3), exchange(input, output, &self.scope)).await;
        control
            .cleanup(Duration::from_millis(250), Duration::from_secs(1))
            .await
            .map_err(|_| Unavailable)?;
        result.map_err(|_| Unavailable)?
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    v: u8,
    id: String,
    direction: String,
    op: String,
    classification: String,
    body: Open,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Open {
    capabilities: Vec<Capability>,
}

#[derive(Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
enum Capability {
    Read,
    Comment,
    WriteBack,
    Assign,
    LinkChange,
    Push,
    Poll,
    Verdict,
}

async fn exchange(
    mut input: impl tokio::io::AsyncWrite + Unpin,
    output: impl tokio::io::AsyncRead + Unpin,
    scope: &str,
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
    let reply: Reply = serde_json::from_slice(&bytes).map_err(|_| Unavailable)?;
    let capabilities = reply.body.capabilities;
    if reply.v != 1
        || reply.direction != "reply"
        || reply.op != "open"
        || reply.id != id
        || reply.classification != "shareable"
        || !capabilities.contains(&Capability::Read)
        || capabilities
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != capabilities.len()
    {
        return Err(Unavailable);
    }
    Ok(())
}
