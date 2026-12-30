use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use nessa_conversation_core::ConversationId;
use nessa_services::{
    application::{
        Ending, Keeper, Kept, KeptFailure, LogPart, Logs, NotDone, Places, Ports, Saved,
        ServiceStore, Services, StartRequest, Started, StoreProblem, MOST_RUNNING,
    },
    domain::{
        Actor, Entry, Port, Run, Service, ServiceCommand, ServiceId, ServiceName, State, What,
    },
};
use nessa_services_core::Event;
use tokio::sync::watch;

#[derive(Clone, Copy, PartialEq)]
enum Program {
    Runs,
    Gone { left_over: bool },
}

#[derive(Default)]
struct World {
    programs: Mutex<HashMap<ServiceId, watch::Sender<Program>>>,
    launches: Mutex<u32>,
    cannot_start: Mutex<bool>,
    slow_start: Mutex<Option<Duration>>,
    will_not_end: Mutex<HashSet<ServiceId>>,
    leaves_over: Mutex<bool>,
    busy: Mutex<u32>,
    unreachable: Mutex<bool>,
    is_away: Mutex<bool>,
    slow_look: Mutex<Option<Duration>>,
    answering: Mutex<HashSet<u16>>,
    rows: Mutex<HashMap<ServiceId, Service>>,
    entries: Mutex<Vec<Entry>>,
    store_fails: Mutex<bool>,
    removed_logs: Mutex<Vec<ServiceId>>,
    trimmed: Mutex<Vec<(ServiceId, u32, bool)>>,
    said: Mutex<Vec<String>>,
}

struct OneProgram {
    world: Arc<World>,
    id: ServiceId,
    state: watch::Receiver<Program>,
}

#[async_trait]
impl Kept for OneProgram {
    async fn exited(&mut self) -> bool {
        let gone = self
            .state
            .wait_for(|now| *now != Program::Runs)
            .await
            .expect("the world outlives its programs");
        matches!(*gone, Program::Gone { left_over: true })
    }

    async fn end(&mut self) -> Ending {
        if self.world.will_not_end.lock().unwrap().contains(&self.id) {
            return Ending::StillRuns;
        }
        let left_over = *self.world.leaves_over.lock().unwrap();
        self.world.exit(&self.id, left_over);
        Ending::Gone { left_over }
    }
}

impl World {
    fn exit(&self, id: &ServiceId, left_over: bool) {
        if let Some(program) = self.programs.lock().unwrap().get(id) {
            program.send_replace(Program::Gone { left_over });
        }
    }

    fn running(&self) -> usize {
        let programs = self.programs.lock().unwrap();
        programs
            .values()
            .filter(|program| *program.borrow() == Program::Runs)
            .count()
    }

    fn attach(self: &Arc<Self>, id: &ServiceId) -> Option<Box<dyn Kept>> {
        let programs = self.programs.lock().unwrap();
        let program = programs.get(id)?;
        let state = program.subscribe();
        let runs = *state.borrow() == Program::Runs;
        runs.then(|| {
            Box::new(OneProgram {
                world: self.clone(),
                id: id.clone(),
                state,
            }) as Box<dyn Kept>
        })
    }

    fn whats(&self) -> Vec<What> {
        let entries = self.entries.lock().unwrap();
        entries.iter().map(|entry| entry.what.clone()).collect()
    }
}

struct Host(Arc<World>);

#[async_trait]
impl Keeper for Host {
    fn can_keep(&self) -> bool {
        true
    }

    async fn start(&self, service: &Service) -> Result<Box<dyn Kept>, KeptFailure> {
        let slow = *self.0.slow_start.lock().unwrap();
        if let Some(slow) = slow {
            tokio::time::sleep(slow).await;
        }
        if *self.0.cannot_start.lock().unwrap() {
            return Err(KeptFailure::Failed("no such program".into()));
        }
        *self.0.launches.lock().unwrap() += 1;
        self.0
            .programs
            .lock()
            .unwrap()
            .insert(service.id.clone(), watch::Sender::new(Program::Runs));
        Ok(self.0.attach(&service.id).expect("it was just started"))
    }

