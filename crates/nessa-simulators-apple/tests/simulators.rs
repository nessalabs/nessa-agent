#![cfg(unix)]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use async_trait::async_trait;
use nessa_https_archives::application::{ArchiveSource, SourceFailure, StagedArchive};
use nessa_simulators::{
    application::{
        Audit, Change, InstallEnd, PowerChange, PowerEnd, Repair, Request, SimulatorError,
        Simulators,
    },
    domain::{
        Appearance, Ask, Button, Install, Listed, Look, Missing, Model, Orientation, Part, Power,
        SimulatorId, Spot, TextSize,
    },
};
use nessa_simulators_apple::{
    AppleInstaller, MakeArchives, Models, NodeHelpers, OwnHand, ProgramEnv, ServeSim, Xcode, Xcrun,
    POWER_TIME, START_SCREEN_TIME,
};
use nessa_timer::clock;
use serde_json::{json, Value};
use tokio::{sync::watch, time::sleep};

const OFF: &str = "4F2E1B6A-0000-4000-8000-000000000001";
const ON: &str = "4F2E1B6A-0000-4000-8000-000000000002";
const WATCH: &str = "4F2E1B6A-0000-4000-8000-000000000003";

struct Kept {
    changes: Mutex<Vec<PowerChange>>,
    installs: Mutex<Vec<Option<InstallEnd>>>,
    repairs: Mutex<Vec<Repair>>,
    room: AtomicUsize,
    is_captured: watch::Sender<bool>,
    captures_again: AtomicBool,
}

