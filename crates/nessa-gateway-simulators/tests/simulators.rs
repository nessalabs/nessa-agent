use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::time::Duration;

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    SimulatorsCancelInstall, SimulatorsDrag, SimulatorsFold, SimulatorsGetLook,
    SimulatorsGetPicture, SimulatorsGetScreen, SimulatorsInstall, SimulatorsList, SimulatorsPress,
    SimulatorsRepair, SimulatorsSetLook, SimulatorsStart, SimulatorsStop, SimulatorsTap,
    SimulatorsTouch, SimulatorsTurn, SimulatorsType, SimulatorsWatch,
};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_frame::{Caller, Feeds, LiveReader};
use nessa_gateway_simulators::{DurableSimulatorAudit, SimulatorsArea};
use nessa_simulators::application::{
    Apple, Cancel, Helper, HelperFailure, Helpers, Installer, NotInstalled, Picture,
    SimulatorError, Simulators,
};
use nessa_simulators::domain::{
    Ask, Button, Element, Look, Mac, Missing, Model, Orientation, Part, Power, Simulator,
    SimulatorId, Spot, System, Told,
};
use serde_json::{json, Value};

const PHONE: &str = "4F2E1B6A-0000-4000-8000-000000000001";

const TOUCH_OFF: HelperFailure = HelperFailure::TouchOff {
    perhaps_done: false,
};

struct Fixed;

impl nessa_auth_ports::application::ports::Clock for Fixed {
    fn unix_milliseconds(&self) -> u64 {
        7
    }
}

#[derive(Clone)]
struct Phone {
    power: Power,
    missing: Option<Missing>,
    fails: Option<SimulatorError>,
    screen: Vec<Element>,
    touched: Option<Spot>,
    helper: Option<HelperFailure>,
    asked: Vec<Ask>,
    pictures: usize,
    look: Look,
}

#[derive(Clone)]
struct Pretend(Arc<Mutex<Phone>>);

#[async_trait]
impl Apple for Pretend {
    async fn read(&self) -> Result<Mac, SimulatorError> {
        let phone = self.0.lock().unwrap().clone();
        let simulator = Simulator {
            id: SimulatorId::parse(PHONE).unwrap(),
            name: "iPhone 17".repeat(40),
            system: System::ios("26-2").unwrap(),
            power: phone.power,
            model: Some(Model {
                name: "iPhone Duo".to_owned(),
                width: 1_398,
                height: 2_034,
                folds: true,
            }),
        };
        Ok(match phone.missing {
            Some(missing) => Mac {
                free_bytes: (missing == Missing::System).then_some(9_800_000_000),
                ..Mac::lacking(missing)
            },
            None => Mac {
                simulators: vec![simulator],
                ..Mac::default()
            },
        })
    }

    async fn read_look(&self, _: &SimulatorId) -> Result<Look, SimulatorError> {
        Ok(self.0.lock().unwrap().look)
    }

    async fn set_look(&self, _: &SimulatorId, look: Look) -> Result<(), SimulatorError> {
        self.0.lock().unwrap().look = look;
        Ok(())
    }

    async fn turn_on(&self, _: &SimulatorId) -> Result<(), SimulatorError> {
        let mut phone = self.0.lock().unwrap();
        phone.fails.clone().map_or(Ok(()), Err)?;
        phone.power = Power::On;
        Ok(())
    }

    async fn turn_off(&self, _: &SimulatorId) -> Result<(), SimulatorError> {
        self.0.lock().unwrap().power = Power::Off;
        Ok(())
    }

    async fn touch_is_off(&self, _: &SimulatorId) -> Result<bool, SimulatorError> {
        Ok(self.0.lock().unwrap().helper == Some(TOUCH_OFF))
    }

    async fn repair_touch(&self, _: &SimulatorId) -> Result<(), SimulatorError> {
        self.0.lock().unwrap().helper = None;
        Ok(())
    }

    async fn picture(&self, _: &SimulatorId, most_bytes: usize) -> Result<Vec<u8>, SimulatorError> {
        self.0
            .lock()
            .unwrap()
            .fails
            .clone()
            .map_or(Ok(vec![255; most_bytes]), Err)
    }
}

