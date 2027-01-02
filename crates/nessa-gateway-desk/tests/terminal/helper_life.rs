use super::{Phase, SupervisedEngine};
use crate::terminal::infrastructure::{HelperChild, HelperSpawn, HelperSpawner};
use crate::terminal::ipc::{self, HelperMessage};
use nessa_timer::clock;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Default)]
struct Counts {
    spawned: AtomicUsize,
    killed: AtomicUsize,
    released: AtomicUsize,
    dead: AtomicBool,
    is_stillborn: AtomicBool,
    is_unawaited: AtomicBool,
}

struct FakeChild(Arc<Counts>);

impl HelperChild for FakeChild {
    fn id(&self) -> u32 {
        7
    }
    fn try_wait(&mut self) -> bool {
        self.0.dead.load(Ordering::SeqCst)
    }
    fn kill(&mut self) {
        self.0.killed.fetch_add(1, Ordering::SeqCst);
        self.0.dead.store(true, Ordering::SeqCst);
    }
    fn wait(&mut self) {}
    fn is_awaited(&self, _: u32) -> bool {
        !self.0.is_unawaited.load(Ordering::SeqCst)
    }
    fn release(&mut self) {
        self.0.released.fetch_add(1, Ordering::SeqCst);
    }
}

struct FakeSpawner(Arc<Counts>);

impl HelperSpawner for FakeSpawner {
    fn spawn(&self, _: &HelperSpawn) -> std::io::Result<Box<dyn HelperChild>> {
        self.0.spawned.fetch_add(1, Ordering::SeqCst);
        let is_stillborn = self.0.is_stillborn.load(Ordering::SeqCst);
        self.0.dead.store(is_stillborn, Ordering::SeqCst);
        Ok(Box::new(FakeChild(Arc::clone(&self.0))))
    }
}

fn greet(stream: &mut UnixStream) {
    ipc::write_frame(stream, 9, &HelperMessage::Ready).unwrap();
    for page in ipc::inventory_pages(9, Vec::new()) {
        ipc::write_frame(stream, 9, &page).unwrap();
    }
}

fn kept_engine(path: &Path, counts: &Arc<Counts>) -> Arc<SupervisedEngine> {
    let engine = SupervisedEngine::start_supervisor(
        path.to_path_buf(),
        PathBuf::from("/tmp/nessa-terminal-helper"),
        Arc::new(FakeSpawner(Arc::clone(counts))),
        true,
        Arc::new(AtomicU32::new(0)),
    );
    {
        let mut state = engine.supervisor.lock();
        state.watch.ask_every = Duration::from_millis(100);
        state.watch.answer_within = Duration::from_secs(1);
    }
    engine
}

fn soon(what: &str, limit: Duration, mut seen: impl FnMut() -> bool) {
    let deadline = clock::os::now() + limit;
    while !seen() {
        assert!(clock::os::now() < deadline, "{what}");
        clock::os::sleep(Duration::from_millis(10));
    }
}

fn ready(path: &Path, counts: &Arc<Counts>) -> (Arc<SupervisedEngine>, UnixListener, UnixStream) {
    let listener = UnixListener::bind(path).unwrap();
    let engine = kept_engine(path, counts);
    engine.ensure_started();
    let (mut first, _) = listener.accept().unwrap();
    greet(&mut first);
    assert!(engine.supervisor.wait_ready(Duration::from_secs(5)));
    (engine, listener, first)
}

#[test]
fn spec_termlife_001_a_helper_that_stops_answering_is_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("helper.sock");
    let counts = Arc::new(Counts::default());
    let (engine, listener, _hung) = ready(&path, &counts);
    soon("the hung helper is ended", Duration::from_secs(10), || {
        counts.killed.load(Ordering::SeqCst) == 1
    });
    let (mut second, _) = listener.accept().unwrap();
    greet(&mut second);
    assert!(engine.supervisor.wait_ready(Duration::from_secs(5)));
    assert_eq!(counts.spawned.load(Ordering::SeqCst), 2);
}

#[test]
fn spec_termlife_001_a_helper_that_answers_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("helper.sock");
    let counts = Arc::new(Counts::default());
    let (engine, _listener, mut link) = ready(&path, &counts);
    let mut asked = 0;
    while asked < 8 {
        let heard = ipc::read_frame(&mut link).unwrap().message;
        assert_eq!(heard, HelperMessage::Ping);
        ipc::write_frame(&mut link, 9, &HelperMessage::Pong).unwrap();
        asked += 1;
    }
    assert_eq!(engine.supervisor.lock().phase, Phase::Ready);
    assert_eq!(counts.killed.load(Ordering::SeqCst), 0);
    assert_eq!(counts.spawned.load(Ordering::SeqCst), 1);
}

