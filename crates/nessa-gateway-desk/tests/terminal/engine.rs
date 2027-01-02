use super::clock;
use crate::terminal::{
    GridSize, OpenRequest, TerminalError, TerminalHub, TerminalKind, TerminalLink, TerminalOwner,
    TerminalSignal, TerminalSignals,
};
use nessa_timer::SystemWallClock;
use pty_runtime::{ProcessError, Runtime, RuntimeError, RuntimeOptions, SessionId};
use std::{path::Path, sync::Arc, time::Duration};

#[test]
fn a_failed_start_is_certain_only_when_the_program_never_ran() {
    for error in [
        RuntimeError::ExistingSession,
        RuntimeError::Capacity,
        RuntimeError::Closed,
        RuntimeError::Process(ProcessError::NotFound),
        RuntimeError::Process(ProcessError::PermissionDenied),
        RuntimeError::Process(ProcessError::OutsideRoots),
        RuntimeError::Process(ProcessError::InvalidCommand),
    ] {
        assert!(matches!(
            super::start_failure(error),
            TerminalError::Spawn(_)
        ));
    }
    for error in [
        RuntimeError::Internal,
        RuntimeError::Process(ProcessError::Timeout),
        RuntimeError::Process(ProcessError::Io),
        RuntimeError::Process(ProcessError::Internal),
        RuntimeError::Process(ProcessError::Capacity),
        RuntimeError::Process(ProcessError::Closed),
    ] {
        assert!(matches!(
            super::start_failure(error),
            TerminalError::StartUnsure(_)
        ));
    }
}

fn exists(pid: u32) -> bool {
    let Ok(raw) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: signal 0 does not deliver; it asks whether `raw` exists.
    let result = unsafe { libc::kill(raw, 0) };
    result == 0
}

fn reaped(pid: u32) -> bool {
    let Ok(raw) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: signal 0 does not deliver; it asks whether `raw` exists.
    let result = unsafe { libc::kill(raw, 0) };
    let exists = result == 0;
    !exists && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
}

fn read_pid(path: &Path) -> Option<u32> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .filter(|pid| *pid > 1)
}

fn drain(signals: &mut TerminalSignals) -> Vec<String> {
    let mut messages = Vec::new();
    while let Some(signal) = signals.try_recv() {
        if let TerminalSignal::Output { message, .. } = signal {
            messages.push(message);
        }
    }
    messages
}

fn until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let start = clock::os::now();
    loop {
        if done() {
            return true;
        }
        if clock::os::now().saturating_duration_since(start) >= limit {
            return false;
        }
        clock::os::sleep(Duration::from_millis(10));
    }
}

struct Running {
    runtime: Arc<Runtime>,
    hub: Arc<TerminalHub>,
    person: TerminalOwner,
    link: TerminalLink,
    signals: TerminalSignals,
    id: String,
    session_id: SessionId,
}

fn start(dir: &Path, request_id: &str, command: String) -> Running {
    start_with(dir, request_id, command, None)
}

fn start_with(
    dir: &Path,
    request_id: &str,
    command: String,
    resume: Option<crate::terminal::ResumeParts>,
) -> Running {
    let runtime = Arc::new(
        Runtime::new(
            vec!["/".into()],
            RuntimeOptions {
                max_sessions: 4,
                replay_bytes: 64 * 1024,
                ..RuntimeOptions::default()
            },
        )
        .expect("pty runtime"),
    );
    let engine = Arc::new(super::GhosttyEngine::new(Arc::clone(&runtime)));
    let hub = TerminalHub::with_resume(Some(engine), Arc::new(SystemWallClock), resume);
    let person = TerminalOwner {
        organization: "org".into(),
        principal: "p".into(),
    };
    let (link, signals) = hub.connect(person.clone(), 1);
    let opened = link
        .open(
            OpenRequest {
                owner: person.clone(),
                request_id: request_id.into(),
                channel_id: None,
                conversation_id: None,
                folder: dir.to_path_buf(),
                runs_on: "here".into(),
                kind: TerminalKind::Run { command },
                size: GridSize { cols: 80, rows: 24 },
                reopen: None,
            },
            "/bin/sh".into(),
        )
        .expect("terminal opens");
    let id = opened.id;
    link.attach(&id, "v", GridSize { cols: 80, rows: 24 })
        .expect("view attaches");
    let session_id = SessionId::new(id.clone()).expect("session id");
    Running {
        runtime,
        hub,
        person,
        link,
        signals,
        id,
        session_id,
    }
}

