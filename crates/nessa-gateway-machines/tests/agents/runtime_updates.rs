use super::*;
use crate::agents::application::{
    AdmittedRuntime, CandidateRefusal, CapturedEnvironment, RuntimeCommandRefusal,
};
use nessa_catalog::application::CatalogAdmission;
use nessa_types::agents::runtimes::RuntimeRefusal;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tokio::sync::{watch, Notify};

#[derive(Default)]
struct Told(Mutex<Vec<String>>);

impl Told {
    fn say(&self, what: impl Into<String>) {
        self.0.lock().unwrap().push(what.into());
    }

    fn all(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

struct Programs {
    told: Arc<Told>,
    states: Mutex<BTreeMap<AgentId, RuntimeState>>,
    running: Mutex<BTreeMap<AgentId, u64>>,
    ended: Mutex<Vec<(AgentId, Option<UpdateTrouble>)>>,
    changes: watch::Sender<()>,
}

impl HostRuntimes for Programs {
    fn status(&self, agent: AgentId) -> AgentRuntimeStatus {
        AgentRuntimeStatus {
            state: self.states.lock().unwrap()[&agent],
            ..AgentRuntimeStatus::resolving(agent, 1)
        }
    }

    fn statuses(&self) -> Vec<AgentRuntimeStatus> {
        let agents: Vec<_> = self.states.lock().unwrap().keys().copied().collect();
        agents.into_iter().map(|agent| self.status(agent)).collect()
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.changes.subscribe()
    }

    fn recheck(&self, _: Option<AgentId>) -> Result<Vec<(AgentId, u64)>, RuntimeCommandRefusal> {
        Err(RuntimeCommandRefusal::Unavailable)
    }

    fn validate_candidate(&self, _: AgentId, _: &Path) -> Result<(), CandidateRefusal> {
        Err(CandidateRefusal::Unavailable)
    }

    fn after_pin_change(&self, _: AgentId) -> u64 {
        0
    }

    fn admit(&self, _: AgentId, _: &CatalogAdmission) -> Result<AdmittedRuntime, RuntimeRefusal> {
        Err(RuntimeRefusal::Resolving)
    }

    fn begin_update(&self, agent: AgentId) -> UpdateStart {
        if self.states.lock().unwrap()[&agent] == RuntimeState::Missing {
            return UpdateStart::Nothing;
        }
        let mut running = self.running.lock().unwrap();
        if let Some(generation) = running.get(&agent) {
            return UpdateStart::Running(*generation);
        }
        running.insert(agent, 2);
        UpdateStart::Started(RuntimeUpdate {
            agent,
            generation: 2,
            program: PathBuf::from("/bin").join(agent.name()),
            version: "1.0.0".into(),
            arguments: vec!["update".into()],
            search_path: Vec::new(),
            environment: Arc::new(CapturedEnvironment::new(
                Vec::new(),
                BTreeMap::new(),
                BTreeMap::new(),
                Vec::new(),
            )),
        })
    }

    fn updater_ended(&self, agent: AgentId) {
        self.told.say(format!("look again {agent}"));
    }

    fn finish_update(&self, agent: AgentId, trouble: Option<UpdateTrouble>) {
        self.told.say(format!("finish {agent}"));
        self.running.lock().unwrap().remove(&agent);
        self.ended.lock().unwrap().push((agent, trouble));
        self.changes.send_replace(());
    }
}

struct Records {
    told: Arc<Told>,
    refuse: Mutex<Option<&'static str>>,
}

impl Records {
    fn keep(&self, phase: &'static str, agent: AgentId) -> Result<(), UpdateAuditFailed> {
        if *self.refuse.lock().unwrap() == Some(phase) {
            return Err(UpdateAuditFailed);
        }
        self.told.say(format!("{phase} {agent}"));
        Ok(())
    }
}

impl UpdateAudit for Records {
    fn requested(&self, requested: &RequestedUpdate) -> Result<(), UpdateAuditFailed> {
        self.keep("requested", requested.update.agent)
    }

    fn finished(
        &self,
        requested: &RequestedUpdate,
        _: &UpdateOutcome,
    ) -> Result<(), UpdateAuditFailed> {
        self.keep("outcome", requested.update.agent)
    }
}

struct Updater {
    told: Arc<Told>,
    end: Mutex<Option<UpdaterEnd>>,
    release: Arc<Notify>,
}

impl RuntimeUpdater for Updater {
    fn run(&self, update: &RuntimeUpdate) -> UpdaterRun {
        let (told, release, agent) = (self.told.clone(), self.release.clone(), update.agent);
        let end = *self.end.lock().unwrap();
        Box::pin(async move {
            told.say(format!("start {agent}"));
            release.notified().await;
            told.say(format!("end {agent}"));
            end.expect("the updater panicked")
        })
    }
}

struct Setup {
    told: Arc<Told>,
    programs: Arc<Programs>,
    runtimes: Arc<dyn HostRuntimes>,
    records: Arc<Records>,
    updater: Arc<Updater>,
    commands: UpdateCommands,
}

fn setup(states: &[(AgentId, RuntimeState)]) -> Setup {
    let told = Arc::new(Told::default());
    let programs = Arc::new(Programs {
        told: told.clone(),
        states: Mutex::new(states.iter().copied().collect()),
        running: Mutex::default(),
        ended: Mutex::default(),
        changes: watch::channel(()).0,
    });
    let records = Arc::new(Records {
        told: told.clone(),
        refuse: Mutex::new(None),
    });
    let updater = Arc::new(Updater {
        told: told.clone(),
        end: Mutex::new(Some(UpdaterEnd::Finished)),
        release: Arc::default(),
    });
    Setup {
        told,
        runtimes: programs.clone(),
        programs,
        commands: UpdateCommands::new(updater.clone(), records.clone()),
        records,
        updater,
    }
}

fn command(agent: Option<AgentId>, request_id: &str) -> UpdateCommand {
    UpdateCommand {
        agent,
        request_id: request_id.into(),
        initiator: CommandInitiator {
            organization_id: "org".into(),
            principal_id: "admin".into(),
            surface_id: "window".into(),
            caller_kind: "person".into(),
        },
        gateway_epoch: "epoch-1".into(),
    }
}

impl Setup {
    fn start(
        &self,
        agent: Option<AgentId>,
        request_id: &str,
    ) -> Result<Vec<(AgentId, u64)>, UpdateRefusal> {
        self.commands
            .start(&self.runtimes, &command(agent, request_id))
    }

    async fn until_ended(&self, count: usize) -> Vec<(AgentId, Option<UpdateTrouble>)> {
        let mut changes = self.programs.changes();
        tokio::time::timeout(Duration::from_secs(5), async {
            while self.programs.ended.lock().unwrap().len() < count {
                changes.changed().await.unwrap();
            }
        })
        .await
        .unwrap();
        self.programs.ended.lock().unwrap().clone()
    }
}

const CLAUDE: AgentId = AgentId::CLAUDE;
const CODEX: AgentId = AgentId::CODEX;

#[tokio::test]
async fn spec_runupd_024_updaters_run_one_at_a_time_between_their_records() {
    let setup = setup(&[
        (CLAUDE, RuntimeState::Ready),
        (CODEX, RuntimeState::Ready),
        (AgentId::KIRO, RuntimeState::Missing),
    ]);
    let first = setup.start(None, "all").unwrap();
    assert_eq!(first, [(CLAUDE, 2), (CODEX, 2)]);
    assert_eq!(setup.start(Some(CODEX), "one").unwrap(), [(CODEX, 2)]);
    setup.updater.release.notify_one();
    setup.until_ended(1).await;
    setup.updater.release.notify_one();
    let ended = setup.until_ended(2).await;
    assert!(ended.iter().all(|(_, trouble)| trouble.is_none()));
    let told = setup.told.all();
    assert_eq!(told[..2], ["requested claude", "requested codex"]);
    let of = |agent: AgentId| {
        ["start", "end", "look again", "outcome", "finish"].map(|step| {
            let line = format!("{step} {agent}");
            let mut at = told.iter().enumerate().filter(|(_, each)| **each == line);
            let (found, _) = at.next().unwrap_or_else(|| panic!("no {line}: {told:?}"));
            assert!(at.next().is_none(), "{line} twice: {told:?}");
            found
        })
    };
    let (claude, codex) = (of(CLAUDE), of(CODEX));
    assert!(claude.is_sorted() && codex.is_sorted(), "{told:?}");
    assert!(claude[1] < codex[0] || codex[1] < claude[0], "{told:?}");
}

#[tokio::test]
async fn spec_runupd_024_a_retry_updates_nothing_again() {
    let setup = setup(&[(CLAUDE, RuntimeState::Ready)]);
    let first = setup.start(None, "once").unwrap();
    setup.updater.release.notify_one();
    setup.until_ended(1).await;
    assert_eq!(setup.start(None, "once").unwrap(), first);
    assert_eq!(
        setup.start(Some(CLAUDE), "once"),
        Err(UpdateRefusal::RequestReused)
    );
    let starts = |told: Vec<String>| told.iter().filter(|each| each.contains("start")).count();
    assert_eq!(starts(setup.told.all()), 1);
}

#[tokio::test]
async fn spec_runupd_024_an_update_that_cannot_be_recorded_does_not_run() {
    let setup = setup(&[(CLAUDE, RuntimeState::Ready)]);
    *setup.records.refuse.lock().unwrap() = Some("requested");
    assert_eq!(setup.start(None, "r"), Err(UpdateRefusal::Audit));
    assert_eq!(
        setup.until_ended(1).await,
        [(CLAUDE, Some(UpdateTrouble::NotRecorded))]
    );
    assert_eq!(setup.told.all(), ["finish claude"]);
    *setup.records.refuse.lock().unwrap() = None;
    assert_eq!(setup.start(None, "r").unwrap(), [(CLAUDE, 2)]);
}

#[tokio::test]
async fn spec_runupd_025_an_update_ends_as_the_program_found_afterwards_says() {
    use RuntimeState::{Outdated, Ready};
    for (end, state, refused, expected) in [
        (Some(UpdaterEnd::Finished), Ready, None, None),
        (
            Some(UpdaterEnd::Finished),
            Outdated,
            None,
            Some(UpdateTrouble::NotEnough),
        ),
        (
            Some(UpdaterEnd::Failed),
            Ready,
            None,
            Some(UpdateTrouble::Failed),
        ),
        (
            Some(UpdaterEnd::TimedOut),
            Outdated,
            None,
            Some(UpdateTrouble::TimedOut),
        ),
        (
            Some(UpdaterEnd::Finished),
            Ready,
            Some("outcome"),
            Some(UpdateTrouble::NotRecorded),
        ),
        (None, Ready, None, Some(UpdateTrouble::Failed)),
    ] {
        let setup = setup(&[(CLAUDE, state)]);
        *setup.updater.end.lock().unwrap() = end;
        *setup.records.refuse.lock().unwrap() = refused;
        setup.start(Some(CLAUDE), "r").unwrap();
        setup.updater.release.notify_one();
        assert_eq!(setup.until_ended(1).await, [(CLAUDE, expected)]);
    }
}

#[tokio::test]
async fn spec_runupd_007_a_managed_gateway_updates_nothing() {
    let setup = setup(&[(CLAUDE, RuntimeState::Managed)]);
    assert_eq!(setup.start(None, "r"), Err(UpdateRefusal::Managed));
    assert!(setup.told.all().is_empty());
}