#[test]
fn spec_termlife_001_an_answer_counts_while_the_gateway_is_behind() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("helper.sock");
    let counts = Arc::new(Counts::default());
    let (engine, _listener, mut link) = ready(&path, &counts);
    *engine.supervisor.frames.lock().unwrap() = Some(Arc::new(|_, _| {}));
    let until = clock::os::now() + Duration::from_secs(3);
    while clock::os::now() < until {
        let heard = ipc::read_frame(&mut link).unwrap().message;
        assert_eq!(heard, HelperMessage::Ping);
        ipc::write_frame(&mut link, 9, &HelperMessage::Pong).unwrap();
    }
    assert_eq!(counts.killed.load(Ordering::SeqCst), 0);
}

#[test]
fn spec_termlife_001_only_the_helper_that_was_chosen_is_linked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("helper.sock");
    let counts = Arc::new(Counts::default());
    counts.is_unawaited.store(true, Ordering::SeqCst);
    let listener = UnixListener::bind(&path).unwrap();
    let engine = kept_engine(&path, &counts);
    engine.ensure_started();
    for _ in 0..3 {
        let (mut other, _) = listener.accept().unwrap();
        let _ = ipc::write_frame(&mut other, 9, &HelperMessage::Ready);
        assert!(ipc::read_frame(&mut other).is_err());
    }
    assert_eq!(engine.supervisor.lock().phase, Phase::Starting);
    counts.is_unawaited.store(false, Ordering::SeqCst);
    soon(
        "the chosen helper is linked",
        Duration::from_secs(5),
        || {
            let (mut link, _) = listener.accept().unwrap();
            let pages = ipc::inventory_pages(9, Vec::new());
            for frame in std::iter::once(HelperMessage::Ready).chain(pages) {
                let _ = ipc::write_frame(&mut link, 9, &frame);
            }
            engine.supervisor.wait_ready(Duration::from_millis(300))
        },
    );
}

#[test]
fn spec_termlife_001_a_new_link_that_never_says_ready_replaces_the_helper() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("helper.sock");
    let counts = Arc::new(Counts::default());
    let (_engine, listener, first) = ready(&path, &counts);
    drop(first);
    let (_silent, _) = listener.accept().unwrap();
    soon(
        "the silent helper is ended",
        Duration::from_secs(10),
        || counts.killed.load(Ordering::SeqCst) == 1,
    );
}

#[test]
fn spec_termlife_002_a_stop_while_connecting_again_is_not_undone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("helper.sock");
    let counts = Arc::new(Counts::default());
    let (engine, listener, first) = ready(&path, &counts);
    std::fs::remove_file(&path).unwrap();
    drop(listener);
    drop(first);
    soon("the link is gone", Duration::from_secs(5), || {
        engine.supervisor.lock().writer.is_none()
    });
    let supervisor = Arc::clone(&engine.supervisor);
    let from = clock::os::now();
    drop(engine);
    assert!(from.elapsed() < Duration::from_secs(3));
    assert_eq!(supervisor.lock().phase, Phase::Stopped);
    assert_eq!(counts.released.load(Ordering::SeqCst), 1);
    assert_eq!(counts.killed.load(Ordering::SeqCst), 0);
}

#[test]
fn spec_termlife_002_a_stop_after_a_failed_start_ends_the_supervision() {
    let dir = tempfile::tempdir().unwrap();
    let counts = Arc::new(Counts::default());
    counts.is_stillborn.store(true, Ordering::SeqCst);
    let engine = kept_engine(&dir.path().join("helper.sock"), &counts);
    engine.ensure_started();
    soon("the start failed", Duration::from_secs(5), || {
        engine.supervisor.lock().phase == Phase::Restarting
    });
    drop(engine);
    assert_eq!(counts.released.load(Ordering::SeqCst), 1);
    assert_eq!(counts.spawned.load(Ordering::SeqCst), 1);
}

#[test]
fn spec_termlife_002_no_step_leaves_a_stop() {
    let dir = tempfile::tempdir().unwrap();
    let counts = Arc::new(Counts::default());
    let engine = kept_engine(&dir.path().join("helper.sock"), &counts);
    for stopped in [Phase::Stopping, Phase::Stopped] {
        for next in [
            Phase::Starting,
            Phase::Ready,
            Phase::Crashed,
            Phase::Restarting,
        ] {
            let mut state = engine.supervisor.lock();
            state.phase = stopped;
            assert!(!state.enter(next));
            assert_eq!(state.phase, stopped);
        }
    }
}

#[test]
fn spec_termlife_003_a_failed_start_is_tried_afresh_once_its_cause_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let kept = dir.path().join("kept");
    std::fs::write(&kept, b"a file, not a folder").unwrap();
    let engine = SupervisedEngine::spawn_kept(
        dir.path().join("helper.sock"),
        PathBuf::from("/nonexistent/helper"),
    );
    engine.ensure_started();
    soon("the first start failed", Duration::from_secs(5), || {
        engine.supervisor.lock().phase == Phase::Restarting
    });
    std::fs::remove_file(&kept).unwrap();
    soon(
        "a later start made the folder",
        Duration::from_secs(12),
        || kept.is_dir(),
    );
}