    async fn take_back(&self, id: &ServiceId) -> Result<Option<Box<dyn Kept>>, KeptFailure> {
        if *self.0.unreachable.lock().unwrap() {
            return Err(KeptFailure::Failed("its record cannot be read".into()));
        }
        let mut busy = self.0.busy.lock().unwrap();
        if *busy > 0 {
            *busy -= 1;
            return Err(KeptFailure::Busy);
        }
        Ok(self.0.attach(id))
    }
}

#[async_trait]
impl ServiceStore for Host {
    async fn all(&self) -> Result<Vec<Service>, StoreProblem> {
        Ok(self.0.rows.lock().unwrap().values().cloned().collect())
    }

    async fn one(&self, id: &ServiceId) -> Result<Option<Service>, StoreProblem> {
        if *self.0.store_fails.lock().unwrap() {
            return Err(StoreProblem("the disk is full".into()));
        }
        Ok(self.0.rows.lock().unwrap().get(id).cloned())
    }

    async fn put(
        &self,
        seen: Option<Run>,
        service: &Service,
        entries: Vec<Entry>,
    ) -> Result<Saved, StoreProblem> {
        if *self.0.store_fails.lock().unwrap() {
            return Err(StoreProblem("the disk is full".into()));
        }
        let mut rows = self.0.rows.lock().unwrap();
        let row = rows.get(&service.id).cloned();
        if row.as_ref().map(|row| row.run) != seen {
            return Ok(Saved::Overtaken(row));
        }
        rows.insert(service.id.clone(), service.clone());
        self.0.entries.lock().unwrap().extend(entries);
        Ok(Saved::Now)
    }

    async fn remove(
        &self,
        seen: Run,
        id: &ServiceId,
        entries: Vec<Entry>,
    ) -> Result<Saved, StoreProblem> {
        let mut rows = self.0.rows.lock().unwrap();
        let row = rows.get(id).cloned();
        if row.as_ref().map(|row| row.run) != Some(seen) {
            return Ok(Saved::Overtaken(row));
        }
        rows.remove(id);
        self.0.entries.lock().unwrap().extend(entries);
        Ok(Saved::Now)
    }

    async fn note(&self, entry: Entry) -> Result<(), StoreProblem> {
        self.0.entries.lock().unwrap().push(entry);
        Ok(())
    }
}

#[async_trait]
impl Places for Host {
    async fn works_here(&self, _: &ConversationId) -> Option<bool> {
        Some(!*self.0.is_away.lock().unwrap())
    }
}

#[async_trait]
impl Ports for Host {
    async fn answers(&self, port: Port) -> bool {
        let slow = *self.0.slow_look.lock().unwrap();
        if let Some(slow) = slow {
            tokio::time::sleep(slow).await;
        }
        self.0.answering.lock().unwrap().contains(&port.number())
    }
}

#[async_trait]
impl Logs for Host {
    async fn tail(&self, _: &ServiceId, run: u32) -> Result<LogPart, StoreProblem> {
        Ok(LogPart {
            text: format!("run {run}"),
            ..LogPart::default()
        })
    }

    async fn say(&self, _: &ServiceId, _: u32, line: &str) {
        self.0.said.lock().unwrap().push(line.to_owned());
    }

    async fn keep_within_limit(&self, id: &ServiceId, run: u32) {
        let is_gone = self.0.running() == 0;
        let trimmed = (id.clone(), run, is_gone);
        self.0.trimmed.lock().unwrap().push(trimmed);
    }

    async fn remove(&self, id: &ServiceId) {
        self.0.removed_logs.lock().unwrap().push(id.clone());
    }
}

async fn gateway(world: &Arc<World>) -> Services {
    let host = Arc::new(Host(world.clone()));
    let opened = Services::open(host.clone(), host.clone(), host.clone(), host.clone()).await;
    let services = opened.expect("the saved services are read");
    services.attach(host);
    services
}

fn chat(name: &str) -> ConversationId {
    let number = name.trim_start_matches("chat-");
    ConversationId::new(&format!("00000000-0000-4000-8000-00000000000{number}"))
        .expect("a chat's name")
}

fn asked(of: &str, name: &str, command: &str, port: Option<u16>) -> StartRequest {
    StartRequest {
        chat: chat(of),
        name: ServiceName::new(name).unwrap(),
        command: ServiceCommand::new(command).unwrap(),
        folder: PathBuf::from("/project"),
        port: port.map(|port| Port::new(port).unwrap()),
    }
}

