mod discovery;
mod installed_models;
use super::agent::AgentRuntime;
use crate::core::RunError;
pub(super) use discovery::Discovery;
pub(super) use installed_models::InstalledModels;
use nessa_catalog::application::{CatalogAdmission, CatalogReader, CatalogSnapshot};
use nessa_catalog::domain::{BandAdapter, CliVersion};
use nessa_gateway_machines::agents::application::{
    search_path, settled_status, AccountLaunch, AccountSignIn, AdmittedRuntime, BandVersion,
    Capture, CaptureState, FileIdentity, GatewayCatalog, HostEnvironment, HostRuntimeParts,
    HostRuntimeSettings, HostRuntimes, LocalHostRuntimes, ProgramUnknown, RuntimeNotes,
    RuntimePins, VerifiedVersion,
};
use nessa_gateway_machines::agents::infrastructure::LocalRuntimeProbe;
use nessa_sdk::application::agent_execution::providers::{
    ExecutableUse, ExecutableUseAdmissionFailure, ExecutableUseError, ExecutableUseGuard,
    ExecutableUseSnapshot, ReportedVersion, VersionFit,
};
use nessa_types::agents::runtimes::{RuntimeNote, RuntimeRefusal, RuntimeState};
use nessa_types::agents::AgentId;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    sync::{Arc, OnceLock},
    time::Duration,
};

#[derive(Clone)]
pub(super) struct HostLaunch {
    runtimes: Arc<dyn HostRuntimes>,
    catalog: Arc<dyn CatalogReader>,
    environment: Arc<dyn HostEnvironment>,
    pins: Arc<StoredPins>,
}

#[derive(Default)]
struct StoredPins {
    pins: OnceLock<Arc<dyn RuntimePins>>,
    handed_over: AtomicBool,
}

