use std::{
    collections::{BTreeSet, HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use keel_rt::{Clock, Timestamp};
use nessa_workflows::{
    application::{
        AgentPlace, AgentWork, Agents, Asker, DoesForm, Keep, LinkForm, Makers, NewRun, RunLook,
        ScriptWork, Scripts, StartsForm, StepForm, StepProblem, StepStanding, StepWork,
        StoreProblem, WayForm, WorkflowForm, WorkflowParts, WorkflowStore, Workflows,
    },
    domain::{
        life::Standing,
        workflow::{StepId, Workflow},
        By, Owner, RunId, WorkName, WorkflowId,
    },
};
use nessa_workflows_keel::{KeelEngine, KeelTimes, SqlWorkflows, WorkflowDatabase};
use serde_json::{json, Value};
use tokio::sync::watch;

pub const ME: &str = "pe_me";

pub const REQUEST: &str = "a-request";

pub fn by_whom(who: &str) -> By {
    By {
        who: who.into(),
        request: REQUEST.into(),
    }
}

pub fn asked_by(person: &str, by: &str) -> Asker {
    let owner = Owner {
        organization: "home".into(),
        person: person.into(),
    };
    let by = by_whom(by);
    Asker { owner, by }
}

pub fn asker() -> &'static Asker {
    static ASKER: LazyLock<Asker> = LazyLock::new(|| asked_by(ME, ME));
    &ASKER
}

pub fn me() -> &'static Owner {
    &asker().owner
}

pub fn step(id: &str, does: DoesForm) -> StepForm {
    StepForm {
        id: id.into(),
        name: id.into(),
        does,
        place: None,
    }
}

pub fn script(id: &str, code: &str) -> StepForm {
    step(id, DoesForm::Script { code: code.into() })
}

pub fn agent(id: &str) -> StepForm {
    let asked = format!("do {id}");
    step(
        id,
        DoesForm::Agent {
            asked,
            session: None,
        },
    )
}

pub fn choice(id: &str, code: &str) -> StepForm {
    let (words, code) = ("it is so".into(), code.into());
    step(id, DoesForm::If { words, code })
}

pub fn ask(id: &str) -> StepForm {
    let question = "Send it?".into();
    step(id, DoesForm::Ask { question })
}

pub fn made(steps: Vec<StepForm>, links: &[&str]) -> Workflow {
    made_to_start(None, steps, links)
}

pub fn made_to_start(starts: Option<StartsForm>, steps: Vec<StepForm>, links: &[&str]) -> Workflow {
    let links = links.iter().map(|link| {
        let (from, rest) = link.split_once(' ').expect("two steps");
        let (to, when) = rest.split_once(' ').map_or((rest, None), |(to, way)| {
            let way = if way == "yes" {
                WayForm::Yes
            } else {
                WayForm::No
            };
            (to, Some(way))
        });
        LinkForm {
            from: from.into(),
            to: to.into(),
            when,
        }
    });
    let mut all = vec![step("start", DoesForm::Start)];
    all.extend(steps);
    let form = WorkflowForm {
        name: "Refunds".into(),
        starts,
        links: links.collect(),
        steps: all,
    };
    Workflow::try_from(form).expect("a workflow")
}

pub struct PlainScripts;

#[async_trait]
impl Scripts for PlainScripts {
    async fn run(&self, work: ScriptWork) -> Result<Value, StepProblem> {
        match work.code.as_str() {
            "given" => Ok(serde_json::to_value(work.given).expect("what was given")),
            "throw" => Err(StepProblem::ScriptThrew("no such order".into())),
            code => serde_json::from_str(code).map_err(|_| StepProblem::NotJson),
        }
    }
}

#[derive(Default, Clone, Debug)]
pub struct Sessions {
    pub begun: Vec<String>,
    pub stopped: BTreeSet<String>,
    pub asked: usize,
}

pub struct TestAgents {
    pub sessions: Mutex<Sessions>,
    held: watch::Sender<BTreeSet<String>>,
    failing: Mutex<BTreeSet<String>>,
    pub refuses_to_stop: Mutex<u32>,
}