fn sleep_command(pid_path: &Path) -> String {
    let sleep = if Path::new("/usr/bin/sleep").is_file() {
        "/usr/bin/sleep"
    } else {
        "/bin/sleep"
    };
    format!("echo $$ > '{}'; exec {sleep} 86400", pid_path.display())
}

fn listed(running: &Running) -> bool {
    running
        .hub
        .list(&running.person)
        .iter()
        .any(|entry| entry.id == running.id)
}

fn child_pid(signals: &mut TerminalSignals, pid_path: &Path) -> Option<u32> {
    let mut child = None;
    let started = until(Duration::from_secs(10), || {
        drop(drain(signals));
        if let Some(pid) = read_pid(pid_path).filter(|pid| exists(*pid)) {
            child = Some(pid);
            true
        } else {
            false
        }
    });
    started.then_some(child).flatten()
}

#[test]
fn spec_appright_017_a_long_screen_is_read_at_any_width() {
    for cols in [80, 1000] {
        let dir = tempfile::tempdir().expect("temp dir");
        let command = "seq 1 700; echo done; exec sleep 86400".to_owned();
        let running = start(dir.path(), "long", command);
        running
            .link
            .fit(&running.id, "v", GridSize { cols, rows: 24 })
            .expect("the view fits");
        let wait = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        let read = |start, count| {
            let owner = running.person.clone();
            wait.block_on(crate::terminal::read(
                &running.hub,
                owner,
                &running.id,
                start,
                count,
            ))
        };
        let printed = until(Duration::from_secs(20), || {
            read(None, 1).is_ok_and(|text| text.lines == ["done"])
        });
        assert!(printed, "{cols} columns");
        let newest = read(None, 500).expect("the newest lines");
        assert_eq!(newest.lines.len(), 500);
        assert_eq!(newest.lines[498], "700");
        let oldest = read(Some(0), 500).expect("the oldest lines");
        assert_eq!(oldest.lines.len(), 500);
        let first = oldest.lines.iter().position(|line| line == "1").expect("1");
        assert_eq!(oldest.lines[first + 99], "100");
    }
}

#[test]
fn a_panic_while_a_terminal_runs_reaps_the_child_and_drops_it_from_the_hub() {
    let dir = tempfile::tempdir().expect("temp dir");
    let pid_path = dir.path().join("child-pid");
    let mut running = start(dir.path(), "panic", sleep_command(&pid_path));
    let pid = child_pid(&mut running.signals, &pid_path).expect("the child never started");
    assert!(listed(&running), "the hub lists the running terminal");
    assert!(
        running.runtime.lookup(&running.session_id).is_ok(),
        "the runtime still has the session"
    );
    assert!(exists(pid), "the child died before the fault");
    running
        .hub
        .fault(&running.person, &running.id)
        .expect("fault reaches the thread");
    let mut seen = Vec::new();
    let cleaned = until(Duration::from_secs(10), || {
        seen.extend(drain(&mut running.signals));
        reaped(pid) && !listed(&running) && running.runtime.lookup(&running.session_id).is_err()
    });
    seen.extend(drain(&mut running.signals));
    assert!(cleaned, "pid {pid} was not reaped and dropped");
    assert!(
        seen.iter().any(|message| {
            message.contains("\"type\":\"exit\"") && message.contains("\"status\":null")
        }),
        "the view was not told the session ended ({} messages)",
        seen.len()
    );
}

