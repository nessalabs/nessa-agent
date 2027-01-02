#![cfg(unix)]

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use nessa_databases_talk::{
    Answer, Found, NotCopied, ProjectDatabases, Question, MAX_QUESTION_BYTES,
};
use nessa_gateway_databases::copying::Copying;
use nessa_gateway_databases::infrastructure::LIMITS;
use nessa_gateway_readers::infrastructure::{Limits, ProgramReader};
use nessa_gateway_readers::{NoAnswer, Reader, MOST_READERS};
use tokio::sync::watch;
use tokio::time::timeout;

fn shell(script: &str) -> ProgramReader {
    shell_within(LIMITS, script)
}

fn shell_within(limits: Limits, script: &str) -> ProgramReader {
    ProgramReader::new("/bin/sh".into(), vec!["-c".into(), script.into()], limits)
}

fn question() -> Question {
    Question::Find {
        folder: "/project".into(),
    }
}

async fn told(reader: ProgramReader) -> Result<Answer, NoAnswer> {
    let (_going, stop) = watch::channel(false);
    reader.read(&question(), stop).await
}

const NONE: &str = r#"{"answer":"found","databases":[],"hasMore":false}"#;

#[tokio::test]
async fn a_program_gets_the_question_and_nothing_else() {
    let script = format!(
        r#"case "$NESSA_DATABASE_QUESTION" in *'"folder":"/project"'*) ;; *) exit 1;; esac
           test -z "$HOME$USER$CARGO" || exit 1
           printf '%s' '{NONE}'; echo noise >&2"#
    );
    let found = Found {
        databases: Vec::new(),
        has_more: false,
    };
    assert_eq!(told(shell(&script)).await, Ok(Answer::Found { found }));
}

#[tokio::test]
async fn spec_database_004_crash_flood_and_nonsense() {
    for script in [
        "kill -SEGV $$",
        &format!("printf '%s' '{NONE}'; exit 3"),
        "head -c 3000000 /dev/zero",
        &format!("head -c 3000000 /dev/zero | tr '\\0' ' '; printf '%s' '{NONE}'"),
        "echo hello",
        "true",
    ] {
        assert_eq!(told(shell(script)).await, Err(NoAnswer::Broken), "{script}");
    }
    let nowhere = ProgramReader::new("/nowhere/nessa".into(), Vec::new(), LIMITS);
    assert_eq!(told(nowhere).await, Err(NoAnswer::Broken));
}

fn endless(limits: Limits, folder: &Path) -> ProgramReader {
    let started = folder.join("started").display().to_string();
    let after = folder.join("after").display().to_string();
    let script =
        format!("trap '' TERM; (sleep 3; touch {after}) & touch {started}; wait; sleep 60");
    shell_within(limits, &script)
}

async fn is_there(file: &Path) {
    let appears = async {
        while !file.exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    timeout(Duration::from_secs(20), appears)
        .await
        .expect("it appears");
}

#[tokio::test]
async fn spec_database_004_late_and_stopped_programs_are_gone() {
    let folder = tempfile::tempdir().expect("folder");
    let late = endless(
        Limits {
            most: Duration::from_millis(500),
            ..LIMITS
        },
        folder.path(),
    );
    assert_eq!(told(late).await, Err(NoAnswer::Late));

    let stopped = tempfile::tempdir().expect("folder");
    let (stop, stops) = watch::channel(false);
    let reader = endless(LIMITS, stopped.path());
    let reads: tokio::task::JoinHandle<Result<Answer, _>> =
        tokio::spawn(async move { reader.read(&question(), stops).await });
    is_there(&stopped.path().join("started")).await;
    stop.send_replace(true);
    let ended = timeout(Duration::from_secs(5), reads).await;
    assert_eq!(
        ended.expect("at once").expect("whole"),
        Err(NoAnswer::Stopped)
    );

    let left = tempfile::tempdir().expect("folder");
    let reader = Arc::new(endless(LIMITS, left.path()));
    let (_going, stop) = watch::channel(false);
    let reads: tokio::task::JoinHandle<Result<Answer, _>> =
        tokio::spawn(async move { reader.read(&question(), stop).await });
    is_there(&left.path().join("started")).await;
    reads.abort();

    tokio::time::sleep(Duration::from_secs(4)).await;
    for folder in [&folder, &stopped, &left] {
        assert!(!folder.path().join("after").exists());
    }
}

#[tokio::test]
async fn a_question_too_large_to_hand_over_is_not_asked() {
    let (_going, stop) = watch::channel(false);
    let question = Question::Find {
        folder: "x".repeat(MAX_QUESTION_BYTES),
    };
    let told: Result<Answer, _> = shell("exit 1").read(&question, stop).await;
    assert_eq!(told, Err(NoAnswer::TooLongAQuestion));
}

#[tokio::test]
async fn spec_owndata_003_too_slow() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path();
    let copying = Copying::new(Arc::new(endless(LIMITS, at)));
    let began = Instant::now();
    let longest = Duration::from_millis(500);
    let copied = copying.copy(at, "dev.db", &at.join("copy"), longest).await;
    assert_eq!(copied, Err(NotCopied::TooSlow));
    assert!(began.elapsed() < Duration::from_secs(3));
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert!(!at.join("after").exists(), "nothing of it goes on");
}

#[tokio::test]
async fn spec_owndata_003_many_chats_wait_for_each_other() {
    let folder = tempfile::tempdir().expect("folder");
    let at = folder.path().display();
    let script = format!(
        r#"mkdir -p '{at}/busy'; touch '{at}/busy/'$$; ls '{at}/busy' | wc -l >> '{at}/counts'
           sleep 0.3; rm '{at}/busy/'$$; printf '%s' '{{"answer":"copied"}}'"#
    );
    let copying = Copying::new(Arc::new(shell(&script)));
    let place = Path::new("/project");
    let copies = (0..12).map(|_| copying.copy(place, "dev.db", place, Duration::from_secs(20)));
    for copied in futures_util::future::join_all(copies).await {
        assert_eq!(copied, Ok(()));
    }
    let counts = std::fs::read_to_string(folder.path().join("counts")).expect("counts");
    let counts: Vec<usize> = counts
        .lines()
        .filter_map(|line| line.trim().parse().ok())
        .collect();
    assert_eq!(counts.len(), 12);
    let most = counts.into_iter().max().expect("a count");
    assert!((2..=MOST_READERS).contains(&most), "{most} at once");
}

#[tokio::test]
async fn spec_owndata_003_a_refusal_keeps_its_reason() {
    for (why, is) in [
        ("in_use", NotCopied::InUse),
        ("too_large", NotCopied::TooLarge),
        ("too_slow", NotCopied::TooSlow),
        ("no_room", NotCopied::NoRoom),
        ("gone", NotCopied::NotThere),
        ("unreachable", NotCopied::ServerOff),
        ("sign_in", NotCopied::NotAllowed),
        ("not_allowed", NotCopied::NotAllowed),
        ("no_program", NotCopied::NoProgram),
        ("not_understood", NotCopied::Failed),
    ] {
        let script = format!(r#"printf '%s' '{{"answer":"refused","why":"{why}"}}'"#);
        let copying = Copying::new(Arc::new(shell(&script)));
        let at = Path::new("/project");
        let longest = Duration::from_secs(20);
        assert_eq!(copying.copy(at, "dev.db", at, longest).await, Err(is));
    }
}