fn named(name: &WorkName) -> String {
    format!("{}/{}", name.step.as_str(), name.tries)
}

impl TestAgents {
    pub fn new(sessions: Sessions) -> Arc<Self> {
        Arc::new(Self {
            sessions: Mutex::new(sessions),
            held: watch::channel(BTreeSet::new()).0,
            failing: Mutex::default(),
            refuses_to_stop: Mutex::default(),
        })
    }

    pub fn hold(&self, name: &str) {
        self.held.send_modify(|held| {
            held.insert(name.into());
        });
    }

    pub fn let_go(&self, name: &str) {
        self.held.send_modify(|held| {
            held.remove(name);
        });
    }

    pub fn fail(&self, name: &str) {
        self.failing.lock().unwrap().insert(name.into());
    }

    pub fn seen(&self) -> Sessions {
        self.sessions.lock().unwrap().clone()
    }
}

#[async_trait]
impl Agents for TestAgents {
    async fn work(&self, work: AgentWork) -> Result<String, StepProblem> {
        let name = named(&work.place.name);
        {
            let mut sessions = self.sessions.lock().unwrap();
            sessions.asked += 1;
            if !sessions.begun.contains(&name) {
                sessions.begun.push(name.clone());
            }
        }
        let mut held = self.held.subscribe();
        let _open = held.wait_for(|held| !held.contains(&name)).await;
        if self.failing.lock().unwrap().contains(&name) {
            return Err(StepProblem::AgentFailed("it gave up".into()));
        }
        Ok(format!("did {}", work.place.name.step.as_str()))
    }

    async fn stop(&self, place: &AgentPlace) -> Result<(), StepProblem> {
        let mut refuses = self.refuses_to_stop.lock().unwrap();
        if *refuses > 0 {
            *refuses -= 1;
            return Err(StepProblem::AgentUnavailable("not now".into()));
        }
        self.sessions
            .lock()
            .unwrap()
            .stopped
            .insert(named(&place.name));
        Ok(())
    }

    fn session(&self, name: &WorkName) -> String {
        named(name)
    }
}

pub const NOON: u64 = 1_800_014_400_000;

pub struct SetClock(watch::Sender<u64>);

impl SetClock {
    pub fn new() -> Arc<Self> {
        Arc::new(Self(watch::Sender::new(NOON)))
    }

    pub fn set(&self, to: u64) {
        self.0.send_replace(to);
    }
}

#[async_trait]
impl Clock for SetClock {
    fn now(&self) -> Timestamp {
        Timestamp(*self.0.borrow())
    }

    async fn sleep(&self, duration: Duration) {
        self.wait_until(self.now().saturating_add(duration)).await;
    }

    async fn wait_until(&self, at: Timestamp) {
        let mut seen = self.0.subscribe();
        let _open = seen.wait_for(|now| *now >= at.as_millis()).await;
    }
}

pub const NOT_THEIRS: &str = "0e7c5b1a-4df1-4c7e-8a43-0a2f6b6f0009";

#[derive(Default)]
pub struct TestMakers {
    pub answers: Mutex<VecDeque<Result<bool, StoreProblem>>>,
    pub asked: Mutex<Vec<String>>,
}

#[async_trait]
impl Makers for TestMakers {
    async fn may_start(&self, _: &Owner, maker: &str) -> Result<bool, StoreProblem> {
        self.asked.lock().unwrap().push(maker.into());
        self.answers.lock().unwrap().pop_front().unwrap_or(Ok(true))
    }

    async fn may_ask_in(
        &self,
        _: &Owner,
        maker: &str,
        session: &str,
    ) -> Result<bool, StoreProblem> {
        self.asked
            .lock()
            .unwrap()
            .push(format!("{maker} in {session}"));
        Ok(session != NOT_THEIRS)
    }
}

pub struct Desk {
    pub workflows: Arc<Workflows>,
    pub store: Arc<SqlWorkflows>,
    pub makers: Arc<TestMakers>,
}

pub fn private_folder() -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("a folder");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let private = std::fs::Permissions::from_mode(0o700);
        std::fs::set_permissions(folder.path(), private).expect("a private folder");
    }
    folder
}