#[async_trait]
impl Helpers for Pretend {
    async fn missing(&self) -> Option<Missing> {
        None
    }

    async fn open(&self, _: &SimulatorId, _: bool) -> Result<Box<dyn Helper>, String> {
        Ok(Box::new(self.clone()))
    }
}

#[async_trait]
impl Installer for Pretend {
    async fn install(
        &self,
        part: Part,
        percent: &(dyn Fn(u8) + Send + Sync),
        mut cancel: Cancel,
    ) -> Result<(), NotInstalled> {
        percent(12);
        if part == Part::System {
            cancel.asked().await;
            return Err(NotInstalled::Cancelled);
        }
        Err(NotInstalled::Failed("no network".to_owned()))
    }
}

#[async_trait]
impl Helper for Pretend {
    async fn ask(&mut self, ask: &Ask) -> Result<Told, HelperFailure> {
        let mut phone = self.0.lock().unwrap();
        phone.asked.push(ask.clone());
        let told = Told {
            elements: phone.screen.clone(),
            at: match ask {
                Ask::TapSpot(at) => Some(*at),
                _ => phone.touched,
            },
        };
        phone.helper.clone().map_or(Ok(told), Err)
    }

    async fn picture(&mut self) -> Result<Box<dyn Picture>, HelperFailure> {
        let mut phone = self.0.lock().unwrap();
        phone.pictures += 1;
        phone.helper.clone().map_or(Ok(Box::new(Packets(1))), Err)
    }
}

struct Packets(u8);

#[async_trait]
impl Picture for Packets {
    async fn next(&mut self) -> Option<Vec<u8>> {
        self.0 += 1;
        (self.0 < 4).then(|| vec![self.0])
    }
}

#[derive(Default)]
struct Shown(Vec<Vec<u8>>);

#[async_trait]
impl LiveReader for Shown {
    async fn send(&mut self, packet: Vec<u8>) -> bool {
        self.0.push(packet);
        true
    }

    async fn took(&mut self) -> bool {
        std::future::pending().await
    }
}

struct World {
    folder: tempfile::TempDir,
    phone: Pretend,
    area: SimulatorsArea,
    _open: tokio::sync::watch::Sender<bool>,
}

fn world() -> World {
    let folder = tempfile::tempdir().unwrap();
    let phone = Pretend(Arc::new(Mutex::new(Phone {
        power: Power::On,
        missing: None,
        fails: None,
        screen: Vec::new(),
        touched: Spot::new(0.5, 0.5),
        helper: None,
        asked: Vec::new(),
        pictures: 0,
        look: Look::default(),
    })));
    let audit = DurableSimulatorAudit::new(folder.path().join("audit"), Arc::new(Fixed));
    let phones = Arc::new(phone.clone());
    let simulators = Simulators::new(phones.clone(), phones.clone(), phones, Arc::new(audit));
    let (_open, closes) = tokio::sync::watch::channel(false);
    World {
        _open,
        folder,
        phone,
        area: SimulatorsArea {
            simulators,
            feeds: Feeds::new(closes),
        },
    }
}

fn me() -> Caller {
    owner(person("p1", "o1"))
}

fn phone() -> Value {
    json!({ "simulatorId": PHONE })
}

fn power() -> Value {
    with(json!({}))
}

fn with(more: Value) -> Value {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed).to_string();
    let mut params = json!({ "simulatorId": PHONE, "requestId": id });
    let more = more.as_object().unwrap().clone();
    params.as_object_mut().unwrap().extend(more);
    params
}

fn element(name: &str) -> Element {
    Element {
        element: name.to_owned(),
        role: "button".to_owned(),
        label: Some("é".repeat(600)),
        value: None,
        enabled: true,
        x: 0.25,
        y: 0.5,
        width: 0.12345,
        height: 1.0,
    }
}

impl World {
    fn change(&self, with: impl FnOnce(&mut Phone)) {
        with(&mut self.phone.0.lock().unwrap());
    }

    fn asked(&self) -> Vec<Ask> {
        self.phone.0.lock().unwrap().asked.clone()
    }

    async fn tap(&self, params: Value) -> Result<Value, Said> {
        ask::<SimulatorsTap>(&self.area, &me(), params).await
    }

