use std::time::Duration;

use nessa_protocol::{lease::CommandEnd, sandbox_runner::StartTask};
use nessa_sandbox_runner::{
    application::ports::Processes,
    domain::{environment::Places, paths::RunnerPaths, runner::Event},
    infrastructure::processes::{Isolation, LocalProcesses},
};
use tokio::sync::mpsc::unbounded_channel;

fn processes(root: &std::path::Path) -> LocalProcesses {
    let paths = RunnerPaths::under(root);
    std::fs::create_dir_all(paths.workspace()).unwrap();
    let places = Places {
        model_base_url: "http://127.0.0.1:9".to_owned(),
        egress_proxy: "http://127.0.0.1:9".to_owned(),
        token_helper: "/bin/false".to_owned(),
        git_credential_helper: "/bin/false".to_owned(),
        workspace: paths.workspace().display().to_string(),
        runner_root: Some(root.display().to_string()),
        git_system_config: None,
    };
    LocalProcesses::new(paths, places, Isolation::Shared, Default::default())
}

#[tokio::test]
async fn a_kill_cuts_the_stop_grace_short() {
    let root = tempfile::tempdir().unwrap();
    let processes = processes(root.path());
    let (inbox, mut events) = unbounded_channel();
    processes.start_task(
        "stubborn".to_owned(),
        0,
        StartTask {
            run: "stubborn".to_owned(),
            cmd_epoch: 1,
            argv: vec![
                "sh".into(),
                "-c".into(),
                "trap '' TERM; while :; do sleep 0.1; done".into(),
            ],
            cwd: "/workspace".to_owned(),
            timeout_ms: 60_000,
        },
        inbox,
    );
    assert!(matches!(
        events.recv().await,
        Some(Event::RunStarted { .. })
    ));
    processes.stop("stubborn", 30_000, 30_000);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let started = std::time::Instant::now();
    processes.kill("stubborn");
    let gone = tokio::time::timeout(Duration::from_secs(10), events.recv())
        .await
        .expect("the kill waited out the stop grace");
    let Some(Event::TaskGone { end, cleanup, .. }) = gone else {
        panic!("expected TaskGone, got {gone:?}");
    };
    assert_eq!(end, CommandEnd::Stopped);
    assert!(cleanup.confirmed);
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[tokio::test]
async fn output_held_by_an_escaped_process_is_bounded() {
    let root = tempfile::tempdir().unwrap();
    let processes = processes(root.path());
    let (inbox, mut events) = unbounded_channel();
    processes.start_task(
        "escaped".to_owned(),
        0,
        StartTask {
            run: "escaped".to_owned(),
            cmd_epoch: 1,
            argv: vec![
                "sh".into(),
                "-c".into(),
                "echo early; setsid sleep 40 & sleep 30".into(),
            ],
            cwd: "/workspace".to_owned(),
            timeout_ms: 300,
        },
        inbox,
    );
    let started = std::time::Instant::now();
    let gone = loop {
        match tokio::time::timeout(Duration::from_secs(25), events.recv())
            .await
            .expect("a pipe held open kept the task from ending")
        {
            Some(Event::RunStarted { .. }) => continue,
            other => break other,
        }
    };
    let Some(Event::TaskGone { end, .. }) = gone else {
        panic!("expected TaskGone, got {gone:?}");
    };
    assert_eq!(end, CommandEnd::TimedOut);
    assert!(started.elapsed() < Duration::from_secs(20));
}