pub fn file(folder: &Path) -> PathBuf {
    folder.join("workflows.sqlite3")
}

pub fn desk_over(database: WorkflowDatabase, agents: Arc<TestAgents>) -> Desk {
    desk_with(database, agents, Arc::new(PlainScripts))
}

pub fn desk_with(
    database: WorkflowDatabase,
    agents: Arc<TestAgents>,
    scripts: Arc<dyn Scripts>,
) -> Desk {
    desk_at(database, agents, scripts, SetClock::new())
}

pub fn desk_at(
    database: WorkflowDatabase,
    agents: Arc<TestAgents>,
    scripts: Arc<dyn Scripts>,
    clock: Arc<SetClock>,
) -> Desk {
    let makers = Arc::new(TestMakers::default());
    let store = Arc::new(SqlWorkflows::new(database.clone()));
    let work = StepWork {
        store: store.clone(),
        scripts: scripts.clone(),
        agents: agents.clone(),
    };
    let workflows = Workflows::new(WorkflowParts {
        store: store.clone(),
        engine: Arc::new(KeelEngine::new(database, work)),
        agents,
        scripts,
        times: Arc::new(KeelTimes::new(clock)),
        makers: makers.clone(),
        in_background: nessa_workflows_keel::in_background,
    });
    Desk {
        workflows,
        store,
        makers,
    }
}

pub fn desk(folder: &Path, agents: Arc<TestAgents>) -> Desk {
    let database = WorkflowDatabase::open(&file(folder)).expect("the database");
    desk_over(database, agents)
}

pub fn refunds() -> WorkflowId {
    WorkflowId::new("refunds").expect("an id")
}

pub fn run_id(id: &str) -> RunId {
    RunId::new(id).expect("an id")
}

pub fn step_id(id: &str) -> StepId {
    StepId::new(id).expect("an id")
}

pub fn new_run(id: &str, revision: u64) -> NewRun {
    NewRun {
        id: run_id(id),
        owner: me().clone(),
        workflow: refunds(),
        revision,
        input: json!({ "amount": 84 }),
        by: by_whom(ME),
    }
}

impl Desk {
    pub async fn started(&self, workflow: &Workflow) -> RunId {
        let revision = self
            .workflows
            .save(asker(), &refunds(), workflow, None, Keep::Kept)
            .await;
        let run = new_run("run", revision.expect("saved"));
        self.workflows.start(run).await.expect("started").id
    }

    pub async fn until(&self, run: &RunId, seen: impl Fn(&RunLook) -> bool) -> RunLook {
        let looked = async {
            loop {
                let look = self.workflows.look(me(), run).await.expect("a look");
                if seen(&look) {
                    return look;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        match tokio::time::timeout(Duration::from_secs(20), looked).await {
            Ok(look) => look,
            Err(_) => panic!("never seen; now {:?}", self.workflows.look(me(), run).await),
        }
    }

    pub async fn ended(&self, run: &RunId) -> RunLook {
        let ended = |look: &RunLook| matches!(look.run.life.standing(), Standing::Ended(_));
        self.until(run, ended).await
    }

    pub async fn told(&self) -> Vec<Value> {
        let events = self.store.events(me(), &refunds()).await.expect("events");
        let told = events.into_iter().map(|event| {
            let who = event.by.map(|by| {
                assert_eq!(by.request, REQUEST);
                by.who
            });
            json!([format!("{:?}", event.kind), who, event.run, event.detail])
        });
        told.collect()
    }
}

pub fn standings(look: &RunLook) -> HashMap<&str, &StepStanding> {
    let steps = look.steps.iter();
    steps
        .map(|look| (look.step.as_str(), &look.standing))
        .collect()
}

pub fn is_asking(step: &'static str) -> impl Fn(&RunLook) -> bool {
    move |look| standings(look)[step] == &StepStanding::Asking
}

pub fn is_now(step: &'static str) -> impl Fn(&RunLook) -> bool {
    move |look| standings(look)[step] == &StepStanding::Now
}