    fn records(&self) -> Vec<Value> {
        let Ok(folder) = std::fs::read_dir(self.folder.path().join("audit")) else {
            return Vec::new();
        };
        folder
            .map(|file| serde_json::from_slice(&std::fs::read(file.unwrap().path()).unwrap()))
            .map(Result::unwrap)
            .collect()
    }
}

#[tokio::test]
async fn spec_sim_001_a_list_says_what_there_is_or_the_first_thing_missing() {
    let world = world();
    let listed = ask::<SimulatorsList>(&world.area, &me(), json!({})).await;
    let mut listed = listed.unwrap();
    let name = listed["items"][0]["name"].take();
    assert_eq!(name.as_str().unwrap().len(), 256);
    let phone = json!({ "simulatorId": PHONE, "name": null, "system": "iOS 26.2", "power": "on", "model": { "name": "iPhone Duo", "width": 1398, "height": 2034, "folds": true } });
    assert_eq!(listed, json!({ "items": [phone], "complete": true }));
    world.change(|phone| phone.missing = Some(Missing::Xcode));
    let listed = ask::<SimulatorsList>(&world.area, &me(), json!({})).await;
    let bare = json!({ "items": [], "complete": true, "missing": "xcode" });
    assert_eq!(listed.unwrap(), bare);
}

#[tokio::test]
async fn spec_sim_002_every_other_call_says_what_is_missing() {
    let world = world();
    world.change(|phone| phone.missing = Some(Missing::System));
    let details = Some(json!({ "missing": "system" }));
    let refused = Err((Happened::Nothing, "simulators_not_ready", details));
    let area = &world.area;
    assert_eq!(ask::<SimulatorsStart>(area, &me(), power()).await, refused);
    assert_eq!(ask::<SimulatorsStop>(area, &me(), power()).await, refused);
    let screen = ask::<SimulatorsGetScreen>(area, &me(), phone()).await;
    assert_eq!(screen, refused);
    let text = with(json!({ "text": "hi" }));
    assert_eq!(ask::<SimulatorsType>(area, &me(), text).await, refused);
}

#[tokio::test]
async fn spec_sim_005_a_screen_tells_each_element_and_says_when_some_did_not_fit() {
    let world = world();
    world.change(|phone| phone.screen = vec![element("e1")]);
    let screen = ask::<SimulatorsGetScreen>(&world.area, &me(), phone()).await;
    let label = "é".repeat(512);
    let told = json!({
        "elementId": "e1", "role": "button", "label": label, "enabled": true,
        "x": 2500, "y": 5000, "width": 1235, "height": 10000,
    });
    assert_eq!(
        screen.unwrap(),
        json!({ "items": [told], "complete": true })
    );
    world.change(|phone| phone.screen = vec![element("e1"); 200]);
    let screen = ask::<SimulatorsGetScreen>(&world.area, &me(), phone()).await;
    let screen = screen.unwrap();
    assert_eq!(screen["complete"], false);
    assert!((1..200).contains(&screen["items"].as_array().unwrap().len()));
}

#[tokio::test]
async fn spec_sim_006_a_tap_names_one_element_or_one_place() {
    let world = world();
    let spot = json!({ "x": 2500, "y": 10000 });
    let place = Spot::new(0.25, 1.0).unwrap();
    world.change(|phone| phone.touched = Some(place));
    let named = world.tap(with(json!({ "elementId": "e1" }))).await;
    assert_eq!(named.unwrap(), spot);
    let placed = world.tap(with(json!({ "spot": spot }))).await;
    assert_eq!(placed.unwrap(), spot);
    let done = [Ask::TapElement("e1".to_owned()), Ask::TapSpot(place)];
    assert_eq!(world.asked(), done);
    for odd in [
        json!({}),
        json!({ "elementId": "e1", "spot": spot }),
        json!({ "spot": { "x": 10001, "y": 0 } }),
        json!({ "simulatorId": "booted", "elementId": "e1" }),
    ] {
        let refused = world.tap(with(odd)).await;
        assert_eq!(refused, Err((Happened::Nothing, "invalid_request", None)));
    }
    world.change(|phone| phone.helper = Some(HelperFailure::Gone));
    let gone = world.tap(with(json!({ "elementId": "e1" }))).await;
    let nothing = Err((Happened::Nothing, "simulator_element_gone", None));
    assert_eq!(gone, nothing);
}

