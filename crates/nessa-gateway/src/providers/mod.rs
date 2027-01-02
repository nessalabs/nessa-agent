pub(crate) mod board;
pub mod github_host;
mod infrastructure;
pub(crate) mod mcp;
pub mod slot_pages;
pub(crate) mod slot_reads;
pub mod slots;
pub mod writes;

use self::infrastructure::Local;
use crate::conversation::domain::ChannelId;
use jsonschema::{Registry, Resource, Validator};
use nessa_agent_ports::agent_execution::providers::{HarnessControl, HarnessProcess};
use nessa_agent_ports::local_programs::LocalPrograms;
use nessa_auth::application::{ports::Clock, session::AuthenticatedSession};
use nessa_issues::domain::ProjectId;
use nessa_protocol::protocol::unique_value;
use nessa_timer::clock::timeout;
use serde::Serialize;
use serde_json::{json, Value};
use std::{future::Future, path::PathBuf, sync::Arc, time::Duration};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::Mutex;
use uuid::Uuid;

const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(3);
const MCP_EXCHANGE_TIMEOUT: Duration = Duration::from_secs(60);
const CLEANUP_GRACE: Duration = Duration::from_millis(250);
const CLEANUP_KILL: Duration = Duration::from_secs(1);
pub const FRAME_LIMIT: u64 = 1 << 20;

pub(crate) struct Binding {
    pub(crate) registration: Uuid,
    pub(crate) durable: bool,
    pub(crate) provider_id: String,
    pub(crate) project: ProjectId,
}

pub struct Probe {
    pub(crate) binding: Option<Binding>,
    organization: String,
    principal: String,
    scope: String,
    slot: Arc<Mutex<Slot>>,
    replies: &'static Validator,
    host: Arc<dyn Host>,
    pub(crate) mcp: Option<McpSource>,
}

#[derive(Clone)]
pub struct McpConnections {
    pub over: Arc<dyn nessa_agent_ports::agent_execution::mcp_servers::McpOverStreams>,
    pub clock: Arc<dyn nessa_agent_ports::clock::Clock>,
}

pub(crate) struct McpSource {
    pub(crate) scopes: Vec<String>,
    pub(crate) mirrors: Arc<dyn nessa_issues::application::MirrorStore>,
    pub(crate) journal: Arc<dyn nessa_issues::application::ProviderWriteJournal>,
    pub(crate) connections: McpConnections,
    pub(crate) run: String,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Unavailable;

trait Host: Send + Sync {
    fn executable(&self) -> &std::path::Path;
    fn start(&self) -> Result<HarnessProcess, Unavailable>;
    fn record(&self, evidence: Evidence) -> Result<(), Unavailable>;
    fn pending(&self, _token: &str) -> Result<bool, Unavailable> {
        Err(Unavailable)
    }
}

#[derive(Serialize)]
struct Evidence {
    operation: String,
    credential_id: String,
    organization: String,
    principal: String,
    phase: Phase,
    at: u64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) enum ClosePhase {
    Started,
    Pending(String),
    Receipt(String),
    Finished(nessa_contract_work::shapes::ProviderCloseOutcome),
    Denied,
}

pub(crate) enum Note {
    Sync(SyncPhase),
    Close(ClosePhase),
    Mirrors(mcp::MirrorAudit),
}

#[derive(Serialize, Clone, Debug, PartialEq)]
enum Phase {
    Sync(SyncPhase),
    Close(ClosePhase),
    Mirrors(mcp::MirrorAudit),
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

#[derive(Serialize, Copy, Clone, Debug, PartialEq)]
enum Exchange {
    Readable,
    Unavailable,
    TimedOut,
}

#[derive(Serialize, Copy, Clone, Debug, PartialEq)]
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

pub(crate) struct Permit {
    _slot: tokio::sync::OwnedMutexGuard<Slot>,
}

enum Slot {
    Idle,
    Opening,
    Running(Uuid, Box<dyn HarnessControl>),
}

impl Slot {
    async fn release(&mut self) -> Cleanup {
        let Self::Running(_, control) = self else {
            return Cleanup::Uncertain;
        };
        match control.cleanup(CLEANUP_GRACE, CLEANUP_KILL).await {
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

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) enum SyncPhase {
    Started,
    Committed,
    Unconfirmed,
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
        programs: Arc<dyn LocalPrograms>,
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
            binding: None,
            organization,
            principal,
            scope,
            slot: Arc::new(Mutex::new(Slot::Idle)),
            replies: validator("#/$defs/reply")?,
            host: Arc::new(Local {
                executable,
                audit,
                programs,
            }),
            mcp: None,
        })
    }

