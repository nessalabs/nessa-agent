#![cfg(unix)]

use nessa_gateway_desk::terminal::ipc::{self, HelperMessage};
use nessa_gateway_desk::terminal::{
    FileResumeStore, GridSize, HelperChild, HelperSpawn, HelperSpawner, OpenRequest, PendingEntry,
    ResumeAudit, ResumeCause, ResumeFact, ResumeParts, ResumePending, ResumeSettings, ResumeStore,
    SupervisedEngine, SystemProcesses, SystemTerminalClock, TerminalEngine, TerminalError,
    TerminalHub, TerminalKind, TerminalOwner, TerminalSignal,
};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn process_exists(pid: impl std::fmt::Display) -> bool {
    let pid = pid.to_string();
    pid != "0"
        && std::process::Command::new("kill")
            .args(["-0", &pid])
            .status()
            .is_ok_and(|status| status.success())
}

fn helper(dir: &Path) -> (Arc<SupervisedEngine>, PathBuf) {
    let socket = dir.join("helper.sock");
    let program = PathBuf::from(env!("CARGO_BIN_EXE_terminal-helper-stub"));
    let engine = SupervisedEngine::spawn(socket.clone(), program);
    (engine, socket)
}

fn request(dir: &Path, id: &str) -> OpenRequest {
    OpenRequest {
        owner: TerminalOwner {
            organization: "org".into(),
            principal: "ada".into(),
        },
        request_id: id.into(),
        channel_id: None,
        conversation_id: None,
        folder: dir.to_path_buf(),
        runs_on: "local".into(),
        kind: TerminalKind::Shell,
        size: GridSize { cols: 80, rows: 24 },
        reopen: None,
    }
}

async fn output_containing(
    signals: &mut nessa_gateway_desk::terminal::TerminalSignals,
    text: &str,
) -> String {
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        let next = tokio::time::timeout(Duration::from_millis(200), signals.recv()).await;
        let Ok(Some(TerminalSignal::Output { message, .. })) = next else {
            continue;
        };
        if message.contains(text) {
            return message;
        }
    }
    panic!("no frame containing {text}");
}

#[tokio::test]
async fn typing_resize_and_two_views_cross_the_helper() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, _) = helper(dir.path());
    let hub = TerminalHub::new(Some(engine), Arc::new(SystemTerminalClock));
    let (link, mut signals) = hub.connect(
        TerminalOwner {
            organization: "org".into(),
            principal: "ada".into(),
        },
        1,
    );
    let entry = link
        .open(request(dir.path(), "one"), PathBuf::from("/bin/sh"))
        .unwrap();
    link.attach(&entry.id, "pane", GridSize { cols: 80, rows: 24 })
        .unwrap();
    link.attach(&entry.id, "split", GridSize { cols: 80, rows: 24 })
        .unwrap();
    assert!(output_containing(&mut signals, "attached")
        .await
        .contains("attached"));
    assert!(output_containing(&mut signals, "attached")
        .await
        .contains("attached"));
    link.input(&entry.id, b"hello".to_vec()).unwrap();
    assert!(output_containing(&mut signals, "hello")
        .await
        .contains("hello"));
    assert!(output_containing(&mut signals, "hello")
        .await
        .contains("hello"));
    link.focus(
        &entry.id,
        "pane",
        GridSize {
            cols: 100,
            rows: 40,
        },
    )
    .unwrap();
    assert!(output_containing(&mut signals, "100x40")
        .await
        .contains("100x40"));
}

