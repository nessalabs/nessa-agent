use nessa_away::{
    application::{RanTo, RunsCommands},
    infrastructure::SetupRunner,
};
use nessa_conversation::{
    application::background_tasks::{
        BackgroundRun, BackgroundRunner, BackgroundTarget, BackgroundTaskError,
    },
    domain::{BackgroundCommand, TaskCause, TaskOutcome, TaskStop},
};
use nessa_processes::groups;
use nessa_timer::clock;
use std::{
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, Command},
    sync::Arc,
    time::Duration,
};
use tokio::sync::watch;

struct Ends {
    cause: TaskCause,
    exit_code: Option<i32>,
    is_gone: bool,
    waits: bool,
}

impl BackgroundRunner for Ends {
    fn run(
        &self,
        command: BackgroundCommand,
        target: BackgroundTarget,
        mut stop: watch::Receiver<Option<TaskStop>>,
    ) -> BackgroundRun<'_, TaskOutcome> {
        Box::pin(async move {
            assert!(command.text().ends_with("\nnpm ci"));
            assert_eq!(target, BackgroundTarget::Local("/work".into()));
            if self.waits {
                let asked = stop.wait_for(|stop| stop.is_some()).await.unwrap();
                assert!(matches!(*asked, Some(TaskStop::ConversationStopped(_))));
            }
            TaskOutcome {
                cause: self.cause,
                exit_code: self.exit_code,
                cleanup_verified: self.is_gone,
                stdout: "out\n".into(),
                stderr: " ".into(),
                error: Some("why".into()),
                ..TaskOutcome::not_started()
            }
        })
    }

    fn shutdown(&self) -> BackgroundRun<'_, Result<(), BackgroundTaskError>> {
        Box::pin(async { Ok(()) })
    }
}

async fn ran(ends: Ends, folder: &str) -> (RanTo, bool, String) {
    let (stops, stop) = watch::channel(false);
    if ends.waits {
        stops.send_replace(true);
    }
    let runner = SetupRunner(Arc::new(ends));
    let marks = tempfile::tempdir().unwrap();
    let mark = marks.path().join("marks/chat");
    let ran = runner.run("npm ci", Path::new(folder), &mark, stop).await;
    (ran.to, ran.is_gone, ran.said)
}

#[tokio::test]
async fn spec_wtsetup_004_a_command_that_fails() {
    let ends = |cause, exit_code| Ends {
        cause,
        exit_code,
        is_gone: true,
        waits: false,
    };
    for (cause, exit_code, to) in [
        (TaskCause::Exited, Some(0), RanTo::GoodEnd),
        (TaskCause::Exited, Some(1), RanTo::BadEnd(Some(1))),
        (TaskCause::Exited, None, RanTo::BadEnd(None)),
        (TaskCause::SpawnFailed, None, RanTo::BadEnd(None)),
        (TaskCause::WorkerFailed, None, RanTo::BadEnd(None)),
        (TaskCause::TimedOut, None, RanTo::TimeLimit),
        (TaskCause::Interrupted, None, RanTo::NessaStop),
    ] {
        let ran = ran(ends(cause, exit_code), "/work").await;
        assert_eq!(ran, (to, true, "out\nwhy".into()), "{cause:?}");
    }
}

#[tokio::test]
async fn spec_wtsetup_005_ends_before_the_folder_goes() {
    for is_gone in [true, false] {
        let ends = Ends {
            cause: TaskCause::Cancelled,
            exit_code: None,
            is_gone,
            waits: true,
        };
        let (to, gone, _) = ran(ends, "/work").await;
        assert_eq!((to, gone), (RanTo::NessaStop, is_gone));
    }
}

struct CrashesMeanwhile(u32);