#[test]
fn a_drive_failure_reaps_the_child_drops_the_row_and_sends_error_not_exit() {
    let dir = tempfile::tempdir().expect("temp dir");
    let pid_path = dir.path().join("child-pid");
    let mut running = start(dir.path(), "fail", sleep_command(&pid_path));
    let pid = child_pid(&mut running.signals, &pid_path).expect("the child never started");
    assert!(exists(pid), "the child died before the failure");
    running
        .hub
        .fail_drive(&running.person, &running.id)
        .expect("failure reaches the thread");
    let mut seen = Vec::new();
    let cleaned = until(Duration::from_secs(10), || {
        seen.extend(drain(&mut running.signals));
        reaped(pid) && !listed(&running) && running.runtime.lookup(&running.session_id).is_err()
    });
    seen.extend(drain(&mut running.signals));
    assert!(cleaned, "pid {pid} was not reaped and dropped");
    assert!(
        seen.iter()
            .any(|message| message.contains("\"type\":\"error\"")),
        "the view was not told the drive failed"
    );
    assert!(
        seen.iter()
            .all(|message| !message.contains("\"type\":\"exit\"")),
        "a drive failure told the view the program exited"
    );
}

#[test]
fn a_panic_kills_the_child_while_resume_writes_are_held() {
    let dir = tempfile::tempdir().expect("temp dir");
    let pid_path = dir.path().join("child-pid");
    let store = Arc::new(crate::terminal::MemoryResumeStore::default());
    let mut running = start_with(
        dir.path(),
        "panic-held",
        sleep_command(&pid_path),
        Some(crate::terminal::ResumeParts {
            store,
            processes: Arc::new(crate::terminal::SystemProcesses),
        }),
    );
    let pid = child_pid(&mut running.signals, &pid_path).expect("the child never started");
    let held = running.hub.hold_resume_writes();
    running
        .hub
        .fault(&running.person, &running.id)
        .expect("fault reaches the thread");
    let died = until(Duration::from_secs(2), || reaped(pid));
    assert!(died, "the child lived until resume storage was free");
    drop(held);
}

#[test]
fn a_program_that_exits_stays_listed_and_keeps_its_runtime_session() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut running = start(dir.path(), "exit", "exit 0".into());
    let mut seen = Vec::new();
    let exited = until(Duration::from_secs(10), || {
        seen.extend(drain(&mut running.signals));
        seen.iter().any(|message| {
            message.contains("\"type\":\"exit\"") && message.contains("\"status\":0")
        })
    });
    assert!(exited, "the program's exit was not reported");
    assert!(listed(&running), "an exited program left the hub");
    assert!(
        running
            .hub
            .list(&running.person)
            .iter()
            .any(|entry| entry.id == running.id && entry.ended.is_some()),
        "the row was not marked exited"
    );
    assert!(
        running.runtime.lookup(&running.session_id).is_ok(),
        "the runtime forgot a session whose thread is still running"
    );
    running.link.close(&running.id).expect("close");
}

#[cfg(target_os = "linux")]
fn wakes(id: &str) -> u64 {
    let name: String = format!("terminal-{id}").chars().take(15).collect();
    std::fs::read_dir("/proc/self/task")
        .unwrap()
        .flatten()
        .filter(|task| {
            std::fs::read_to_string(task.path().join("comm"))
                .is_ok_and(|found| found.trim() == name)
        })
        .filter_map(|task| std::fs::read_to_string(task.path().join("status")).ok())
        .filter_map(|status| {
            status
                .lines()
                .find_map(|line| line.strip_prefix("voluntary_ctxt_switches:"))
                .and_then(|count| count.trim().parse::<u64>().ok())
        })
        .max()
        .expect("the terminal has its thread")
}

#[cfg(target_os = "linux")]
#[test]
fn spec_termlife_004_an_idle_terminal_sleeps_and_still_answers() {
    let dir = tempfile::tempdir().unwrap();
    let mut running = start(
        dir.path(),
        "idle",
        "read line; echo \"got $line\" > heard; exit 3".into(),
    );
    clock::os::sleep(Duration::from_secs(1));
    drain(&mut running.signals);
    let before = wakes(&running.id);
    clock::os::sleep(Duration::from_secs(1));
    assert!(wakes(&running.id) - before < 10);
    running
        .link
        .input(&running.id, b"here\n".to_vec())
        .expect("input");
    let heard = dir.path().join("heard");
    assert!(until(Duration::from_secs(5), || {
        std::fs::read_to_string(&heard).is_ok_and(|text| text == "got here\n")
    }));
    assert!(until(Duration::from_secs(5), || {
        drain(&mut running.signals)
            .iter()
            .any(|message| message.contains("\"status\":3"))
    }));
    running.link.close(&running.id).expect("close");
}