#[async_trait]
impl Audit for Kept {
    async fn record(&self, change: Change) -> Result<(), String> {
        let change = match change {
            Change::Power(change) => change,
            Change::Repair(change) => {
                self.repairs.lock().unwrap().push(change);
                return Ok(());
            }
            Change::Install(change) => {
                if self.captures_again.load(Ordering::Relaxed) {
                    self.is_captured.send_replace(false);
                }
                self.installs.lock().unwrap().push(change.end);
                return Ok(());
            }
        };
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

fn of_model(id: &str, model: &str) -> Value {
    let mut device = device(id, "Shutdown");
    device["deviceTypeIdentifier"] = json!(model);
    device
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
    world_on(devices, xcrun, serve_sim, node, power_time, a_mac())
}

struct OnMac {
    xcodes: Vec<PathBuf>,
    macos: &'static str,
    has_apple_silicon: bool,
    archives: Option<MakeArchives>,
    start_screen_time: Duration,
    settle_time: Duration,
}

fn a_mac() -> OnMac {
    OnMac {
        xcodes: vec![stand_in("Xcode")],
        macos: "26.6",
        has_apple_silicon: true,
        archives: None,
        start_screen_time: START_SCREEN_TIME,
        settle_time: Duration::ZERO,
    }
}

fn world_on(
    devices: Value,
    xcrun: Option<PathBuf>,
    serve_sim: PathBuf,
    node: &str,
    power_time: Duration,
    mac: OnMac,
) -> World {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("devices.json"), devices.to_string()).unwrap();
    let at = folder.path().as_os_str().to_owned();
    let audit = Arc::new(Kept {
        changes: Mutex::default(),
        installs: Mutex::default(),
        repairs: Mutex::default(),
        room: usize::MAX.into(),
        is_captured: watch::channel(true).0,
        captures_again: false.into(),
    });
    let kept = audit.clone();
    let env: ProgramEnv = Arc::new(move || {
        let (at, mut is_captured) = (at.clone(), kept.is_captured.subscribe());
        Box::pin(async move {
            is_captured
                .wait_for(|is_captured| *is_captured)
                .await
                .unwrap();
            vec![
                ("PATH".into(), std::env::var_os("PATH").unwrap()),
                ("TMPDIR".into(), at.clone()),
                (OsString::from("NESSA_STAND_IN_PHONES"), at),
            ]
        })
    });
    let version = format!(
        "<plist><dict><key>ProductVersion</key>\n<string>{}</string></dict></plist>",
        mac.macos
    );
    let system_version = folder.path().join("SystemVersion.plist");
    fs::write(&system_version, version).unwrap();
    let xcode = Arc::new(Xcode {
        env,
        folders: mac.xcodes,
        system_version,
        has_apple_silicon: mac.has_apple_silicon,
    });
    let env = xcode.program_env();
    let xcrun = Arc::new(Xcrun {
        program: xcrun,
        xcode,
        power_time,
        start_screen_time: mac.start_screen_time,
        settle_time: mac.settle_time,
        models: Models::default(),
    });
    let all = Simulators::new(
        xcrun.clone(),
        Arc::new(NodeHelpers {
            node: node.into(),
            serve_sim: serve_sim.clone(),
            folder: folder.path().join("helper"),
            env,
            own_hand: OwnHand {
                xcrun: xcrun.clone(),
                folder: folder.path().join("hand"),
            },
        }),
        Arc::new(AppleInstaller {
            xcrun,
            serve_sim: mac.archives.map(|archives| ServeSim {
                folder: folder.path().join("simulators"),
                archives,
            }),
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

fn typed(text: &str) -> Ask {
    Ask::Type {
        text: text.to_owned(),
        by_keys: false,
    }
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
        let next = path.with_extension("next");
        fs::write(&next, devices.to_string()).unwrap();
        fs::rename(next, path).unwrap();
    }

    fn set_power(&self, state: &str) {
        self.change(|devices| {
            devices["devices"]["com.apple.CoreSimulator.SimRuntime.iOS-26-2"][1]["state"] =
                json!(state);
        });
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
async fn spec_simsetup_001_a_node_that_is_not_there_is_named_before_the_helper() {
    for node in ["no-such-node", "/no/such/node"] {
        let xcrun = Some(stand_in("xcrun.mjs"));
        for serve_sim in [stand_in("serve-sim"), "/no/such/folder".into()] {
            let world = world_of(usual(), xcrun.clone(), serve_sim, node, POWER_TIME);
            assert_eq!(missing(&world).await, Some(Missing::Node));
            let gone = id("4F2E1B6A-0000-4000-8000-000000000009");
            let refused = world.all.stop(new(), gone).await;
            assert_eq!(refused, Err(SimulatorError::NotFound));
            let refused = world.all.install(new(), Part::Helper).await;
            assert_eq!(refused, Err(SimulatorError::NotReady(Missing::Node)));
        }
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
async fn spec_sim_003_a_start_waits_until_apples_start_screen_is_gone() {
    let world = world();
    world.change(|devices| devices["startPictures"] = json!(3));
    world.all.start(new(), id(OFF)).await.unwrap();
    assert_eq!(world.asked("simctl io "), 4);
    world.all.start(new(), id(OFF)).await.unwrap();
    assert_eq!(world.asked("simctl io "), 4);
}

#[tokio::test]
async fn spec_sim_003_a_start_screen_that_stays_does_not_hold_a_start_for_ever() {
    for unseen in ["startPictures", "picturesFail"] {
        let world = waiting(Duration::from_millis(1_500), Duration::ZERO, POWER_TIME);
        world.change(|devices| devices[unseen] = json!(1_000));
        world.all.start(new(), id(OFF)).await.unwrap();
        assert!(world.asked("simctl io ") > 0);
        assert_eq!(world.power(OFF).await, Power::On);
    }
}

fn waiting(start_screen_time: Duration, settle_time: Duration, power_time: Duration) -> World {
    let mac = OnMac {
        start_screen_time,
        settle_time,
        ..a_mac()
    };
    let xcrun = Some(stand_in("xcrun.mjs"));
    world_on(
        usual(),
        xcrun,
        stand_in("serve-sim"),
        "node",
        power_time,
        mac,
    )
}

#[tokio::test]
async fn spec_sim_003_a_picture_that_fails_once_does_not_end_the_wait() {
    let world = world();
    world.change(|devices| {
        devices["picturesFail"] = json!(1);
        devices["startPictures"] = json!(2);
    });
    world.all.start(new(), id(OFF)).await.unwrap();
    assert_eq!(world.asked("simctl io "), 3);
}

#[tokio::test]
async fn spec_sim_003_a_start_waits_a_moment_after_the_start_screen_and_not_past_its_time() {
    let settle = Duration::from_millis(700);
    let world = waiting(START_SCREEN_TIME, settle, POWER_TIME);
    let began = clock::now();
    world.all.start(new(), id(OFF)).await.unwrap();
    assert!(clock::now() - began >= settle);

    let power_time = Duration::from_secs(5);
    let world = waiting(START_SCREEN_TIME, Duration::from_secs(60), power_time);
    let late = world.all.start(new(), id(OFF)).await;
    assert_eq!(world.asked("simctl io "), 1);
    assert_eq!(
        late,
        Err(SimulatorError::perhaps(
            "Apple's Simulator did not answer in time"
        ))
    );
}

#[tokio::test]
async fn spec_sim_003_one_turned_off_while_its_start_screen_shows_is_not_answered_as_on() {
    let settle = Duration::from_millis(900);
    for (through_nessa, start_pictures) in [(true, 1_000), (false, 1_000), (false, 0)] {
        let world = waiting(START_SCREEN_TIME, settle, POWER_TIME);
        world.change(|devices| devices["startPictures"] = json!(start_pictures));
        let start = tokio::spawn({
            let all = world.all.clone();
            async move { all.start(new(), id(OFF)).await }
        });
        until(|| world.asked("simctl io ") > 0).await;
        sleep(Duration::from_millis(400)).await;
        let ended = if through_nessa {
            world.all.stop(new(), id(OFF)).await.unwrap();
            SimulatorError::Stopped { perhaps_done: true }
        } else {
            world.change(|all| {
                let phones = &mut all["devices"]["com.apple.CoreSimulator.SimRuntime.iOS-26-2"];
                phones[0]["state"] = json!("Shutdown");
            });
            SimulatorError::failed("The simulator was turned off")
        };
        assert_eq!(start.await.unwrap(), Err(ended));
        assert_eq!(world.power(OFF).await, Power::Off);
    }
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
    let stopped = |perhaps_done| SimulatorError::Stopped { perhaps_done };
    assert_eq!(start.await.unwrap(), Err(stopped(true)));
    assert_eq!(waits.await.unwrap(), Err(stopped(false)));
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
    let touched = world.all.tap(new(), phone.clone(), tap.clone()).await;
    assert_eq!(touched, Ok(Spot::new(0.5, 0.275).unwrap()));
    world.shows(json!({ "nodes": [] }));
    let gone = world.all.act(new(), phone.clone(), tap.clone()).await;
    assert_eq!(gone, Err(SimulatorError::ElementGone));
    let touches = world.done(ON)[1..].to_vec();
    assert_eq!(touches.len(), 2);
    assert_eq!(touches[0]["y"], json!(0.275));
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
    assert!(world.done(ON).iter().all(|line| line["input"].is_null()));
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
    let (words, button) = (typed("hi"), Ask::Press(Button::Home));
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
    assert!(matches!(first, Ok(Some(_))));
    assert_eq!(first, again);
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
    while first.len() < 5 {
        let packet = soon(watched.next()).await.unwrap();
        if packet[0] != 5 {
            first.push(packet);
        }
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
    world.shows(json!({ "refuses": "begin" }));
    world.all.act(new(), id(ON), spot()).await.unwrap_err();
    world.shows(json!({ "shadowed": true }));
    let refused = world.all.act(new(), id(ON), spot()).await;
    assert_eq!(
        refused,
        Err(SimulatorError::TouchOff {
            perhaps_done: false
        })
    );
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

fn touches(world: &World) -> Vec<Value> {
    let touch = |line: &Value| {
        ["begin", "move", "end"]
            .contains(&line["type"].as_str()?)
            .then(|| line["type"].clone())
    };
    world.done(ON).iter().filter_map(touch).collect()
}

#[tokio::test]
async fn spec_sim_018_a_finger_is_followed_while_it_moves() {
    let world = world();
    let (phone, at) = (id(ON), |x| Spot::new(x, 0.5).unwrap());
    let step = |step, x, lifted| {
        world
            .all
            .touch(&phone, "one".to_owned(), step, at(x), lifted)
    };
    step(0, 0.5, false).await.unwrap();
    step(1, 0.6, false).await.unwrap();
    assert_eq!(touches(&world), ["begin", "move"]);
    step(2, 0.7, true).await.unwrap();
    assert_eq!(touches(&world).last().unwrap(), "end");
}

#[tokio::test]
async fn spec_sim_020_a_phone_is_folded_and_turned() {
    let world = world();
    world.shows(json!({ "folds": true }));
    let fold = Ask::Fold { degrees: 51 };
    world.all.act(new(), id(ON), fold).await.unwrap();
    let turn = Ask::Turn(Orientation::LandscapeRight);
    world.all.act(new(), id(ON), turn).await.unwrap();
    let done = [
        json!({ "folded": 51 }),
        json!({ "turned": "landscape_right" }),
    ];
    assert_eq!(world.done(ON)[1..], done);
}

#[tokio::test]
async fn spec_sim_020_a_fold_or_a_turn_asked_again_is_done_once() {
    let world = world();
    world.shows(json!({ "folds": true }));
    for (name, ask) in [
        ("one", Ask::Fold { degrees: 130 }),
        ("two", Ask::Turn(Orientation::LandscapeLeft)),
    ] {
        for _ in 0..2 {
            let again = world.all.act(asked(name, "person"), id(ON), ask.clone());
            again.await.unwrap();
        }
    }
    assert_eq!(world.done(ON).len(), 3);
}

#[tokio::test]
async fn spec_sim_020_one_that_can_not_fold_says_so_and_keeps_its_helper() {
    let world = world();
    let fold = Ask::Fold { degrees: 90 };
    let refused = world.all.act(new(), id(ON), fold).await;
    let words = "This phone didn’t fold";
    assert_eq!(refused, Err(SimulatorError::failed(words)));
    world.all.act(new(), id(ON), spot()).await.unwrap();
    assert_eq!(world.helpers(ON).len(), 1);
}

const fn dark() -> Look {
    Look {
        appearance: Some(Appearance::Dark),
        text_size: None,
    }
}

#[tokio::test]
async fn spec_sim_022_a_phone_is_dark_or_light_and_its_text_large_or_small() {
    let world = world();
    let seen = world.all.look(&id(ON)).await.unwrap();
    let new_phone = Look {
        appearance: Some(Appearance::Light),
        text_size: TextSize::parse("large"),
    };
    assert_eq!(seen, new_phone);
    world.all.set_look(new(), id(ON), dark()).await.unwrap();
    for size in TextSize::all() {
        let look = Look {
            appearance: None,
            text_size: Some(size),
        };
        world.all.set_look(new(), id(ON), look).await.unwrap();
        let both = Look {
            text_size: Some(size),
            ..dark()
        };
        assert_eq!(world.all.look(&id(ON)).await, Ok(both));
    }
}

#[tokio::test]
async fn spec_sim_022_a_look_asked_again_is_set_once() {
    let world = world();
    for _ in 0..2 {
        let again = world.all.set_look(asked("one", "person"), id(ON), dark());
        again.await.unwrap();
    }
    assert_eq!(world.asked(&format!("simctl ui {ON} appearance dark")), 1);
}

#[tokio::test]
async fn spec_sim_022_one_that_is_off_or_fails_says_so_and_a_part_it_does_not_know_is_left_out() {
    let world = world_with(
        json!({
            "devices": { "com.apple.CoreSimulator.SimRuntime.iOS-26-2": [
                { "udid": ON, "name": "iPhone 17", "state": "Booted", "isAvailable": true },
                { "udid": OFF, "name": "iPhone 17", "state": "Shutdown", "isAvailable": true },
            ]},
            "looks": { ON: { "appearance": "unsupported", "content_size": "extra-Small" } },
            "noLook": "large",
        }),
        Some(stand_in("xcrun.mjs")),
        stand_in("serve-sim"),
    );
    let seen = world.all.look(&id(ON)).await.unwrap();
    assert_eq!(seen.appearance, None);
    assert_eq!(seen.text_size, TextSize::parse("extra-small"));
    let off = world.all.set_look(new(), id(OFF), dark()).await;
    assert_eq!(off, Err(SimulatorError::Off));
    assert_eq!(world.all.look(&id(OFF)).await, Err(SimulatorError::Off));
    let large = Look {
        text_size: TextSize::parse("large"),
        appearance: None,
    };
    let failed = "Could not change the look";
    let refused = world.all.set_look(new(), id(ON), large).await;
    assert_eq!(refused, Err(SimulatorError::failed(failed)));
    let both = Look {
        text_size: large.text_size,
        ..dark()
    };
    let half = world.all.set_look(new(), id(ON), both).await;
    assert_eq!(half, Err(SimulatorError::perhaps(failed)));
}

#[tokio::test]
async fn spec_sim_021_each_simulator_says_which_model_it_is_and_the_shape_of_its_screen() {
    let world = world_with(
        json!({ "devices": { "com.apple.CoreSimulator.SimRuntime.iOS-27-1": [
            of_model(ON, "iPhone-Duo"),
            of_model(OFF, "iPhone-17"),
            of_model(WATCH, "iPhone-Unknown"),
        ]}}),
        Some(stand_in("xcrun.mjs")),
        stand_in("serve-sim"),
    );
    let model = |name: &str, width, height, folds| {
        Some(Model {
            name: name.to_owned(),
            width,
            height,
            folds,
        })
    };
    for _ in 0..2 {
        let listed = world.all.list().await.unwrap().simulators;
        let found = |of: &str| listed.iter().find(|each| each.id == id(of)).unwrap();
        assert_eq!(found(ON).model, model("iPhone Duo", 1_398, 2_034, true));
        assert_eq!(found(OFF).model, model("iPhone 17", 1_206, 2_622, false));
        assert_eq!(found(WATCH).model, None);
    }
    assert_eq!(world.asked("simctl list devicetypes"), 1);
}

#[tokio::test]
async fn spec_sim_006_a_phone_that_folds_is_touched_once_it_says_how_far_it_is_open() {
    for (model, looks) in [("iPhone-Duo", 4), ("iPhone-17", 1)] {
        let mut phone = of_model(ON, model);
        phone["state"] = json!("Booted");
        let world = world_with(
            json!({ "devices": { "com.apple.CoreSimulator.SimRuntime.iOS-27-1": [phone] } }),
            Some(stand_in("xcrun.mjs")),
            stand_in("serve-sim"),
        );
        world.shows(json!({ "folds": true, "unsure": 2, "looks": true }));
        world.all.act(new(), id(ON), spot()).await.unwrap();
        let done = world.done(ON);
        let asked = done.iter().filter(|line| line["looked"] == true).count();
        assert_eq!(asked, looks, "{model}");
    }
}

#[tokio::test]
async fn spec_sim_019_a_repair_makes_touches_work_again() {
    let world = world();
    world.shows(json!({ "shadowed": true }));
    let refused = world.all.act(new(), id(ON), spot()).await;
    assert_eq!(
        refused,
        Err(SimulatorError::TouchOff {
            perhaps_done: false
        })
    );
    world
        .all
        .repair(asked("one", "person"), id(ON))
        .await
        .unwrap();
    world.all.act(new(), id(ON), spot()).await.unwrap();
    assert_eq!(world.helpers(ON).len(), 2);
    let repair = |end| Repair {
        simulator: id(ON),
        end,
        request: asked("one", "person"),
    };
    assert_eq!(world.asked(&format!("simctl spawn {ON} launchctl list")), 6);
    let kept = world.audit.repairs.lock().unwrap().clone();
    assert_eq!(kept, [repair(None), repair(Some(PowerEnd::Done))]);
}

#[tokio::test]
async fn spec_sim_019_a_repair_with_nothing_to_repair_only_sees_that_the_helper_answers() {
    let world = world();
    world.all.repair(new(), id(ON)).await.unwrap();
    assert_eq!(world.helpers(ON).len(), 1);
    world.all.act(new(), id(ON), spot()).await.unwrap();
    world.all.repair(new(), id(ON)).await.unwrap();
    world.all.act(new(), id(ON), spot()).await.unwrap();
    assert_eq!(world.helpers(ON).len(), 1);
}

#[tokio::test]
async fn spec_sim_019_a_repair_says_so_when_touch_is_switched_off_again_at_once() {
    let world = world();
    world.shows(json!({ "shadowed": true }));
    world.change(|devices| devices["takenAgain"] = json!(true));
    let taken = world.all.repair(new(), id(ON)).await;
    assert_eq!(taken, Err(SimulatorError::TouchOff { perhaps_done: true }));
    let kept = world.audit.repairs.lock().unwrap().clone();
    let end = PowerEnd::Failed(SimulatorError::TouchOff { perhaps_done: true });
    assert_eq!(kept.last().unwrap().end, Some(end));
}

#[tokio::test]
async fn spec_sim_019_a_repair_that_cannot_be_checked_may_have_been_done_and_is_not_done_again() {
    let world = world();
    world.shows(json!({ "shadowed": true }));
    world.change(|devices| devices["lostAfter"] = json!(true));
    for _ in 0..2 {
        let unsure = world.all.repair(asked("one", "person"), id(ON)).await;
        let words = "The phone said nothing.";
        assert_eq!(unsure, Err(SimulatorError::perhaps(words)));
    }
    let restarted = format!("simctl spawn {ON} launchctl kickstart");
    assert_eq!(world.asked(&restarted), 1);
}

#[tokio::test]
async fn spec_sim_023_touch_that_is_switched_off_goes_on_by_nessas_own_hand() {
    let world = world();
    world.change(|devices| devices["hand"] = json!(true));
    world.all.act(new(), id(ON), spot()).await.unwrap();
    world.shows(json!({ "shadowed": true }));
    world.all.act(new(), id(ON), spot()).await.unwrap();
    world.all.repair(new(), id(ON)).await.unwrap();
    world.all.act(new(), id(ON), spot()).await.unwrap();
    assert_eq!(world.helpers(ON).len(), 1);
    assert_eq!(world.asked(&format!("simctl spawn {ON} launchctl")), 0);
    assert!(world.audit.repairs.lock().unwrap().is_empty());
    let by_hand = world
        .done(ON)
        .iter()
        .filter(|line| line.get("hand").is_some())
        .count();
    assert_eq!(by_hand, 4);
    world.all.stop(new(), id(ON)).await.unwrap();
    world.all.start(new(), id(ON)).await.unwrap();
    world.all.act(new(), id(ON), spot()).await.unwrap();
    assert_eq!(world.helpers(ON).len(), 2);
    assert_eq!(world.asked("--sdk iphonesimulator clang"), 1);
}

#[tokio::test]
async fn spec_sim_023_a_phone_that_refuses_the_hand_is_repaired_as_before() {
    let world = world();
    world.change(|devices| devices["hand"] = json!("ERROR this iOS took no touch screen"));
    world.shows(json!({ "shadowed": true }));
    world.all.repair(new(), id(ON)).await.unwrap();
    world.all.act(new(), id(ON), spot()).await.unwrap();
    let restarted = format!("simctl spawn {ON} launchctl kickstart");
    assert_eq!(world.asked(&restarted), 1);
}

#[tokio::test]
async fn spec_sim_019_a_repair_replaces_a_helper_that_no_longer_answers() {
    let world = world();
    world.all.act(new(), id(ON), spot()).await.unwrap();
    let [helper] = world.helpers(ON)[..] else {
        panic!("one helper");
    };
    world.shows(json!({ "deaf": helper }));
    world.all.repair(new(), id(ON)).await.unwrap();
    assert_eq!(world.helpers(ON).len(), 2);
}

#[tokio::test]
async fn spec_sim_019_a_helper_that_refused_is_replaced_once_touch_is_on_again() {
    let world = world();
    world.shows(json!({ "shadowed": true }));
    world.all.act(new(), id(ON), spot()).await.unwrap_err();
    world.shows(json!({}));
    world.all.repair(new(), id(ON)).await.unwrap();
    world.all.repair(new(), id(ON)).await.unwrap();
    assert_eq!(world.helpers(ON).len(), 2);
}

#[tokio::test]
async fn spec_sim_019_a_stop_cuts_a_repair_and_a_phone_turned_on_anew_needs_none() {
    let world = world();
    world.shows(json!({ "shadowed": true }));
    world.change(|devices| devices["kickHangs"] = json!(true));
    let restarted = format!("simctl spawn {ON} launchctl kickstart");
    let stopped = async {
        while world.asked(&restarted) == 0 {
            sleep(Duration::from_millis(20)).await;
        }
        world.all.stop(new(), id(ON)).await
    };
    let (cut, stopped) = tokio::join!(world.all.repair(new(), id(ON)), stopped);
    let error = SimulatorError::Stopped { perhaps_done: true };
    assert_eq!((cut, stopped), (Err(error.clone()), Ok(())));
    let kept = world.audit.repairs.lock().unwrap().clone();
    assert_eq!(kept.last().unwrap().end, Some(PowerEnd::Failed(error)));
    world.shows(json!({}));
    world.all.start(new(), id(ON)).await.unwrap();
    world.all.repair(new(), id(ON)).await.unwrap();
    assert_eq!(world.asked(&restarted), 1);
    assert_eq!(world.audit.repairs.lock().unwrap().len(), kept.len());
}

#[tokio::test]
async fn spec_sim_019_a_failed_repair_is_forgotten_once_the_phone_was_seen_off() {
    let world = world();
    world.shows(json!({ "shadowed": true }));
    world.change(|devices| devices["kickFails"] = json!(true));
    world.all.repair(new(), id(ON)).await.unwrap_err();
    world.shows(json!({}));
    world.set_power("Shutdown");
    let off = world.all.repair(new(), id(ON)).await;
    assert_eq!(off, Err(SimulatorError::Off));
    world.set_power("Booted");
    world.all.repair(new(), id(ON)).await.unwrap();
    let restarted = format!("simctl spawn {ON} launchctl kickstart");
    assert_eq!(world.asked(&restarted), 1);
}

#[tokio::test]
async fn spec_sim_019_a_repair_asked_again_is_done_once() {
    let world = world();
    world.shows(json!({ "shadowed": true }));
    let repair = || world.all.repair(asked("one", "person"), id(ON));
    let (first, again) = tokio::join!(repair(), repair());
    assert_eq!((first, again), (Ok(()), Ok(())));
    repair().await.unwrap();
    let restarted = format!("simctl spawn {ON} launchctl kickstart");
    assert_eq!(world.asked(&restarted), 1);
}

#[tokio::test]
async fn spec_sim_019_a_repair_that_fails_or_has_nothing_to_repair_says_so() {
    let world = world();
    let off = world.all.repair(new(), id(OFF)).await;
    assert_eq!(off, Err(SimulatorError::Off));
    assert!(world.audit.repairs.lock().unwrap().is_empty());
    world.all.act(new(), id(ON), spot()).await.unwrap();
    world.all.repair(new(), id(ON)).await.unwrap();
    assert_eq!(world.asked(&format!("simctl spawn {ON} launchctl")), 0);
    assert!(world.audit.repairs.lock().unwrap().is_empty());
    world.shows(json!({ "shadowed": true }));
    world.change(|devices| devices["kickFails"] = json!(true));
    let failed = world.all.repair(new(), id(ON)).await.unwrap_err();
    assert!(matches!(failed, SimulatorError::Failed { .. }));
    let kept = world.audit.repairs.lock().unwrap().clone();
    assert_eq!(kept.last().unwrap().end, Some(PowerEnd::Failed(failed)));
    world.change(|devices| devices["kickFails"] = json!(false));
    world.all.repair(new(), id(ON)).await.unwrap();
    world.all.act(new(), id(ON), spot()).await.unwrap();
}

#[tokio::test]
async fn spec_sim_009_a_helper_that_fails_three_times_in_a_row_is_replaced() {
    let world = world();
    let tap = || world.all.act(new(), id(ON), spot());
    for fails in [2, 2, 3] {
        world.shows(json!({}));
        tap().await.unwrap();
        assert_eq!(world.helpers(ON).len(), 1);
        world.shows(json!({ "refuses": "begin" }));
        for _ in 0..fails {
            tap().await.unwrap_err();
        }
    }
    world.shows(json!({}));
    tap().await.unwrap();
    assert_eq!(world.helpers(ON).len(), 2);
}

#[tokio::test]
async fn spec_sim_003_a_phone_with_two_screens_is_ready_too() {
    let world = world();
    world.change(|devices| devices["twoScreens"] = json!(true));
    let began = clock::now();
    world.all.start(new(), id(OFF)).await.unwrap();
    assert!(clock::now() - began < START_SCREEN_TIME);
    assert_eq!(world.asked("simctl io "), 2);
}

fn no_phones(with: Value) -> Value {
    let mut devices = json!({ "devices": {} });
    let all = devices.as_object_mut().unwrap();
    all.extend(with.as_object().unwrap().clone());
    devices
}

fn world_without_phones(with: Value) -> World {
    let xcrun = Some(stand_in("xcrun.mjs"));
    world_with(no_phones(with), xcrun, stand_in("serve-sim"))
}

fn ios(version: &str) -> Value {
    let model = |id: &str| json!({ "identifier": id, "name": id, "productFamily": "iPhone" });
    json!({
        "identifier": format!("com.apple.CoreSimulator.SimRuntime.iOS-{version}"),
        "isAvailable": true,
        "supportedDeviceTypes": [model("iPhone-16"), model("iPhone-17"), model("iPhone-17-Pro-Max")],
    })
}

async fn missing(world: &World) -> Option<Missing> {
    world.all.list().await.unwrap().missing
}

#[tokio::test]
async fn spec_simsetup_001_what_xcode_lacks_is_named_in_order() {
    let unavailable = json!({ "identifier": "com.apple.CoreSimulator.SimRuntime.iOS-26-2" });
    for (with, first) in [
        (json!({ "notAgreedTo": true }), Missing::XcodeOpened),
        (json!({ "neverOpened": true }), Missing::XcodeOpened),
        (
            json!({ "neverOpened": true, "listFails": true }),
            Missing::XcodeOpened,
        ),
        (json!({}), Missing::System),
        (json!({ "runtimes": [unavailable] }), Missing::System),
        (json!({ "runtimes": [ios("26-2")] }), Missing::Phone),
    ] {
        let world = world_without_phones(with.clone());
        assert_eq!(missing(&world).await, Some(first), "{with}");
    }
    let broken = world_without_phones(json!({ "listFails": true }));
    let words = "CoreSimulatorService connection became invalid";
    let failed = broken.all.list().await.unwrap_err();
    assert_eq!(failed, SimulatorError::failed(words));
}

#[tokio::test]
async fn spec_simsetup_001_002_without_an_xcode_the_mac_is_looked_at_and_no_program_is_run() {
    let tools = tempfile::tempdir().unwrap();
    for (macos, has_apple_silicon, first) in [
        ("26.5.9", true, Missing::Macos),
        ("15.7", true, Missing::Macos),
        ("26.6", true, Missing::Xcode),
        ("26.6.1", true, Missing::Xcode),
        ("27.0", true, Missing::Xcode),
        ("unknown", true, Missing::Xcode),
        ("27.0", false, Missing::Silicon),
    ] {
        let mac = OnMac {
            xcodes: vec![tools.path().to_owned(), "/no/such/Xcode".into()],
            macos,
            has_apple_silicon,
            ..a_mac()
        };
        let xcrun = Some(stand_in("xcrun.mjs"));
        let sim = stand_in("serve-sim");
        let world = world_on(usual(), xcrun, sim, "node", POWER_TIME, mac);
        assert_eq!(missing(&world).await, Some(first), "{macos}");
        assert_eq!(world.asked(""), 0);
    }
}

#[tokio::test]
async fn spec_simsetup_001_002_the_first_xcode_that_can_run_simulators_is_used() {
    let all = tempfile::tempdir().unwrap();
    let at = |name: &str| all.path().canonicalize().unwrap().join(name);
    for name in ["tools", "chosen", "other"] {
        fs::create_dir_all(at(name).join("usr/bin")).unwrap();
    }
    for name in ["chosen", "other"] {
        fs::write(at(name).join("usr/bin/simctl"), "").unwrap();
    }
    let mac = OnMac {
        xcodes: ["tools", "chosen", "other"].map(at).to_vec(),
        macos: "15.0",
        has_apple_silicon: false,
        ..a_mac()
    };
    let xcrun = Some(stand_in("xcrun.mjs"));
    let sim = stand_in("serve-sim");
    let world = world_on(usual(), xcrun, sim, "node", POWER_TIME, mac);
    assert_eq!(missing(&world).await, None);
    world.all.screen(&id(ON)).await.unwrap();
    let told = fs::read_to_string(world.folder.path().join("xcode.log")).unwrap();
    let chosen = at("chosen");
    assert!(told.lines().count() > 2);
    assert!(told.lines().all(|told| Path::new(told) == chosen), "{told}");
}

#[tokio::test]
async fn spec_simsetup_003_004_007_ios_and_then_a_phone_are_installed() {
    let world = world_without_phones(json!({ "downloadMs": 400 }));
    let listed = world.all.list().await.unwrap();
    assert_eq!(listed.missing, Some(Missing::System));
    assert!(listed.free_bytes.is_some_and(|free| free > 0));
    world.all.install(new(), Part::System).await.unwrap();
    let running = |percent| {
        Some(Install::Running {
            part: Part::System,
            percent,
        })
    };
    let mut told = Vec::new();
    while let Some(install) = world.all.list().await.unwrap().install {
        told.push(Some(install));
        sleep(Duration::from_millis(5)).await;
    }
    told.dedup();
    assert!(told.contains(&running(Some(12))), "{told:?}");
    let listed = world.all.list().await.unwrap();
    assert_eq!(
        (listed.missing, listed.free_bytes),
        (Some(Missing::Phone), None)
    );
    world.all.install(new(), Part::Phone).await.unwrap();
    while world.all.list().await.unwrap().install.is_some() {
        sleep(Duration::from_millis(5)).await;
    }
    let listed = world.all.list().await.unwrap();
    assert_eq!((listed.missing, listed.install), (None, None));
    let names: Vec<_> = listed
        .simulators
        .iter()
        .map(|each| each.name.as_str())
        .collect();
    assert_eq!(names, ["iPhone 17"]);
    let done = Some(InstallEnd::Done);
    let kept = world.audit.installs.lock().unwrap().clone();
    assert_eq!(kept, [None, done.clone(), None, done]);
}

#[tokio::test]
async fn spec_simsetup_004_a_download_that_fails_says_what_apple_said() {
    let world = world_without_phones(json!({ "noDownload": true }));
    world.all.install(new(), Part::System).await.unwrap();
    let failed = loop {
        match world.all.list().await.unwrap().install {
            Some(Install::Failed { part, reason }) => break (part, reason),
            _ => sleep(Duration::from_millis(5)).await,
        }
    };
    let reason = "iOS 26.2 is not available for download.".to_owned();
    assert_eq!(failed, (Part::System, reason));
}

#[tokio::test]
async fn spec_simsetup_005_a_cancel_ends_apples_program() {
    let world = world_without_phones(json!({ "downloadMs": 60_000 }));
    world.all.install(new(), Part::System).await.unwrap();
    let log = world.folder.path().join("download.log");
    let pid = || fs::read_to_string(&log).unwrap_or_default().trim().parse();
    until(|| pid().is_ok()).await;
    let pid = pid().unwrap();
    assert!(runs(pid));
    world.all.cancel_install(new()).await.unwrap();
    until(|| !runs(pid)).await;
    let listed = world.all.list().await.unwrap();
    assert_eq!(
        (listed.missing, listed.install),
        (Some(Missing::System), None)
    );
}

#[tokio::test]
async fn spec_simsetup_005_a_cancel_that_comes_at_once_ends_apples_program() {
    let world = world_without_phones(json!({ "downloadMs": 60_000 }));
    world.all.install(new(), Part::System).await.unwrap();
    world.all.cancel_install(new()).await.unwrap();
    let ended = world.audit.installs.lock().unwrap().last().cloned();
    assert!(matches!(ended, Some(Some(InstallEnd::Cancelled(_)))));
}

#[tokio::test]
async fn spec_simsetup_005_a_cancel_before_the_shell_has_answered_starts_no_program() {
    for answers_with_the_cancel in [false, true] {
        let programs = tempfile::tempdir().unwrap();
        let xcrun = programs.path().join("xcrun");
        std::os::unix::fs::symlink(stand_in("xcrun.mjs"), &xcrun).unwrap();
        let world = world_with(no_phones(json!({})), Some(xcrun.clone()), "/none".into());
        world.audit.captures_again.store(true, Ordering::Relaxed);
        world.all.install(new(), Part::System).await.unwrap();
        until(|| world.audit.is_captured.receiver_count() == 1).await;
        fs::remove_file(&xcrun).unwrap();
        let (cancelled, ()) = soon(async {
            tokio::join!(world.all.cancel_install(new()), async {
                if answers_with_the_cancel {
                    world.audit.is_captured.send_replace(true);
                }
            })
        })
        .await;
        cancelled.unwrap();
        let ended = world.audit.installs.lock().unwrap().last().cloned();
        assert!(
            matches!(ended, Some(Some(InstallEnd::Cancelled(_)))),
            "{ended:?}"
        );
    }
}

#[tokio::test]
async fn spec_simsetup_007_a_phone_is_made_for_the_newest_ios() {
    let world = world_without_phones(json!({
        "runtimes": [ios("18-5"), ios("26-2"), ios("26-1")]
    }));
    world.all.install(new(), Part::Phone).await.unwrap();
    while world.all.list().await.unwrap().install.is_some() {
        sleep(Duration::from_millis(5)).await;
    }
    let listed = world.all.list().await.unwrap();
    let systems: Vec<_> = listed
        .simulators
        .iter()
        .map(|each| each.system.to_string())
        .collect();
    assert_eq!(systems, ["iOS 26.2"]);
}

#[tokio::test]
async fn spec_simsetup_004_a_phone_that_took_too_long_is_not_told_as_made() {
    let world = world_without_phones(json!({
        "runtimes": [ios("26-2")],
        "createMs": 60_000
    }));
    world.all.install(new(), Part::Phone).await.unwrap();
    until(|| world.asked("simctl create") == 1).await;
    while world.all.list().await.unwrap().simulators.is_empty() {
        sleep(Duration::from_millis(5)).await;
    }
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(31)).await;
    tokio::time::resume();
    until(|| world.audit.installs.lock().unwrap().len() == 2).await;
    let ended = world.audit.installs.lock().unwrap()[1].clone();
    let failed = matches!(&ended, Some(InstallEnd::Failed(why)) if why.contains("in time"));
    assert!(failed, "{ended:?}");
    let listed = world.all.list().await.unwrap();
    assert_eq!((listed.missing, listed.install), (None, None));
}

struct Stalls {
    asked: Arc<AtomicUsize>,
    until: Arc<tokio::sync::Mutex<()>>,
}

impl ArchiveSource for Stalls {
    fn download(&self, _: &str, _: u64, _: &mut StagedArchive) -> Result<(), SourceFailure> {
        self.asked.fetch_add(1, Ordering::Relaxed);
        drop(self.until.blocking_lock());
        Ok(())
    }
}

#[tokio::test]
async fn spec_simsetup_005_a_cancel_does_not_wait_for_a_network_that_stalls() {
    let (asked, until_told) = (
        Arc::new(AtomicUsize::new(0)),
        Arc::new(tokio::sync::Mutex::new(())),
    );
    let stalled = until_told.lock().await;
    let (counted, waits) = (asked.clone(), until_told.clone());
    let archives: MakeArchives = Arc::new(move || {
        Some(Box::new(Stalls {
            asked: counted.clone(),
            until: waits.clone(),
        }))
    });
    let mac = OnMac {
        archives: Some(archives),
        ..a_mac()
    };
    let xcrun = Some(stand_in("xcrun.mjs"));
    let world = world_on(usual(), xcrun, "/none".into(), "node", POWER_TIME, mac);
    for count in 1..=2 {
        world.all.install(new(), Part::Helper).await.unwrap();
        until(|| asked.load(Ordering::Relaxed) == count).await;
        world.all.cancel_install(new()).await.unwrap();
        let ended = world.audit.installs.lock().unwrap().last().cloned();
        assert!(matches!(ended, Some(Some(InstallEnd::Cancelled(_)))));
    }
    drop(stalled);
    let folder = world.folder.path().join("simulators");
    let left = || fs::read_dir(folder.join("installing")).unwrap().count();
    until(|| left() == 0).await;
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
}

#[tokio::test]
async fn spec_simsetup_006_a_serve_sim_of_ones_own_is_left_alone() {
    let own = tempfile::tempdir().unwrap();
    fs::write(own.path().join("mine"), "").unwrap();
    let xcrun = Some(stand_in("xcrun.mjs"));
    let world = world_with(usual(), xcrun, own.path().to_owned());
    world.all.install(new(), Part::Helper).await.unwrap();
    let failed = || {
        let installs = world.audit.installs.lock().unwrap();
        matches!(installs.last(), Some(Some(InstallEnd::Failed(_))))
    };
    until(failed).await;
    assert!(own.path().join("mine").is_file());
}

#[tokio::test]
async fn spec_sim_017_a_picture_is_a_jpeg_of_the_screen_as_it_is_now() {
    let world = world();
    let picture = world.all.picture(&id(ON), 60_000).await.unwrap();
    assert_eq!(picture.len(), 60_000);
    assert_eq!(picture[..3], [0xff, 0xd8, 0xff]);
    assert_eq!(world.asked("simctl io"), 1);
    assert_eq!(
        world.asked("sips -s format jpeg -s formatOptions 60 -Z 1000"),
        1
    );
    world.change(|devices| devices["picturesFail"] = json!(2));
    let failed = world.all.picture(&id(ON), 60_000).await;
    let words = "Unable to take a picture";
    assert_eq!(failed, Err(SimulatorError::failed(words)));
}

#[tokio::test]
async fn spec_sim_017_a_picture_that_is_too_large_is_made_smaller_until_it_fits() {
    let world = world();
    for (most, side, quality) in [(59_999, 1000, 35), (30_000, 800, 35), (27_999, 600, 25)] {
        let picture = world.all.picture(&id(ON), most).await.unwrap();
        assert_eq!(picture.len(), side * quality);
    }
    let large = world.all.picture(&id(ON), 14_999).await;
    let words = "The picture of its screen is too large";
    assert_eq!(large, Err(SimulatorError::failed(words)));
}

#[tokio::test]
async fn spec_sim_017_a_simulator_that_is_off_has_no_picture() {
    let world = world();
    let refused = world.all.picture(&id(OFF), 60_000).await;
    assert_eq!(refused, Err(SimulatorError::Off));
    assert_eq!(world.asked("simctl io"), 0);
}