#[tokio::test]
async fn spec_sim_007_a_drag_text_and_a_button_reach_the_simulator() {
    let world = world();
    let ends = json!({ "from": { "x": 0, "y": 0 }, "to": { "x": 10000, "y": 0 } });
    let drag = |time: Option<u64>| {
        let mut params = with(ends.clone());
        if let Some(time) = time {
            params["milliseconds"] = json!(time);
        }
        let area = &world.area;
        async move { ask::<SimulatorsDrag>(area, &me(), params).await }
    };
    drag(None).await.unwrap();
    for text in [
        json!({ "text": "héllo 👋" }),
        json!({ "text": "hi", "byKeys": true }),
    ] {
        ask::<SimulatorsType>(&world.area, &me(), with(text))
            .await
            .unwrap();
    }
    let side = with(json!({ "button": "side" }));
    ask::<SimulatorsPress>(&world.area, &me(), side)
        .await
        .unwrap();
    assert_eq!(
        world.asked(),
        [
            Ask::Drag {
                from: Spot::new(0.0, 0.0).unwrap(),
                to: Spot::new(1.0, 0.0).unwrap(),
                time: std::time::Duration::from_millis(300),
            },
            Ask::Type {
                text: "héllo 👋".to_owned(),
                by_keys: false,
            },
            Ask::Type {
                text: "hi".to_owned(),
                by_keys: true,
            },
            Ask::Press(Button::Side),
        ]
    );
    for time in [0, 5_001] {
        let refused = drag(Some(time)).await;
        assert_eq!(refused, Err((Happened::Nothing, "invalid_request", None)));
    }
    let long = with(json!({ "text": "é".repeat(8_193) }));
    let refused = ask::<SimulatorsType>(&world.area, &me(), long).await;
    assert_eq!(refused, Err((Happened::Nothing, "invalid_request", None)));
    let many = with(json!({ "text": "é".repeat(201), "byKeys": true }));
    let refused = ask::<SimulatorsType>(&world.area, &me(), many).await;
    assert_eq!(refused, Err((Happened::Nothing, "invalid_request", None)));
}

#[tokio::test]
async fn spec_sim_018_a_moving_finger_is_told_step_by_step() {
    let world = world();
    let step = |step: u64, x: u64, lifted: bool| {
        let spot = json!({ "x": x, "y": 5000 });
        let touch = json!({
            "requestId": step.to_string(), "simulatorId": PHONE, "touchId": "one", "step": step, "spot": spot, "lifted": lifted,
        });
        async { ask::<SimulatorsTouch>(&world.area, &me(), touch).await }
    };
    step(0, 5000, false).await.unwrap();
    step(1, 7500, true).await.unwrap();
    let told = |step, x, lifted| Ask::Touch {
        touch: "one".to_owned(),
        step,
        at: Spot::new(x, 0.5).unwrap(),
        lifted,
    };
    assert_eq!(world.asked(), [told(0, 0.5, false), told(1, 0.75, true)]);
    let outside = step(2, 10_001, false).await;
    assert_eq!(outside, Err((Happened::Nothing, "invalid_request", None)));
    assert_eq!(world.records(), Vec::<Value>::new());
}

#[tokio::test]
async fn spec_sim_020_a_phone_is_folded_to_an_angle_and_turned() {
    let world = world();
    for degrees in [0, 180] {
        let fold = with(json!({ "degrees": degrees }));
        ask::<SimulatorsFold>(&world.area, &me(), fold)
            .await
            .unwrap();
    }
    for degrees in [181, 256] {
        let refused =
            ask::<SimulatorsFold>(&world.area, &me(), with(json!({ "degrees": degrees }))).await;
        assert_eq!(refused, Err((Happened::Nothing, "invalid_request", None)));
    }
    for orientation in [
        Orientation::Portrait,
        Orientation::PortraitUpsideDown,
        Orientation::LandscapeLeft,
        Orientation::LandscapeRight,
    ] {
        let turn = with(json!({ "orientation": orientation.as_str() }));
        ask::<SimulatorsTurn>(&world.area, &me(), turn)
            .await
            .unwrap();
        assert_eq!(world.asked().last(), Some(&Ask::Turn(orientation)));
    }
    let folds = [Ask::Fold { degrees: 0 }, Ask::Fold { degrees: 180 }];
    assert_eq!(world.asked()[..2], folds);
}