impl BackgroundRunner for CrashesMeanwhile {
    fn run(
        &self,
        command: BackgroundCommand,
        target: BackgroundTarget,
        _: watch::Receiver<Option<TaskStop>>,
    ) -> BackgroundRun<'_, TaskOutcome> {
        Box::pin(async move {
            let BackgroundTarget::Local(folder) = target else {
                panic!("it runs elsewhere");
            };
            let mut shell = shell_in(Path::new(&folder), command.text(), self.0);
            std::thread::spawn(move || shell.wait());
            let is_there = folder + "/there";
            clock::timeout(Duration::from_secs(10), async {
                while !Path::new(&is_there).exists() {
                    clock::sleep(Duration::from_millis(10)).await;
                }
            })
            .await
            .unwrap();
            TaskOutcome {
                cleanup_verified: false,
                ..TaskOutcome::not_started()
            }
        })
    }

    fn shutdown(&self) -> BackgroundRun<'_, Result<(), BackgroundTaskError>> {
        Box::pin(async { Ok(()) })
    }
}

fn shell_in(folder: &Path, line: &str, group: u32) -> Child {
    Command::new("/bin/bash")
        .args(["--noprofile", "--norc", "-c", line])
        .current_dir(folder)
        .process_group(i32::try_from(group).unwrap())
        .spawn()
        .unwrap()
}

#[tokio::test]
async fn spec_wtsetup_005_left_running_by_a_crash() {
    let root = tempfile::tempdir().unwrap();
    let (folder, elsewhere) = (root.path().join("it's work"), root.path().join("other"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&elsewhere).unwrap();
    let mark = root.path().join("it's marks/chat");
    let mut leader = shell_in(&elsewhere, "sleep 60 & wait", 0);
    let runner = SetupRunner(Arc::new(CrashesMeanwhile(leader.id())));
    runner.clear(&mark).await.unwrap();

    let (_stops, stop) = watch::channel(false);
    let line = format!(
        "sleep 60 & cd '{}'; touch \"$OLDPWD/there\"; wait",
        elsewhere.display()
    );
    let ran = runner.run(&line, &folder, &mark, stop).await;
    assert_eq!((ran.to, ran.is_gone), (RanTo::BadEnd(None), false));
    let group = leader.id();
    let started = groups::started(group).unwrap();
    let kept = std::fs::read_to_string(&mark).unwrap();
    assert!(kept.starts_with(&format!("{group} {started} ")), "{kept}");
    runner.clear(&mark).await.unwrap();
    assert!(!groups::still_runs(group, started));
    assert!(!mark.exists());
    leader.wait().unwrap();

    let mut unrelated = shell_in(&folder, "sleep 60 & wait", 0);
    let later = groups::started(unrelated.id()).unwrap();
    let boot = groups::boot().unwrap();
    for other in [
        format!("{} {} {boot}", unrelated.id(), later + 1),
        format!("{} {later} {}", unrelated.id(), boot - 60),
    ] {
        std::fs::write(&mark, other).unwrap();
        runner.clear(&mark).await.unwrap();
        assert_eq!(unrelated.try_wait().unwrap(), None);
    }
    std::fs::write(&mark, "half").unwrap();
    assert!(runner.clear(&mark).await.is_err());
    let long_ago = std::time::UNIX_EPOCH + Duration::from_secs(1);
    let file = std::fs::File::options().write(true).open(&mark).unwrap();
    file.set_modified(long_ago).unwrap();
    runner.clear(&mark).await.unwrap();
    assert!(!mark.exists());
    assert!(groups::end(unrelated.id(), later));
    unrelated.wait().unwrap();
}

#[tokio::test]
async fn spec_wtsetup_005_nothing_runs_before_it_is_kept() {
    let root = tempfile::tempdir().unwrap();
    let mark = root.path().join("marks/chat");
    let mut leader = shell_in(root.path(), "sleep 60 & wait", 0);
    let runner = SetupRunner(Arc::new(CrashesMeanwhile(leader.id())));
    let (_stops, stop) = watch::channel(false);
    let line = format!("cp '{}' there", mark.display());
    runner.run(&line, root.path(), &mark, stop).await;
    let seen = std::fs::read_to_string(root.path().join("there")).unwrap();
    assert!(seen.starts_with(&format!("{} ", leader.id())), "{seen}");
    assert!(groups::end(leader.id(), 0));
    leader.wait().unwrap();
}
