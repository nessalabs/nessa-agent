#![cfg(unix)]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use async_trait::async_trait;
use nessa_simulators::{
    application::{PowerAudit, PowerChange, PowerEnd, Request, SimulatorError, Simulators},
    domain::{Ask, Button, Listed, Missing, Power, SimulatorId, Spot},
};
use nessa_simulators_apple::{NodeHelpers, ProgramEnv, Xcrun, POWER_TIME};
use serde_json::{json, Value};
use tokio::time::sleep;

const OFF: &str = "4F2E1B6A-0000-4000-8000-000000000001";
const ON: &str = "4F2E1B6A-0000-4000-8000-000000000002";
const WATCH: &str = "4F2E1B6A-0000-4000-8000-000000000003";

struct Kept {
    changes: Mutex<Vec<PowerChange>>,
    room: AtomicUsize,
}

#[async_trait]
impl PowerAudit for Kept {
    async fn record(&self, change: PowerChange) -> Result<(), String> {
        let mut changes = self.changes.lock().unwrap();
        if changes.len() >= self.room.load(Ordering::Relaxed) {
            return Err("the disk is full".to_owned());
        }
        changes.push(change);
        Ok(())
    }
}

struct World {
    folder: tempfile::TempDir,
    all: Arc<Simulators>,
    audit: Arc<Kept>,
}

fn stand_in(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/stand-in")
        .join(name)
}

fn device(id: &str, state: &str) -> Value {
    json!({ "udid": id, "name": format!("Phone {}", &id[35..]), "state": state, "isAvailable": true })
}

fn usual() -> Value {
    json!({ "devices": {
        "com.apple.CoreSimulator.SimRuntime.iOS-26-2": [device(OFF, "Shutdown"), device(ON, "Booted")],
        "com.apple.CoreSimulator.SimRuntime.watchOS-26-2": [device(WATCH, "Shutdown")],
    }})
}

fn world_with(devices: Value, xcrun: Option<PathBuf>, serve_sim: PathBuf) -> World {
    world_of(devices, xcrun, serve_sim, "node", POWER_TIME)
}

fn world_of(
    devices: Value,
    xcrun: Option<PathBuf>,
    serve_sim: PathBuf,
    node: &str,
    power_time: Duration,
) -> World {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("devices.json"), devices.to_string()).unwrap();
    let at = folder.path().as_os_str().to_owned();
    let env: ProgramEnv = Arc::new(move || {
        vec![
            ("PATH".into(), std::env::var_os("PATH").unwrap()),
            ("TMPDIR".into(), at.clone()),
            (OsString::from("NESSA_STAND_IN_PHONES"), at.clone()),
        ]
    });
    let audit = Arc::new(Kept {
        changes: Mutex::default(),
        room: usize::MAX.into(),
    });
    let all = Simulators::new(
        Arc::new(Xcrun {
            program: xcrun,
            env: env.clone(),
            power_time,
        }),
        Arc::new(NodeHelpers {
            node: node.into(),
            serve_sim,
            folder: folder.path().join("helper"),
            env,
        }),
        audit.clone(),
    );
    World { folder, all, audit }
}

fn world() -> World {
    world_with(usual(), Some(stand_in("xcrun.mjs")), stand_in("serve-sim"))
}

fn id(text: &str) -> SimulatorId {
    SimulatorId::parse(text).unwrap()
}

fn spot() -> Ask {
    Ask::TapSpot(Spot::new(0.5, 0.5).unwrap())
}

fn asked(id: &str, by: &str) -> Request {
    Request {
        id: id.to_owned(),
        by: by.to_owned(),
    }
}

fn new() -> Request {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    asked(&NEXT.fetch_add(1, Ordering::Relaxed).to_string(), "person")
}

impl World {
    fn shows(&self, screen: Value) {
        fs::write(self.folder.path().join("screen.json"), screen.to_string()).unwrap();
    }

    fn change(&self, with: impl FnOnce(&mut Value)) {
        let path = self.folder.path().join("devices.json");
        let mut devices = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        with(&mut devices);
        fs::write(path, devices.to_string()).unwrap();
    }