#[tokio::test]
async fn spec_sim_022_a_look_is_set_and_told_in_the_same_words() {
    let world = world();
    let seen = ask::<SimulatorsGetLook>(&world.area, &me(), phone()).await;
    assert_eq!(seen, Ok(json!({})));
    let nothing = ask::<SimulatorsSetLook>(&world.area, &me(), with(json!({}))).await;
    assert_eq!(nothing, Err((Happened::Nothing, "invalid_request", None)));
    for appearance in ["light", "dark"] {
        for size in [
            "extra_small",
            "small",
            "medium",
            "large",
            "extra_large",
            "extra_extra_large",
            "extra_extra_extra_large",
            "accessibility_medium",
            "accessibility_large",
            "accessibility_extra_large",
            "accessibility_extra_extra_large",
            "accessibility_extra_extra_extra_large",
        ] {
            let look = json!({ "appearance": appearance, "textSize": size });
            ask::<SimulatorsSetLook>(&world.area, &me(), with(look.clone()))
                .await
                .unwrap();
            let seen = ask::<SimulatorsGetLook>(&world.area, &me(), phone()).await;
            assert_eq!(seen, Ok(look));
        }
    }
}

#[tokio::test]
async fn spec_sim_019_touch_that_is_off_is_said_and_a_repair_is_recorded() {
    let world = world();
    world.change(|phone| phone.helper = Some(TOUCH_OFF));
    let tap = || world.tap(with(json!({ "elementId": "e1" })));
    let off = Err((Happened::Nothing, "simulator_touch_off", None));
    assert_eq!(tap().await, off);
    let repair = power();
    ask::<SimulatorsRepair>(&world.area, &me(), repair.clone())
        .await
        .unwrap();
    tap().await.unwrap();
    let mut records = world.records();
    records.sort_by_key(|record| !record["end"].is_null());
    let ends: Vec<_> = records.iter().map(|record| &record["end"]).collect();
    assert_eq!(ends, [&Value::Null, &json!({ "after": "takes_touches" })]);
    for record in &records {
        assert_eq!(record["kind"], "simulator_repair");
        assert_eq!(record["simulatorId"], PHONE);
        assert_eq!(record["requestId"], repair["requestId"]);
        assert_eq!(record["cause"], "caller_requested");
        assert_eq!(record["initiator"]["principalId"], "p1");
    }
}

#[tokio::test]
async fn spec_sim_009_an_input_that_may_have_been_done_says_so() {
    let world = world();
    let half = HelperFailure::TouchOff { perhaps_done: true };
    world.change(|phone| phone.helper = Some(half));
    let failed = world.tap(with(json!({ "elementId": "e1" }))).await;
    assert_eq!(
        failed,
        Err((Happened::Unknown, "simulator_touch_off", None))
    );
    let words = || "the helper ended".to_owned();
    let details = || Some(json!({ "reason": "the helper ended" }));
    for (failure, happened) in [
        (HelperFailure::PerhapsDone(words()), Happened::Unknown),
        (HelperFailure::NotDone(words()), Happened::Nothing),
    ] {
        world.change(|phone| phone.helper = Some(failure));
        let failed = world.tap(with(json!({ "elementId": "e1" }))).await;
        assert_eq!(failed, Err((happened, "simulator_failed", details())));
    }
    world.change(|phone| phone.power = Power::Off);
    let off = world.tap(with(json!({ "elementId": "e1" }))).await;
    assert_eq!(off, Err((Happened::Nothing, "simulator_off", None)));
}

