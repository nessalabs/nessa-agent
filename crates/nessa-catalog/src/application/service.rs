use super::Catalog;
use super::CatalogMembers;
use crate::domain::{override_sha256, CatalogSource, OverrideState};
use nessa_sdk::application::model_catalog::ModelChoices;
use nessa_types::agents::runtimes::{CatalogRevision, SnapshotId};
use nessa_types::agents::{AgentId, EnabledLaunch};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

pub const OVERRIDE_POLL: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CatalogSources {
    pub layer: Option<Vec<u8>>,
    pub discovery: BTreeMap<AgentId, ModelChoices>,
    pub enablements: BTreeMap<AgentId, EnabledLaunch>,
}

pub trait CatalogInputs: Send + Sync {
    fn revision(&self) -> CatalogRevision;
    fn source(&self) -> CatalogSource;
    fn members_with(
        &self,
        override_bytes: Option<&[u8]>,
        sources: &CatalogSources,
    ) -> Result<CatalogMembers, String>;

    fn members(&self, override_bytes: Option<&[u8]>) -> Result<CatalogMembers, String> {
        self.members_with(override_bytes, &CatalogSources::default())
    }
}

pub trait EnablementStore: Send + Sync {
    fn load(&self) -> Result<BTreeMap<AgentId, EnabledLaunch>, String>;
    fn save(&self, enablements: &BTreeMap<AgentId, EnabledLaunch>) -> Result<(), String>;
}

pub struct NoLayer;

impl OverrideFile for NoLayer {
    fn read(&self) -> OverrideRead {
        OverrideRead::Missing
    }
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
    AgentLayerChanged,
    ModelDiscovery(AgentId),
    AgentEnablement,
}