    fn done(&self, phone: &str) -> Vec<Value> {
        fs::read_to_string(self.folder.path().join(format!("{phone}.log")))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn helpers(&self, phone: &str) -> Vec<i32> {
        let opened = |line: &Value| Some(line["opened"].as_i64()? as i32);
        self.done(phone).iter().filter_map(opened).collect()
    }

    fn asked(&self, words: &str) -> usize {
        fs::read_to_string(self.folder.path().join("xcrun.log"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.starts_with(words))
            .count()
    }

    async fn power(&self, phone: &str) -> Power {
        let Listed { simulators, .. } = self.all.list().await.unwrap();
        simulators
            .into_iter()
            .find(|each| each.id.as_str() == phone)
            .unwrap()
            .power
    }
}

async fn until(what: impl Fn() -> bool) {
    for _ in 0..500 {
        if what() {
            return;
        }
        sleep(Duration::from_millis(10)).await;
    }
    panic!("it never happened");
}

fn runs(pid: i32) -> bool {
    let asked = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let state = String::from_utf8(asked.stdout).unwrap();
    !state.trim().is_empty() && !state.trim().starts_with('Z')
}

#[tokio::test]
async fn spec_sim_001_only_ios_simulators_that_can_be_used_are_listed() {
    let world = world();
    world.change(|devices| {
        let mut old = device("4F2E1B6A-0000-4000-8000-000000000004", "Shutdown");
        old["isAvailable"] = json!(false);
        devices["devices"]["com.apple.CoreSimulator.SimRuntime.iOS-15-0"] = json!([old]);
    });
    let listed = world.all.list().await.unwrap();
    let told: Vec<_> = listed
        .simulators
        .iter()
        .map(|each| (each.id.as_str(), each.system.to_string(), each.power))
        .collect();
    assert_eq!(
        told,
        [
            (ON, "iOS 26.2".to_owned(), Power::On),
            (OFF, "iOS 26.2".to_owned(), Power::Off)
        ]
    );
    assert_eq!((listed.missing, listed.more), (None, false));
}

#[tokio::test]
async fn spec_sim_002_the_first_thing_missing_is_named_and_a_start_changes_nothing() {
    let xcrun = || Some(stand_in("xcrun.mjs"));
    let no_xcode = json!({ "noXcode": true, "devices": {} });
    let no_system = json!({ "devices": {} });
    let nowhere = || PathBuf::from("/no/such/folder");
    for (devices, xcrun, serve_sim, missing) in [
        (usual(), None, nowhere(), Missing::Mac),
        (
            usual(),
            Some("/no/such/xcrun".into()),
            nowhere(),
            Missing::Xcode,
        ),
        (no_xcode, xcrun(), nowhere(), Missing::Xcode),
        (no_system, xcrun(), nowhere(), Missing::System),
        (usual(), xcrun(), nowhere(), Missing::Helper),
    ] {
        let world = world_with(devices, xcrun, serve_sim);
        let listed = world.all.list().await.unwrap();
        assert_eq!(listed.missing, Some(missing));
        assert_eq!(listed.simulators.is_empty(), missing != Missing::Helper);
        let refused = SimulatorError::NotReady(missing);
        assert_eq!(world.all.start(new(), id(OFF)).await, Err(refused.clone()));
        assert_eq!(
            world.all.act(new(), id(ON), spot()).await.unwrap_err(),
            refused
        );
        assert_eq!(world.asked("simctl boot"), 0);
        assert!(world.audit.changes.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn spec_sim_002_a_helper_with_no_node_to_run_it_is_missing() {
    for node in ["no-such-node", "/no/such/node"] {
        let xcrun = Some(stand_in("xcrun.mjs"));
        let world = world_of(usual(), xcrun, stand_in("serve-sim"), node, POWER_TIME);
        let listed = world.all.list().await.unwrap();
        assert_eq!(listed.missing, Some(Missing::Helper));
    }
}

#[tokio::test]
async fn spec_sim_003_a_start_that_takes_too_long_may_have_been_done() {
    let xcrun = Some(stand_in("xcrun.mjs"));
    let time = Duration::from_millis(1_500);
    let world = world_of(usual(), xcrun, stand_in("serve-sim"), "node", time);
    world.change(|devices| devices["bootMs"] = json!(60_000));
    let late = world.all.start(new(), id(OFF)).await.unwrap_err();
    assert!(matches!(
        late,
        SimulatorError::Failed {
            perhaps_done: true,
            ..
        }
    ));
    assert_eq!(world.power(OFF).await, Power::Starting);
}

#[tokio::test]
async fn spec_sim_003_one_apple_did_not_answer_in_time_may_have_been_done_though_it_looks_as_before(
) {
    let xcrun = Some(stand_in("xcrun.mjs"));
    let time = Duration::from_millis(1_500);
    let world = world_of(usual(), xcrun, stand_in("serve-sim"), "node", time);
    world.change(|devices| devices["stalls"] = json!(true));
    let late = Err(SimulatorError::perhaps(
        "Apple's Simulator did not answer in time",
    ));
    let start = || world.all.start(asked("start", "person"), id(OFF));
    assert_eq!(start().await, late);
    assert_eq!(world.power(OFF).await, Power::Off);
    assert_eq!(start().await, late);
    assert_eq!(world.asked("simctl boot "), 1);
    assert_eq!(world.all.stop(new(), id(ON)).await, late);
    assert_eq!(world.power(ON).await, Power::On);
}

#[tokio::test]
async fn spec_sim_003_a_start_answers_when_it_is_ready_and_leaves_one_that_is_on() {
    let world = world();
    world.all.start(new(), id(OFF)).await.unwrap();
    assert_eq!(world.power(OFF).await, Power::On);
    world.all.start(new(), id(ON)).await.unwrap();
    assert_eq!(world.asked("simctl boot "), 1);
}

#[tokio::test]
async fn spec_sim_003_two_starts_turn_it_on_once() {
    let world = world();
    let (one, two) = tokio::join!(
        world.all.start(new(), id(OFF)),
        world.all.start(new(), id(OFF))
    );
    assert_eq!((one, two), (Ok(()), Ok(())));
    assert_eq!(world.asked("simctl boot "), 1);
}

#[tokio::test]
async fn spec_sim_003_a_start_that_fails_says_why() {
    let world = world();
    world.change(|devices| devices["bootFails"] = json!(true));
    let failed = world.all.start(new(), id(OFF)).await.unwrap_err();
    assert_eq!(failed, SimulatorError::failed("The device would not start"));
    let unknown = id("4F2E1B6A-0000-4000-8000-00000000000F");
    let refused = world.all.start(new(), unknown).await;
    assert_eq!(refused, Err(SimulatorError::NotFound));
}

#[tokio::test]
async fn spec_sim_004_a_stop_cuts_a_start_and_what_waits_but_not_what_comes_after() {
    let world = world();
    world.change(|devices| devices["bootMs"] = json!(60_000));
    let start = tokio::spawn({
        let all = world.all.clone();
        async move { all.start(new(), id(OFF)).await }
    });
    until(|| world.asked("simctl bootstatus") == 1).await;
    let waits = tokio::spawn({
        let all = world.all.clone();
        async move { all.act(new(), id(OFF), spot()).await }
    });
    sleep(Duration::from_millis(50)).await;
    world.change(|devices| devices["bootMs"] = json!(20));
    world.all.stop(new(), id(OFF)).await.unwrap();
    let stopped = |perhaps_done| Err(SimulatorError::Stopped { perhaps_done });
    assert_eq!(start.await.unwrap(), stopped(true));
    assert_eq!(waits.await.unwrap(), stopped(false));
    assert_eq!(world.power(OFF).await, Power::Off);
    world.all.start(new(), id(OFF)).await.unwrap();
    assert_eq!(world.power(OFF).await, Power::On);
}

#[tokio::test]
async fn spec_sim_004_a_stop_ends_the_helper_and_can_be_asked_again() {
    let world = world();
    world.all.act(new(), id(ON), spot()).await.unwrap();
    let helper = world.helpers(ON)[0];
    world.all.stop(new(), id(ON)).await.unwrap();
    until(|| !runs(helper)).await;
    let left = fs::read_dir(world.folder.path()).unwrap().any(|entry| {
        let name = entry.unwrap().file_name();
        name.to_string_lossy().starts_with("nessa-sim-")
    });
    assert!(!left);
    world.all.stop(new(), id(ON)).await.unwrap();
    assert_eq!(world.asked("simctl shutdown"), 1);
    let refused = world.all.act(new(), id(ON), spot()).await;
    assert_eq!(refused, Err(SimulatorError::Off));
}

#[tokio::test]
async fn spec_sim_006_an_element_is_tapped_by_name_and_one_that_is_gone_is_refused() {
    let world = world();
    let phone = id(ON);
    let told = world.all.screen(&phone).await.unwrap();
    let general = told
        .iter()
        .find(|each| each.label.as_deref() == Some("General"));
    let tap = Ask::TapElement(general.unwrap().element.clone());
    world
        .all
        .act(new(), phone.clone(), tap.clone())
        .await
        .unwrap();
    world.shows(json!({ "nodes": [] }));
    let gone = world.all.act(new(), phone.clone(), tap.clone()).await;
    assert_eq!(gone, Err(SimulatorError::ElementGone));
    assert_eq!(world.done(ON)[1..], [json!({ "tapped": "@e2" })]);
    assert_eq!(world.helpers(ON).len(), 1);
}

#[tokio::test]
async fn spec_sim_006_a_name_from_before_the_helper_was_replaced_is_gone() {
    let world = world();
    let phone = id(ON);
    let told = world.all.screen(&phone).await.unwrap();
    let tap = Ask::TapElement(told[1].element.clone());
    world.shows(json!({ "dies": true }));
    world.all.screen(&phone).await.unwrap_err();
    world.shows(json!({}));
    let now = world.all.screen(&phone).await.unwrap();
    assert_ne!(now[1].element, told[1].element);
    let gone = world.all.act(new(), phone, tap).await;
    assert_eq!(gone, Err(SimulatorError::ElementGone));
    assert!(!world.done(ON).contains(&json!({ "tapped": "@e2" })));
}

#[tokio::test]
async fn spec_sim_008_one_simulator_takes_one_thing_at_a_time_in_order() {
    let world = world();
    let phone = id(ON);
    let across = Ask::Drag {
        from: Spot::new(0.1, 0.5).unwrap(),
        to: Spot::new(0.9, 0.5).unwrap(),
        time: Duration::from_millis(100),
    };
    let (words, button) = (Ask::Type("hi".to_owned()), Ask::Press(Button::Home));
    let (drag, text, home) = tokio::join!(
        world.all.act(new(), phone.clone(), across),
        world.all.act(new(), phone.clone(), words),
        world.all.act(new(), phone.clone(), button),
    );
    assert!(drag.is_ok() && text.is_ok() && home.is_ok());
    let done = world.done(ON);
    let at = |what: &dyn Fn(&Value) -> bool| done.iter().position(what).unwrap();
    let lifted = at(&|line| line["type"] == "end");
    let pasted = at(&|line| line["pasteboard"] == "hi");
    let pressed = at(&|line| line["button"] == "home");
    assert!(lifted < pasted && pasted < pressed);
    assert_eq!(pressed, done.len() - 1);
}

#[tokio::test]
async fn spec_sim_008_one_simulator_never_waits_for_another() {
    let world = world();
    world.change(|devices| devices["bootMs"] = json!(60_000));
    let start = tokio::spawn({
        let all = world.all.clone();
        async move { all.start(new(), id(OFF)).await }
    });
    until(|| world.asked("simctl bootstatus") == 1).await;
    world.all.act(new(), id(ON), spot()).await.unwrap();
    assert!(!start.is_finished());
    world.all.stop(new(), id(OFF)).await.unwrap();
}

#[tokio::test]
async fn spec_sim_009_a_helper_that_ends_is_replaced_and_its_input_may_have_been_done() {
    let world = world();
    let phone = id(ON);
    world.all.screen(&phone).await.unwrap();
    world.shows(json!({ "dies": true }));
    let tapped = world
        .all
        .act(new(), phone.clone(), spot())
        .await
        .unwrap_err();
    assert!(matches!(
        tapped,
        SimulatorError::Failed {
            perhaps_done: true,
            ..
        }
    ));
    let read = world.all.screen(&phone).await.unwrap_err();
    assert!(matches!(
        read,
        SimulatorError::Failed {
            perhaps_done: false,
            ..
        }
    ));
    world.shows(json!({}));
    world.all.act(new(), phone.clone(), spot()).await.unwrap();
    let helpers = world.helpers(ON);
    assert_eq!(helpers.len(), 3);
    assert!(!runs(helpers[0]) && !runs(helpers[1]));
}

#[tokio::test]
async fn spec_sim_009_one_turned_off_in_apples_window_is_off() {
    let world = world();
    let phone = id(ON);
    world.all.screen(&phone).await.unwrap();
    world.change(|devices| {
        let all = &mut devices["devices"]["com.apple.CoreSimulator.SimRuntime.iOS-26-2"];
        all[1]["state"] = json!("Shutdown");
    });
    world.shows(json!({ "dies": true }));
    let read = world.all.screen(&phone).await;
    assert_eq!(read, Err(SimulatorError::Off));
}

#[tokio::test]
async fn spec_sim_009_the_helper_ends_with_nessa() {
    let world = world();
    world.all.act(new(), id(ON), spot()).await.unwrap();
    let helper = world.helpers(ON)[0];
    assert!(runs(helper));
    drop(world.all);
    until(|| !runs(helper)).await;
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn spec_sim_010_the_helper_opens_no_port() {
    let world = world();
    world.all.act(new(), id(ON), spot()).await.unwrap();
    let helper = world.helpers(ON)[0];
    let sockets: Vec<String> = fs::read_dir(format!("/proc/{helper}/fd"))
        .unwrap()
        .filter_map(|entry| fs::read_link(entry.ok()?.path()).ok())
        .filter_map(|link| {
            let link = link.to_string_lossy().into_owned();
            Some(link.strip_prefix("socket:[")?.strip_suffix(']')?.to_owned())
        })
        .collect();
    assert!(!sockets.is_empty());
    assert!(fs::exists("/proc/net/tcp").unwrap());
    for table in ["tcp", "tcp6"] {
        let open = fs::read_to_string(format!("/proc/net/{table}")).unwrap_or_default();
        let ours = open.lines().filter(|line| {
            let inode = line.split_whitespace().nth(9);
            inode.is_some_and(|inode| sockets.iter().any(|each| each == inode))
        });
        assert_eq!(ours.count(), 0);
    }
}

#[tokio::test]
async fn spec_sim_012_turning_on_and_off_is_recorded_also_when_it_fails() {
    let world = world();
    let by = |id: &str| asked(id, "person");
    world.all.start(by("one"), id(ON)).await.unwrap();
    world.all.stop(by("two"), id(ON)).await.unwrap();
    world.change(|devices| devices["bootFails"] = json!(true));
    let failed = world.all.start(by("three"), id(ON)).await.unwrap_err();
    let change = |request, before, asked, end| PowerChange {
        simulator: id(ON),
        before,
        asked,
        end,
        request: by(request),
    };
    let (on, off, failed) = (Power::On, Power::Off, PowerEnd::Failed(failed));
    assert_eq!(
        *world.audit.changes.lock().unwrap(),
        [
            change("two", on, off, None),
            change("two", on, off, Some(PowerEnd::Done)),
            change("three", off, on, None),
            change("three", off, on, Some(failed)),
        ]
    );
}

#[tokio::test]
async fn spec_sim_012_who_asked_is_recorded_before_anything_is_done() {
    let world = world();
    world.audit.room.store(0, Ordering::Relaxed);
    let refused = world.all.start(new(), id(OFF)).await.unwrap_err();
    assert!(matches!(
        refused,
        SimulatorError::Failed { perhaps_done: false, words } if words.contains("record")
    ));
    assert_eq!(world.asked("simctl boot "), 0);
    world.audit.room.store(usize::MAX, Ordering::Relaxed);
    world.change(|devices| devices["bootMs"] = json!(60_000));
    let all = world.all.clone();
    let start = tokio::spawn(async move { all.start(asked("one", "person"), id(OFF)).await });
    until(|| world.asked("simctl bootstatus") == 1).await;
    let kept = world.audit.changes.lock().unwrap().clone();
    assert_eq!(kept.len(), 1);
    assert_eq!(
        (&kept[0].end, &kept[0].request),
        (&None, &asked("one", "person"))
    );
    start.abort();
}

#[tokio::test]
async fn spec_sim_012_one_that_could_not_be_recorded_is_not_answered_as_done() {
    let world = world();
    let unrecorded = |done: Result<(), SimulatorError>| {
        let SimulatorError::Failed {
            words,
            perhaps_done,
        } = done.unwrap_err()
        else {
            panic!("it is a failure");
        };
        assert!(perhaps_done && words.contains("record"), "{words}");
    };
    world.audit.room.store(1, Ordering::Relaxed);
    unrecorded(world.all.start(new(), id(OFF)).await);
    assert_eq!(world.power(OFF).await, Power::On);
    unrecorded(world.all.stop(new(), id(OFF)).await);
    assert_eq!(world.power(OFF).await, Power::Off);
    world.audit.room.store(2, Ordering::Relaxed);
    world.change(|devices| devices["bootFails"] = json!(true));
    let failed = world.all.start(new(), id(OFF)).await.unwrap_err();
    assert_eq!(failed, SimulatorError::failed("The device would not start"));
}

#[tokio::test]
async fn spec_sim_012_a_start_a_stop_cut_short_is_recorded_too() {
    let world = world();
    world.change(|devices| devices["bootMs"] = json!(60_000));
    let start = tokio::spawn({
        let all = world.all.clone();
        async move { all.start(new(), id(OFF)).await }
    });
    until(|| world.asked("simctl bootstatus") == 1).await;
    world.all.stop(asked("1", "other"), id(OFF)).await.unwrap();
    start.await.unwrap().unwrap_err();
    let kept = world.audit.changes.lock().unwrap();
    let told: Vec<_> = kept
        .iter()
        .filter(|change| change.end.is_some())
        .map(|change| (change.before, change.asked, change.request.by.as_str()))
        .collect();
    assert_eq!(told.len(), 2);
    assert!(told.contains(&(Power::Off, Power::On, "person")));
    assert!(told.contains(&(Power::Starting, Power::Off, "other")));
}

#[tokio::test]
async fn spec_sim_014_an_input_asked_again_is_done_once() {
    let world = world();
    let tap = |id: &str, by: &str| world.all.act(asked(id, by), self::id(ON), spot());
    let (first, again) = tokio::join!(tap("one", "person"), tap("one", "person"));
    assert_eq!((first, again), (Ok(()), Ok(())));
    tap("one", "person").await.unwrap();
    let taps = || {
        let down = |line: &&Value| line["type"] == "begin";
        world.done(ON).iter().filter(down).count()
    };
    assert_eq!(taps(), 1);
    let other = world.all.stop(asked("one", "person"), id(ON)).await;
    assert_eq!(other, Err(SimulatorError::RequestReused));
    tap("one", "other").await.unwrap();
    assert_eq!(taps(), 2);
}

#[tokio::test]
async fn spec_sim_014_only_what_may_have_been_done_is_remembered() {
    let world = world();
    let tap = || world.all.act(asked("one", "person"), id(OFF), spot());
    assert_eq!(tap().await, Err(SimulatorError::Off));
    let start = || world.all.start(asked("two", "person"), id(OFF));
    start().await.unwrap();
    tap().await.unwrap();
    world.all.stop(new(), id(OFF)).await.unwrap();
    start().await.unwrap();
    assert_eq!(world.power(OFF).await, Power::Off);
    world.all.start(new(), id(OFF)).await.unwrap();
    world.shows(json!({ "dies": true }));
    let lost = || world.all.act(asked("three", "person"), id(OFF), spot());
    let first = lost().await;
    assert!(first.is_err());
    world.shows(json!({}));
    assert_eq!(lost().await, first);
}

async fn soon<T>(work: impl std::future::Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(20), work)
        .await
        .unwrap()
}

#[tokio::test]
async fn spec_sim_015_the_picture_comes_in_whole_packets_beside_other_calls() {
    let world = world();
    let mut watched = world.all.watch(&id(ON)).await.unwrap();
    let mut first = Vec::new();
    for _ in 0..5 {
        first.push(soon(watched.next()).await.unwrap());
    }
    assert_eq!(first[0], b"\x04seed");
    assert_eq!(first[1], b"\x01how");
    assert_eq!((first[2][0], first[2].len()), (2, 3_000_001));
    assert!(first[2][1..].iter().all(|byte| *byte == 7));
    assert_eq!(first[3], [3, 0, 0, 0, 1]);
    assert_eq!(first[4], [3, 0, 0, 0, 2]);
    soon(world.all.act(new(), id(ON), spot())).await.unwrap();
    assert_eq!(soon(watched.next()).await.unwrap()[0], 3);
}

#[tokio::test]
async fn spec_sim_015_one_that_is_off_has_no_picture() {
    let world = world();
    let refused = world.all.watch(&id(OFF)).await.err();
    assert_eq!(refused, Some(SimulatorError::Off));
}

#[tokio::test]
async fn spec_sim_015_the_picture_ends_with_a_stop_and_with_the_helper() {
    let world = world();
    let mut watched = world.all.watch(&id(ON)).await.unwrap();
    soon(watched.next()).await.unwrap();
    world.shows(json!({ "dies": true }));
    world.all.screen(&id(ON)).await.unwrap_err();
    soon(async { while watched.next().await.is_some() {} }).await;
    world.shows(json!({}));
    let mut watched = world.all.watch(&id(ON)).await.unwrap();
    soon(watched.next()).await.unwrap();
    world.all.stop(new(), id(ON)).await.unwrap();
    assert_eq!(soon(watched.next()).await, None);
}

#[tokio::test]
async fn spec_sim_015_leaving_the_picture_ends_it_at_its_source() {
    let world = world();
    let mut watched = world.all.watch(&id(ON)).await.unwrap();
    soon(watched.next()).await.unwrap();
    drop(watched);
    let log = world.folder.path().join(format!("{ON}.log"));
    soon(async {
        while !fs::read_to_string(&log).unwrap().contains("watched") {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
}

#[tokio::test]
async fn spec_sim_015_a_refused_tap_or_a_refused_picture_leaves_the_picture_of_others() {
    let world = world();
    let mut watched = world.all.watch(&id(ON)).await.unwrap();
    soon(watched.next()).await.unwrap();
    world.shows(json!({ "screen": { "width": 800, "height": 400 } }));
    let refused = world.all.act(new(), id(ON), spot()).await.unwrap_err();
    assert!(matches!(
        refused,
        SimulatorError::Failed {
            perhaps_done: false,
            ..
        }
    ));
    world.shows(json!({ "noPicture": true }));
    assert!(world.all.watch(&id(ON)).await.is_err());
    for _ in 0..8 {
        assert!(soon(watched.next()).await.is_some());
    }
    assert_eq!(world.helpers(ON).len(), 1);
}

#[tokio::test]
async fn spec_sim_015_a_stop_is_told_before_the_packets_that_wait() {
    let world = world();
    let watched = world.all.watch(&id(ON)).await.unwrap();
    let stopped = watched.stopped();
    world.all.stop(new(), id(ON)).await.unwrap();
    soon(stopped).await;
}