#[tokio::test]
async fn spec_sim_012_each_turn_on_and_off_is_a_file_and_text_is_in_none() {
    let world = world();
    let area = &world.area;
    let text = with(json!({ "text": "a secret" }));
    ask::<SimulatorsType>(area, &me(), text).await.unwrap();
    assert_eq!(world.records(), Vec::<Value>::new());
    let kept = |asked: &str| {
        let mut kept = world.records();
        kept.retain(|record| record["asked"] == asked);
        kept.sort_by_key(|record| !record["end"].is_null());
        for record in &mut kept {
            record.as_object_mut().unwrap().remove("recordId").unwrap();
        }
        kept
    };
    let record = |before: &str, asked: &str, request: &Value, end: Value| {
        json!({
            "observedAtMs": 7, "kind": "simulator_power", "simulatorId": PHONE,
            "requestId": request["requestId"],
            "before": before, "asked": asked, "end": end, "cause": "caller_requested",
            "initiator": { "kind": "principal", "principalId": "p1" },
        })
    };
    let stop = power();
    ask::<SimulatorsStop>(area, &me(), stop.clone())
        .await
        .unwrap();
    let ends = |end| [Value::Null, end];
    assert_eq!(
        kept("off"),
        ends(json!({ "after": "off" })).map(|end| record("on", "off", &stop, end))
    );
    world.change(|phone| phone.fails = Some(SimulatorError::failed("no room")));
    let start = power();
    ask::<SimulatorsStart>(area, &me(), start.clone())
        .await
        .unwrap_err();
    let end = json!({ "after": null, "failure": "failed", "error": "no room" });
    assert_eq!(
        kept("on"),
        ends(end).map(|end| record("off", "on", &start, end))
    );
}

#[tokio::test]
async fn spec_sim_014_a_request_id_is_one_callers_and_one_calls() {
    let world = world();
    let tap = with(json!({ "elementId": "e1" }));
    world.tap(tap.clone()).await.unwrap();
    world.tap(tap.clone()).await.unwrap();
    assert_eq!(world.asked().len(), 1);
    let mut other = tap.clone();
    other["elementId"] = json!("e2");
    let reused = Err((Happened::Nothing, "request_reused", None));
    assert_eq!(world.tap(other).await, reused);
    let someone = owner(person("p2", "o1"));
    let done = ask::<SimulatorsTap>(&world.area, &someone, tap.clone()).await;
    done.unwrap();
    assert_eq!(world.asked().len(), 2);
    let mut bare = tap;
    bare["requestId"] = json!("");
    let refused = Err((Happened::Nothing, "invalid_request", None));
    assert_eq!(world.tap(bare).await, refused);
}

#[tokio::test]
async fn spec_sim_015_a_watch_answers_a_ticket_for_the_picture() {
    let world = world();
    let told = ask::<SimulatorsWatch>(&world.area, &me(), phone())
        .await
        .unwrap();
    let ticket = told["ticket"].as_str().unwrap().parse().unwrap();
    let feed = world.area.feeds.take(ticket).unwrap();
    let mut shown = Shown::default();
    assert_eq!(
        feed.run(&mut shown).await,
        Some(nessa_product_values::shapes::LiveFeedEnd::Ended)
    );
    assert_eq!(shown.0, [[2], [3]]);
}

#[tokio::test]
async fn spec_sim_015_a_watch_that_shows_nothing_says_why() {
    let world = world();
    world.phone.0.lock().unwrap().power = Power::Off;
    let refused = ask::<SimulatorsWatch>(&world.area, &me(), phone()).await;
    assert_eq!(refused, Err((Happened::Nothing, "simulator_off", None)));
}

#[tokio::test]
async fn spec_feed_005_a_watch_too_many_is_busy() {
    let world = world();
    for _ in 0..8 {
        ask::<SimulatorsWatch>(&world.area, &me(), phone())
            .await
            .unwrap();
    }
    let opened = world.phone.0.lock().unwrap().pictures;
    let refused = ask::<SimulatorsWatch>(&world.area, &me(), phone()).await;
    assert_eq!(refused, Err((Happened::Nothing, "busy", None)));
    assert_eq!((opened, world.phone.0.lock().unwrap().pictures), (8, 8));
}

