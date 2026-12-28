use super::host_environment::{Capture, CaptureState, CapturedEnvironment, HostEnvironment};
use super::host_runtimes::{
    AdmittedRuntime, CandidateRefusal, HostRuntimes, RuntimeCommandRefusal, RuntimeUpdate,
    UpdateStart,
};
use super::reported_version::VerifiedVersion;
use crate::agents::domain::runtime_resolution::{
    decide, status, update_plan, CandidateRank, CaptureView, Decision, FileIdentity, Probed,
    ProbedCandidate, StatusInputs, UpdateMark, UpdatePlan,
};
use nessa_catalog::application::{CatalogAdmission, CatalogReader, CatalogSnapshot};
use nessa_catalog::domain::{AgentRuntimeRules, BandAdapter, CliVersion, Platform};
use nessa_types::agents::runtimes::{
    AgentRuntimeStatus, InvalidReason, RuntimeNote, RuntimeRefusal, UpdateTrouble,
};
use nessa_types::agents::AgentId;
use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use tokio::sync::{watch, Semaphore};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inspection {
    Absent,
    Invalid(InvalidReason),
    File {
        executable: PathBuf,
        identity: FileIdentity,
    },
}

pub type VersionAnswer = Pin<Box<dyn Future<Output = Option<String>> + Send>>;

pub trait RuntimeProbe: Send + Sync {
    fn inspect(&self, path: &Path) -> Inspection;
    fn version(
        &self,
        program: &Path,
        arguments: &[String],
        search_path: &[PathBuf],
    ) -> VersionAnswer;
}

pub trait RuntimePins: Send + Sync {
    fn pin(&self, agent: AgentId) -> Option<PathBuf>;
}

pub trait RuntimeNotes: Send + Sync {
    fn notes(&self, agent: AgentId, capture: &Capture) -> Vec<RuntimeNote>;
}

pub struct NoRuntimePins;

impl RuntimePins for NoRuntimePins {
    fn pin(&self, _: AgentId) -> Option<PathBuf> {
        None
    }
}

#[derive(Clone, Debug)]
pub struct HostRuntimeSettings {
    pub platform: Platform,
    pub home: Option<PathBuf>,
    pub process_path: Vec<PathBuf>,
    pub adapters: BTreeMap<AgentId, BandAdapter>,
    pub probe_permits: usize,
    pub max_candidates: usize,
}

impl HostRuntimeSettings {
    pub fn of_this_process(adapters: BTreeMap<AgentId, BandAdapter>) -> Self {
        Self {
            platform: if cfg!(target_os = "macos") {
                Platform::Macos
            } else {
                Platform::Linux
            },
            home: std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|home| home.is_absolute()),
            process_path: std::env::var_os("PATH")
                .map(|path| search_path(&path))
                .unwrap_or_default(),
            adapters,
            probe_permits: 4,
            max_candidates: 16,
        }
    }
}

pub fn search_path(value: &std::ffi::OsStr) -> Vec<PathBuf> {
    std::env::split_paths(value)
        .filter(|entry| entry.is_absolute())
        .collect()
}

pub struct HostRuntimeParts {
    pub environment: Arc<dyn HostEnvironment>,
    pub catalog: Arc<dyn CatalogReader>,
    pub probe: Arc<dyn RuntimeProbe>,
    pub pins: Arc<dyn RuntimePins>,
    pub notes: Arc<dyn RuntimeNotes>,
    pub settings: HostRuntimeSettings,
}

pub struct LocalHostRuntimes {
    shared: Arc<Shared>,
}

struct Shared {
    environment: Arc<dyn HostEnvironment>,
    catalog: Arc<dyn CatalogReader>,
    probe: Arc<dyn RuntimeProbe>,
    pins: Arc<dyn RuntimePins>,
    notes: Arc<dyn RuntimeNotes>,
    settings: HostRuntimeSettings,
    entries: Mutex<BTreeMap<AgentId, Entry>>,
    versions: Mutex<VersionAnswers>,
    changes: watch::Sender<()>,
    permits: Arc<Semaphore>,
    handle: tokio::runtime::Handle,
}