#[tokio::test]
async fn a_dropped_socket_reattaches_the_open_view() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("helper.sock");
    let mut marker = socket.as_os_str().to_owned();
    marker.push(".drop-once");
    std::fs::write(marker, b"1").unwrap();
    let program = PathBuf::from(env!("CARGO_BIN_EXE_terminal-helper-stub"));
    let engine = SupervisedEngine::spawn_kept(socket.clone(), program);
    let hub = TerminalHub::new(
        Some(Arc::clone(&engine) as Arc<dyn TerminalEngine>),
        Arc::new(SystemTerminalClock),
    );
    let (link, mut signals) = hub.connect(
        TerminalOwner {
            organization: "org".into(),
            principal: "ada".into(),
        },
        2,
    );
    let entry = link
        .open(request(dir.path(), "stay"), PathBuf::from("/bin/sh"))
        .unwrap();
    link.attach(&entry.id, "pane", GridSize { cols: 80, rows: 24 })
        .unwrap();
    let mut dropped = socket.as_os_str().to_owned();
    dropped.push(".dropped");
    let dropped = PathBuf::from(dropped);
    let deadline = Instant::now() + Duration::from_secs(30);
    while !dropped.is_file() && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        dropped.is_file(),
        "the helper did not drop its socket after the first attach"
    );
    assert!(output_containing(&mut signals, "replayed")
        .await
        .contains("replayed"));
    link.input(&entry.id, b"still-open".to_vec()).unwrap();
    assert!(output_containing(&mut signals, "still-open")
        .await
        .contains("still-open"));
    let helper_pid = engine.helper_process_id().unwrap();
    let shell = std::fs::read_to_string(format!("{}.{}.pid", socket.display(), entry.id))
        .unwrap()
        .trim()
        .parse::<i32>()
        .unwrap();
    assert!(process_exists(shell));
    drop(signals);
    drop(link);
    drop(hub);
    drop(engine);
    let _ = std::process::Command::new("kill")
        .args(["-9", &helper_pid.to_string()])
        .status();
    let deadline = Instant::now() + Duration::from_secs(2);
    while process_exists(shell) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[tokio::test]
async fn a_killed_helper_ends_the_view_and_reaps_its_shell() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, socket) = helper(dir.path());
    let hub = TerminalHub::new(
        Some(Arc::clone(&engine) as Arc<dyn TerminalEngine>),
        Arc::new(SystemTerminalClock),
    );
    let (link, mut signals) = hub.connect(
        TerminalOwner {
            organization: "org".into(),
            principal: "ada".into(),
        },
        3,
    );
    let mut shells = Vec::new();
    for (name, view) in [("crash", "pane"), ("other", "split")] {
        let entry = link
            .open(request(dir.path(), name), PathBuf::from("/bin/sh"))
            .unwrap();
        link.attach(&entry.id, view, GridSize { cols: 80, rows: 24 })
            .unwrap();
        output_containing(&mut signals, "attached").await;
        let shell = std::fs::read_to_string(format!("{}.{}.pid", socket.display(), entry.id))
            .unwrap()
            .trim()
            .parse::<i32>()
            .unwrap();
        assert!(process_exists(shell));
        shells.push((entry.id, shell));
    }
    let helper_pid = engine.helper_process_id().unwrap();
    assert!(std::process::Command::new("kill")
        .args(["-9", &helper_pid.to_string()])
        .status()
        .unwrap()
        .success());
    assert!(output_containing(&mut signals, "terminal helper stopped")
        .await
        .contains("terminal helper stopped"));
    for _ in &shells {
        assert!(output_containing(&mut signals, "\"Exit\"")
            .await
            .contains("\"Exit\""));
    }
    let listed = link.list().unwrap();
    for (id, _) in &shells {
        assert!(listed
            .iter()
            .any(|row| row.id == *id && row.ended.is_some()));
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    for (_, shell) in &shells {
        while process_exists(shell) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!process_exists(shell), "shell {shell} was still running");
    }
    let again = link
        .open(request(dir.path(), "after"), PathBuf::from("/bin/sh"))
        .unwrap();
    assert!(again.ended.is_none());
}