    pub fn over_mcp(
        mut self,
        scopes: Vec<String>,
        mirrors: Arc<dyn nessa_issues::application::MirrorStore>,
        journal: Arc<dyn nessa_issues::application::ProviderWriteJournal>,
        connections: McpConnections,
    ) -> Option<Self> {
        let unique: std::collections::BTreeSet<&String> = scopes.iter().collect();
        if scopes.is_empty()
            || unique.len() != scopes.len()
            || scopes
                .iter()
                .any(|scope| scope.is_empty() || scope.len() > 2048)
        {
            return None;
        }
        self.mcp = Some(McpSource {
            scopes,
            mirrors,
            journal,
            connections,
            run: Uuid::new_v4().to_string(),
        });
        Some(self)
    }

    pub fn for_project(mut self, provider_id: String, project: &str) -> Option<Self> {
        if !validator("#/$defs/key")?.is_valid(&json!(provider_id)) {
            return None;
        }
        ChannelId::new(project).ok()?;
        self.binding = Some(Binding {
            registration: Uuid::new_v4(),
            durable: false,
            provider_id,
            project: ProjectId::new(project).ok()?,
        });
        Some(self)
    }

    pub fn persistent(mut self, instance: &str) -> Option<Self> {
        use sha2::{Digest, Sha256};
        let binding = self.binding.as_mut()?;
        let generation = Uuid::parse_str(instance).ok()?;
        if generation.is_nil() {
            return None;
        }
        let tuple = json!([
            generation.to_string(),
            self.host.executable().to_str()?,
            self.organization,
            self.principal,
            binding.provider_id,
            binding.project.as_str(),
            self.scope
        ]);
        let digest = Sha256::digest(tuple.to_string().as_bytes());
        binding.registration = Uuid::from_slice(&digest[..16]).ok()?;
        binding.durable = true;
        Some(self)
    }

    pub(crate) fn matches(&self, session: &AuthenticatedSession) -> bool {
        let context = session.context();
        context.organization_id().as_str() == self.organization
            && context.principal_id().as_str() == self.principal
    }

    pub(crate) async fn attempt(
        &self,
        session: &AuthenticatedSession,
        clock: &dyn Clock,
        selecting: bool,
        launch: impl Future<Output = Option<AuthenticatedSession>>,
        cleanup: impl Future<Output = Option<AuthenticatedSession>>,
    ) -> Result<bool, ProbeError> {
        self.run(
            session,
            clock,
            launch,
            cleanup,
            &mut board::Job::Probe {
                poll: selecting && self.binding.as_ref().is_some_and(|binding| binding.durable),
            },
            None,
        )
        .await
        .map(|permit| permit.is_some())
    }

    pub(crate) async fn run(
        &self,
        session: &AuthenticatedSession,
        clock: &dyn Clock,
        launch: impl Future<Output = Option<AuthenticatedSession>>,
        cleanup: impl Future<Output = Option<AuthenticatedSession>>,
        job: &mut board::Job,
        scope: Option<board::Scope<'_>>,
    ) -> Result<Option<Permit>, ProbeError> {
        let mut slot = if matches!(
            job,
            board::Job::Read(..) | board::Job::Write(..) | board::Job::Slot(..)
        ) {
            timeout(EXCHANGE_TIMEOUT, self.slot.clone().lock_owned())
                .await
                .map_err(|_| ProbeError::Busy)?
        } else {
            self.slot
                .clone()
                .try_lock_owned()
                .map_err(|_| ProbeError::Busy)?
        };
        if matches!(*slot, Slot::Opening) || !self.matches(session) {
            return Err(ProbeError::Busy);
        }
        let operation = scope.map_or_else(Uuid::new_v4, |s| s.operation);
        let record = |phase| self.record(operation, session, phase, clock.unix_milliseconds());
        let intent = record(Phase::Started).await;
        if intent.is_err() && !matches!(*slot, Slot::Running(..)) {
            return Err(ProbeError::Audit);
        }
        let admission = match *slot {
            Slot::Running(..) => cleanup.await,
            Slot::Idle => launch.await,
            Slot::Opening => None,
        };
        let phase = if admission.is_some_and(|caller| self.matches(&caller)) {
            self.check(&mut slot, operation, job, scope).await
        } else {
            Phase::NotLaunched
        };
        record(phase.clone()).await.map_err(|_| ProbeError::Audit)?;
        intent.map_err(|_| ProbeError::Audit)?;
        Ok(phase.readable().then_some(Permit { _slot: slot }))
    }

    pub(crate) async fn note(
        &self,
        operation: Uuid,
        session: &AuthenticatedSession,
        note: Note,
        clock: &dyn Clock,
    ) -> Result<(), Unavailable> {
        let phase = match note {
            Note::Sync(phase) => Phase::Sync(phase),
            Note::Close(phase) => Phase::Close(phase),
            Note::Mirrors(audit) => Phase::Mirrors(audit),
        };
        self.record(operation, session, phase, clock.unix_milliseconds())
            .await
    }