type VersionKey = (PathBuf, PathBuf, FileIdentity, Vec<String>, Vec<PathBuf>);

#[derive(Default)]
struct VersionAnswers {
    epoch: u64,
    known: HashMap<VersionKey, String>,
}

struct Entry {
    generation: u64,
    status: AgentRuntimeStatus,
    resolved: Option<Arc<Resolved>>,
    update: UpdateMark,
}

impl Entry {
    fn unresolved(agent: AgentId) -> Self {
        Self {
            generation: 0,
            status: AgentRuntimeStatus::resolving(agent, 0),
            resolved: None,
            update: UpdateMark::None,
        }
    }

    fn look_again(&mut self, agent: AgentId) -> u64 {
        self.generation += 1;
        self.resolved = None;
        self.status = AgentRuntimeStatus {
            update: self.update.shown(false),
            update_trouble: self.update.trouble(),
            ..AgentRuntimeStatus::resolving(agent, self.generation)
        };
        self.generation
    }

    fn updating(&self) -> bool {
        self.update == UpdateMark::Running
    }
}

struct Resolved {
    capture: Capture,
    pin: Option<PathBuf>,
    detection: Option<DetectionKey>,
    candidates: Vec<ProbedCandidate>,
    notes: Vec<RuntimeNote>,
}

#[derive(PartialEq, Eq)]
struct DetectionKey {
    names: Vec<String>,
    macos: Vec<String>,
    linux: Vec<String>,
    version_arguments: Vec<String>,
    version_pattern: String,
}

impl DetectionKey {
    fn of(rules: &AgentRuntimeRules) -> Self {
        let detection = &rules.detection;
        Self {
            names: detection.names.clone(),
            macos: detection.fallback_paths.macos.clone(),
            linux: detection.fallback_paths.linux.clone(),
            version_arguments: detection.version_arguments.clone(),
            version_pattern: detection.version_pattern.as_str().to_owned(),
        }
    }
}

impl LocalHostRuntimes {
    pub fn start(parts: HostRuntimeParts) -> Self {
        let listed: Vec<AgentId> = parts.catalog.current().agents().ids().collect();
        let entries = listed
            .iter()
            .map(|agent| (*agent, Entry::unresolved(*agent)))
            .collect();
        let shared = Arc::new(Shared {
            permits: Arc::new(Semaphore::new(parts.settings.probe_permits.max(1))),
            environment: parts.environment,
            catalog: parts.catalog,
            probe: parts.probe,
            pins: parts.pins,
            notes: parts.notes,
            settings: parts.settings,
            entries: Mutex::new(entries),
            versions: Mutex::new(VersionAnswers::default()),
            changes: watch::channel(()).0,
            handle: tokio::runtime::Handle::current(),
        });
        let captures = shared.environment.changes();
        let snapshots = shared.catalog.changes();
        shared.reprobe(&listed, false);
        shared
            .handle
            .spawn(follow(Arc::downgrade(&shared), captures, snapshots));
        Self { shared }
    }
}

async fn follow(
    shared: Weak<Shared>,
    mut captures: watch::Receiver<super::host_environment::CaptureGeneration>,
    mut snapshots: watch::Receiver<nessa_types::agents::runtimes::SnapshotId>,
) {
    let mut capturing = true;
    let mut publishing = true;
    while capturing || publishing {
        tokio::select! {
            changed = captures.changed(), if capturing => match (changed, shared.upgrade()) {
                (Ok(()), Some(shared)) => {
                    shared.reprobe(&shared.listed(), false);
                }
                (Err(_), Some(_)) => capturing = false,
                (_, None) => return,
            },
            changed = snapshots.changed(), if publishing => match (changed, shared.upgrade()) {
                (Ok(()), Some(shared)) => shared.republish(),
                (Err(_), Some(_)) => publishing = false,
                (_, None) => return,
            },
        }
    }
}