impl CatalogChangeCause {
    pub fn name(self) -> &'static str {
        match self {
            Self::GatewayStart => "gateway_start",
            Self::OverrideFileChanged => "override_file_changed",
            Self::ModelDiscovery(_) => "model_discovery",
            Self::AgentLayerChanged => "agent_layer_changed",
            Self::AgentEnablement => "agent_enablement",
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
    pub correlation: Option<String>,
    pub agent: Option<AgentId>,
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
    pub layer: Arc<dyn OverrideFile>,
    pub enablements: Arc<dyn EnablementStore>,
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
    sources: CatalogSources,
    layer_seen: Option<OverrideRead>,
    enablements_unreadable: Option<String>,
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
        let (sources, layer_seen, enablements_unreadable) = starting_sources(&ports);
        let baseline = ports
            .inputs
            .members_with(None, &sources)
            .map_err(CatalogStartError)?;
        let (accepted, store_problem) = match ports.accepted.load() {
            Ok(None) => (None, None),
            Ok(Some(bytes)) => match ports.inputs.members_with(Some(&bytes), &sources) {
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
            sources,
            layer_seen,
            enablements_unreadable,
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
        let layered = self.refresh_layer(&mut held);
        self.refresh_override(&mut held).or(layered)
    }

    pub fn replace_choices(
        &self,
        agent: AgentId,
        choices: Option<ModelChoices>,
    ) -> Option<SnapshotId> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if choices.as_ref().is_some_and(|c| c.agent() != agent)
            || held.sources.discovery.get(&agent) == choices.as_ref()
        {
            return None;
        }
        let mut sources = held.sources.clone();
        match choices {
            Some(choices) => {
                sources.discovery.insert(agent, choices);
            }
            None => {
                sources.discovery.remove(&agent);
            }
        }
        match self.republish(
            &mut held,
            sources,
            CatalogChangeCause::ModelDiscovery(agent),
        ) {
            Ok(id) => id,
            Err(
                SourcesRefused::Invalid(problem)
                | SourcesRefused::Unaudited(problem)
                | SourcesRefused::Stale(problem),
            ) => {
                tracing::warn!(agent=agent.name(),%problem,"model discovery was not published");
                None
            }
        }
    }

    fn refresh_layer(&self, held: &mut Held) -> Option<SnapshotId> {
        let read = self.ports.layer.read();
        if held.layer_seen.as_ref() == Some(&read) {
            return None;
        }
        let layer = match &read {
            OverrideRead::Changing => return None,
            OverrideRead::Missing => None,
            OverrideRead::Present(bytes) => Some(bytes.clone()),
            OverrideRead::Unreadable(problem) => {
                if self.refuse(
                    held,
                    CatalogChangeCause::AgentLayerChanged,
                    format!("the catalog agent layer cannot be read: {problem}"),
                ) {
                    held.layer_seen = Some(read);
                }
                return None;
            }
        };
        let sources = CatalogSources {
            layer,
            ..held.sources.clone()
        };
        match self.republish(held, sources, CatalogChangeCause::AgentLayerChanged) {
            Ok(published) => {
                held.layer_seen = Some(read);
                published
            }
            Err(SourcesRefused::Invalid(problem)) => {
                if self.refuse(held, CatalogChangeCause::AgentLayerChanged, problem) {
                    held.layer_seen = Some(read);
                }
                None
            }
            Err(SourcesRefused::Unaudited(problem) | SourcesRefused::Stale(problem)) => {
                held.note_unaudited(problem);
                None
            }
        }
    }

    fn refuse(&self, held: &mut Held, cause: CatalogChangeCause, problem: String) -> bool {
        let current = super::CatalogReader::current(&self.catalog);
        let record = CatalogAuditRecord {
            outcome: CatalogOutcome::Refused,
            cause,
            override_sha256: held.accepted.bytes.as_deref().map(override_sha256),
            before_sha256: held.accepted.bytes.as_deref().map(override_sha256),
            snapshot_before: Some(current.id()),
            snapshot_after: None,
            problem: Some(problem.clone()),
            correlation: None,
            agent: None,
        };
        if self.ports.audit.record(&record).is_err() {
            held.note_unaudited(format!(
                "the catalog audit could not be written, so the refusal of a catalog change is retried: {problem}"
            ));
            return false;
        }
        tracing::error!(%problem, "a catalog change is refused; the current snapshot stays");
        true
    }

    fn republish(
        &self,
        held: &mut Held,
        sources: CatalogSources,
        cause: CatalogChangeCause,
    ) -> Result<Option<SnapshotId>, SourcesRefused> {
        let members = self
            .ports
            .inputs
            .members_with(held.accepted.bytes.as_deref(), &sources)
            .map_err(SourcesRefused::Invalid)?;
        let current = super::CatalogReader::current(&self.catalog);
        if members.same_as(current.members()) {
            held.sources = sources;
            held.accepted.members = members;
            return Ok(None);
        }
        let after = current.id().next();
        let record = CatalogAuditRecord {
            outcome: CatalogOutcome::Applied,
            cause,
            override_sha256: held.accepted.bytes.as_deref().map(override_sha256),
            before_sha256: held.accepted.bytes.as_deref().map(override_sha256),
            snapshot_before: Some(current.id()),
            snapshot_after: Some(after),
            problem: None,
            correlation: None,
            agent: match cause {
                CatalogChangeCause::ModelDiscovery(agent) => Some(agent),
                _ => None,
            },
        };
        if self.ports.audit.record(&record).is_err() {
            return Err(SourcesRefused::Unaudited(
                "the catalog audit could not be written, so the catalog change is not applied"
                    .into(),
            ));
        }
        let id = self
            .catalog
            .publish(
                after,
                self.ports.inputs.revision(),
                self.ports.inputs.source(),
                members.clone(),
                current.override_state().clone(),
            )
            .map_err(|stale| {
                SourcesRefused::Stale(format!(
                    "the catalog moved under a change (now {}); it is retried",
                    stale.current.get()
                ))
            })?;
        held.sources = sources;
        held.accepted.members = members;
        Ok(Some(id))
    }

    pub fn enablement(&self, agent: AgentId) -> Option<EnablementView> {
        let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let current = super::CatalogReader::current(&self.catalog);
        let launch_digest = current
            .agents()
            .described(agent)
            .and_then(|entry| entry.standard())
            .map(|facts| facts.entry().launch_digest.clone());
        let enabled_digest = held
            .sources
            .enablements
            .get(&agent)
            .map(|enabled| enabled.launch_digest.clone());
        (launch_digest.is_some() || enabled_digest.is_some()).then_some(EnablementView {
            launch_digest,
            enabled_digest,
        })
    }

    pub fn set_enabled(
        &self,
        agent: AgentId,
        request: &EnablementRequest,
        correlation: &str,
    ) -> Result<EnablementChange, EnablementRefusal> {
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(problem) = &held.enablements_unreadable {
            return Err(EnablementRefusal::Storage(problem.clone()));
        }
        let current = super::CatalogReader::current(&self.catalog);
        let facts = current
            .agents()
            .described(agent)
            .and_then(|entry| entry.standard());
        let stored = held.sources.enablements.get(&agent).cloned();
        let mut sources = held.sources.clone();
        let (enabled, launch_digest) = match request {
            EnablementRequest::Enable { launch_digest } => {
                let facts = facts.ok_or(EnablementRefusal::NotCatalogAgent)?;
                let current_digest = &facts.entry().launch_digest;
                if current_digest != launch_digest {
                    return Err(EnablementRefusal::LaunchChanged {
                        current: current_digest.clone(),
                    });
                }
                sources.enablements.insert(agent, facts.enabling());
                (true, current_digest.clone())
            }
            EnablementRequest::Disable => {
                let digest = match (&stored, facts) {
                    (Some(stored), _) => stored.launch_digest.clone(),
                    (None, Some(facts)) => facts.entry().launch_digest.clone(),
                    (None, None) => return Err(EnablementRefusal::NotCatalogAgent),
                };
                sources.enablements.remove(&agent);
                (false, digest)
            }
        };
        let change = EnablementChange {
            agent,
            enabled,
            launch_digest,
            previous: stored,
            snapshot: current.id(),
        };
        if sources == held.sources {
            return Ok(change);
        }
        let members = self
            .ports
            .inputs
            .members_with(held.accepted.bytes.as_deref(), &sources)
            .map_err(EnablementRefusal::Invalid)?;
        let after = (!members.same_as(current.members())).then(|| current.id().next());
        let record = |outcome, problem| CatalogAuditRecord {
            outcome,
            cause: CatalogChangeCause::AgentEnablement,
            override_sha256: None,
            before_sha256: None,
            snapshot_before: Some(current.id()),
            snapshot_after: after,
            problem,
            correlation: Some(correlation.to_owned()),
            agent: Some(agent),
        };
        if self
            .ports
            .audit
            .record(&record(CatalogOutcome::Applied, None))
            .is_err()
        {
            return Err(EnablementRefusal::Unaudited(
                "the catalog audit could not be written, so the enablement is not applied".into(),
            ));
        }
        if let Err(problem) = self.ports.enablements.save(&sources.enablements) {
            let problem = format!("enablement.json could not be written: {problem}");
            if self
                .ports
                .audit
                .record(&record(CatalogOutcome::Refused, Some(problem.clone())))
                .is_err()
            {
                tracing::error!(%problem, "the withdrawal of an enablement could not be audited");
            }
            return Err(EnablementRefusal::Storage(problem));
        }
        let snapshot = match after {
            None => current.id(),
            Some(after) => match self.catalog.publish(
                after,
                self.ports.inputs.revision(),
                self.ports.inputs.source(),
                members.clone(),
                current.override_state().clone(),
            ) {
                Ok(id) => id,
                Err(stale) => {
                    let problem = format!(
                        "the catalog moved under an enablement (now {}); it is not applied",
                        stale.current.get()
                    );
                    if let Err(kept) = self.ports.enablements.save(&held.sources.enablements) {
                        held.enablements_unreadable = Some(format!(
                            "enablement.json holds an enablement that was not published: {kept}"
                        ));
                    }
                    if self
                        .ports
                        .audit
                        .record(&record(CatalogOutcome::Refused, Some(problem.clone())))
                        .is_err()
                    {
                        tracing::error!(%problem, "the withdrawal of an enablement could not be audited");
                    }
                    return Err(EnablementRefusal::Stale(problem));
                }
            },
        };
        held.sources = sources;
        held.accepted.members = members;
        Ok(EnablementChange { snapshot, ..change })
    }

    fn refresh_override(&self, held: &mut Held) -> Option<SnapshotId> {
        let read = self.ports.file.read();
        if held.seen.as_ref() == Some(&read) {
            return None;
        }
        let current = super::CatalogReader::current(&self.catalog);
        let next = transition(&self.ports, held, &read)?;
        if next.leaves(current.members(), current.override_state()) {
            held.seen = Some(read);
            return None;
        }
        let after = current.id().next();
        let committed = match commit(
            &self.ports,
            held,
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
        let (members, state) = committed.published(held);
        let published = self.catalog.publish(
            after,
            self.ports.inputs.revision(),
            self.ports.inputs.source(),
            members,
            state,
        );
        match published {
            Ok(id) => {
                settle(held, committed);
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnablementChange {
    pub agent: AgentId,
    pub enabled: bool,
    pub launch_digest: String,
    pub previous: Option<EnabledLaunch>,
    pub snapshot: SnapshotId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnablementView {
    pub launch_digest: Option<String>,
    pub enabled_digest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnablementRequest {
    Enable { launch_digest: String },
    Disable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EnablementRefusal {
    NotCatalogAgent,
    LaunchChanged { current: String },
    Invalid(String),
    Storage(String),
    Unaudited(String),
    Stale(String),
}

enum SourcesRefused {
    Invalid(String),
    Unaudited(String),
    Stale(String),
}

fn starting_sources(
    ports: &CatalogPorts,
) -> (CatalogSources, Option<OverrideRead>, Option<String>) {
    let (enablements, unreadable) = match ports.enablements.load() {
        Ok(enablements) => (enablements, None),
        Err(problem) => {
            tracing::error!(%problem, "agent enablements cannot be read; no catalog agent is enabled and none can be changed until the gateway restarts with a readable file");
            (
                BTreeMap::new(),
                Some(format!("enablement.json cannot be read: {problem}")),
            )
        }
    };
    let read = ports.layer.read();
    let layer = match &read {
        OverrideRead::Present(bytes) => Some(bytes.clone()),
        _ => None,
    };
    let sources = CatalogSources {
        layer,
        enablements,
        ..Default::default()
    };
    match ports.inputs.members_with(None, &sources) {
        Ok(_) => (sources, Some(read), unreadable),
        Err(problem) => {
            tracing::error!(%problem, "the catalog agent layer is refused at start");
            (
                CatalogSources {
                    layer: None,
                    ..sources
                },
                None,
                unreadable,
            )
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
        match ports
            .inputs
            .members_with(candidate.as_deref(), &held.sources)
        {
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
        correlation: None,
        agent: None,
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
                correlation: None,
                agent: None,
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