fn web() -> StartRequest {
    asked("chat-1", "web", "pnpm dev", Some(5173))
}

fn agent() -> Actor {
    Actor::Agent {
        turn: "turn-1".into(),
    }
}

fn person() -> Actor {
    Actor::Person {
        principal: "ada".into(),
        credential: "desktop".into(),
    }
}

async fn started(services: &Services, asked: StartRequest) -> Service {
    match services.start(asked, agent()).await {
        Ok(Started::Now(service)) => service,
        other => panic!("expected a start, got {other:?}"),
    }
}

async fn comes_to(services: &Services, id: &ServiceId, state: State) {
    let mut changes = services.changes();
    let reached = async {
        while services.find(id).map(|now| now.run.state()) != Some(state) {
            changes.changed().await.unwrap();
        }
    };
    let waited = tokio::time::timeout(Duration::from_secs(60), reached).await;
    assert!(waited.is_ok(), "{state:?}, not {:?}", services.find(id));
}

#[tokio::test(start_paused = true)]
async fn spec_services_001_never_two_with_one_name() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let (one, two) = tokio::join!(
        services.start(web(), agent()),
        services.start(web(), agent())
    );
    let first = started_id(&one.unwrap());
    assert_eq!(started_id(&two.unwrap()), first);
    comes_to(&services, &first, State::Running).await;
    assert_eq!((world.running(), *world.launches.lock().unwrap()), (1, 1));
}

fn started_id(started: &Started) -> ServiceId {
    match started {
        Started::Now(service) | Started::Already(service) => service.id.clone(),
    }
}

#[tokio::test(start_paused = true)]
async fn spec_services_001_another_command_refused() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    let other = asked("chat-1", "web", "pnpm start", Some(5173));
    let refused = services.start(other, agent()).await;
    assert_eq!(refused, Err(NotDone::AnotherCommandRuns));
    assert_eq!(services.find(&web.id).unwrap().command.text(), "pnpm dev");
}

#[tokio::test(start_paused = true)]
async fn spec_services_001_a_ninth_refused() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    for number in 0..MOST_RUNNING {
        started(
            &services,
            asked("chat-1", &format!("s{number}"), "run", None),
        )
        .await;
    }
    let ninth = asked("chat-1", "ninth", "run", None);
    assert_eq!(services.start(ninth, agent()).await, Err(NotDone::TooMany));
    started(&services, asked("chat-2", "ninth", "run", None)).await;
}