#[tokio::test]
async fn an_open_that_never_answers_does_not_leave_the_shell() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("helper.sock");
    let program = PathBuf::from(env!("CARGO_BIN_EXE_terminal-helper-stub"));
    let engine = SupervisedEngine::spawn_with(socket.clone(), program, Arc::new(HoldingHelper));
    let hub = TerminalHub::new(
        Some(engine as Arc<dyn TerminalEngine>),
        Arc::new(SystemTerminalClock),
    );
    let (link, _) = hub.connect(
        TerminalOwner {
            organization: "org".into(),
            principal: "ada".into(),
        },
        4,
    );
    let watched = dir.path().to_path_buf();
    let watcher = tokio::task::spawn_blocking(move || {
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            if let Ok(entries) = std::fs::read_dir(&watched) {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if let Some(text) = name.strip_suffix(".pid") {
                        if text.contains("helper.sock.") {
                            if let Ok(body) = std::fs::read_to_string(entry.path()) {
                                return body.trim().parse::<i32>().unwrap();
                            }
                        }
                    }
                }
            }
            if Instant::now() >= deadline {
                panic!("held shell did not record a pid");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    let error = link
        .open(request(dir.path(), "held"), PathBuf::from("/bin/sh"))
        .err();
    assert!(error.is_some());
    let shell = watcher.await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while process_exists(shell) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!process_exists(shell));
}

#[tokio::test]
async fn a_restarted_gateway_adopts_the_helper_and_its_shells() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("helper.sock");
    let program = PathBuf::from(env!("CARGO_BIN_EXE_terminal-helper-stub"));
    let engine = SupervisedEngine::spawn_kept(socket.clone(), program.clone());
    let hub = TerminalHub::new(
        Some(Arc::clone(&engine) as Arc<dyn TerminalEngine>),
        Arc::new(SystemTerminalClock),
    );
    let (link, signals) = hub.connect(
        TerminalOwner {
            organization: "org".into(),
            principal: "ada".into(),
        },
        5,
    );
    let mut shells = Vec::new();
    for name in ["kept", "other"] {
        let entry = link
            .open(request(dir.path(), name), PathBuf::from("/bin/sh"))
            .unwrap();
        let shell = std::fs::read_to_string(format!("{}.{}.pid", socket.display(), entry.id))
            .unwrap()
            .trim()
            .parse::<i32>()
            .unwrap();
        shells.push((entry.id, shell));
    }
    let helper_pid = engine.helper_process_id().unwrap();
    drop(signals);
    drop(link);
    drop(hub);
    drop(engine);
    for (_, shell) in &shells {
        assert!(process_exists(shell));
    }
    assert!(process_exists(helper_pid as i32));
    let engine = SupervisedEngine::spawn_kept(socket.clone(), program);
    let hub = TerminalHub::new(
        Some(Arc::clone(&engine) as Arc<dyn TerminalEngine>),
        Arc::new(SystemTerminalClock),
    );
    assert!(hub.restore_when_ready(Duration::from_secs(120)));
    assert_eq!(engine.helper_process_id(), Some(helper_pid));
    let (link, mut signals) = hub.connect(
        TerminalOwner {
            organization: "org".into(),
            principal: "ada".into(),
        },
        6,
    );
    let listed = link.list().unwrap();
    for (id, shell) in &shells {
        assert!(listed
            .iter()
            .any(|row| row.id == *id && row.ended.is_none()));
        let again = std::fs::read_to_string(format!("{}.{}.pid", socket.display(), id))
            .unwrap()
            .trim()
            .parse::<i32>()
            .unwrap();
        assert_eq!(again, *shell);
        assert!(process_exists(shell));
    }
    link.attach(&shells[0].0, "pane", GridSize { cols: 80, rows: 24 })
        .unwrap();
    assert!(output_containing(&mut signals, "attached")
        .await
        .contains("attached"));
    link.input(&shells[0].0, b"still-here".to_vec()).unwrap();
    assert!(output_containing(&mut signals, "still-here")
        .await
        .contains("still-here"));
    let after = std::fs::read_to_string(format!("{}.{}.pid", socket.display(), shells[0].0))
        .unwrap()
        .trim()
        .parse::<i32>()
        .unwrap();
    assert_eq!(after, shells[0].1);
}