    async fn record(
        &self,
        operation: Uuid,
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
        nessa_telemetry::blocking(move || host.record(evidence))
            .await
            .map_err(|_| Unavailable)?
    }

    async fn check(
        &self,
        slot: &mut Slot,
        operation: Uuid,
        job: &mut board::Job,
        scope: Option<board::Scope<'_>>,
    ) -> Phase {
        match slot {
            Slot::Running(original, _) => {
                return Phase::Retry {
                    original: original.to_string(),
                    cleanup: slot.release().await,
                };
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
        let answered = match &self.mcp {
            Some(source) => {
                timeout(
                    MCP_EXCHANGE_TIMEOUT,
                    mcp::exchange(input, output, job, source, scope),
                )
                .await
            }
            None => timeout(EXCHANGE_TIMEOUT, job.exchange(input, output, self, scope)).await,
        };
        let exchange = match answered {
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

fn validator(reference: &str) -> Option<&'static Validator> {
    static VALIDATORS: std::sync::LazyLock<Option<Vec<(&str, Validator)>>> =
        std::sync::LazyLock::new(|| {
            let schema: Value =
                serde_json::from_str(include_str!("../../../../protocol/providers/v1.json"))
                    .ok()?;
            let product = nessa_product_values::schema::area_schema(
                "work",
                nessa_contract_work::schema::SCHEMA_JSON,
            );
            let id = product["$id"].as_str()?.to_owned();
            let registry = Registry::new()
                .add(&id, Resource::from_contents(product))
                .ok()?
                .prepare()
                .ok()?;
            ["key", "reply", "issue", "review", "failure"]
                .into_iter()
                .map(|name| {
                    let selected =
                        json!({"$defs":schema["$defs"], "$ref":format!("#/$defs/{name}")});
                    let built = jsonschema::options()
                        .offline()
                        .with_registry(&registry)
                        .build(&selected)
                        .ok()?;
                    Some((name, built))
                })
                .collect()
        });
    let name = reference.strip_prefix("#/$defs/")?;
    VALIDATORS
        .as_ref()?
        .iter()
        .find_map(|(key, built)| (*key == name).then_some(built))
}

fn request_line(op: &str, id: &str, body: Value) -> Result<Vec<u8>, Unavailable> {
    let mut line = json!({"v":1,"direction":"request","op":op,"id":id,"body":body})
        .to_string()
        .into_bytes();
    line.push(b'\n');
    if line.len() as u64 > FRAME_LIMIT {
        return Err(Unavailable);
    }
    Ok(line)
}

async fn exchange(
    mut input: impl AsyncWrite + Unpin,
    output: impl AsyncRead + Unpin,
    scope: &str,
    replies: &Validator,
    poll: bool,
) -> Result<(), Unavailable> {
    let id = Uuid::new_v4().to_string();
    let line = request_line("open", &id, json!({ "scope": scope }))?;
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
    match readable(text, &id, replies, poll)? {
        Readable::Shareable => Ok(()),
        Readable::LocalOnly => Err(Unavailable),
    }
}

enum Readable {
    Shareable,
    LocalOnly,
}

fn readable(
    text: &str,
    id: &str,
    replies: &Validator,
    poll: bool,
) -> Result<Readable, Unavailable> {
    let reply = unique_value(text).map_err(|_| Unavailable)?;
    let classification = classify_reply(&reply, id, "open", replies)?;
    let caps = capabilities(&reply["body"])?;
    if poll && !caps.poll {
        return Err(Unavailable);
    }
    Ok(classification)
}

struct Capabilities {
    poll: bool,
    write_back: bool,
}

fn capabilities(body: &Value) -> Result<Capabilities, Unavailable> {
    let caps = body["capabilities"].as_array().ok_or(Unavailable)?;
    let has = |name: &str| caps.iter().any(|value| value == name);
    if !has("read") {
        return Err(Unavailable);
    }
    Ok(Capabilities {
        poll: has("poll"),
        write_back: has("writeBack"),
    })
}

fn classify_reply(
    reply: &Value,
    id: &str,
    op: &str,
    replies: &Validator,
) -> Result<Readable, Unavailable> {
    if reply["id"] != id || reply["op"] != op || !replies.is_valid(reply) {
        return Err(Unavailable);
    }
    match reply["classification"].as_str() {
        Some("shareable") => Ok(Readable::Shareable),
        Some("localOnly") => Ok(Readable::LocalOnly),
        _ => Err(Unavailable),
    }
}

#[cfg(all(test, unix))]
#[path = "../../tests/providers/process.rs"]
mod process;

#[cfg(all(test, unix))]
#[path = "../../tests/providers/cleanup.rs"]
mod cleanup;