#[tokio::test(start_paused = true)]
async fn spec_services_001_taken_back_after_a_restart() {
    let world = Arc::new(World::default());
    let before = gateway(&world).await;
    let web = started(&before, web()).await;
    comes_to(&before, &web.id, State::Running).await;
    *world.busy.lock().unwrap() = 3;
    let after = gateway(&world).await;
    assert!(!after.find(&web.id).unwrap().run.state().is_over());
    tokio::time::sleep(Duration::from_secs(5)).await;
    let back = after.find(&web.id).unwrap();
    assert_eq!((back.run.state(), back.run.number()), (State::Running, 1));
    assert_eq!(*world.launches.lock().unwrap(), 1);
    after.stop(&web.id, person()).await.unwrap();
    assert_eq!(world.running(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_services_001_ended_while_away() {
    let world = Arc::new(World::default());
    let before = gateway(&world).await;
    let web = started(&before, web()).await;
    comes_to(&before, &web.id, State::Running).await;
    let row = world.rows.lock().unwrap()[&web.id].clone();
    world.exit(&web.id, false);
    comes_to(&before, &web.id, State::Ended { left_over: false }).await;
    world.rows.lock().unwrap().insert(web.id.clone(), row);
    let after = gateway(&world).await;
    comes_to(&after, &web.id, State::Ended { left_over: true }).await;
    assert_eq!(*world.launches.lock().unwrap(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_services_002_port_already_taken() {
    let world = Arc::new(World::default());
    world.answering.lock().unwrap().insert(5173);
    let services = gateway(&world).await;
    let refused = services.start(web(), agent()).await;
    assert_eq!(refused, Err(NotDone::PortTaken));
    assert!(services.of_chat(&chat("chat-1")).is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_services_002_port_answers() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    world.answering.lock().unwrap().insert(5173);
    comes_to(&services, &web.id, State::Answering).await;
    world.answering.lock().unwrap().clear();
    comes_to(&services, &web.id, State::Running).await;
}

#[tokio::test(start_paused = true)]
async fn spec_services_002_slow_to_answer() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    tokio::time::sleep(Duration::from_secs(600)).await;
    let now = services.find(&web.id).unwrap().run.state();
    assert_eq!((now, world.running()), (State::Running, 1));
}

#[tokio::test(start_paused = true)]
async fn spec_services_002_no_port_named() {
    let world = Arc::new(World::default());
    world.answering.lock().unwrap().insert(5173);
    let services = gateway(&world).await;
    let worker = started(&services, asked("chat-1", "worker", "run", None)).await;
    tokio::time::sleep(Duration::from_secs(60)).await;
    let now = services.find(&worker.id).unwrap().run.state();
    assert_eq!(now, State::Running);
}

#[tokio::test(start_paused = true)]
async fn spec_services_002_ends_by_itself() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    world.exit(&web.id, false);
    comes_to(&services, &web.id, State::Ended { left_over: false }).await;
    tokio::time::sleep(Duration::from_secs(600)).await;
    assert_eq!(*world.launches.lock().unwrap(), 1);
    let again = services.start_again(&web.id, person()).await.unwrap();
    let Started::Now(again) = again else {
        panic!("it was over")
    };
    assert_eq!((again.id, again.run.number()), (web.id.clone(), 2));
    assert_eq!(services.log(&web.id).await.unwrap().text, "run 2");
}

#[tokio::test(start_paused = true)]
async fn spec_services_002_cannot_start() {
    let world = Arc::new(World::default());
    *world.cannot_start.lock().unwrap() = true;
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Failed).await;
    let said = world.said.lock().unwrap().clone();
    assert_eq!(said, ["It could not start: no such program"]);
}

#[tokio::test(start_paused = true)]
async fn spec_services_003_stopped_twice() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    let (one, two) = tokio::join!(
        services.stop(&web.id, person()),
        services.stop(&web.id, agent())
    );
    let stopped = State::Stopped { left_over: false };
    assert_eq!(one.unwrap().run.state(), stopped);
    assert_eq!(two.unwrap().run.state(), stopped);
    let stops = world.whats();
    let stops = stops.iter().filter(|what| **what == What::StopAsked);
    assert_eq!(stops.count(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_services_003_left_over_after_stop() {
    let world = Arc::new(World::default());
    *world.leaves_over.lock().unwrap() = true;
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    let stopped = services.stop(&web.id, person()).await.unwrap();
    assert_eq!(stopped.run.state(), State::Stopped { left_over: true });
}

#[tokio::test(start_paused = true)]
async fn spec_services_003_still_running() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    world.will_not_end.lock().unwrap().insert(web.id.clone());
    let refused = services.stop(&web.id, person()).await;
    assert_eq!(refused, Err(NotDone::StillRuns));
    let again = services.start(crate::web(), agent()).await;
    assert_eq!(again, Err(NotDone::IsStopping));
    world.will_not_end.lock().unwrap().clear();
    let stopped = services.stop(&web.id, person()).await.unwrap();
    assert_eq!(stopped.run.state(), State::Stopped { left_over: false });
}

#[tokio::test(start_paused = true)]
async fn spec_services_003_stop_while_starting() {
    let world = Arc::new(World::default());
    *world.slow_start.lock().unwrap() = Some(Duration::from_secs(3));
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    let stopped = services.stop(&web.id, person()).await.unwrap();
    assert_eq!(stopped.run.state(), State::Stopped { left_over: false });
    assert_eq!(world.running(), 0);
    let came = world.whats();
    assert!(!came.iter().any(|what| matches!(
        what,
        What::Came {
            to: State::Running,
            ..
        }
    )));
}

#[tokio::test(start_paused = true)]
async fn spec_services_003_killed_while_stopping() {
    let world = Arc::new(World::default());
    let before = gateway(&world).await;
    let web = started(&before, web()).await;
    comes_to(&before, &web.id, State::Running).await;
    world.will_not_end.lock().unwrap().insert(web.id.clone());
    let _ = before.stop(&web.id, person()).await;
    world.will_not_end.lock().unwrap().clear();
    let after = gateway(&world).await;
    comes_to(&after, &web.id, State::Stopped { left_over: false }).await;
    assert_eq!(world.running(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_services_004_chat_deleted() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    started(&services, asked("chat-1", "api", "run", None)).await;
    let other = started(&services, asked("chat-2", "web", "run", None)).await;
    services.chat_goes(&chat("chat-1")).await.unwrap();
    assert!(services.of_chat(&chat("chat-1")).is_empty());
    assert_eq!(world.removed_logs.lock().unwrap().len(), 2);
    assert!(world.removed_logs.lock().unwrap().contains(&web.id));
    comes_to(&services, &other.id, State::Running).await;
    assert_eq!(world.running(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_services_004_start_while_deleting() {
    let world = Arc::new(World::default());
    *world.slow_start.lock().unwrap() = Some(Duration::from_secs(3));
    let services = gateway(&world).await;
    let asked_for = services.start(web(), agent());
    let the_chat = chat("chat-1");
    let (_, gone) = tokio::join!(asked_for, services.chat_goes(&the_chat));
    gone.unwrap();
    let refused = services.start(web(), agent()).await;
    assert_eq!(refused, Err(NotDone::ChatIsGoing));
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!(world.running(), 0);
    assert!(services.of_chat(&chat("chat-1")).is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_services_004_still_running_holds_it() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    world.will_not_end.lock().unwrap().insert(web.id.clone());
    let held = services.chat_goes(&chat("chat-1")).await;
    assert_eq!(held, Err(NotDone::StillRuns));
    assert!(services.find(&web.id).is_some());
    world.will_not_end.lock().unwrap().clear();
    services.chat_goes(&chat("chat-1")).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn spec_services_004_left_over_does_not() {
    let world = Arc::new(World::default());
    *world.leaves_over.lock().unwrap() = true;
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    services.chat_goes(&chat("chat-1")).await.unwrap();
    let left = What::Came {
        from: State::Stopping,
        to: State::Stopped { left_over: true },
    };
    assert!(world.whats().contains(&left));
}

#[tokio::test(start_paused = true)]
async fn spec_services_006_on_record() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    services.stop(&web.id, person()).await.unwrap();
    let entries = world.entries.lock().unwrap();
    let told: Vec<_> = entries
        .iter()
        .map(|entry| (entry.by.clone(), entry.run, entry.what.clone()))
        .collect();
    let came = |from, to| What::Came { from, to };
    let stopped = State::Stopped { left_over: false };
    assert_eq!(
        told,
        [
            (agent(), Some(1), What::StartAsked),
            (
                Actor::Itself,
                Some(1),
                came(State::Starting, State::Running)
            ),
            (person(), Some(1), What::StopAsked),
            (Actor::Itself, Some(1), came(State::Stopping, stopped)),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn spec_services_006_no_record_no_start() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let worker = started(&services, asked("chat-1", "worker", "run", None)).await;
    comes_to(&services, &worker.id, State::Running).await;
    *world.store_fails.lock().unwrap() = true;
    let refused = services.start(web(), agent()).await;
    assert_eq!(refused, Err(NotDone::NotRecorded));
    let refused = services.stop(&worker.id, person()).await;
    assert_eq!(refused, Err(NotDone::NotRecorded));
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert_eq!((world.running(), *world.launches.lock().unwrap()), (1, 1));
}

#[tokio::test(start_paused = true)]
async fn spec_services_006_refusal_on_record() {
    let world = Arc::new(World::default());
    world.answering.lock().unwrap().insert(5173);
    let services = gateway(&world).await;
    let _ = services.start(web(), agent()).await;
    assert_eq!(world.whats(), [What::Refused { why: "port-taken" }]);
}

#[tokio::test(start_paused = true)]
async fn spec_services_007_others_go_on() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let stuck = started(&services, web()).await;
    comes_to(&services, &stuck.id, State::Running).await;
    world.will_not_end.lock().unwrap().insert(stuck.id.clone());
    let _ = services.stop(&stuck.id, person()).await;
    let api = started(&services, asked("chat-1", "api", "run", None)).await;
    comes_to(&services, &api.id, State::Running).await;
    assert_eq!(services.log(&api.id).await.unwrap().text, "run 1");
    services.stop(&api.id, person()).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn spec_services_003_a_stop_nobody_can_carry_out_is_answered() {
    let world = Arc::new(World::default());
    let before = gateway(&world).await;
    let web = started(&before, web()).await;
    comes_to(&before, &web.id, State::Running).await;
    *world.unreachable.lock().unwrap() = true;
    let after = gateway(&world).await;
    let answer = after.stop(&web.id, person()).await;
    assert_eq!(answer, Err(NotDone::StillRuns));
    assert_eq!(
        after.chat_goes(&chat("chat-1")).await,
        Err(NotDone::StillRuns)
    );
    *world.unreachable.lock().unwrap() = false;
    comes_to(&after, &web.id, State::Stopped { left_over: false }).await;
    assert_eq!(world.running(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_services_012_nothing_starts_while_its_chat_moves() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let of = chat("chat-1");
    let web = started(&services, web()).await;
    assert!(services.stays_still(&of).await.is_none());
    services.stop(&web.id, person()).await.unwrap();
    let still = services.stays_still(&of).await.expect("nothing runs");
    let again = services.start_again(&web.id, person()).await;
    assert_eq!(again, Err(NotDone::ChatIsElsewhere));
    let late = services.start_again(&web.id, person());
    *world.is_away.lock().unwrap() = true;
    drop(still);
    assert_eq!(late.await, Err(NotDone::ChatIsElsewhere));
    *world.is_away.lock().unwrap() = false;
    let again = services.start_again(&web.id, person()).await;
    assert!(matches!(again, Ok(Started::Now(_))), "{again:?}");
}

#[tokio::test(start_paused = true)]
async fn spec_services_012_a_start_that_waited_asks_where_its_chat_is_now() {
    let world = Arc::new(World::default());
    *world.slow_look.lock().unwrap() = Some(Duration::from_secs(10));
    let services = gateway(&world).await;
    let first = services.start(web(), agent());
    let waited = services.start(asked("chat-1", "api", "run", None), agent());
    let leaves = async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        *world.is_away.lock().unwrap() = true;
    };
    let (first, waited, ()) = tokio::join!(first, waited, leaves);
    assert!(matches!(first, Ok(Started::Now(_))), "{first:?}");
    assert_eq!(waited, Err(NotDone::ChatIsElsewhere));
}

#[tokio::test(start_paused = true)]
async fn spec_services_006_a_refused_removal_is_on_record() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    let answer = services.remove(&web.id, person()).await;
    assert_eq!(answer, Err(NotDone::StillRuns));
    let entries = world.entries.lock().unwrap();
    let last = entries.last().unwrap();
    assert_eq!(last.what, What::Refused { why: "still-runs" });
    assert_eq!((last.run, &last.by), (Some(1), &person()));
}

#[tokio::test(start_paused = true)]
async fn spec_services_012_what_ran_for_a_chat_that_left_ends() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    world.will_not_end.lock().unwrap().insert(web.id.clone());
    let of = chat("chat-1");
    assert_eq!(services.chat_left(&of).await, Err(NotDone::StillRuns));
    {
        let entries = world.entries.lock().unwrap();
        let last = entries.last().unwrap();
        assert_eq!(last.what, What::Refused { why: "still-runs" });
        assert_eq!(last.by, Actor::ChatLeft);
    }
    world.will_not_end.lock().unwrap().clear();
    services.chat_left(&of).await.unwrap();
    assert_eq!(world.running(), 0);
    assert_eq!(services.of_chat(&of).len(), 1, "it stays listed");
}

#[tokio::test(start_paused = true)]
async fn spec_services_006_a_removal_and_a_late_stop_are_written_once() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    world.will_not_end.lock().unwrap().insert(web.id.clone());
    let late = services.stop(&web.id, person()).await;
    assert_eq!(late, Err(NotDone::StillRuns));
    let refused = What::Refused { why: "still-runs" };
    assert!(world.whats().contains(&refused));
    world.will_not_end.lock().unwrap().clear();
    let of = chat("chat-1");
    let (one, two) = tokio::join!(services.chat_goes(&of), services.chat_goes(&of));
    assert_eq!((one, two), (Ok(()), Ok(())));
    let removed = world
        .whats()
        .into_iter()
        .filter(|what| *what == What::Removed);
    assert_eq!(removed.count(), 1);
}

fn ends(world: &World) -> usize {
    let whats = world.whats();
    let ends = whats
        .iter()
        .filter(|what| matches!(what, What::Came { to, .. } if to.is_over()));
    ends.count()
}

#[tokio::test(start_paused = true)]
async fn spec_services_003_a_stop_saved_while_the_next_gateway_waited() {
    let world = Arc::new(World::default());
    let before = gateway(&world).await;
    let web = started(&before, web()).await;
    comes_to(&before, &web.id, State::Running).await;
    *world.busy.lock().unwrap() = 3;
    let after = gateway(&world).await;
    let mut saved = world.rows.lock().unwrap()[&web.id].clone();
    let number = saved.run.number();
    saved.run = saved.run.after(number, Event::StopAsked).unwrap();
    world.rows.lock().unwrap().insert(web.id.clone(), saved);
    comes_to(&after, &web.id, State::Stopped { left_over: false }).await;
    assert_eq!(world.running(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_services_003_a_stop_asked_of_the_gateway_that_waits() {
    let world = Arc::new(World::default());
    let before = gateway(&world).await;
    let web = started(&before, web()).await;
    comes_to(&before, &web.id, State::Running).await;
    *world.busy.lock().unwrap() = 3;
    let after = gateway(&world).await;
    let stopped = after.stop(&web.id, person()).await.unwrap();
    assert_eq!(stopped.run.state(), State::Stopped { left_over: false });
    assert_eq!(world.running(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_services_003_ended_or_removed_while_the_next_gateway_waited() {
    let world = Arc::new(World::default());
    let before = gateway(&world).await;
    let web = started(&before, web()).await;
    let api = started(&before, asked("chat-1", "api", "run", None)).await;
    comes_to(&before, &web.id, State::Running).await;
    comes_to(&before, &api.id, State::Running).await;
    *world.busy.lock().unwrap() = 6;
    let after = gateway(&world).await;
    before.stop(&web.id, person()).await.unwrap();
    before.stop(&api.id, person()).await.unwrap();
    before.remove(&api.id, person()).await.unwrap();
    comes_to(&after, &web.id, State::Stopped { left_over: false }).await;
    tokio::time::sleep(Duration::from_secs(10)).await;
    assert!(after.find(&api.id).is_none());
    assert!(!world.rows.lock().unwrap().contains_key(&api.id));
}

#[tokio::test(start_paused = true)]
async fn spec_services_006_a_row_that_cannot_be_read_is_read_again() {
    let world = Arc::new(World::default());
    let before = gateway(&world).await;
    let web = started(&before, web()).await;
    comes_to(&before, &web.id, State::Running).await;
    let after = gateway(&world).await;
    *world.store_fails.lock().unwrap() = true;
    tokio::time::sleep(Duration::from_secs(20)).await;
    *world.store_fails.lock().unwrap() = false;
    tokio::time::sleep(Duration::from_secs(40)).await;
    after.stop(&web.id, person()).await.unwrap();
    assert_eq!(world.running(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_services_006_an_end_that_cannot_be_written_yet() {
    let world = Arc::new(World::default());
    *world.slow_start.lock().unwrap() = Some(Duration::from_secs(3));
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    let asks = services.clone();
    let id = web.id.clone();
    let stop = tokio::spawn(async move { asks.stop(&id, person()).await });
    tokio::time::sleep(Duration::from_secs(1)).await;
    *world.store_fails.lock().unwrap() = true;
    assert_eq!(stop.await.unwrap(), Err(NotDone::EndNotRecorded));
    assert_eq!(world.running(), 0);
    let again = services.stop(&web.id, person()).await;
    assert_eq!(again, Err(NotDone::EndNotRecorded));
    let refused = services.start(crate::web(), agent()).await;
    assert_eq!(refused, Err(NotDone::NotRecorded));
    assert_eq!(ends(&world), 0);
    *world.store_fails.lock().unwrap() = false;
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(ends(&world), 1);
    assert!(world.rows.lock().unwrap()[&web.id].run.state().is_over());
    assert!(services.stop(&web.id, person()).await.is_ok());
    assert_eq!(ends(&world), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_services_006_an_unwritten_end_comes_before_the_next_start() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    *world.store_fails.lock().unwrap() = true;
    world.exit(&web.id, false);
    comes_to(&services, &web.id, State::Ended { left_over: false }).await;
    *world.store_fails.lock().unwrap() = false;
    started(&services, crate::web()).await;
    let whats = world.whats();
    let end = whats
        .iter()
        .position(|what| matches!(what, What::Came { to, .. } if to.is_over()));
    let start = whats.iter().rposition(|what| *what == What::StartAsked);
    assert!(end.unwrap() < start.unwrap());
    assert_eq!(ends(&world), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_services_007_cut_once_more_at_the_end() {
    for stops in [true, false] {
        let world = Arc::new(World::default());
        let services = gateway(&world).await;
        let web = started(&services, web()).await;
        comes_to(&services, &web.id, State::Running).await;
        if stops {
            services.stop(&web.id, person()).await.unwrap();
        } else {
            world.exit(&web.id, false);
            comes_to(&services, &web.id, State::Ended { left_over: false }).await;
        }
        let trimmed = world.trimmed.lock().unwrap();
        assert_eq!(trimmed.last(), Some(&(web.id.clone(), 1, true)));
    }
}

async fn waits_beside(world: &Arc<World>) -> (Services, Services, Service) {
    let before = gateway(world).await;
    let web = started(&before, web()).await;
    comes_to(&before, &web.id, State::Running).await;
    *world.busy.lock().unwrap() = 5;
    let after = gateway(world).await;
    (before, after, web)
}

#[tokio::test(start_paused = true)]
async fn spec_services_003_a_stop_of_a_run_the_old_gateway_started_meanwhile() {
    let world = Arc::new(World::default());
    let (before, after, web) = waits_beside(&world).await;
    before.stop(&web.id, person()).await.unwrap();
    before.start_again(&web.id, person()).await.unwrap();
    comes_to(&before, &web.id, State::Running).await;
    let stopped = after.stop(&web.id, person()).await.unwrap();
    assert_eq!(stopped.run.number(), 2);
    assert_eq!(stopped.run.state(), State::Stopped { left_over: false });
    assert_eq!((world.running(), ends(&world)), (0, 2));
}

#[tokio::test(start_paused = true)]
async fn spec_services_003_a_stop_of_what_the_old_gateway_removed_meanwhile() {
    let world = Arc::new(World::default());
    let (before, after, web) = waits_beside(&world).await;
    before.stop(&web.id, person()).await.unwrap();
    before.remove(&web.id, person()).await.unwrap();
    let refused = after.stop(&web.id, person()).await;
    assert_eq!(refused, Err(NotDone::NoSuchService));
    assert!(world.rows.lock().unwrap().is_empty());
    assert!(after.find(&web.id).is_none());
}

#[tokio::test(start_paused = true)]
async fn spec_services_006_a_late_retry_never_undoes_what_came_after() {
    let world = Arc::new(World::default());
    let before = gateway(&world).await;
    let web = started(&before, web()).await;
    comes_to(&before, &web.id, State::Running).await;
    *world.store_fails.lock().unwrap() = true;
    world.exit(&web.id, false);
    comes_to(&before, &web.id, State::Ended { left_over: false }).await;
    tokio::time::sleep(Duration::from_secs(20)).await;
    *world.store_fails.lock().unwrap() = false;
    let after = gateway(&world).await;
    comes_to(&after, &web.id, State::Ended { left_over: true }).await;
    after.start_again(&web.id, person()).await.unwrap();
    tokio::time::sleep(Duration::from_secs(60)).await;
    let row = world.rows.lock().unwrap()[&web.id].run;
    assert_eq!((row.number(), row.state()), (2, State::Running));
    assert_eq!((world.running(), ends(&world)), (1, 1));
}

#[tokio::test(start_paused = true)]
async fn spec_services_006_an_entry_says_when_it_happened() {
    let world = Arc::new(World::default());
    let services = gateway(&world).await;
    let web = started(&services, web()).await;
    comes_to(&services, &web.id, State::Running).await;
    *world.store_fails.lock().unwrap() = true;
    world.exit(&web.id, false);
    comes_to(&services, &web.id, State::Ended { left_over: false }).await;
    let ended_by = std::time::SystemTime::now();
    std::thread::sleep(Duration::from_millis(5));
    *world.store_fails.lock().unwrap() = false;
    started(&services, crate::web()).await;
    let entries = world.entries.lock().unwrap();
    let mut found = entries.iter();
    let end = found.find(|entry| matches!(entry.what, What::Came { to, .. } if to.is_over()));
    assert!(end.unwrap().at <= ended_by);
}
