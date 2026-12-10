use super::agent::AgentRuntime;
use crate::core::RunError;
use nessa_catalog::application::{CatalogAdmission, CatalogReader};
use nessa_catalog::domain::{BandAdapter, CliVersion};
use nessa_gateway::agents::application::{
    search_path, settled_status, GatewayCatalog, HostRuntimeParts, HostRuntimeSettings,
    HostRuntimes, LocalHostRuntimes, ProgramUnknown, RuntimePins, UncapturedEnvironment,
};
use nessa_gateway::agents::infrastructure::LocalRuntimeProbe;
use nessa_protocol::agents::AgentId;
use nessa_sdk::application::agent_execution::providers::{
    ExecutableUse, ExecutableUseAdmissionFailure, ExecutableUseError, ExecutableUseGuard,
    ExecutableUseSnapshot,
};
use nessa_types::agents::runtimes::{RuntimeRefusal, RuntimeState};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
    time::Duration,
};

#[derive(Clone)]
pub(super) struct HostLaunch {
    runtimes: Arc<dyn HostRuntimes>,
    catalog: Arc<dyn CatalogReader>,
    pins: Arc<StoredPins>,
}

#[derive(Default)]
struct StoredPins(OnceLock<Arc<dyn RuntimePins>>);

impl RuntimePins for StoredPins {
    fn pin(&self, agent: AgentId) -> Option<PathBuf> {
        self.0.get().and_then(|pins| pins.pin(agent))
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
    pub(super) fn new(runtimes: Arc<dyn HostRuntimes>, catalog: Arc<dyn CatalogReader>) -> Self {
        let launch = Self::with_pins(runtimes, catalog, Arc::default());
        launch.read_pins_from(Arc::new(nessa_gateway::agents::application::NoRuntimePins));
        launch
    }

    fn with_pins(
        runtimes: Arc<dyn HostRuntimes>,
        catalog: Arc<dyn CatalogReader>,
        pins: Arc<StoredPins>,
    ) -> Self {
        Self {
            runtimes,
            catalog,
            pins,
        }
    }

    pub(super) fn read_pins_from(&self, pins: Arc<dyn RuntimePins>) {
        if self.pins.0.set(pins).is_ok() {
            for agent in AgentId::ALL.iter().copied() {
                if self.pins.pin(agent).is_some() {
                    self.runtimes.after_pin_change(agent);
                }
            }
        }
    }

    pub(super) fn start(catalog: &GatewayCatalog) -> Self {
        let reader = catalog.reader().clone();
        let settings = HostRuntimeSettings {
            process_path: super::agent::agent_search_path(
                std::env::var_os("NESSA_AGENT_PATH"),
                std::env::var_os("PATH"),
            )
            .map(|path| search_path(&path))
            .unwrap_or_default(),
            ..HostRuntimeSettings::of_this_process(bundled_adapters())
        };
        let probe = LocalRuntimeProbe::of_this_process(settings.home.clone());
        let pins = Arc::new(StoredPins::default());
        let runtimes = LocalHostRuntimes::start(HostRuntimeParts {
            environment: Arc::new(UncapturedEnvironment::default()),
            catalog: reader.clone(),
            probe: Arc::new(probe),
            pins: pins.clone(),
            settings,
        });
        Self::with_pins(Arc::new(runtimes), reader, pins)
    }

    pub(super) fn runtimes(&self) -> &Arc<dyn HostRuntimes> {
        &self.runtimes
    }

    pub(super) fn program(&self, agent: AgentId) -> HostProgram {
        if self.pins.0.get().is_none() {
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
    ) -> ExecutableUseSnapshot {
        ExecutableUseSnapshot::new(
            spawned.clone(),
            Arc::new(HostExecutableUse {
                agent,
                spawned,
                cli,
                launch: self.clone(),
            }),
        )
        .expect("the use names the path it governs")
    }

    fn check(
        &self,
        agent: AgentId,
        cli: &Path,
        admission: &CatalogAdmission,
    ) -> Result<(), RuntimeRefusal> {
        if self.pins.0.get().is_none() {
            return Err(RuntimeRefusal::Resolving);
        }
        let admitted = self.runtimes.admit(agent, admission)?;
        if admitted.executable != cli {
            return Err(RuntimeRefusal::Changed);
        }
        Ok(())
    }
}

impl nessa_gateway::agents::application::AgentPrograms for HostLaunch {
    fn program(&self, agent: AgentId) -> Result<Option<PathBuf>, ProgramUnknown> {
        match HostLaunch::program(self, agent) {
            HostProgram::Ready(path) => Ok(Some(path)),
            HostProgram::Absent => Ok(None),
            HostProgram::NotRunnable(_) => Err(ProgramUnknown),
        }
    }
}

struct HostExecutableUse {
    agent: AgentId,
    spawned: PathBuf,
    cli: PathBuf,
    launch: HostLaunch,
}

impl ExecutableUse for HostExecutableUse {
    fn executable(&self) -> &Path {
        &self.spawned
    }

    fn admit(&self) -> Result<Box<dyn ExecutableUseGuard>, ExecutableUseAdmissionFailure> {
        let admission = self.launch.catalog.admission();
        match self.launch.check(self.agent, &self.cli, &admission) {
            Ok(()) => Ok(Box::new(HostUseGuard(Some(admission)))),
            Err(refusal) => Err(ExecutableUseAdmissionFailure::without_owner(
                ExecutableUseError::new(refusal.code()),
            )),
        }
    }

    fn check_session(&self) -> Result<(), ExecutableUseError> {
        let admission = self.launch.catalog.admission();
        self.launch
            .check(self.agent, &self.cli, &admission)
            .map_err(|refusal| ExecutableUseError::new(refusal.code()))
    }
}

struct HostUseGuard(Option<CatalogAdmission>);

impl ExecutableUseGuard for HostUseGuard {
    fn release(&mut self) -> Result<(), ExecutableUseError> {
        self.0.take();
        Ok(())
    }

    fn spawned(&mut self) {
        self.0.take();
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
    ) -> Result<Self, RunError> {
        let variable = agent
            .descriptor()
            .launch
            .bundled
            .as_ref()
            .ok_or_else(|| RunError::Agent(format!("{} has no bundled adapter", agent.name())))?
            .executable_variable;
        let environment = BTreeMap::from([(OsString::from(variable), cli.as_os_str().to_owned())]);
        let command = launch.use_of(agent, adapter.command.executable().to_owned(), cli);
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
    [
        (
            AgentId::CLAUDE,
            nessa_agent_launch::vendors::claude::VERSION,
        ),
        (AgentId::CODEX, nessa_agent_launch::vendors::codex::VERSION),
    ]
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
    agent
        .descriptor()
        .launch
        .installed_arguments
        .iter()
        .map(|argument| (*argument).to_owned())
        .collect()
}

#[cfg(test)]
#[path = "../../tests/composition/host_adapter.rs"]
mod tests;