impl Shared {
    fn entries(&self) -> MutexGuard<'_, BTreeMap<AgentId, Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn adapter(&self, agent: AgentId) -> BandAdapter {
        self.settings
            .adapters
            .get(&agent)
            .cloned()
            .unwrap_or(BandAdapter::Direct)
    }

    fn reprobe(self: &Arc<Self>, agents: &[AgentId], forget_versions: bool) -> Vec<(AgentId, u64)> {
        if forget_versions {
            let mut versions = self.versions.lock().unwrap_or_else(PoisonError::into_inner);
            versions.epoch += 1;
            versions.known.clear();
        }
        let started = {
            let mut entries = self.entries();
            agents
                .iter()
                .filter_map(|agent| {
                    let entry = entries.get_mut(agent)?;
                    entry.update = entry.update.after_another_look();
                    Some((*agent, entry.look_again(*agent)))
                })
                .collect::<Vec<_>>()
        };
        self.look(&started);
        started
    }

    fn look(self: &Arc<Self>, started: &[(AgentId, u64)]) {
        self.changes.send_replace(());
        for (agent, generation) in started {
            self.handle
                .spawn(resolve(self.clone(), *agent, *generation));
        }
    }

    fn listed(&self) -> Vec<AgentId> {
        self.catalog.current().agents().ids().collect()
    }

    fn republish(self: &Arc<Self>) {
        let snapshot = self.catalog.current();
        let unresolved = {
            let mut entries = self.entries();
            for agent in snapshot.agents().ids() {
                entries
                    .entry(agent)
                    .or_insert_with(|| Entry::unresolved(agent));
            }
            let mut unresolved = Vec::new();
            for (agent, entry) in entries.iter_mut() {
                let detection = snapshot.runtimes().agent(*agent).map(DetectionKey::of);
                match entry
                    .resolved
                    .as_ref()
                    .filter(|resolved| resolved.detection == detection)
                {
                    Some(resolved) => {
                        entry.generation += 1;
                        entry.status = self.compute(
                            *agent,
                            entry.generation,
                            resolved,
                            &snapshot,
                            entry.update,
                        );
                    }
                    None => unresolved.push((*agent, entry.look_again(*agent))),
                }
            }
            unresolved
        };
        self.look(&unresolved);
    }

    fn decision(
        &self,
        agent: AgentId,
        resolved: &Resolved,
        snapshot: &CatalogSnapshot,
    ) -> (Decision, Option<AgentRuntimeRules>) {
        let rules = snapshot.runtimes().agent(agent).cloned();
        let adapter = self.adapter(agent);
        let band = rules.as_ref().and_then(|rules| rules.band(&adapter));
        (
            decide(
                &resolved.candidates,
                resolved.pin.is_some(),
                view(&resolved.capture.state),
                band,
            ),
            rules,
        )
    }

    fn compute(
        &self,
        agent: AgentId,
        generation: u64,
        resolved: &Resolved,
        snapshot: &CatalogSnapshot,
        mark: UpdateMark,
    ) -> AgentRuntimeStatus {
        let (decision, rules) = self.decision(agent, resolved, snapshot);
        let adapter = self.adapter(agent);
        status(StatusInputs {
            agent,
            generation,
            candidates: &resolved.candidates,
            decision: &decision,
            rules: rules.as_ref(),
            band: rules.as_ref().and_then(|rules| rules.band(&adapter)),
            platform: self.settings.platform,
            pinned: resolved.pin.is_some(),
            notes: &resolved.notes,
            can_update: self.update_plan(agent, resolved, snapshot).is_some(),
            mark,
        })
    }

    fn update_plan(
        &self,
        agent: AgentId,
        resolved: &Resolved,
        snapshot: &CatalogSnapshot,
    ) -> Option<UpdatePlan> {
        if launched_from_catalog(snapshot, agent) {
            return None;
        }
        let (decision, rules) = self.decision(agent, resolved, snapshot);
        let rules = rules?;
        let band = rules.band(&self.adapter(agent))?;
        update_plan(&resolved.candidates, &decision, &rules, band)
    }

    fn still_there(&self, plan: &UpdatePlan) -> bool {
        matches!(
            self.probe.inspect(&plan.program),
            Inspection::File { identity, .. } if identity == plan.identity
        )
    }

    fn launch_environment(&self, capture: &Capture) -> Option<Arc<CapturedEnvironment>> {
        match &capture.state {
            CaptureState::InFlight => None,
            CaptureState::Ready(environment) => Some(environment.clone()),
            CaptureState::Failed(_) => Some(Arc::new(CapturedEnvironment::new(
                self.launch_search_path(capture),
                BTreeMap::new(),
                BTreeMap::new(),
                Vec::new(),
            ))),
        }
    }

    fn settle(&self, agent: AgentId, generation: u64, resolved: Resolved) {
        let snapshot = self.catalog.current();
        {
            let mut entries = self.entries();
            let Some(entry) = entries.get_mut(&agent) else {
                return;
            };
            if entry.generation != generation {
                return;
            }
            entry.status = self.compute(agent, generation, &resolved, &snapshot, entry.update);
            entry.resolved = Some(Arc::new(resolved));
        }
        self.changes.send_replace(());
    }

    fn candidates(
        &self,
        rules: &AgentRuntimeRules,
        pin: Option<&Path>,
        capture: &Capture,
    ) -> Vec<(CandidateRank, PathBuf)> {
        if let Some(pin) = pin {
            return vec![(CandidateRank::Pin, pin.to_path_buf())];
        }
        let login = match &capture.state {
            CaptureState::Ready(environment) => environment.search_path().to_vec(),
            CaptureState::InFlight | CaptureState::Failed(_) => Vec::new(),
        };
        let on = |rank, folders: &[PathBuf]| {
            folders
                .iter()
                .flat_map(|folder| {
                    rules
                        .detection
                        .names
                        .iter()
                        .map(move |name| (rank, folder.join(name)))
                })
                .collect::<Vec<_>>()
        };
        let fallback = match self.settings.platform {
            Platform::Macos => &rules.detection.fallback_paths.macos,
            Platform::Linux => &rules.detection.fallback_paths.linux,
        }
        .iter()
        .filter_map(|path| expand(path, self.settings.home.as_deref()))
        .map(|path| (CandidateRank::Fallback, path));
        let mut seen = std::collections::HashSet::new();
        let searched: Vec<_> = on(CandidateRank::LoginPath, &login)
            .into_iter()
            .chain(on(CandidateRank::ProcessPath, &self.settings.process_path))
            .filter(|(_, path)| seen.insert(path.clone()))
            .take(self.settings.max_candidates)
            .collect();
        let fallback: Vec<_> = fallback
            .filter(|(_, path)| seen.insert(path.clone()))
            .collect();
        searched.into_iter().chain(fallback).collect()
    }

    fn launch_search_path(&self, capture: &Capture) -> Vec<PathBuf> {
        super::host_environment::launch_search_path(capture, &self.settings.process_path)
    }

    async fn version(
        self: &Arc<Self>,
        program: &Path,
        executable: &Path,
        identity: FileIdentity,
        rules: &AgentRuntimeRules,
        search_path: Vec<PathBuf>,
    ) -> Result<Option<CliVersion>, FileMoved> {
        let key = (
            program.to_path_buf(),
            executable.to_path_buf(),
            identity,
            rules.detection.version_arguments.clone(),
            search_path,
        );
        let (epoch, known) = {
            let versions = self.versions.lock().unwrap_or_else(PoisonError::into_inner);
            (versions.epoch, versions.known.get(&key).cloned())
        };
        let text = match known {
            Some(text) => text,
            None => {
                let Ok(_permit) = self.permits.clone().acquire_owned().await else {
                    return Ok(None);
                };
                let answer = self
                    .probe
                    .version(program, &rules.detection.version_arguments, &key.4)
                    .await;
                if !same_file(&self.probe.inspect(program), executable, identity) {
                    return Err(FileMoved);
                }
                let Some(text) = answer else {
                    return Ok(None);
                };
                let mut versions = self.versions.lock().unwrap_or_else(PoisonError::into_inner);
                if versions.epoch == epoch {
                    versions.known.insert(key, text.clone());
                }
                text
            }
        };
        Ok(rules.detection.version(&text))
    }
}