#[test]
fn a_restart_finishes_an_unknown_close_after_resume_is_disabled() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("helper.sock");
    let program = PathBuf::from(env!("CARGO_BIN_EXE_terminal-helper-stub"));
    let store_path = dir.path().join("resume");
    let store = Arc::new(FileResumeStore::new(store_path.clone()));
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    let owner = request(dir.path(), "unused").owner;
    let make_hub = |engine: Arc<SupervisedEngine>, store: Arc<FileResumeStore>| {
        TerminalHub::with_resume(
            Some(engine),
            Arc::new(SystemTerminalClock),
            Some(ResumeParts {
                store,
                processes: Arc::new(SystemProcesses),
            }),
        )
    };
    let engine = SupervisedEngine::spawn_kept(socket.clone(), program.clone());
    let hub = make_hub(engine.clone(), store.clone());
    let (link, signals) = hub.connect(owner.clone(), 7);
    let closing = link
        .open(request(dir.path(), "closing"), "/bin/sh".into())
        .unwrap();
    let kept = link
        .open(request(dir.path(), "kept"), "/bin/sh".into())
        .unwrap();
    let shell_pid = |id: &str| {
        std::fs::read_to_string(format!("{}.{}.pid", socket.display(), id))
            .unwrap()
            .trim()
            .parse::<i32>()
            .unwrap()
    };
    let closing_pid = shell_pid(&closing.id);
    let kept_pid = shell_pid(&kept.id);
    let helper_pid = engine.helper_process_id().unwrap();
    let hold = socket.with_extension("hold-close");
    std::fs::write(&hold, b"1").unwrap();
    assert_eq!(link.close(&closing.id), Err(TerminalError::Unknown));
    hub.set_resume_settings(&owner, ResumeSettings::default())
        .unwrap();
    drop(signals);
    drop(link);
    drop(hub);
    drop(engine);
    drop(store);
    assert!(process_exists(closing_pid));
    assert!(process_exists(kept_pid));

    let reopened = Arc::new(FileResumeStore::new(store_path.clone()));
    assert!(!reopened.settings().enabled);
    assert!(matches!(
        reopened.record().pending.as_slice(),
        [PendingEntry { id, pending: ResumePending::Forget { cause: ResumeCause::Person, initiator, .. } }]
        if id == &closing.id && initiator == "org:ada"
    ));
    std::fs::remove_file(hold).unwrap();
    let engine = SupervisedEngine::spawn_kept(socket.clone(), program);
    let hub = make_hub(engine.clone(), reopened.clone());
    assert!(hub.restore_when_ready(Duration::from_secs(30)));
    assert_eq!(engine.helper_process_id(), Some(helper_pid));
    let deadline = Instant::now() + Duration::from_secs(10);
    while !reopened.record().pending.is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(reopened.record().pending.is_empty());
    assert!(!process_exists(closing_pid));
    assert_eq!(shell_pid(&kept.id), kept_pid);
    assert!(process_exists(kept_pid));
    let (link, _signals) = hub.connect(owner, 8);
    assert!(link.list().unwrap().iter().all(|row| row.id != closing.id));
    let log = std::fs::read_to_string(store_path.join("audit.jsonl")).unwrap();
    let closes: Vec<ResumeAudit> = log
        .lines()
        .map(|line| serde_json::from_str::<ResumeAudit>(line).unwrap())
        .filter(|row| row.fact == ResumeFact::Close)
        .collect();
    assert_eq!(closes.len(), 1);
    assert_eq!(closes[0].target, closing.id);
    assert_eq!(closes[0].initiator, "org:ada");
    assert_eq!(closes[0].cause, ResumeCause::Person);
    link.close(&kept.id).unwrap();
}