impl RuntimePins for StoredPins {
    fn pin(&self, agent: AgentId) -> Option<PathBuf> {
        self.pins.get().and_then(|pins| pins.pin(agent))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HostProgram {
    Ready(PathBuf),
    Absent,
    NotRunnable(RuntimeRefusal),
}

impl HostLaunch {
    #[cfg(test)]
    pub(super) fn new(
        runtimes: Arc<dyn HostRuntimes>,
        catalog: Arc<dyn CatalogReader>,
        environment: Arc<dyn HostEnvironment>,
    ) -> Self {
        let launch = Self::with_pins(runtimes, catalog, environment, Arc::default());
        launch.read_pins_from(Arc::new(
            nessa_gateway_machines::agents::application::NoRuntimePins,
        ));
        launch
    }

    fn with_pins(
        runtimes: Arc<dyn HostRuntimes>,
        catalog: Arc<dyn CatalogReader>,
        environment: Arc<dyn HostEnvironment>,
        pins: Arc<StoredPins>,
    ) -> Self {
        Self {
            runtimes,
            catalog,
            environment,
            pins,
        }
    }

    pub(super) fn read_pins_from(&self, pins: Arc<dyn RuntimePins>) {
        if self.pins.pins.set(pins).is_ok() {
            for agent in nessa_types::agents::vendors::ids() {
                if self.pins.pin(agent).is_some() {
                    self.runtimes.after_pin_change(agent);
                }
            }
            self.pins.handed_over.store(true, Ordering::Release);
        }
    }

    pub(super) fn start(catalog: &GatewayCatalog, environment: Arc<dyn HostEnvironment>) -> Self {
        let reader = catalog.reader().clone();
        let settings = HostRuntimeSettings {
            process_path: std::env::var_os("PATH")
                .map(|path| search_path(&path))
                .unwrap_or_default(),
            ..HostRuntimeSettings::of_this_process(bundled_adapters())
        };
        let probe = LocalRuntimeProbe::of_this_process(settings.home.clone());
        let pins = Arc::new(StoredPins::default());
        let runtimes = LocalHostRuntimes::start(HostRuntimeParts {
            environment: environment.clone(),
            catalog: reader.clone(),
            probe: Arc::new(probe),
            pins: pins.clone(),
            notes: Arc::new(LaunchRuntimeNotes),
            settings,
        });
        Self::with_pins(Arc::new(runtimes), reader, environment, pins)
    }

    pub(super) fn runtimes(&self) -> &Arc<dyn HostRuntimes> {
        &self.runtimes
    }

    pub(super) fn program(&self, agent: AgentId) -> HostProgram {
        if !self.pins.handed_over.load(Ordering::Acquire) {
            return HostProgram::NotRunnable(RuntimeRefusal::Resolving);
        }
        let status = self.runtimes.status(agent);
        match (status.state, status.provisional, status.path) {
            (RuntimeState::Ready, false, Some(path)) => HostProgram::Ready(PathBuf::from(path)),
            (RuntimeState::Missing | RuntimeState::Unresolved, _, _) => HostProgram::Absent,
            (state, _, _) => {
                HostProgram::NotRunnable(state.refusal().unwrap_or(RuntimeRefusal::Resolving))
            }
        }
    }

    pub(super) async fn settled(&self, agent: AgentId, within: Duration) {
        let _ = nessa_timer::clock::timeout(within, settled_status(self.runtimes.as_ref(), agent))
            .await;
    }

    pub(super) fn use_of(
        &self,
        agent: AgentId,
        spawned: PathBuf,
        cli: PathBuf,
        built_with: &Capture,
        digest: Option<String>,
    ) -> ExecutableUseSnapshot {
        ExecutableUseSnapshot::new(
            spawned.clone(),
            Arc::new(HostExecutableUse {
                agent,
                spawned,
                cli,
                built_with: built_with.clone(),
                launch: self.clone(),
                digest,
            }),
        )
        .expect("the use names the path it governs")
    }

    fn check(
        &self,
        agent: AgentId,
        cli: &Path,
        spawning_with: Option<&Capture>,
        admission: &CatalogAdmission,
    ) -> Result<AdmittedRuntime, RuntimeRefusal> {
        if !self.pins.handed_over.load(Ordering::Acquire) {
            return Err(RuntimeRefusal::Resolving);
        }
        let admitted = self.runtimes.admit(agent, admission)?;
        if admitted.program != cli {
            return Err(RuntimeRefusal::Changed);
        }
        if spawning_with.is_some_and(|built_with| self.environment.current() != *built_with) {
            return Err(RuntimeRefusal::Changed);
        }
        Ok(admitted)
    }
}

impl nessa_gateway_machines::agents::application::AgentPrograms for HostLaunch {
    fn program(&self, agent: AgentId) -> Result<Option<PathBuf>, ProgramUnknown> {
        match HostLaunch::program(self, agent) {
            HostProgram::Ready(path) => Ok(Some(path)),
            HostProgram::Absent => Ok(None),
            HostProgram::NotRunnable(_) => Err(ProgramUnknown),
        }
    }

    fn account_sign_in(&self, account: &AccountLaunch) -> AccountSignIn {
        let agent = account.agent;
        let launch =
            super::agent::account_launch_environment(agent, &self.environment.current(), account);
        let program = match HostLaunch::program(self, agent) {
            HostProgram::Ready(path) => Some(path),
            HostProgram::Absent | HostProgram::NotRunnable(_) => None,
        };
        AccountSignIn {
            provider: nessa_gateway_machines::agents::infrastructure::sign_in_provider(
                agent,
                program.as_deref(),
                &launch,
            ),
            home: nessa_types::agents::vendors::compiled(agent)
                .and_then(|descriptor| descriptor.launch.account_home)
                .and_then(|variable| launch.get(std::ffi::OsStr::new(variable)))
                .map(PathBuf::from),
        }
    }
}

struct HostExecutableUse {
    agent: AgentId,
    spawned: PathBuf,
    cli: PathBuf,
    built_with: Capture,
    launch: HostLaunch,
    digest: Option<String>,
}

impl ExecutableUse for HostExecutableUse {
    fn executable(&self) -> &Path {
        &self.spawned
    }

    fn admit(&self) -> Result<Box<dyn ExecutableUseGuard>, ExecutableUseAdmissionFailure> {
        let admission = self.launch.catalog.admission();
        listed(self.agent, self.digest.as_deref(), &admission)
            .map_err(ExecutableUseAdmissionFailure::without_owner)?;
        match self
            .launch
            .check(self.agent, &self.cli, Some(&self.built_with), &admission)
        {
            Ok(admitted) => Ok(Box::new(HostUseGuard {
                admission: Some(admission),
                reported: Arc::new(AdmittedProcess {
                    agent: self.agent,
                    cli: self.cli.clone(),
                    launch: self.launch.clone(),
                    executable: admitted.executable,
                    identity: admitted.identity,
                    version: admitted.version,
                }),
            })),
            Err(refusal) => Err(ExecutableUseAdmissionFailure::without_owner(
                ExecutableUseError::new(refusal.code()),
            )),
        }
    }

    fn check_session(&self) -> Result<(), ExecutableUseError> {
        listed(
            self.agent,
            self.digest.as_deref(),
            &self.launch.catalog.admission(),
        )
    }

    fn check_turn(&self) -> Result<(), ExecutableUseError> {
        listed(
            self.agent,
            self.digest.as_deref(),
            &self.launch.catalog.admission(),
        )
    }

    fn offered(&self) -> bool {
        offered_in(
            self.agent,
            self.digest.as_deref(),
            &self.launch.catalog.current(),
        )
    }
}

fn listed(
    agent: AgentId,
    digest: Option<&str>,
    admission: &CatalogAdmission,
) -> Result<(), ExecutableUseError> {
    if offered_in(agent, digest, admission.snapshot()) {
        Ok(())
    } else {
        Err(ExecutableUseError::agent_unavailable())
    }
}

fn offered_in(agent: AgentId, digest: Option<&str>, snapshot: &CatalogSnapshot) -> bool {
    let listed = snapshot.agents().get(agent);
    let enabled = listed
        .and_then(|entry| entry.standard())
        .and_then(|facts| facts.enabled());
    match (listed, digest, enabled) {
        (Some(_), None, None) => true,
        (Some(_), Some(built), Some(enabled)) => built == enabled.launch_digest,
        _ => false,
    }
}

struct AdmittedProcess {
    agent: AgentId,
    cli: PathBuf,
    launch: HostLaunch,
    executable: PathBuf,
    identity: FileIdentity,
    version: VerifiedVersion,
}

impl ReportedVersion for AdmittedProcess {
    fn check(&self, reported: Option<&str>) -> Result<VersionFit, RuntimeRefusal> {
        self.version.check(reported)
    }

    fn check_session(&self) -> Result<(), RuntimeRefusal> {
        let admission = self.launch.catalog.admission();
        let now = self.launch.check(self.agent, &self.cli, None, &admission)?;
        if now.executable == self.executable && now.identity == self.identity {
            Ok(())
        } else {
            Err(RuntimeRefusal::Changed)
        }
    }
}

struct HostUseGuard {
    admission: Option<CatalogAdmission>,
    reported: Arc<dyn ReportedVersion>,
}

impl ExecutableUseGuard for HostUseGuard {
    fn release(&mut self) -> Result<(), ExecutableUseError> {
        self.admission.take();
        Ok(())
    }

    fn spawned(&mut self) {
        self.admission.take();
    }

    fn reported_version(&self) -> Option<Arc<dyn ReportedVersion>> {
        Some(self.reported.clone())
    }
}

pub(super) fn direct_program_use(
    agent: AgentId,
    program: ExecutableUseSnapshot,
    catalog: Arc<dyn CatalogReader>,
    digest: Option<String>,
) -> ExecutableUseSnapshot {
    catalog_program_use(agent, program, catalog, true, digest)
}

pub(super) fn listed_program_use(
    agent: AgentId,
    program: ExecutableUseSnapshot,
    catalog: Arc<dyn CatalogReader>,
) -> ExecutableUseSnapshot {
    catalog_program_use(agent, program, catalog, false, None)
}

fn catalog_program_use(
    agent: AgentId,
    program: ExecutableUseSnapshot,
    catalog: Arc<dyn CatalogReader>,
    banded: bool,
    digest: Option<String>,
) -> ExecutableUseSnapshot {
    ExecutableUseSnapshot::new(
        program.executable().to_owned(),
        Arc::new(CatalogProgramUse {
            agent,
            program,
            catalog,
            banded,
            digest,
        }),
    )
    .expect("the use names the path it governs")
}

struct CatalogProgramUse {
    agent: AgentId,
    program: ExecutableUseSnapshot,
    catalog: Arc<dyn CatalogReader>,
    banded: bool,
    digest: Option<String>,
}

impl ExecutableUse for CatalogProgramUse {
    fn executable(&self) -> &Path {
        self.program.executable()
    }

    fn admit(&self) -> Result<Box<dyn ExecutableUseGuard>, ExecutableUseAdmissionFailure> {
        let program = self.program.admit()?;
        if program.reported_version().is_some() {
            return Ok(program);
        }
        let admission = self.catalog.admission();
        if let Err(error) = listed(self.agent, self.digest.as_deref(), &admission) {
            return Err(ExecutableUseAdmissionFailure::with_confirmed_generation(
                error, program,
            ));
        }
        if !self.banded {
            return Ok(Box::new(ListedUseGuard {
                program,
                admission: Some(admission),
            }));
        }
        let Some(band) = admission
            .snapshot()
            .runtimes()
            .agent(self.agent)
            .and_then(|rules| {
                Some(BandVersion {
                    agent: self.agent,
                    band: rules.band(&BandAdapter::Direct)?.clone(),
                    detection: rules.detection.clone(),
                })
            })
        else {
            return Err(ExecutableUseAdmissionFailure::with_confirmed_generation(
                ExecutableUseError::new(RuntimeRefusal::Unresolved.code()),
                program,
            ));
        };
        Ok(Box::new(BandUseGuard {
            program,
            admission: Some(admission),
            band: Arc::new(band),
        }))
    }

    fn check_session(&self) -> Result<(), ExecutableUseError> {
        listed(
            self.agent,
            self.digest.as_deref(),
            &self.catalog.admission(),
        )?;
        self.program.check_session()
    }

    fn check_turn(&self) -> Result<(), ExecutableUseError> {
        listed(
            self.agent,
            self.digest.as_deref(),
            &self.catalog.admission(),
        )?;
        self.program.check_turn()
    }

    fn offered(&self) -> bool {
        offered_in(self.agent, self.digest.as_deref(), &self.catalog.current())
            && self.program.offered()
    }
}

struct ListedUseGuard {
    program: Box<dyn ExecutableUseGuard>,
    admission: Option<CatalogAdmission>,
}

impl ExecutableUseGuard for ListedUseGuard {
    fn release(&mut self) -> Result<(), ExecutableUseError> {
        self.admission.take();
        self.program.release()
    }

    fn spawned(&mut self) {
        self.admission.take();
        self.program.spawned();
    }

    fn reported_version(&self) -> Option<Arc<dyn ReportedVersion>> {
        self.program.reported_version()
    }
}

struct BandUseGuard {
    program: Box<dyn ExecutableUseGuard>,
    admission: Option<CatalogAdmission>,
    band: Arc<BandVersion>,
}

impl ExecutableUseGuard for BandUseGuard {
    fn release(&mut self) -> Result<(), ExecutableUseError> {
        self.admission.take();
        self.program.release()
    }

    fn spawned(&mut self) {
        self.admission.take();
        self.program.spawned();
    }

    fn reported_version(&self) -> Option<Arc<dyn ReportedVersion>> {
        Some(self.band.clone())
    }
}

pub(super) struct HostAdapter {
    pub runtime: AgentRuntime,
    pub environment: BTreeMap<OsString, OsString>,
}

impl HostAdapter {
    pub fn new(
        agent: AgentId,
        adapter: &AgentRuntime,
        cli: PathBuf,
        launch: &HostLaunch,
        built_with: &Capture,
    ) -> Result<Self, RunError> {
        let variable = nessa_types::agents::vendors::compiled(agent)
            .and_then(|descriptor| descriptor.launch.bundled.as_ref())
            .ok_or_else(|| RunError::Agent(format!("{} has no bundled adapter", agent.name())))?
            .executable_variable;
        let environment = BTreeMap::from([(OsString::from(variable), cli.as_os_str().to_owned())]);
        let command = launch.use_of(
            agent,
            adapter.command.executable().to_owned(),
            cli,
            built_with,
            None,
        );
        Ok(Self {
            runtime: AgentRuntime {
                command,
                ..adapter.clone()
            },
            environment,
        })
    }
}

pub(super) fn bundled_adapters() -> BTreeMap<AgentId, BandAdapter> {
    nessa_agent_launch::vendors::adapter_versions()
        .into_iter()
        .map(|(agent, version)| {
            (
                agent,
                BandAdapter::Bundled(
                    CliVersion::parse(version).expect("a shipped adapter names a semantic version"),
                ),
            )
        })
        .collect()
}

pub(super) fn host_arguments(agent: AgentId) -> Vec<String> {
    nessa_types::agents::vendors::compiled(agent)
        .into_iter()
        .flat_map(|descriptor| descriptor.launch.installed_arguments)
        .map(|argument| (*argument).to_owned())
        .collect()
}

#[cfg(test)]
#[path = "../../tests/composition/host_adapter.rs"]
mod tests;

struct LaunchRuntimeNotes;

impl RuntimeNotes for LaunchRuntimeNotes {
    fn notes(&self, agent: AgentId, capture: &Capture) -> Vec<RuntimeNote> {
        let shell_credentials = match &capture.state {
            CaptureState::Ready(environment) => environment.credential_names(),
            CaptureState::InFlight | CaptureState::Failed(_) => &[],
        };
        crate::agents::infrastructure::runtime_notes(
            agent,
            &super::agent::launch_environment(agent, capture),
            shell_credentials,
        )
    }
}