fn launched_from_catalog(snapshot: &CatalogSnapshot, agent: AgentId) -> bool {
    snapshot
        .agents()
        .described(agent)
        .is_some_and(|entry| entry.standard().is_some())
}

struct FileMoved;

const PROBE_ATTEMPTS: usize = 3;

fn same_file(inspection: &Inspection, executable: &Path, identity: FileIdentity) -> bool {
    matches!(
        inspection,
        Inspection::File { executable: now, identity: now_identity }
            if now == executable && *now_identity == identity
    )
}

fn probe_search_path(found: &Path, search_path: &[PathBuf]) -> Vec<PathBuf> {
    found
        .parent()
        .map(Path::to_path_buf)
        .into_iter()
        .chain(search_path.iter().cloned())
        .collect()
}

fn expand(path: &str, home: Option<&Path>) -> Option<PathBuf> {
    match path.strip_prefix("~/") {
        Some(rest) => home.map(|home| {
            rest.split('/')
                .fold(home.to_path_buf(), |acc, part| acc.join(part))
        }),
        None => Some(PathBuf::from(path)).filter(|path| path.is_absolute()),
    }
}

fn view(state: &CaptureState) -> CaptureView {
    match state {
        CaptureState::InFlight => CaptureView::InFlight,
        CaptureState::Ready(_) => CaptureView::Ready,
        CaptureState::Failed(_) => CaptureView::Failed,
    }
}

