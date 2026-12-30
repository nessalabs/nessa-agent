use nessa_eval_control::{
    agent_environment, before_statement, flag, read_clock, read_faults, start, Ack, Flag, FEATURES,
};
use nessa_timer::clock::{os, sim};
use std::{fs, io::Write, path::Path, sync::Mutex, time::Duration};

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

const SOON: Duration = Duration::from_secs(5);

fn ack(folder: &Path, process: &str) -> Option<Ack> {
    let text = fs::read_to_string(folder.join("seen").join(format!("{process}.json"))).ok()?;
    serde_json::from_str(&text).ok()
}

fn wait_for(folder: &Path, process: &str, done: impl Fn(&Ack) -> bool) -> Ack {
    let started = os::now();
    loop {
        if let Some(ack) = ack(folder, process).filter(|ack| done(ack)) {
            return ack;
        }
        assert!(
            started.elapsed() < SOON,
            "no acknowledgement came: {:?}",
            ack(folder, process)
        );
        os::sleep(Duration::from_millis(5));
    }
}

fn append(folder: &Path, text: &str) {
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join("clock.jsonl"))
        .expect("clock.jsonl");
    file.write_all(text.as_bytes()).expect("append");
}

fn line(seq: u64, mono: Duration, wall: Duration) -> String {
    format!(
        "{{\"seq\":{seq},\"kind\":\"monotonic\",\"byMs\":0,\"monoMs\":{},\"wallMs\":{}}}\n",
        mono.as_millis(),
        wall.as_millis()
    )
}

#[test]
fn warps_written_before_start_are_applied_and_acknowledged_before_it_returns() {
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = tempfile::tempdir().expect("folder");
    let base = sim::offsets();
    let ahead = base.monotonic + Duration::from_secs(7200);
    append(folder.path(), &line(1, ahead, base.wall));
    let running = start(folder.path(), "gateway").expect("start");
    assert!(sim::offsets().monotonic >= ahead);
    assert_eq!(sim::offsets().wall, base.wall);
    let seen = ack(folder.path(), "gateway").expect("acknowledged at start");
    assert_eq!(seen.pid, std::process::id());
    assert_eq!(seen.clock, 1);
    assert_eq!(
        seen.features,
        [
            "sim-clock",
            "slow-store",
            "flags",
            "login-shell",
            "model-choices",
            "catalog-agents",
            "key-store"
        ]
    );
    assert!(start(folder.path(), "again").is_err());
    let environment = agent_environment();
    assert_eq!(environment.len(), 2);
    assert!(environment
        .iter()
        .all(|(_, value)| Path::new(value) == folder.path()));
    drop(running);
    assert!(agent_environment().is_empty());
}

#[test]
fn a_line_being_written_waits_and_a_late_line_never_moves_back() {
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = tempfile::tempdir().expect("folder");
    let base = sim::offsets();
    let _running = start(folder.path(), "gateway").expect("start");
    let first = base.monotonic + Duration::from_secs(60);
    let half = line(1, first, base.wall + Duration::from_secs(60));
    append(folder.path(), &half[..half.len() / 2]);
    os::sleep(Duration::from_millis(60));
    assert_eq!(ack(folder.path(), "gateway").expect("ack").clock, 0);
    append(folder.path(), &half[half.len() / 2..]);
    wait_for(folder.path(), "gateway", |ack| ack.clock == 1);
    assert!(sim::offsets().monotonic >= first);
    assert!(sim::offsets().wall >= base.wall + Duration::from_secs(60));
    append(
        folder.path(),
        &line(3, first + Duration::from_secs(60), base.wall),
    );
    append(folder.path(), &line(2, base.monotonic, base.wall));
    wait_for(folder.path(), "gateway", |ack| ack.clock == 3);
    assert!(sim::offsets().monotonic >= first + Duration::from_secs(60));
    assert!(sim::offsets().wall >= base.wall + Duration::from_secs(60));
    append(folder.path(), "not json\n");
    let refused = wait_for(folder.path(), "gateway", |ack| !ack.refused.is_empty());
    assert!(refused.refused[0].starts_with("clock.jsonl line 4"));
}

