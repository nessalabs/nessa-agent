use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use futures_util::future::BoxFuture;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_gateway_frame::testing::{
    connected, person, KeptEnds, Question, StandInGate, StandInStanding, StandInWire, Told,
};
use nessa_gateway_frame::{
    Admitted, AdmittedAs, Caller, Connected, ConnectionId, ConnectionIds, End, Ends, Handle, How,
    LaneSizes, Lanes, NotAdmitted, Refusal, Refused, Routes, WayIn, Wire,
};
use nessa_gateway_frame_core::Happened;
use nessa_product_values::{
    ErrorCode, Method, ProductLane, SharedRefusal, TimeLimit, ORDINARY_TIME_LIMIT,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::Semaphore;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Asked {
    #[serde(default)]
    does: Does,
    #[serde(default)]
    #[allow(dead_code)]
    request_id: Option<String>,
    #[serde(default)]
    #[allow(dead_code)]
    long: bool,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Does {
    #[default]
    Answers,
    RefusesUnchanged,
    CannotTell,
    RefusesShared,
    CannotTellShared,
    Panics,
    WaitsToAnswer,
    WaitsToPanic,
}

#[derive(Debug, Serialize)]
struct Seen {
    principal: String,
    organization: String,
    credential: String,
    owner: bool,
    frame: String,
}

#[derive(Debug)]
struct NoSuchGroup;

impl ErrorCode for NoSuchGroup {
    fn code(&self) -> &'static str {
        "group_not_found"
    }

    fn details(&self) -> Option<Value> {
        Some(json!({ "revision": 7 }))
    }
}

macro_rules! method {
    ($name:ident, $wire:literal, $changes:literal, $lane:ident, $limit:expr) => {
        struct $name;
        impl Method for $name {
            const NAME: &'static str = $wire;
            const CHANGES: bool = $changes;
            const LANE: ProductLane = ProductLane::$lane;
            const GRANT: Option<&'static str> = Some("organization.manage");
            const ANSWERED_WITHIN: TimeLimit = $limit;
            type Params = Asked;
            type Answer = Seen;
            type Error = NoSuchGroup;
        }
    };
}

const LONG: Duration = Duration::from_secs(300);

method!(
    Change,
    "test.change",
    true,
    Requests,
    TimeLimit::With(&["long"], LONG)
);
method!(Read, "test.read", false, Requests, TimeLimit::Ordinary);
method!(
    AppCall,
    "test.appCall",
    true,
    AppCalls,
    TimeLimit::Always(LONG)
);
method!(
    RecordRead,
    "test.recordRead",
    false,
    RecordReads,
    TimeLimit::Ordinary
);
method!(
    Elsewhere,
    "test.elsewhere",
    true,
    Requests,
    TimeLimit::Ordinary
);

struct Area {
    came_by: Mutex<Option<(ConnectionId, Option<String>)>>,
    entered: AtomicUsize,
    finish: Semaphore,
}

impl Area {
    fn entered(&self) -> usize {
        self.entered.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl<M> Handle<M> for Area
where
    M: Method<Params = Asked, Answer = Seen, Error = NoSuchGroup>,
{
    async fn handle(&self, caller: &Caller, asked: Asked) -> Result<Seen, Refused<NoSuchGroup>> {
        self.entered.fetch_add(1, Ordering::SeqCst);
        *self.came_by.lock().unwrap() =
            Some((caller.connection(), caller.client().map(str::to_owned)));
        match asked.does {
            Does::Answers => {}
            Does::RefusesUnchanged => return Err(Refused::Because(NoSuchGroup)),
            Does::CannotTell => return Err(Refused::Unknown(NoSuchGroup)),
            Does::RefusesShared => return Err(Refused::Shared(SharedRefusal::Unavailable)),
            Does::CannotTellShared => {
                return Err(Refused::UnknownShared(SharedRefusal::Unavailable))
            }
            Does::Panics => panic!("the handler broke"),
            Does::WaitsToAnswer => self.finish.acquire().await.unwrap().forget(),
            Does::WaitsToPanic => {
                self.finish.acquire().await.unwrap().forget();
                panic!("the handler broke late")
            }
        }
        Ok(Seen {
            principal: caller.principal().as_str().to_owned(),
            organization: caller.organization().as_str().to_owned(),
            credential: caller.credential().as_str().to_owned(),
            owner: caller.admitted_as() == &AdmittedAs::Owner,
            frame: caller.frame().to_owned(),
        })
    }
}

struct World {
    area: Arc<Area>,
    way_in: Arc<WayIn<StandInWire>>,
    lanes: Lanes,
    gate: StandInGate,
    ends: KeptEnds,
    session: AuthenticatedSession,
}

const PLACES: usize = 2;

fn world() -> World {
    let area = Arc::new(Area {
        entered: AtomicUsize::new(0),
        came_by: Mutex::default(),
        finish: Semaphore::new(0),
    });
    let routes = Routes::new()
        .on::<Change, _>(&area)
        .on::<Read, _>(&area)
        .on::<AppCall, _>(&area)
        .not_set_up::<Elsewhere>();
    World {
        area,
        way_in: Arc::new(WayIn::new(routes, StandInWire::default())),
        lanes: Lanes::new(LaneSizes {
            requests: PLACES,
            controls: 1,
            record_reads: 1,
            upload_begins: 1,
            artifact_reads: 1,
            change_reads: 1,
            deletions: 1,
        }),
        gate: StandInGate::default(),
        ends: KeptEnds::default(),
        session: person("ada", "acme"),
    }
}

impl World {
    fn wire_carries(mut self, largest: usize) -> Self {
        self.way_in = Arc::new(WayIn::new(
            self.way_in.routes().clone(),
            StandInWire { largest },
        ));
        self
    }

    fn admit(&self, method: &str, params: Value) -> Result<Admitted, Told> {
        let request = self
            .way_in
            .request(
                method,
                "frame-1".to_owned(),
                params,
                connected(self.session.clone()),
                Arc::new(self.ends.clone()),
            )
            .expect("an area answers the method");
        self.way_in.admit(&self.lanes, request)
    }

    async fn ask(&self, method: &str, params: Value) -> Told {
        match self.admit(method, params) {
            Ok(admitted) => self.way_in.answer(admitted, &self.gate).await,
            Err(told) => told,
        }
    }

    fn asked_alone(&self, method: &str, params: Value) -> tokio::task::JoinHandle<Told> {
        let admitted = self.admit(method, params).expect("a place is free");
        let (way_in, gate) = (self.way_in.clone(), self.gate.clone());
        tokio::spawn(async move { way_in.answer(admitted, &gate).await })
    }

    fn free(&self) -> usize {
        self.lanes
            .pool(ProductLane::Requests)
            .unwrap()
            .available_permits()
    }

    fn hows(&self) -> Vec<(How, Option<Happened>)> {
        self.ends
            .ends()
            .into_iter()
            .map(|end| (end.how, end.happened))
            .collect()
    }
}

async fn until(what: impl Fn() -> bool) {
    for _ in 0..1000 {
        if what() {
            return;
        }
        tokio::task::yield_now().await;
    }
    panic!("it never happened");
}

fn refused(code: &'static str, happened: Happened) -> Told {
    Told::Refusal(Refusal {
        code,
        happened,
        details: None,
    })
}

fn waiting() -> Value {
    json!({ "does": "waitsToAnswer" })
}

#[tokio::test]
async fn spec_gwcall_003_lane_full() {
    let world = world();
    let held: Vec<_> = (0..PLACES)
        .map(|_| world.asked_alone("test.change", waiting()))
        .collect();
    until(|| world.area.entered() == PLACES).await;
    let busy = SharedRefusal::Busy.code();
    assert_eq!(
        world.ask("test.change", json!({})).await,
        refused(busy, Happened::No)
    );
    assert_eq!(world.area.entered(), PLACES);
    let limit_id = "server.requests";
    assert_eq!(
        world.hows(),
        [(How::LaneFull { limit_id }, Some(Happened::No))]
    );
    drop(held);
}

async fn refused_by_the_gate(code: &'static str) {
    let mut world = world();
    world.gate.refuses = Some(NotAdmitted { code });
    for method in ["test.change", "test.elsewhere"] {
        assert_eq!(
            world.ask(method, json!({ "odd": 1 })).await,
            refused(code, Happened::No)
        );
    }
    assert_eq!(world.area.entered(), 0);
    assert_eq!(world.free(), PLACES);
}

#[tokio::test]
async fn spec_gwcall_003_session_ended() {
    refused_by_the_gate("not_signed_in").await;
}

#[tokio::test]
async fn spec_gwcall_003_denied() {
    refused_by_the_gate("not_allowed").await;
}

#[tokio::test]
async fn the_gate_is_asked_once_about_this_request() {
    let world = world();
    let params = json!({ "requestId": "ask-1" });
    world.ask("test.change", params.clone()).await;
    let asked = Question {
        connected: world.session.clone(),
        method: "test.change",
        frame: "frame-1".to_owned(),
        params,
    };
    assert_eq!(world.gate.asked(), [asked]);
}

#[tokio::test]
async fn a_gate_that_breaks_refuses_the_request() {
    let mut world = world();
    world.gate.breaks = true;
    assert_eq!(
        world.ask("test.change", json!({})).await,
        refused("internal_error", Happened::No)
    );
    assert_eq!(world.hows(), [(How::Broke, Some(Happened::No))]);
    assert_eq!(world.free(), PLACES);
}

#[tokio::test]
async fn spec_gwcall_003_bad_params() {
    let world = world();
    for params in [json!({ "odd": 1 }), json!([]), json!("text")] {
        assert_eq!(
            world.ask("test.change", params).await,
            refused(SharedRefusal::InvalidRequest.code(), Happened::No)
        );
    }
    assert_eq!(world.area.entered(), 0);
    assert_eq!(world.free(), PLACES);
}

#[tokio::test]
async fn spec_gwcall_003_not_set_up() {
    let world = world();
    assert_eq!(
        world.ask("test.elsewhere", json!({ "odd": 1 })).await,
        refused(SharedRefusal::NotSupported.code(), Happened::No)
    );
    assert_eq!(world.free(), PLACES);
}

#[tokio::test]
async fn a_request_without_params_is_one_with_none() {
    let world = world();
    assert!(matches!(
        world.ask("test.read", Value::Null).await,
        Told::Answer(_)
    ));
}

#[tokio::test]
async fn spec_gwcall_005_facts_from_the_session() {
    let mut world = world();
    let session = world.session.clone();
    let seen = |owner: bool| {
        Told::Answer(json!({
            "principal": "ada",
            "organization": "acme",
            "credential": session.context().credential_id().as_str(),
            "owner": owner,
            "frame": "frame-1",
        }))
    };
    assert_eq!(world.ask("test.change", json!({})).await, seen(true));
    for admitted_as in [
        AdmittedAs::Grant {
            receiver: "phone".into(),
            policy_revision: 3,
        },
        AdmittedAs::Share {
            person: "grace".into(),
        },
    ] {
        world.gate.admits = Some(admitted_as);
        assert_eq!(world.ask("test.change", json!({})).await, seen(false));
    }
    assert_eq!(
        world
            .ask("test.change", json!({ "principal": "eve" }))
            .await,
        refused(SharedRefusal::InvalidRequest.code(), Happened::No)
    );
    assert_eq!(
        world.ask("test.change", json!({ "frame": "other" })).await,
        refused(SharedRefusal::InvalidRequest.code(), Happened::No)
    );
}

#[tokio::test]
async fn a_handler_gets_the_session_the_gate_read() {
    let mut world = world();
    world.gate.session_now = Some(person("grace", "acme"));
    let Told::Answer(seen) = world.ask("test.change", json!({})).await else {
        panic!("the handler answers");
    };
    assert_eq!(seen["principal"], "grace");
}

#[tokio::test]
async fn a_handler_says_whether_anything_happened() {
    let world = world();
    let details = Some(json!({ "revision": 7 }));
    let because = |happened| {
        Told::Refusal(Refusal {
            code: "group_not_found",
            happened,
            details: details.clone(),
        })
    };
    let unchanged = json!({ "does": "refusesUnchanged" });
    let cannot_tell = json!({ "does": "cannotTell" });
    assert_eq!(
        world.ask("test.change", unchanged).await,
        because(Happened::No)
    );
    assert_eq!(
        world.ask("test.change", cannot_tell.clone()).await,
        because(Happened::Unknown)
    );
    assert_eq!(
        world.ask("test.read", cannot_tell).await,
        because(Happened::No)
    );
    assert_eq!(
        world
            .ask("test.change", json!({ "does": "refusesShared" }))
            .await,
        refused(SharedRefusal::Unavailable.code(), Happened::No)
    );
    assert_eq!(
        world
            .ask("test.change", json!({ "does": "cannotTellShared" }))
            .await,
        refused(SharedRefusal::Unavailable.code(), Happened::Unknown)
    );
}

#[tokio::test]
async fn spec_gwcall_006_change_panics() {
    let world = world();
    assert_eq!(
        world.ask("test.change", json!({ "does": "panics" })).await,
        refused("internal_error", Happened::Unknown)
    );
    assert_eq!(world.hows(), [(How::Broke, Some(Happened::Unknown))]);
}

#[tokio::test]
async fn spec_gwcall_006_read_panics() {
    let world = world();
    assert_eq!(
        world.ask("test.read", json!({ "does": "panics" })).await,
        refused("internal_error", Happened::No)
    );
}

#[tokio::test]
async fn spec_gwcall_009_after_a_panic() {
    let world = world();
    world.ask("test.change", json!({ "does": "panics" })).await;
    assert_eq!(world.free(), PLACES);
}

#[tokio::test(start_paused = true)]
async fn spec_gwcall_007_change_times_out() {
    let world = world();
    assert_eq!(
        world.ask("test.change", waiting()).await,
        refused("internal_error", Happened::Unknown)
    );
    assert_eq!(
        world.ask("test.read", waiting()).await,
        refused("internal_error", Happened::No)
    );
    assert_eq!(
        world.hows(),
        [
            (How::DeadlinePassed, Some(Happened::Unknown)),
            (How::DeadlinePassed, Some(Happened::No)),
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn spec_gwcall_009_after_the_deadline() {
    let world = world();
    world.ask("test.change", waiting()).await;
    assert_eq!(world.free(), PLACES - 1);
    world.area.finish.add_permits(1);
    until(|| world.free() == PLACES).await;
}

#[tokio::test(start_paused = true)]
async fn spec_gwcall_007_late_end_says_nothing_more() {
    let world = world();
    world.ask("test.change", waiting()).await;
    world
        .ask("test.change", json!({ "does": "waitsToPanic" }))
        .await;
    world.area.finish.add_permits(2);
    until(|| world.ends.late().len() == 2).await;
    let late: Vec<_> = world.ends.late().into_iter().map(|end| end.how).collect();
    assert_eq!(late, [How::Answered, How::Broke]);
    assert_eq!(world.ends.ends().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn spec_contract_022_the_way_in_waits_for_the_methods_own_limit() {
    let took = |asked: Value| async move {
        let world = world();
        let begun = tokio::time::Instant::now();
        let told = world.asked_alone("test.change", asked).await.unwrap();
        assert_eq!(told, refused("internal_error", Happened::Unknown));
        begun.elapsed()
    };
    let ordinary = took(waiting()).await;
    let mut asks_for_longer = waiting();
    asks_for_longer["long"] = json!(true);
    let longer = took(asks_for_longer).await;
    assert!((ORDINARY_TIME_LIMIT..ORDINARY_TIME_LIMIT * 2).contains(&ordinary));
    assert!((LONG..LONG * 2).contains(&longer));
}

#[tokio::test]
async fn spec_gwcall_009_after_the_caller_left() {
    let world = world();
    let asked = world.asked_alone("test.change", waiting());
    until(|| world.area.entered() == 1).await;
    asked.abort();
    assert!(asked.await.unwrap_err().is_cancelled());
    assert_eq!(world.free(), PLACES - 1);
    assert!(world.ends.ends().is_empty());
    world.area.finish.add_permits(1);
    until(|| world.free() == PLACES).await;
}

#[tokio::test]
async fn spec_gwcall_011_caller_left() {
    let world = world();
    let asked = world.asked_alone("test.change", waiting());
    until(|| world.area.entered() == 1).await;
    asked.abort();
    let _ = asked.await;
    world.area.finish.add_permits(1);
    until(|| !world.ends.ends().is_empty()).await;
    assert_eq!(world.hows(), [(How::Answered, None)]);
    assert!(world.ends.late().is_empty());
}

#[tokio::test]
async fn spec_gwcall_011_app_call_stopped() {
    let world = world();
    let asked = world.asked_alone("test.appCall", waiting());
    until(|| world.area.entered() == 1).await;
    asked.abort();
    let _ = asked.await;
    assert_eq!(world.hows(), [(How::CallerLeft, Some(Happened::Unknown))]);
    world.area.finish.add_permits(1);
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    assert_eq!(world.area.finish.available_permits(), 1);
    assert_eq!(world.ends.ends().len(), 1);
    assert!(world.ends.late().is_empty());
}

#[tokio::test(start_paused = true)]
async fn an_app_call_stops_at_its_deadline() {
    let world = world();
    assert_eq!(
        world.ask("test.appCall", waiting()).await,
        refused("internal_error", Happened::Unknown)
    );
    world.area.finish.add_permits(1);
    for _ in 0..100 {
        tokio::task::yield_now().await;
    }
    assert_eq!(world.area.finish.available_permits(), 1);
    assert_eq!(
        world.hows(),
        [(How::DeadlinePassed, Some(Happened::Unknown))]
    );
    assert!(world.ends.late().is_empty());
}

#[tokio::test]
async fn an_app_call_dropped_before_its_handler_is_recorded() {
    let mut world = world();
    let gate = Arc::new(Semaphore::new(0));
    world.gate.waits = Some(gate.clone());
    let unpolled = world.admit("test.appCall", json!({})).unwrap();
    drop(world.way_in.answer(unpolled, &world.gate));
    let asked = world.asked_alone("test.appCall", json!({}));
    until(|| world.gate.asked().len() == 1).await;
    asked.abort();
    let _ = asked.await;
    let left = || (How::CallerLeft, Some(Happened::No));
    assert_eq!(world.hows(), [left(), left()]);
    assert_eq!(world.area.entered(), 0);
}

struct EndsWorkWhileAnswering {
    area: Arc<Area>,
    ends: KeptEnds,
}

impl Wire for EndsWorkWhileAnswering {
    type Message = Refusal;

    fn answer(&self, _: &str, _: &Value) -> Option<Refusal> {
        None
    }

    fn refusal(&self, _: &str, refusal: Refusal) -> Refusal {
        let area = self.area.clone();
        std::thread::spawn(move || area.finish.add_permits(1))
            .join()
            .expect("the work is told to finish");
        for _ in 0..5_000 {
            if !self.ends.ends().is_empty() || !self.ends.late().is_empty() {
                return refusal;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("the work that ended late was never recorded")
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn work_that_ends_just_after_the_deadline_leaves_the_record_as_the_answer() {
    let world = world();
    let routes = Routes::new().on_within::<Change, _>(&world.area, Duration::from_millis(1));
    let way_in = WayIn::new(
        routes,
        EndsWorkWhileAnswering {
            area: world.area.clone(),
            ends: world.ends.clone(),
        },
    );
    let ends = Arc::new(world.ends.clone());
    let request = way_in
        .request(
            "test.change",
            "frame-1".into(),
            waiting(),
            connected(world.session.clone()),
            ends,
        )
        .unwrap();
    let Ok(admitted) = way_in.admit(&world.lanes, request) else {
        panic!("a place is free");
    };
    let gate = world.gate.clone();
    let told = tokio::spawn(async move { way_in.answer(admitted, &gate).await })
        .await
        .unwrap();
    assert_eq!(told.happened, Happened::Unknown);
    assert_eq!(
        world.hows(),
        [(How::DeadlinePassed, Some(Happened::Unknown))]
    );
    assert_eq!(world.ends.late().len(), 1);
}

#[tokio::test]
async fn work_that_already_ended_keeps_its_own_end_when_its_caller_leaves() {
    for method in ["test.appCall", "test.change"] {
        let world = world();
        let admitted = world.admit(method, json!({})).unwrap();
        let mut answering = Box::pin(world.way_in.answer(admitted, &world.gate));
        let started = futures_util::poll!(&mut answering);
        assert!(started.is_pending());
        until(|| world.area.entered() == 1).await;
        drop(answering);
        assert_eq!(world.hows(), [(How::Answered, None)], "{method}");
        assert!(world.ends.late().is_empty());
    }
}

struct BreaksAnswering;

impl Wire for BreaksAnswering {
    type Message = ();

    fn answer(&self, _: &str, _: &Value) -> Option<()> {
        panic!("the wire broke")
    }

    fn refusal(&self, _: &str, _: Refusal) {
        panic!("the wire broke")
    }
}

#[tokio::test(start_paused = true)]
async fn a_wire_that_breaks_still_leaves_one_record() {
    let ended = [
        (json!({}), Happened::Unknown),
        (waiting(), Happened::Unknown),
        (json!({ "odd": 1 }), Happened::No),
    ];
    for (params, happened) in ended {
        let world = world();
        let way_in = WayIn::new(world.way_in.routes().clone(), BreaksAnswering);
        let request = way_in
            .request(
                "test.change",
                "frame-1".into(),
                params,
                connected(world.session.clone()),
                Arc::new(world.ends.clone()),
            )
            .unwrap();
        let admitted = way_in.admit(&world.lanes, request).unwrap();
        let gate = world.gate.clone();
        let answering = tokio::spawn(async move { way_in.answer(admitted, &gate).await });
        assert!(answering.await.unwrap_err().is_panic());
        assert_eq!(world.hows(), [(How::Broke, Some(happened))]);
    }
}

#[derive(Default)]
struct CountsCarried(AtomicUsize);

impl Ends for CountsCarried {
    fn ended(&self, _: &End) {}

    fn ended_late(&self, _: &End) {}

    fn carry(&self, work: BoxFuture<'static, ()>) -> BoxFuture<'static, ()> {
        self.0.fetch_add(1, Ordering::SeqCst);
        work
    }
}

#[tokio::test]
async fn a_handler_knows_the_connection_and_the_client_a_request_came_by() {
    let world = world();
    let ids = ConnectionIds::default();
    ids.next();
    let connection = ids.next();
    for client in [Some("nessa-browser"), None] {
        let connected = Connected {
            session: world.session.clone(),
            connection,
            client: client.map(Into::into),
            asks: Arc::new(StandInStanding::default()),
        };
        let ends = Arc::new(world.ends.clone());
        let request = world
            .way_in
            .request("test.read", "frame-1".into(), json!({}), connected, ends)
            .unwrap();
        let admitted = world.way_in.admit(&world.lanes, request).unwrap();
        world.way_in.answer(admitted, &world.gate).await;
        assert_eq!(
            world.area.came_by.lock().unwrap().take(),
            Some((connection, client.map(str::to_owned)))
        );
    }
}

#[tokio::test]
async fn a_handler_runs_inside_what_the_record_carries() {
    let world = world();
    let carried = Arc::new(CountsCarried::default());
    let request = world
        .way_in
        .request(
            "test.change",
            "frame-1".into(),
            json!({}),
            connected(world.session.clone()),
            carried.clone(),
        )
        .unwrap();
    let admitted = world.way_in.admit(&world.lanes, request).unwrap();
    world.way_in.answer(admitted, &world.gate).await;
    assert_eq!(carried.0.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_request_id_too_long_to_be_one_is_not_recorded() {
    let world = world();
    let named = json!({ "requestId": "a".repeat(257) });
    world.ask("test.change", named).await;
    let [end] = world.ends.ends().try_into().expect("one record");
    assert_eq!(end.request, None);
}

#[tokio::test]
async fn spec_gwcall_011_refused() {
    let world = world();
    let named = json!({ "requestId": "ask-1", "does": "refusesUnchanged" });
    world.ask("test.change", named).await;
    let [end] = world.ends.ends().try_into().expect("one record");
    assert_eq!(end.method, "test.change");
    assert_eq!(end.frame, "frame-1");
    assert_eq!(end.request.as_deref(), Some("ask-1"));
    assert_eq!(end.session, world.session);
    assert_eq!(end.how, How::Refused("group_not_found"));
    assert_eq!(end.happened, Some(Happened::No));
}

#[tokio::test]
async fn spec_gwcall_011_answered() {
    let world = world();
    world.ask("test.change", json!({})).await;
    assert_eq!(world.hows(), [(How::Answered, None)]);
    assert!(world.ends.late().is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_gwcall_011_late() {
    let world = world();
    world.ask("test.change", waiting()).await;
    tokio::time::advance(ORDINARY_TIME_LIMIT).await;
    world.area.finish.add_permits(1);
    until(|| !world.ends.late().is_empty()).await;
    let [ended] = world.ends.ends().try_into().expect("one record");
    let [late] = world.ends.late().try_into().expect("one late end");
    assert!((ORDINARY_TIME_LIMIT..ORDINARY_TIME_LIMIT * 2).contains(&ended.took));
    assert!(late.took >= ORDINARY_TIME_LIMIT * 2);
}

#[tokio::test]
async fn spec_gwcall_012_read_too_large() {
    let world = world().wire_carries(10);
    let too_large = SharedRefusal::TooLarge.code();
    assert_eq!(
        world.ask("test.read", json!({})).await,
        refused(too_large, Happened::No)
    );
}

#[tokio::test]
async fn spec_gwcall_012_change_too_large() {
    let world = world().wire_carries(10);
    let too_large = SharedRefusal::TooLarge.code();
    assert_eq!(
        world.ask("test.change", json!({})).await,
        refused(too_large, Happened::Unknown)
    );
    assert_eq!(
        world.hows(),
        [(How::Refused(too_large), Some(Happened::Unknown))]
    );
}

#[test]
fn a_method_no_area_answers_is_left_to_the_gateway() {
    let world = world();
    assert!(world.way_in.routes().answers("test.elsewhere"));
    assert!(!world.way_in.routes().answers("test.unknown"));
}

#[test]
#[should_panic(expected = "test.change has two handlers")]
fn a_method_has_one_handler() {
    let area = world().area;
    let one = Routes::new().on::<Change, _>(&area);
    let _ = one.join(Routes::new().not_set_up::<Change>());
}

#[test]
fn a_gateway_knows_which_methods_still_wait() {
    let area = world().area;
    let waits = Routes::new().not_set_up::<Change>().not_set_up::<Read>();
    assert_eq!(waits.waiting(), ["test.change", "test.read"]);
    let one = waits.set_up(Routes::new().on::<Change, _>(&area));
    assert_eq!(one.waiting(), ["test.read"]);
    let both = one.set_up(Routes::new().on::<Read, _>(&area));
    assert!(both.waiting().is_empty());
}

#[test]
#[should_panic(expected = "test.change is not a method that waits")]
fn an_area_sets_up_only_methods_the_gateway_leaves_to_areas() {
    let _ = Routes::new().set_up(Routes::new().on::<Change, _>(&world().area));
}

#[test]
#[should_panic(expected = "test.change is not a method that waits")]
fn a_method_is_set_up_once() {
    let area = world().area;
    let set_up = Routes::new().on::<Change, _>(&area);
    let _ = set_up.set_up(Routes::new().on::<Change, _>(&area));
}

#[test]
#[should_panic(expected = "test.recordRead is a record read")]
fn a_record_read_stays_with_the_socket() {
    let _ = Routes::new().on::<RecordRead, _>(&world().area);
}

#[test]
fn every_lane_has_its_own_places() {
    let world = world();
    let lanes = [
        ProductLane::Requests,
        ProductLane::Controls,
        ProductLane::RecordReads,
        ProductLane::Deletions,
        ProductLane::UploadBegins,
        ProductLane::ArtifactReads,
        ProductLane::ChangeReads,
    ];
    let mut held = Vec::new();
    for lane in lanes {
        let limit = if lane == ProductLane::Requests {
            PLACES
        } else {
            1
        };
        for _ in 0..limit {
            held.push(world.lanes.take(lane).expect("a place of its own"));
        }
        let full = world.lanes.take(lane).unwrap_err();
        assert_eq!(full.limit_id, Lanes::limit_id(lane));
    }
    drop(held);
    for lane in lanes {
        assert!(world.lanes.take(lane).is_ok());
    }
}