#[tokio::test]
async fn a_restart_adopts_the_size_and_title_the_helper_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("helper.sock");
    let program = PathBuf::from(env!("CARGO_BIN_EXE_terminal-helper-stub"));
    let engine = SupervisedEngine::spawn_kept(socket, program.clone());
    let hub = TerminalHub::new(
        Some(Arc::clone(&engine) as Arc<dyn TerminalEngine>),
        Arc::new(SystemTerminalClock),
    );
    let owner = TerminalOwner {
        organization: "org".into(),
        principal: "ada".into(),
    };
    let (link, mut signals) = hub.connect(owner.clone(), 9);
    let entry = link
        .open(request(dir.path(), "named"), PathBuf::from("/bin/sh"))
        .unwrap();
    link.attach(&entry.id, "pane", GridSize { cols: 80, rows: 24 })
        .unwrap();
    link.fit(
        &entry.id,
        "pane",
        GridSize {
            cols: 120,
            rows: 30,
        },
    )
    .unwrap();
    assert!(output_containing(&mut signals, "120x30")
        .await
        .contains("120x30"));
    link.rename(&entry.id, "logs".into()).unwrap();
    let id = entry.id;
    drop(signals);
    drop(link);
    drop(hub);
    drop(engine);
    let engine = SupervisedEngine::spawn_kept(dir.path().join("helper.sock"), program);
    let hub = TerminalHub::new(
        Some(Arc::clone(&engine) as Arc<dyn TerminalEngine>),
        Arc::new(SystemTerminalClock),
    );
    assert!(hub.restore_when_ready(Duration::from_secs(120)));
    let (link, _signals) = hub.connect(owner.clone(), 10);
    let listed = link.list().unwrap();
    let row = listed.iter().find(|row| row.id == id).unwrap();
    assert_eq!(row.title, "logs");
    assert_eq!(
        hub.size_of(&owner, &id),
        Some((
            None,
            GridSize {
                cols: 120,
                rows: 30
            }
        ))
    );
}

#[tokio::test]
async fn closing_a_shell_reaps_it_and_drops_the_row() {
    let dir = tempfile::tempdir().unwrap();
    let (engine, socket) = helper(dir.path());
    let hub = TerminalHub::new(Some(engine), Arc::new(SystemTerminalClock));
    let (link, _signals) = hub.connect(
        TerminalOwner {
            organization: "org".into(),
            principal: "ada".into(),
        },
        11,
    );
    let entry = link
        .open(request(dir.path(), "closed"), PathBuf::from("/bin/sh"))
        .unwrap();
    let pid = std::fs::read_to_string(format!("{}.{}.pid", socket.display(), entry.id))
        .unwrap()
        .trim()
        .parse::<i32>()
        .unwrap();
    link.close(&entry.id).unwrap();
    assert!(!process_exists(pid));
    assert!(link.list().unwrap().iter().all(|row| row.id != entry.id));
}

struct HoldingHelper;

struct HoldingChild {
    child: std::process::Child,
    exited: bool,
}

impl HelperSpawner for HoldingHelper {
    fn spawn(&self, spec: &HelperSpawn) -> std::io::Result<Box<dyn HelperChild>> {
        let child = std::process::Command::new(&spec.program)
            .arg("--socket")
            .arg(&spec.socket)
            .env("NESSA_STUB_HOLD_OPEN", "1")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()?;
        Ok(Box::new(HoldingChild {
            child,
            exited: false,
        }))
    }
}

impl HelperChild for HoldingChild {
    fn id(&self) -> u32 {
        self.child.id()
    }

    fn try_wait(&mut self) -> bool {
        if self.exited {
            return true;
        }
        if matches!(self.child.try_wait(), Ok(Some(_))) {
            self.exited = true;
        }
        self.exited
    }

    fn kill(&mut self) {
        if !self.exited {
            let _ = self.child.kill();
        }
    }

    fn wait(&mut self) {
        if !self.exited {
            self.exited = true;
            let _ = self.child.wait();
        }
    }
}