#[tokio::test]
async fn spec_simsetup_003_004_005_008_an_install_is_told_cancelled_and_recorded() {
    let (world, caller) = (world(), me());
    world.change(|phone| phone.missing = Some(Missing::System));
    let params = |id: &str, part: &str| json!({ "requestId": id, "part": part });
    let install = |params| ask::<SimulatorsInstall>(&world.area, &caller, params);
    let list = || ask::<SimulatorsList>(&world.area, &caller, json!({}));
    install(params("one", "system")).await.unwrap();
    tokio::task::yield_now().await;
    let told = list().await.unwrap();
    assert_eq!(told["missing"], "system");
    assert_eq!(told["freeMegabytes"], 9_800);
    assert_eq!(told["install"], json!({ "part": "system", "percent": 12 }));
    let busy = install(params("two", "helper")).await.unwrap_err();
    assert_eq!(busy.1, "busy");
    let cancel = json!({ "requestId": "three" });
    ask::<SimulatorsCancelInstall>(&world.area, &caller, cancel)
        .await
        .unwrap();
    assert_eq!(list().await.unwrap().get("install"), None);
    let missing = install(params("four", "helper")).await.unwrap_err();
    assert_eq!(missing.1, "simulators_not_ready");
    let records = world.records();
    let ends: Vec<_> = records.iter().map(|record| &record["end"]).collect();
    assert_eq!(records.len(), 2);
    assert!(ends.contains(&&Value::Null));
    let cancelled = ends.into_iter().find(|end| !end.is_null()).unwrap();
    assert_eq!(cancelled["failure"], "cancelled");
    assert_eq!(cancelled["requestId"], "three");
    for record in &records {
        assert_eq!(record["kind"], "simulator_install");
        assert_eq!(record["part"], "system");
        assert_eq!(record["requestId"], "one");
        assert_eq!(record["cause"], "caller_requested");
        assert!(record["initiator"]["principalId"].is_string());
    }
}

#[tokio::test]
async fn spec_simsetup_004_a_failed_install_says_why() {
    let (world, caller) = (world(), me());
    world.change(|phone| phone.missing = Some(Missing::Phone));
    let params = json!({ "requestId": "one", "part": "phone" });
    ask::<SimulatorsInstall>(&world.area, &caller, params)
        .await
        .unwrap();
    let failed = json!({ "part": "phone", "failed": "no network" });
    let says_why = async {
        while ask::<SimulatorsList>(&world.area, &caller, json!({}))
            .await
            .unwrap()["install"]
            != failed
        {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(15), says_why)
        .await
        .expect("it never said that it failed");
}

#[tokio::test]
async fn spec_simsetup_008_a_cancel_whose_end_cannot_be_recorded_is_perhaps_done() {
    let (world, caller) = (world(), me());
    world.change(|phone| phone.missing = Some(Missing::System));
    let params = json!({ "requestId": "one", "part": "system" });
    ask::<SimulatorsInstall>(&world.area, &caller, params)
        .await
        .unwrap();
    let audit = world.folder.path().join("audit");
    std::fs::remove_dir_all(&audit).unwrap();
    std::fs::write(&audit, "").unwrap();
    let cancel = json!({ "requestId": "two" });
    let refused = ask::<SimulatorsCancelInstall>(&world.area, &caller, cancel).await;
    let (happened, code, _) = refused.unwrap_err();
    assert_eq!((happened, code), (Happened::Unknown, "simulator_failed"));
    let told = ask::<SimulatorsList>(&world.area, &caller, json!({})).await;
    assert!(told.unwrap()["install"]["failed"].is_string());
}

#[tokio::test]
async fn spec_sim_017_a_picture_fits_one_answer_and_needs_no_elements() {
    let world = world();
    world.change(|phone| phone.helper = Some(HelperFailure::Refused("no elements".to_owned())));
    let shown = ask::<SimulatorsGetPicture>(&world.area, &me(), phone()).await;
    let shown = shown.unwrap();
    assert_eq!(shown["mediaType"], "image/jpeg");
    let data = shown["data"].as_str().unwrap();
    assert!(data.starts_with("////"));
    assert!(shown.to_string().len() < 64 * 1024);
}

#[tokio::test]
async fn spec_sim_017_no_picture_of_one_that_is_off_or_not_there() {
    let world = world();
    world.change(|phone| phone.power = Power::Off);
    let off = ask::<SimulatorsGetPicture>(&world.area, &me(), phone()).await;
    assert_eq!(off, Err((Happened::Nothing, "simulator_off", None)));
    let odd = json!({ "simulatorId": "booted" });
    let odd = ask::<SimulatorsGetPicture>(&world.area, &me(), odd).await;
    assert_eq!(odd, Err((Happened::Nothing, "invalid_request", None)));
}