async fn resolve(shared: Arc<Shared>, agent: AgentId, generation: u64) {
    let capture = shared.environment.current();
    let pin = shared.pins.pin(agent);
    let notes = {
        let source = shared.notes.clone();
        let captured = capture.clone();
        nessa_telemetry::blocking(move || source.notes(agent, &captured))
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(agent = agent.name(), %error, "reading readiness notes failed");
                Vec::new()
            })
    };
    let snapshot = shared.catalog.current();
    let Some(rules) = snapshot.runtimes().agent(agent).cloned() else {
        shared.settle(
            agent,
            generation,
            Resolved {
                capture,
                pin,
                detection: None,
                candidates: Vec::new(),
                notes,
            },
        );
        return;
    };
    let search_path = shared.launch_search_path(&capture);
    let mut candidates = Vec::new();
    for (rank, path) in shared.candidates(&rules, pin.as_deref(), &capture) {
        let mut result = Probed::Invalid(InvalidReason::VersionUnreadable);
        for _ in 0..PROBE_ATTEMPTS {
            let probe = shared.probe.clone();
            let inspected = path.clone();
            let inspection = nessa_telemetry::blocking(move || probe.inspect(&inspected))
                .await
                .unwrap_or(Inspection::Invalid(InvalidReason::VersionUnreadable));
            result = match inspection {
                Inspection::Absent => Probed::Absent,
                Inspection::Invalid(reason) => Probed::Invalid(reason),
                Inspection::File {
                    executable,
                    identity,
                } => match shared
                    .version(
                        &path,
                        &executable,
                        identity,
                        &rules,
                        probe_search_path(&path, &search_path),
                    )
                    .await
                {
                    Ok(Some(version)) => Probed::Verified {
                        executable,
                        identity,
                        version,
                    },
                    Ok(None) => Probed::Invalid(InvalidReason::VersionUnreadable),
                    Err(FileMoved) => {
                        result = Probed::Invalid(InvalidReason::VersionUnreadable);
                        continue;
                    }
                },
            };
            break;
        }
        candidates.push(ProbedCandidate {
            rank,
            path,
            probed: result,
        });
    }
    shared.settle(
        agent,
        generation,
        Resolved {
            capture,
            pin,
            detection: Some(DetectionKey::of(&rules)),
            candidates,
            notes,
        },
    );
}

impl HostRuntimes for LocalHostRuntimes {
    fn status(&self, agent: AgentId) -> AgentRuntimeStatus {
        self.shared.entries().get(&agent).map_or_else(
            || AgentRuntimeStatus::resolving(agent, 0),
            |entry| entry.status.clone(),
        )
    }

    fn statuses(&self) -> Vec<AgentRuntimeStatus> {
        let listed = self.shared.listed();
        let entries = self.shared.entries();
        listed
            .iter()
            .filter_map(|agent| entries.get(agent).map(|entry| entry.status.clone()))
            .collect()
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.shared.changes.subscribe()
    }