#[test]
fn the_socket_hop_against_a_channel() {
    let samples = 400;
    let message = HelperMessage::Shutdown;
    for _ in 0..20 {
        let (sender, receiver) = std::sync::mpsc::channel();
        sender.send(message.clone()).unwrap();
        receiver.recv().unwrap();
    }
    let mut channel = Vec::with_capacity(samples);
    for _ in 0..samples {
        let (sender, receiver) = std::sync::mpsc::channel();
        let started = Instant::now();
        sender.send(message.clone()).unwrap();
        receiver.recv().unwrap();
        channel.push(started.elapsed().as_nanos());
    }
    let (reader_stream, mut writer) = UnixStream::pair().unwrap();
    let echoed = samples + 20;
    let echo = std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(reader_stream);
        for _ in 0..echoed {
            let envelope = ipc::read_frame(&mut reader).unwrap();
            ipc::write_frame(reader.get_mut(), envelope.generation, &envelope.message).unwrap();
        }
    });
    let mut socket = Vec::with_capacity(samples);
    let mut reader = std::io::BufReader::new(writer.try_clone().unwrap());
    for _ in 0..20 {
        ipc::write_frame(&mut writer, 1, &message).unwrap();
        ipc::read_frame(&mut reader).unwrap();
    }
    for _ in 0..samples {
        let started = Instant::now();
        ipc::write_frame(&mut writer, 1, &message).unwrap();
        ipc::read_frame(&mut reader).unwrap();
        socket.push(started.elapsed().as_nanos());
    }
    echo.join().unwrap();
    let line = format!(
        "terminal helper ipc hop p50={}ns p99={}ns mpsc p50={}ns p99={}ns overhead p50={}ns p99={}ns",
        percentile(&socket, 50),
        percentile(&socket, 99),
        percentile(&channel, 50),
        percentile(&channel, 99),
        percentile(&socket, 50).saturating_sub(percentile(&channel, 50)),
        percentile(&socket, 99).saturating_sub(percentile(&channel, 99)),
    );
    eprintln!("{line}");
    let _ = std::fs::create_dir_all("/opt/cursor/artifacts");
    let _ = std::fs::write("/opt/cursor/artifacts/terminal-helper-latency.txt", &line);
}

fn percentile(samples: &[u128], pct: usize) -> u128 {
    let mut samples = samples.to_vec();
    samples.sort_unstable();
    samples[samples.len() * pct / 100]
}

