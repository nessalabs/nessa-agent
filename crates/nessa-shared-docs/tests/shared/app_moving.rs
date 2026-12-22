use nessa_cloud_contract::{ChangePart, Person};
use nessa_shared_docs::application::{AppChange, AppMoving, Bytes, MovingProblem};
use nessa_shared_docs::infrastructure::{MovingLimits, ProcessAppMoving};
use serde::Deserialize;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;
use yrs::{Doc, Map, Transact};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct By {
    who: Person,
    agent: Option<String>,
    at_ms: u64,
}

#[derive(Deserialize)]
struct Change {
    part: ChangePart,
    plain: String,
    by: By,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Example {
    pub saved: Option<String>,
    changes: Vec<Change>,
    keeps_comments: bool,
    moved: Option<String>,
}

fn bytes(text: &str) -> Bytes {
    hex::decode(text).unwrap().into()
}

pub fn moving(limits: MovingLimits) -> ProcessAppMoving {
    let program = env!("CARGO_BIN_EXE_nessa-move-app-content");
    ProcessAppMoving::new(program.into(), limits)
}

pub fn examples() -> Vec<Example> {
    serde_json::from_str(include_str!("../../app-script/moved-copy-examples.json")).unwrap()
}

impl Example {
    pub fn changes(&self) -> Vec<(ChangePart, Bytes)> {
        let changes = self.changes.iter();
        changes.map(|one| (one.part, bytes(&one.plain))).collect()
    }
}

async fn moved(moving: &ProcessAppMoving, example: &Example) -> Result<String, MovingProblem> {
    let changes = example.changes.iter().map(|change| AppChange {
        part: change.part,
        by: change.by.who.clone(),
        agent: change.by.agent.clone(),
        at_ms: change.by.at_ms,
        plain: bytes(&change.plain),
    });
    let saved = example.saved.as_deref().map(bytes);
    let moved = moving
        .moved(saved, changes.collect(), example.keeps_comments)
        .await;
    moved.map(|moved| hex::encode(&*moved))
}

#[tokio::test]
async fn spec_shareddoc_015_same_bytes_as_the_app_script() {
    let moving = moving(MovingLimits::default());
    let examples = examples();
    assert!(examples.len() > 80);
    for (at, example) in examples.iter().enumerate() {
        let wanted = example.moved.clone();
        let wanted = wanted.ok_or(MovingProblem::SavedCopyUnreadable);
        assert_eq!(moved(&moving, example).await, wanted, "example {at}");
    }
}

#[tokio::test]
async fn spec_shareddoc_015_too_much_time_or_memory() {
    let small = [
        MovingLimits {
            time: Duration::ZERO,
            ..MovingLimits::default()
        },
        MovingLimits {
            memory_bytes: 1 << 20,
            ..MovingLimits::default()
        },
        MovingLimits {
            memory_bytes: 1 << 10,
            ..MovingLimits::default()
        },
    ];
    for limits in small {
        let moving = moving(limits);
        let answer = moved(&moving, &examples()[8]).await;
        assert_eq!(answer, Err(MovingProblem::NotMoved), "{limits:?}");
    }
}

fn many_changes() -> Vec<AppChange> {
    let doc = Doc::with_client_id(7);
    let votes = doc.get_or_insert_map("map:votes");
    let changes = (0..6).map(|change| {
        let mut now = doc.transact_mut();
        for key in 0..1_000 {
            votes.insert(&mut now, format!("{change}-{key}"), "yes");
        }
        AppChange {
            part: ChangePart::Content,
            by: Person::Account {
                account: "zoe".into(),
            },
            agent: None,
            at_ms: 1,
            plain: now.encode_update_v1().into(),
        }
    });
    changes.collect()
}

#[tokio::test]
async fn spec_shareddoc_015_memory_runs_out_at_any_moment() {
    let with = |memory_bytes| {
        moving(MovingLimits {
            memory_bytes,
            ..MovingLimits::default()
        })
    };
    let wanted = with(1 << 30).moved(None, many_changes(), true).await;
    let wanted = wanted.unwrap();
    assert!(String::from_utf8_lossy(&wanted).contains("5-999"));
    let (mut too_little, mut enough) = (0, 0);
    for megabytes in 1..25 {
        let moving = with(megabytes << 20);
        match moving.moved(None, many_changes(), true).await {
            Ok(moved) => {
                assert!(moved == wanted, "{megabytes}");
                enough += 1;
            }
            Err(problem) => {
                assert_eq!(problem, MovingProblem::NotMoved, "{megabytes}");
                too_little += 1;
            }
        }
    }
    assert!(too_little > 3 && enough > 3, "{too_little} {enough}");
}

#[tokio::test]
async fn spec_shareddoc_015_given_up_halfway() {
    let moving = moving(MovingLimits::default());
    let mut long = Example {
        saved: None,
        changes: Vec::new(),
        keeps_comments: true,
        moved: None,
    };
    for _ in 0..200 {
        long.changes
            .extend(examples().into_iter().flat_map(|one| one.changes));
    }
    let gave_up = tokio::time::timeout(Duration::from_millis(50), moved(&moving, &long)).await;
    assert!(gave_up.is_err());
    let next = tokio::time::timeout(Duration::from_secs(5), moved(&moving, &examples()[0])).await;
    assert_eq!(next.unwrap().ok(), examples()[0].moved);
}

fn alone(plain: Bytes) -> Vec<AppChange> {
    vec![AppChange {
        part: ChangePart::Action,
        by: Person::Account {
            account: "zoe".into(),
        },
        agent: None,
        at_ms: 1,
        plain,
    }]
}

fn long_list() -> Vec<AppChange> {
    let list = format!("[{}0]", "0,".repeat(12 << 20));
    alone(list.into_bytes().into())
}

#[tokio::test]
async fn spec_shareddoc_015_one_long_step_is_stopped_too() {
    let limits = MovingLimits {
        time: Duration::from_millis(400),
        memory_bytes: 1 << 40,
        ..MovingLimits::default()
    };
    let moving = moving(limits);
    let started = std::time::Instant::now();
    let answer = moving.moved(None, long_list(), true).await;
    assert_eq!(answer.err(), Some(MovingProblem::NotMoved));
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[tokio::test]
async fn spec_shareddoc_015_one_long_step_keeps_to_the_memory() {
    let limits = MovingLimits {
        memory_bytes: 64 << 20,
        ..MovingLimits::default()
    };
    let answer = moving(limits).moved(None, long_list(), true).await;
    assert_eq!(answer.err(), Some(MovingProblem::NotMoved));
}

#[tokio::test]
async fn spec_shareddoc_015_deep_content_is_only_a_change_it_cannot_read() {
    let deep = "[".repeat(4 << 20).into_bytes();
    let moving = moving(MovingLimits::default());
    let with = moving.moved(None, alone(deep.into()), true).await;
    let without = moving.moved(None, Vec::new(), true).await;
    assert_eq!(with, without);
    assert!(with.is_ok());
}

#[tokio::test]
async fn spec_shareddoc_015_a_program_that_is_not_there() {
    let moving = ProcessAppMoving::new("/not/there".into(), MovingLimits::default());
    let answer = moving.moved(None, Vec::new(), true).await;
    assert_eq!(answer.err(), Some(MovingProblem::NotMoved));
}

#[test]
fn spec_shareddoc_015_ends_when_nobody_waits() {
    let mut engine = Command::new(env!("CARGO_BIN_EXE_nessa-move-app-content"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let plain = &long_list()[0].plain;
    let head = serde_json::json!({
        "memory_bytes": 1u64 << 40,
        "saved": null,
        "changes": [{
            "part": "action",
            "by": Person::Account { account: "zoe".into() },
            "agent": null,
            "at_ms": 1,
            "length": plain.len(),
        }],
        "keeps_comments": true,
    });
    let head = head.to_string();
    let mut stdin = engine.stdin.take().unwrap();
    stdin.write_all(&(head.len() as u64).to_be_bytes()).unwrap();
    stdin.write_all(head.as_bytes()).unwrap();
    stdin.write_all(plain).unwrap();
    drop(stdin);
    assert_eq!(engine.wait().unwrap().code(), Some(6));
}

#[cfg(unix)]
fn program(folder: &tempfile::TempDir, script: &str) -> std::path::PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let program = folder.path().join("engine");
    std::fs::write(&program, format!("#!/bin/sh\n{script}")).unwrap();
    std::fs::set_permissions(&program, PermissionsExt::from_mode(0o700)).unwrap();
    program
}

#[cfg(unix)]
#[tokio::test]
async fn spec_shareddoc_015_nothing_runs_on_after_giving_up() {
    let folder = tempfile::tempdir().unwrap();
    let program = program(&folder, "echo $$ >> \"$0.log\"\nexec /bin/sleep 60\n");
    let limits = MovingLimits {
        time: Duration::from_millis(500),
        ..MovingLimits::default()
    };
    let moving = ProcessAppMoving::new(program, limits);
    let answer = moving.moved(None, Vec::new(), true).await;
    assert_eq!(answer.err(), Some(MovingProblem::NotMoved));
    let short = Duration::from_millis(250);
    let dropped = tokio::time::timeout(short, moving.moved(None, Vec::new(), true)).await;
    assert!(dropped.is_err());
    let log = std::fs::read_to_string(folder.path().join("engine.log")).unwrap();
    assert_eq!(log.lines().count(), 2);
    for engine in log.lines() {
        let found = Command::new("/bin/kill").args(["-0", engine]).output();
        assert!(!found.unwrap().status.success(), "{engine} still runs");
    }
}

#[tokio::test]
async fn spec_shareddoc_015_an_answer_nobody_could_read_back() {
    let with = |bytes: usize| {
        let doc = Doc::with_client_id(7);
        let votes = doc.get_or_insert_map("map:votes");
        let mut now = doc.transact_mut();
        votes.insert(&mut now, "zoe", "y".repeat(bytes));
        let mut change = alone(now.encode_update_v1().into());
        change[0].part = ChangePart::Content;
        change
    };
    let fits = moving(MovingLimits::default());
    let answer_bytes = fits.moved(None, with(1 << 20), true).await.unwrap().len();
    let limits = MovingLimits {
        answer_bytes,
        ..MovingLimits::default()
    };
    let moving = moving(limits);
    assert!(moving.moved(None, with(1 << 20), true).await.is_ok());
    let answer = moving.moved(None, with((1 << 20) + 1), true).await;
    assert_eq!(answer.err(), Some(MovingProblem::NotMoved));
}

#[cfg(unix)]
#[tokio::test]
async fn spec_shareddoc_015_one_app_at_a_time() {
    let folder = tempfile::tempdir().unwrap();
    let script = "echo start >> \"$0.log\"\n/bin/sleep 0.2\necho end >> \"$0.log\"\n";
    let program = program(&folder, script);
    let moving = ProcessAppMoving::new(program, MovingLimits::default());
    let both = tokio::join!(
        moving.moved(None, Vec::new(), true),
        moving.moved(None, Vec::new(), true)
    );
    drop(both);
    let log = std::fs::read_to_string(folder.path().join("engine.log")).unwrap();
    assert_eq!(log, "start\nend\nstart\nend\n");
}