    fn recheck(
        &self,
        agent: Option<AgentId>,
    ) -> Result<Vec<(AgentId, u64)>, RuntimeCommandRefusal> {
        self.shared.environment.recapture();
        let agents = agent.map_or_else(|| self.shared.listed(), |agent| vec![agent]);
        Ok(self.shared.reprobe(&agents, true))
    }

    fn validate_candidate(&self, agent: AgentId, path: &Path) -> Result<(), CandidateRefusal> {
        let (executable, identity) = match self.shared.probe.inspect(path) {
            Inspection::Absent => {
                return Err(CandidateRefusal::Invalid(InvalidReason::PinnedMissing))
            }
            Inspection::Invalid(reason) => return Err(CandidateRefusal::Invalid(reason)),
            Inspection::File {
                executable,
                identity,
            } => (executable, identity),
        };
        let snapshot = self.shared.catalog.current();
        let rules = snapshot
            .runtimes()
            .agent(agent)
            .cloned()
            .ok_or(CandidateRefusal::Unavailable)?;
        let search_path = self
            .shared
            .launch_search_path(&self.shared.environment.current());
        let answer = self.shared.probe.version(
            path,
            &rules.detection.version_arguments,
            &probe_search_path(path, &search_path),
        );
        let text = std::thread::scope(|scope| {
            scope
                .spawn(move || {
                    tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .ok()?
                        .block_on(answer)
                })
                .join()
                .ok()
                .flatten()
        });
        if !same_file(&self.shared.probe.inspect(path), &executable, identity) {
            return Err(CandidateRefusal::Invalid(InvalidReason::VersionUnreadable));
        }
        text.as_deref()
            .and_then(|text| rules.detection.version(text))
            .map(drop)
            .ok_or(CandidateRefusal::Invalid(InvalidReason::VersionUnreadable))
    }

    fn after_pin_change(&self, agent: AgentId) -> u64 {
        self.shared
            .reprobe(&[agent], false)
            .first()
            .map_or(0, |(_, generation)| *generation)
    }

    fn admit(
        &self,
        agent: AgentId,
        admission: &CatalogAdmission,
    ) -> Result<AdmittedRuntime, RuntimeRefusal> {
        let (generation, resolved) = {
            let entries = self.shared.entries();
            let entry = entries.get(&agent).ok_or(RuntimeRefusal::Unresolved)?;
            (entry.generation, entry.resolved.clone())
        };
        let resolved = resolved.ok_or(RuntimeRefusal::Resolving)?;
        let capture = self.shared.environment.current();
        if capture != resolved.capture {
            return Err(RuntimeRefusal::Resolving);
        }
        let environment = self
            .shared
            .launch_environment(&capture)
            .ok_or(RuntimeRefusal::Resolving)?;
        if self.shared.pins.pin(agent) != resolved.pin {
            self.shared.reprobe(&[agent], false);
            return Err(RuntimeRefusal::Changed);
        }
        let snapshot = admission.snapshot();
        if resolved.detection != snapshot.runtimes().agent(agent).map(DetectionKey::of) {
            return Err(RuntimeRefusal::Resolving);
        }
        if launched_from_catalog(snapshot, agent) && resolved.pin.is_some() {
            return Err(RuntimeRefusal::Invalid);
        }
        let (decision, rules) = self.shared.decision(agent, &resolved, snapshot);
        if !decision.admits() {
            return Err(decision
                .state
                .refusal()
                .unwrap_or(RuntimeRefusal::Resolving));
        }
        let Some((
            program,
            Probed::Verified {
                executable,
                identity,
                version,
            },
        )) = decision
            .chosen
            .and_then(|index| resolved.candidates.get(index))
            .map(|candidate| (&candidate.path, &candidate.probed))
        else {
            return Err(RuntimeRefusal::Unresolved);
        };
        let still = match self.shared.probe.inspect(program) {
            Inspection::File {
                executable: now,
                identity: now_identity,
            } => now == *executable && now_identity == *identity,
            Inspection::Absent | Inspection::Invalid(_) => false,
        };
        if !still {
            self.shared.reprobe(&[agent], false);
            return Err(RuntimeRefusal::Changed);
        }
        let adapter = self.shared.adapter(agent);
        let rules = rules.as_ref().ok_or(RuntimeRefusal::Unresolved)?;
        let band = rules
            .band(&adapter)
            .cloned()
            .ok_or(RuntimeRefusal::Unresolved)?;
        Ok(AdmittedRuntime {
            program: program.clone(),
            executable: executable.clone(),
            identity: *identity,
            version: VerifiedVersion {
                agent,
                version: version.clone(),
                band,
                detection: rules.detection.clone(),
            },
            environment,
            generation,
        })
    }