#[cfg(feature = "terminal-engine")]
#[test]
fn a_detached_native_clear_survives_adoption_and_cold_restart() {
    use nessa_gateway_desk::terminal::{Processes, ResumeRule, RuleAction, SystemTerminalHost};
    use std::io::Read;
    use std::net::Shutdown;

    fn wait_until(mut ready: impl FnMut() -> bool, description: &str) {
        let deadline = Instant::now() + Duration::from_secs(15);
        while !ready() {
            assert!(Instant::now() < deadline, "{description}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("helper.sock");
    let program = dir.path().join("native-helper");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_terminal-helper-stub"), &program).unwrap();
    let script = dir.path().join("report.py");
    std::fs::write(
        &script,
        r#"
import hashlib
import os
import pathlib
import time

def report(value):
    body = f'pid={os.getpid()}:time={int(time.time())}:{value}'
    mac = hashlib.sha256(f'{body}:{os.environ["OSC7577_TOKEN"]}'.encode()).hexdigest()
    os.write(1, f'\x1b]7577;{body}:mac={mac}\x07'.encode())

pathlib.Path('pid').write_text(str(os.getpid()))
while not pathlib.Path('save').exists():
    time.sleep(0.02)
report('argv=L2Jpbi9zbGVlcA==,NjA=')
while not pathlib.Path('clear').exists():
    time.sleep(0.02)
report('clear=1')
# Block until the native pump has consumed the PTY bytes preceding this output.
for _ in range(128):
    os.write(1, b'x' * 1023 + b'\n')
pathlib.Path('cleared').touch()
while True:
    time.sleep(1)
"#,
    )
    .unwrap();

    let store_path = dir.path().join("resume");
    let store = Arc::new(FileResumeStore::new(store_path.clone()));
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: vec![ResumeRule {
                program: "/bin/sleep".into(),
                folder: None,
                args: vec![],
                action: RuleAction::Allow,
            }],
        })
        .unwrap();
    let make_hub = |engine: Arc<SupervisedEngine>| {
        TerminalHub::with_resume(
            Some(engine),
            Arc::new(SystemTerminalClock),
            Some(ResumeParts {
                store: Arc::new(FileResumeStore::new(store_path.clone())),
                processes: Arc::new(SystemProcesses),
            }),
        )
    };
    let engine = SupervisedEngine::spawn_kept(socket.clone(), program.clone());
    let hub = make_hub(engine.clone());
    let mut open = request(dir.path(), "detached-clear");
    let owner = open.owner.clone();
    open.kind = TerminalKind::Run {
        command: "python3 ./report.py; :".into(),
    };
    let (link, signals) = hub.connect(owner.clone(), 12);
    let entry = link.open(open, "/bin/sh".into()).unwrap();
    std::fs::write(dir.path().join("save"), b"").unwrap();
    wait_until(
        || store.saved().iter().any(|saved| saved.id == entry.id),
        "initial command was saved",
    );
    let helper_pid = engine.helper_process_id().unwrap();
    let shell_pid = std::fs::read_to_string(dir.path().join("pid")).unwrap();
    drop(signals);
    drop(link);
    drop(hub);
    drop(engine);

    let mut probe = UnixStream::connect(&socket).unwrap();
    probe
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    assert_eq!(
        ipc::read_frame(&mut probe).unwrap().message,
        HelperMessage::Ready
    );
    probe.shutdown(Shutdown::Write).unwrap();
    probe.read_to_end(&mut Vec::new()).unwrap();
    std::fs::write(dir.path().join("clear"), b"").unwrap();
    wait_until(
        || dir.path().join("cleared").exists(),
        "native pump consumed the detached clear",
    );
    assert!(process_exists(&shell_pid));
    assert_eq!(store.saved().len(), 1);

    let engine = SupervisedEngine::spawn_kept(socket.clone(), program.clone());
    let hub = make_hub(engine.clone());
    assert!(hub.restore_when_ready(Duration::from_secs(30)));
    assert_eq!(engine.helper_process_id(), Some(helper_pid));
    let (link, signals) = hub.connect(owner.clone(), 13);
    assert!(link
        .list()
        .unwrap()
        .iter()
        .any(|row| row.id == entry.id && row.ended.is_none()));
    let retained_after_adoption = store.saved();
    assert!(process_exists(&shell_pid));
    drop(signals);
    drop(link);
    drop(hub);
    drop(engine);

    let mut old = UnixStream::connect(&socket).unwrap();
    old.set_read_timeout(Some(Duration::from_secs(15))).unwrap();
    let ready = ipc::read_frame(&mut old).unwrap();
    ipc::write_frame(&mut old, ready.generation, &HelperMessage::Shutdown).unwrap();
    old.read_to_end(&mut Vec::new()).unwrap();
    let shell_pid = shell_pid.parse().unwrap();
    wait_until(
        || {
            SystemProcesses.facts(shell_pid).is_none()
                && SystemProcesses.facts(helper_pid).is_none()
        },
        "old native helper and shell stopped",
    );

    let engine = SupervisedEngine::spawn(dir.path().join("cold.sock"), program);
    let hub = make_hub(engine.clone());
    assert!(hub.restore_when_ready(Duration::from_secs(30)));
    assert_ne!(engine.helper_process_id(), Some(helper_pid));
    assert_eq!(
        hub.resume_saved(&SystemTerminalHost),
        0,
        "cold restart relaunched the cleared command"
    );
    assert!(retained_after_adoption.is_empty());
    let audit = std::fs::read_to_string(store_path.join("audit.jsonl")).unwrap();
    let clears: Vec<ResumeAudit> = audit
        .lines()
        .map(|line| serde_json::from_str::<ResumeAudit>(line).unwrap())
        .filter(|row| row.fact == ResumeFact::Forget)
        .collect();
    assert_eq!(clears.len(), 1);
    assert_eq!(clears[0].target, entry.id);
    assert_eq!(clears[0].initiator, "program");
    assert_eq!(clears[0].cause, ResumeCause::Helper);
}
