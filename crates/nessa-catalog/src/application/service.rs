use super::Catalog;
use super::CatalogMembers;
use crate::domain::{override_sha256, CatalogSource, OverrideState};
use nessa_types::agents::runtimes::{CatalogRevision, SnapshotId};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

pub const OVERRIDE_POLL: Duration = Duration::from_secs(10);

pub trait CatalogInputs: Send + Sync {
    fn revision(&self) -> CatalogRevision;
    fn source(&self) -> CatalogSource;
    fn members(&self, override_bytes: Option<&[u8]>) -> Result<CatalogMembers, String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OverrideRead {
    Missing,
    Present(Vec<u8>),
    Unreadable(String),
    Changing,
}

pub trait OverrideFile: Send + Sync {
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

#[derive(Clone)]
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
    seen: Option<OverrideRead>,
    accepted: Accepted,
    store_problem: Option<String>,
    unaudited: Option<String>,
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

struct Transition {
    accepted: Accepted,
    state: OverrideState,
    outcome: CatalogOutcome,
    override_sha256: Option<String>,
    problem: Option<String>,
}

impl Transition {
    fn leaves(&self, members: &CatalogMembers, state: &OverrideState) -> bool {
        self.accepted.members.same_as(members) && &self.state == state
    }
}

struct Unaudited(String);

impl CatalogService {
    pub fn start(ports: CatalogPorts) -> Result<Self, CatalogStartError> {
        let baseline = ports.inputs.members(None).map_err(CatalogStartError)?;
        let (accepted, store_problem) = match ports.accepted.load() {
            Ok(None) => (None, None),
            Ok(Some(bytes)) => match ports.inputs.members(Some(&bytes)) {
                Ok(members) => (
                    Some(Accepted {
                        bytes: Some(bytes),
                        members,
                    }),
                    None,
                ),
                Err(problem) => (
                    None,
                    Some(format!(
                        "the last accepted override no longer applies: {problem}"
                    )),
                ),
            },
            Err(problem) => (
                None,
                Some(format!("accepted-override.json cannot be read: {problem}")),
            ),
        };
        let mut held = Held {
            seen: None,
            accepted: accepted.unwrap_or(Accepted {
                bytes: None,
                members: baseline,
            }),
            store_problem,
            unaudited: None,
        };
        let before_state = match &held.store_problem {
            Some(problem) => OverrideState::invalid(problem.clone()),
            None => held.accepted.state(),
        };
        let before_members = held.accepted.members.clone();
        let read = ports.file.read();
        let (members, state) = match transition(&ports, &held, &read) {
            None => (before_members, before_state),
            Some(next) if next.leaves(&before_members, &before_state) => {
                held.seen = Some(read);
                (next.accepted.members, next.state)
            }
            Some(next) => match commit(
                &ports,
                &held,
                next,
                CatalogChangeCause::GatewayStart,
                None,
                SnapshotId::FIRST,
            ) {
                Ok(committed) => {
                    held.seen = Some(read);
                    settle(&mut held, committed)
                }
                Err(Unaudited(problem)) => {
                    held.note_unaudited(problem.clone());
                    (
                        held.accepted.members.clone(),
                        OverrideState::invalid(problem),
                    )
                }
            },
        };
        let catalog = Catalog::start(
            ports.inputs.revision(),
            ports.inputs.source(),
            members,
            state,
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
        let read = self.ports.file.read();
        if held.seen.as_ref() == Some(&read) {
            return None;
        }
        let current = super::CatalogReader::current(&self.catalog);
        let next = transition(&self.ports, &held, &read)?;
        if next.leaves(current.members(), current.override_state()) {
            held.seen = Some(read);
            return None;
        }
        let after = current.id().next();
        let committed = match commit(
            &self.ports,
            &held,
            next,
            CatalogChangeCause::OverrideFileChanged,
            Some(current.id()),
            after,
        ) {
            Ok(committed) => committed,
            Err(Unaudited(problem)) => {
                held.note_unaudited(problem);
                return None;
            }
        };
        let (members, state) = committed.published(&held);
        let published = self.catalog.publish(
            after,
            self.ports.inputs.revision(),
            self.ports.inputs.source(),
            members,
            state,
        );
        match published {
            Ok(id) => {
                settle(&mut held, committed);
                held.seen = Some(read);
                Some(id)
            }
            Err(stale) => {
                tracing::error!(
                    expected = after.get(),
                    current = stale.current.get(),
                    "the catalog moved under the override refresh; it is retried on the next poll"
                );
                None
            }
        }
    }
}

pub async fn keep_current(service: Arc<CatalogService>, every: Duration) {
    loop {
        nessa_timer::clock::sleep(every).await;
        let service = service.clone();
        if let Err(error) = tokio::task::spawn_blocking(move || service.refresh()).await {
            tracing::error!(%error, "the catalog override refresh failed; it is retried on the next poll");
        }
    }
}

fn transition(ports: &CatalogPorts, held: &Held, read: &OverrideRead) -> Option<Transition> {
    let candidate = match read {
        OverrideRead::Changing => return None,
        OverrideRead::Missing => None,
        OverrideRead::Present(bytes) => Some(bytes.clone()),
        OverrideRead::Unreadable(problem) => {
            return Some(refused(
                held,
                None,
                format!("override.json cannot be read: {problem}"),
            ));
        }
    };
    let candidate_sha = candidate.as_deref().map(override_sha256);
    let outcome = if candidate.is_some() {
        CatalogOutcome::Applied
    } else {
        CatalogOutcome::Cleared
    };
    let accepted = if candidate == held.accepted.bytes {
        held.accepted.clone()
    } else {
        match ports.inputs.members(candidate.as_deref()) {
            Ok(members) => Accepted {
                bytes: candidate,
                members,
            },
            Err(problem) => return Some(refused(held, candidate_sha, problem)),
        }
    };
    Some(Transition {
        state: accepted.state(),
        accepted,
        outcome,
        override_sha256: candidate_sha,
        problem: held.store_problem.clone(),
    })
}

fn refused(held: &Held, override_sha256: Option<String>, problem: String) -> Transition {
    Transition {
        accepted: held.accepted.clone(),
        state: OverrideState::invalid(problem.clone()),
        outcome: CatalogOutcome::Refused,
        override_sha256,
        problem: Some(problem),
    }
}

impl Held {
    fn note_unaudited(&mut self, problem: String) {
        if self.unaudited.as_ref() != Some(&problem) {
            tracing::error!(%problem, "the catalog override change is not applied; it is retried on the next poll");
            self.unaudited = Some(problem);
        }
    }
}

enum Committed {
    Changed(Transition),
    Withdrawn(OverrideState),
}

impl Committed {
    fn published(&self, held: &Held) -> (CatalogMembers, OverrideState) {
        match self {
            Self::Changed(next) => (next.accepted.members.clone(), next.state.clone()),
            Self::Withdrawn(state) => (held.accepted.members.clone(), state.clone()),
        }
    }
}

fn settle(held: &mut Held, committed: Committed) -> (CatalogMembers, OverrideState) {
    let published = committed.published(held);
    held.unaudited = None;
    if let Committed::Changed(next) = committed {
        if next.outcome != CatalogOutcome::Refused {
            held.accepted = next.accepted;
            held.store_problem = None;
        }
    }
    published
}

fn commit(
    ports: &CatalogPorts,
    held: &Held,
    next: Transition,
    cause: CatalogChangeCause,
    before: Option<SnapshotId>,
    after: SnapshotId,
) -> Result<Committed, Unaudited> {
    let before_sha256 = held.accepted.bytes.as_deref().map(override_sha256);
    let record = CatalogAuditRecord {
        outcome: next.outcome,
        cause,
        override_sha256: next.override_sha256.clone(),
        before_sha256: before_sha256.clone(),
        snapshot_before: before,
        snapshot_after: Some(after),
        problem: next.problem.clone(),
    };
    if ports.audit.record(&record).is_err() {
        return Err(Unaudited(
            "the catalog audit could not be written, so override.json is not applied".into(),
        ));
    }
    let saves = next.outcome != CatalogOutcome::Refused
        && (next.accepted.bytes != held.accepted.bytes || held.store_problem.is_some());
    if saves {
        if let Err(problem) = ports.accepted.save(next.accepted.bytes.as_deref()) {
            let problem = format!(
                "accepted-override.json could not be written, so override.json is not applied: {problem}"
            );
            let withdrawn = CatalogAuditRecord {
                outcome: CatalogOutcome::Refused,
                cause,
                override_sha256: next.override_sha256,
                before_sha256,
                snapshot_before: before,
                snapshot_after: Some(after),
                problem: Some(problem.clone()),
            };
            if ports.audit.record(&withdrawn).is_err() {
                return Err(Unaudited(problem));
            }
            tracing::error!(%problem, "the catalog override is not applied until override.json changes or the gateway restarts");
            return Ok(Committed::Withdrawn(OverrideState::invalid(problem)));
        }
    }
    Ok(Committed::Changed(next))
}