    fn begin_update(&self, agent: AgentId) -> UpdateStart {
        loop {
            let (generation, resolved) = {
                let entries = self.shared.entries();
                let Some(entry) = entries.get(&agent) else {
                    return UpdateStart::Nothing;
                };
                if entry.updating() {
                    return UpdateStart::Running(entry.generation);
                }
                let Some(resolved) = entry.resolved.clone() else {
                    return UpdateStart::Nothing;
                };
                (entry.generation, resolved)
            };
            let snapshot = self.shared.catalog.current();
            let plan = self.shared.update_plan(agent, &resolved, &snapshot);
            let Some(plan) = plan else {
                return UpdateStart::Nothing;
            };
            if !self.shared.still_there(&plan) {
                self.shared.reprobe(&[agent], false);
                return UpdateStart::Nothing;
            }
            let generation = {
                let mut entries = self.shared.entries();
                let Some(entry) = entries
                    .get_mut(&agent)
                    .filter(|entry| entry.generation == generation)
                else {
                    continue;
                };
                entry.generation += 1;
                entry.update = UpdateMark::Running;
                entry.status = self.shared.compute(
                    agent,
                    entry.generation,
                    &resolved,
                    &snapshot,
                    entry.update,
                );
                entry.generation
            };
            self.shared.changes.send_replace(());
            let search_path = self.shared.launch_search_path(&resolved.capture);
            return UpdateStart::Started(RuntimeUpdate {
                agent,
                generation,
                search_path: probe_search_path(&plan.program, &search_path),
                program: plan.program,
                version: plan.version.to_string(),
                arguments: plan.arguments,
                capture: resolved.capture.clone(),
            });
        }
    }

    fn still_wanted(&self, update: &RuntimeUpdate) -> bool {
        let resolved = self
            .shared
            .entries()
            .get(&update.agent)
            .and_then(|entry| entry.resolved.clone());
        let snapshot = self.shared.catalog.current();
        resolved
            .and_then(|resolved| self.shared.update_plan(update.agent, &resolved, &snapshot))
            .is_some_and(|plan| {
                plan.program == update.program
                    && plan.version.to_string() == update.version
                    && plan.arguments == update.arguments
                    && self.shared.still_there(&plan)
            })
    }

    fn updater_ended(&self, agent: AgentId) {
        self.shared.reprobe(&[agent], true);
    }

    fn finish_update(&self, agent: AgentId, trouble: Option<UpdateTrouble>) {
        let snapshot = self.shared.catalog.current();
        let unresolved = {
            let mut entries = self.shared.entries();
            let Some(entry) = entries.get_mut(&agent) else {
                return;
            };
            entry.update = trouble.map_or(UpdateMark::None, UpdateMark::Trouble);
            match entry.resolved.clone() {
                Some(resolved) => {
                    entry.generation += 1;
                    entry.status = self.shared.compute(
                        agent,
                        entry.generation,
                        &resolved,
                        &snapshot,
                        entry.update,
                    );
                    None
                }
                None => Some((agent, entry.look_again(agent))),
            }
        };
        self.shared.look(unresolved.as_slice());
    }
}

pub async fn settled_status(runtimes: &dyn HostRuntimes, agent: AgentId) -> AgentRuntimeStatus {
    let mut changes = runtimes.changes();
    loop {
        let status = runtimes.status(agent);
        let resolving = status.state == nessa_types::agents::runtimes::RuntimeState::Resolving
            || status.provisional;
        if !resolving || changes.changed().await.is_err() {
            return status;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/agents/local_host_runtimes.rs"]
mod tests;
