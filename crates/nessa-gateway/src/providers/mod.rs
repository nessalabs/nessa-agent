mod infrastructure;

use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::protocol::unique_value;
use nessa_sdk::application::agent_execution::providers::HarnessProcess;
use nessa_timer::clock::timeout;
use serde_json::{json, Value};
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

fn valid_reply(value: &Value) -> bool {
    static VALIDATOR: std::sync::OnceLock<Option<jsonschema::Validator>> =
        std::sync::OnceLock::new();
    VALIDATOR
        .get_or_init(|| validator("#/$defs/reply"))
        .as_ref()
        .is_some_and(|validator| validator.is_valid(value))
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
    let text = std::str::from_utf8(&bytes).map_err(|_| Unavailable)?;
    let reply = unique_value(text).map_err(|_| Unavailable)?;
    if !valid_reply(&reply)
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