#[test]
fn spec_evalworld_010_unknown_flag_refused() {
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = tempfile::tempdir().expect("folder");
    assert!(!flag(Flag::StoreFenceOff));
    let _running = start(folder.path(), "gateway").expect("start");
    assert!(!flag(Flag::StoreFenceOff));
    fs::write(
        folder.path().join("faults.json"),
        r#"{"seq":1,"slowStore":{"seed":3,"maxMs":40},"flags":["store-fence-off","no-such-guard"],"frames":{"delayMs":[0,40]}}"#,
    )
    .expect("faults");
    let seen = wait_for(folder.path(), "gateway", |ack| ack.faults == 1);
    assert_eq!(seen.refused, ["flag no-such-guard"]);
    assert!(!flag(Flag::StoreFenceOff));
    let waited = os::now();
    for _ in 0..20 {
        before_statement();
    }
    assert!(waited.elapsed() < Duration::from_millis(40));
    fs::write(
        folder.path().join("faults.json"),
        r#"{"seq":2,"flags":["store-fence-off"]}"#,
    )
    .expect("faults");
    let seen = wait_for(folder.path(), "gateway", |ack| ack.faults == 2);
    assert!(seen.refused.is_empty());
    assert!(flag(Flag::StoreFenceOff));
    fs::write(
        folder.path().join("faults.json"),
        r#"{"seq":3,"slowStore":{"seed":3,"maxMs":40},"flags":["store-fence-off","typo"]}"#,
    )
    .expect("faults");
    let seen = wait_for(folder.path(), "gateway", |ack| ack.faults == 3);
    assert_eq!(seen.refused, ["flag typo"]);
    assert!(flag(Flag::StoreFenceOff));
    let waited = os::now();
    for _ in 0..20 {
        before_statement();
    }
    assert!(waited.elapsed() < Duration::from_millis(40));
    fs::write(
        folder.path().join("faults.json"),
        r#"{"seq":4,"slowStore":{"seed":3,"maxMs":40}}"#,
    )
    .expect("faults");
    let seen = wait_for(folder.path(), "gateway", |ack| ack.faults == 4);
    assert!(seen.refused.is_empty());
    let waited = os::now();
    for _ in 0..20 {
        before_statement();
    }
    assert!(waited.elapsed() > Duration::from_millis(40));
    fs::write(folder.path().join("faults.json"), r#"{"seq":5}"#).expect("faults");
    let seen = wait_for(folder.path(), "gateway", |ack| ack.faults == 5);
    assert!(seen.refused.is_empty());
    assert!(!flag(Flag::StoreFenceOff));
    let waited = os::now();
    for _ in 0..20 {
        before_statement();
    }
    assert!(waited.elapsed() < Duration::from_millis(40));
}

#[test]
fn faults_created_after_startup_with_default_seq_zero_applies() {
    let _turn = ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let folder = tempfile::tempdir().expect("folder");
    let _running = start(folder.path(), "gateway").expect("start");
    assert!(!flag(Flag::StoreFenceOff));
    fs::write(
        folder.path().join("faults.json"),
        r#"{"flags":["store-fence-off"]}"#,
    )
    .expect("faults");
    let deadline = os::now() + Duration::from_secs(2);
    while !flag(Flag::StoreFenceOff) && os::now() < deadline {
        os::sleep(Duration::from_millis(10));
    }
    assert!(flag(Flag::StoreFenceOff));
}

#[test]
fn the_readers_parse_what_the_world_writes() {
    let (newest, refused) = read_clock(
        "{\"seq\":2,\"kind\":\"wall\",\"byMs\":5,\"monoMs\":9,\"wallMs\":5}\n{\"seq\":1,\"kind\":\"monotonic\",\"byMs\":4,\"monoMs\":4,\"wallMs\":0}\n{\"seq\":3,",
    );
    let newest = newest.expect("a line");
    assert_eq!((newest.seq, newest.mono_ms, newest.wall_ms), (2, 9, 5));
    assert!(refused.is_empty());
    assert_eq!(read_clock("").0, None);
    let faults =
        read_faults(r#"{"seq":4,"jitter":{"seed":1,"maxMs":20},"flags":[]}"#).expect("faults");
    assert_eq!(faults.seq, 4);
    assert_eq!(
        faults.jitter.map(|jitter| jitter.max),
        Some(Duration::from_millis(20))
    );
    assert!(faults.slow_store.is_none());
    assert!(read_faults("{").is_err());
    assert_eq!(Flag::named("store-fence-off"), Some(Flag::StoreFenceOff));
    assert_eq!(Flag::named("store-fence"), None);
}

const WIRE: &str = include_str!("../../../verification/eval/src/control-wire.json");

#[test]
fn the_wire_table_the_world_writes_reads_back_here() {
    let wire: serde_json::Value = serde_json::from_str(WIRE).expect("wire table");
    let lines = wire["clockLines"]
        .as_array()
        .expect("clock lines")
        .iter()
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    let (newest, refused) = read_clock(&lines);
    let newest = newest.expect("a line");
    assert_eq!(
        (newest.seq, newest.mono_ms, newest.wall_ms),
        (2, 3_660_000, 60_000)
    );
    assert!(refused.is_empty());
    let faults = read_faults(&wire["faults"].to_string()).expect("faults");
    assert_eq!(faults.seq, 1);
    assert!(faults.refused.is_empty());
    assert!(faults.flags.contains(&Flag::StoreFenceOff));
    assert_eq!(
        faults.slow_store.map(|slow| slow.max),
        Some(Duration::from_millis(40))
    );
    let ack: Ack = serde_json::from_value(wire["ack"].clone()).expect("ack");
    assert_eq!(ack.features, FEATURES.map(str::to_owned));
    assert_eq!(serde_json::to_value(&ack).expect("ack"), wire["ack"]);
}
