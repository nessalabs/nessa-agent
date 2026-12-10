use super::Catalog;
use super::CatalogMembers;
use crate::domain::{override_sha256, CatalogSource, OverrideState};
use nessa_types::agents::runtimes::{CatalogRevision, SnapshotId};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

pub const OVERRIDE_POLL: Duration = Duration::from_secs(10);

pub trait CatalogInputs: Send + Sync {
    fn revision(&self) -> CatalogRevision;
    fn source(&self) -> CatalogSource;
    fn members(&self, override_bytes: Option<&[u8]>) -> Result<CatalogMembers, String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileIdentity {
    pub device: u64,
    pub inode: u64,
    pub size: u64,
    pub modified_ns: i128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverrideRead {
    Missing,
    Present {
        bytes: Vec<u8>,
        identity: FileIdentity,
    },
    Unreadable(String),
}

pub trait OverrideFile: Send + Sync {
    fn identity(&self) -> Result<Option<FileIdentity>, String>;
    fn read(&self) -> OverrideRead;
}

pub trait AcceptedOverrideStore: Send + Sync {
    fn load(&self) -> Result<Option<Vec<u8>>, String>;
    fn save(&self, bytes: Option<&[u8]>) -> Result<(), String>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogChangeCause {
    GatewayStart,
    OverrideFileChanged,
}

impl CatalogChangeCause {
    pub fn name(self) -> &'static str {
        match self {
            Self::GatewayStart => "gateway_start",
            Self::OverrideFileChanged => "override_file_changed",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogOutcome {
    Applied,
    Cleared,
    Refused,
}

impl CatalogOutcome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Cleared => "cleared",
            Self::Refused => "refused",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CatalogAuditRecord {
    pub outcome: CatalogOutcome,
    pub cause: CatalogChangeCause,
    pub override_sha256: Option<String>,
    pub before_sha256: Option<String>,
    pub snapshot_before: Option<SnapshotId>,
    pub snapshot_after: Option<SnapshotId>,
    pub problem: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalogAuditFailed;

pub trait CatalogAudit: Send + Sync {
    fn record(&self, record: &CatalogAuditRecord) -> Result<(), CatalogAuditFailed>;
}

pub struct CatalogPorts {
    pub inputs: Arc<dyn CatalogInputs>,
    pub file: Arc<dyn OverrideFile>,
    pub accepted: Arc<dyn AcceptedOverrideStore>,
    pub audit: Arc<dyn CatalogAudit>,
}

struct Accepted {
    bytes: Option<Vec<u8>>,
    members: CatalogMembers,
}

impl Accepted {
    fn state(&self) -> OverrideState {
        match &self.bytes {
            None => OverrideState::None,
            Some(bytes) => OverrideState::Applied {
                sha256: override_sha256(bytes),
            },
        }
    }
}

struct Held {
    seen: Option<Option<FileIdentity>>,
    accepted: Accepted,
    reported: Option<String>,
    refused: HashSet<String>,
}

pub struct CatalogService {
    catalog: Catalog,
    ports: CatalogPorts,
    held: Mutex<Held>,
}

#[derive(Debug)]
pub struct CatalogStartError(pub String);

impl std::fmt::Display for CatalogStartError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for CatalogStartError {}

struct Evaluated {
    members: CatalogMembers,
    state: OverrideState,
}

impl CatalogService {
    pub fn start(ports: CatalogPorts) -> Result<Self, CatalogStartError> {
        let baseline = ports.inputs.members(None).map_err(CatalogStartError)?;
        let (accepted, reported) = match ports.accepted.load() {
            Ok(None) => (
                Accepted {
                    bytes: None,
                    members: baseline,
                },
                None,
            ),
            Ok(Some(bytes)) => match ports.inputs.members(Some(&bytes)) {
                Ok(members) => (
                    Accepted {
                        bytes: Some(bytes),
                        members,
                    },
                    None,
                ),
                Err(problem) => (
                    Accepted {
                        bytes: None,
                        members: baseline,
                    },
                    Some(format!(
                        "the last accepted override no longer applies: {problem}"
                    )),
                ),
            },
            Err(problem) => (
                Accepted {
                    bytes: None,
                    members: baseline,
                },
                Some(format!("accepted-override.json cannot be read: {problem}")),
            ),
        };
        let mut held = Held {
            seen: None,
            accepted,
            reported,
            refused: HashSet::new(),
        };
        let read = ports.file.read();
        let identity = identity_of(&read);
        let evaluated = match evaluate(
            &ports,
            &mut held,
            read,
            CatalogChangeCause::GatewayStart,
            None,
            SnapshotId::FIRST,
        ) {
            Ok(evaluated) => {
                held.seen = Some(identity);
                evaluated
            }
            Err(Unaudited(problem)) => kept(&held, Some(problem)),
        };
        let catalog = Catalog::start(
            ports.inputs.revision(),
            ports.inputs.source(),
            evaluated.members,
            evaluated.state,
        );
        Ok(Self {
            catalog,
            ports,
            held: Mutex::new(held),
        })
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    pub fn refresh(&self) -> Option<SnapshotId> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let (Ok(identity), Some(seen)) = (self.ports.file.identity(), held.seen) {
            if identity == seen {
                return None;
            }
        }
        let read = self.ports.file.read();
        let identity = identity_of(&read);
        let current = super::CatalogReader::current(&self.catalog);
        let next = current.id().next();
        let evaluated = evaluate(
            &self.ports,
            &mut held,
            read,
            CatalogChangeCause::OverrideFileChanged,
            Some(current.id()),
            next,
        )
        .ok()?;
        if evaluated.members.same_as(current.members())
            && &evaluated.state == current.override_state()
        {
            held.seen = Some(identity);
            return None;
        }
        let published = self
            .catalog
            .publish(
                next,
                self.ports.inputs.revision(),
                self.ports.inputs.source(),
                evaluated.members,
                evaluated.state,
            )
            .ok()?;
        held.seen = Some(identity);
        Some(published)
    }
}

pub async fn keep_current(service: Arc<CatalogService>, every: Duration) {
    loop {
        nessa_timer::clock::sleep(every).await;
        let service = service.clone();
        if tokio::task::spawn_blocking(move || service.refresh())
            .await
            .is_err()
        {
            return;
        }
    }
}

fn identity_of(read: &OverrideRead) -> Option<FileIdentity> {
    match read {
        OverrideRead::Present { identity, .. } => Some(*identity),
        OverrideRead::Missing | OverrideRead::Unreadable(_) => None,
    }
}

struct Unaudited(String);

fn kept(held: &Held, problem: Option<String>) -> Evaluated {
    let state = match problem.or_else(|| held.reported.clone()) {
        Some(problem) => OverrideState::invalid(problem),
        None => held.accepted.state(),
    };
    Evaluated {
        members: held.accepted.members.clone(),
        state,
    }
}

fn evaluate(
    ports: &CatalogPorts,
    held: &mut Held,
    read: OverrideRead,
    cause: CatalogChangeCause,
    before: Option<SnapshotId>,
    after: SnapshotId,
) -> Result<Evaluated, Unaudited> {
    let candidate = match read {
        OverrideRead::Missing => None,
        OverrideRead::Present { bytes, .. } => Some(bytes),
        OverrideRead::Unreadable(problem) => {
            return refuse(
                ports,
                held,
                cause,
                before,
                format!("unreadable:{problem}"),
                format!("override.json cannot be read: {problem}"),
            );
        }
    };
    if candidate == held.accepted.bytes {
        held.reported = None;
        return Ok(kept(held, None));
    }
    let candidate_sha = candidate.as_deref().map(override_sha256);
    let members = match ports.inputs.members(candidate.as_deref()) {
        Ok(members) => members,
        Err(problem) => {
            let key = candidate_sha.unwrap_or_default();
            return refuse(ports, held, cause, before, key, problem);
        }
    };
    let record = CatalogAuditRecord {
        outcome: if candidate.is_some() {
            CatalogOutcome::Applied
        } else {
            CatalogOutcome::Cleared
        },
        cause,
        override_sha256: candidate_sha,
        before_sha256: held.accepted.bytes.as_deref().map(override_sha256),
        snapshot_before: before,
        snapshot_after: Some(after),
        problem: None,
    };
    if ports.audit.record(&record).is_err() {
        return Err(Unaudited(
            "the catalog audit could not be written, so override.json is not applied".into(),
        ));
    }
    if let Err(problem) = ports.accepted.save(candidate.as_deref()) {
        return Err(Unaudited(format!(
            "accepted-override.json could not be written, so override.json is not applied: {problem}"
        )));
    }
    held.accepted = Accepted {
        bytes: candidate,
        members,
    };
    held.reported = None;
    Ok(kept(held, None))
}

fn refuse(
    ports: &CatalogPorts,
    held: &mut Held,
    cause: CatalogChangeCause,
    before: Option<SnapshotId>,
    key: String,
    problem: String,
) -> Result<Evaluated, Unaudited> {
    if held.refused.insert(key.clone()) {
        let record = CatalogAuditRecord {
            outcome: CatalogOutcome::Refused,
            cause,
            override_sha256: (!key.starts_with("unreadable:") && !key.is_empty())
                .then(|| key.clone()),
            before_sha256: held.accepted.bytes.as_deref().map(override_sha256),
            snapshot_before: before,
            snapshot_after: None,
            problem: Some(problem.clone()),
        };
        if ports.audit.record(&record).is_err() {
            held.refused.remove(&key);
            return Err(Unaudited(format!(
                "the catalog audit could not be written, so the refusal is not reported: {problem}"
            )));
        }
    }
    Ok(kept(held, Some(problem)))
}
