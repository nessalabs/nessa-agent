//! The hub's rules for several views of one terminal, against a fake engine
//! that records what it is asked. The same rules as the TLA+ model in
//! `docs/state/tla/services/desktop/workspace/share-a-terminal-between-views.tla`.
use super::*;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Recorded(
    Mutex<Vec<String>>,
    Mutex<Vec<tokio::sync::mpsc::Sender<TerminalSignal>>>,
    std::sync::atomic::AtomicUsize,
);

struct FakeRunning(Arc<Recorded>);

impl RunningTerminal for FakeRunning {
    fn send(&self, command: EngineCommand) -> Result<(), TerminalError> {
        let line = match command {
            EngineCommand::Attach { key, out } => {
                self.0 .1.lock().unwrap().push(out);
                format!("attach {}", key.view)
            }
            EngineCommand::Detach { key } => format!("detach {}", key.view),
            EngineCommand::Input(bytes) => format!("input {}", String::from_utf8_lossy(&bytes)),
            EngineCommand::Resize(size) => {
                if self.0 .2.load(std::sync::atomic::Ordering::SeqCst) > 0 {
                    self.0 .2.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                    return Err(TerminalError::Unavailable);
                }
                format!("resize {}x{}", size.cols, size.rows)
            }
            EngineCommand::History { key, start, count } => {
                format!("history {} {start} {count}", key.view)
            }
            EngineCommand::Close => "close".to_owned(),
            EngineCommand::Fault => "fault".to_owned(),
            EngineCommand::Fail => "fail".to_owned(),
        };
        self.0 .0.lock().unwrap().push(line);
        Ok(())
    }
}

/// Run while a terminal starts, with its id and where it reports.
type DuringStart = Box<dyn FnOnce(&str, Arc<dyn EngineEvents>) + Send>;

#[derive(Default)]
struct FakeEngine {
    recorded: Arc<Recorded>,
    events: Mutex<Option<Arc<dyn EngineEvents>>>,
    starts: std::sync::atomic::AtomicUsize,
    during_start: Mutex<Option<DuringStart>>,
    next_error: Mutex<Option<TerminalError>>,
    refuse_close: std::sync::atomic::AtomicBool,
    unknown_close: std::sync::atomic::AtomicBool,
    refuse_forget: std::sync::atomic::AtomicBool,
    renames: Mutex<Vec<String>>,
    hook: Mutex<Option<ipc::InventoryHook>>,
    during_forget: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    during_retention: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    during_close: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    confirm_close: std::sync::atomic::AtomicBool,
    forget_times: Mutex<Vec<Option<u64>>>,
    forgotten: Mutex<Vec<String>>,
    rename_calls: std::sync::atomic::AtomicUsize,
    fail_rename_call: Mutex<Option<usize>>,
    rename_pause: Mutex<Option<Arc<RenamePause>>>,
}

struct RenamePause {
    entered: std::sync::atomic::AtomicUsize,
    release: Mutex<bool>,
    wake: std::sync::Condvar,
}

impl TerminalEngine for FakeEngine {
    fn start(
        &self,
        id: &str,
        _spec: &StartSpec,
        events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        self.starts
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        *self.events.lock().unwrap() = Some(events.clone());
        let during = self.during_start.lock().unwrap().take();
        if let Some(during) = during {
            during(id, events);
        }
        if let Some(error) = self.next_error.lock().unwrap().take() {
            return Err(error);
        }
        Ok(Box::new(FakeRunning(self.recorded.clone())))
    }

    fn close_session(&self, _id: &str) -> Result<SessionClose, TerminalError> {
        if self.unknown_close.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(TerminalError::Unknown);
        }
        if self.refuse_close.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(TerminalError::Refused);
        }
        if let Some(during) = self.during_close.lock().unwrap().take() {
            during();
        }
        if self.confirm_close.load(std::sync::atomic::Ordering::SeqCst) {
            return Ok(SessionClose::Confirmed);
        }
        Ok(SessionClose::Local)
    }

    fn forget_resume(&self, id: &str, revision: Option<u64>) -> Result<(), TerminalError> {
        if self.refuse_forget.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(TerminalError::Unavailable);
        }
        self.forget_times.lock().unwrap().push(revision);
        self.forgotten.lock().unwrap().push(id.to_owned());
        if let Some(during) = self.during_forget.lock().unwrap().take() {
            during();
        }
        Ok(())
    }

    fn set_retention(&self, enabled: bool) -> Result<(), TerminalError> {
        let _ = enabled;
        if let Some(during) = self.during_retention.lock().unwrap().take() {
            during();
        }
        Ok(())
    }

    fn rename_session(
        &self,
        _id: &str,
        title: &str,
    ) -> Result<Option<RecordedRename>, TerminalError> {
        let call = self
            .rename_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if self
            .fail_rename_call
            .lock()
            .unwrap()
            .is_some_and(|at| at == call)
        {
            return Err(TerminalError::Unavailable);
        }
        self.renames.lock().unwrap().push(title.to_owned());
        if let Some(pause) = self.rename_pause.lock().unwrap().clone() {
            pause
                .entered
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let mut release = pause.release.lock().unwrap();
            while !*release {
                release = pause.wake.wait(release).unwrap();
            }
        }
        Ok(None)
    }

    fn on_inventory(&self, hook: ipc::InventoryHook) {
        *self.hook.lock().unwrap() = Some(hook);
    }
}

struct Fixed;
impl TerminalClock for Fixed {
    fn now_ms(&self) -> u64 {
        1_000
    }
}

fn owner(name: &str) -> TerminalOwner {
    TerminalOwner {
        organization: "org".into(),
        principal: name.into(),
    }
}

fn size(cols: u16, rows: u16) -> GridSize {
    GridSize { cols, rows }
}

fn request(owner: &TerminalOwner, id: &str) -> OpenRequest {
    OpenRequest {
        owner: owner.clone(),
        request_id: id.into(),
        channel_id: None,
        conversation_id: None,
        folder: "/tmp".into(),
        runs_on: "here".into(),
        kind: TerminalKind::Shell,
        size: size(80, 24),
        reopen: None,
    }
}

fn setup() -> (Arc<TerminalHub>, Arc<FakeEngine>) {
    let engine = Arc::new(FakeEngine::default());
    let hub = TerminalHub::new(Some(engine.clone()), Arc::new(Fixed));
    (hub, engine)
}

fn log(engine: &FakeEngine) -> Vec<String> {
    std::mem::take(&mut *engine.recorded.0.lock().unwrap())
}

#[test]
fn a_close_the_helper_does_not_record_leaves_the_row() {
    let (hub, engine) = setup();
    engine
        .refuse_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let (link, _out) = hub.connect(owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    assert_eq!(link.close(&id), Err(TerminalError::Refused));
    assert_eq!(hub.list(&owner("p")).len(), 1);
    assert!(log(&engine).is_empty());
}

#[test]
fn a_build_without_an_engine_refuses_every_open() {
    let hub = TerminalHub::new(None, Arc::new(Fixed));
    let (link, _out) = hub.connect(owner("p"));
    assert_eq!(
        link.open(request(&owner("p"), "r1"), "/bin/sh".into()),
        Err(TerminalError::Unavailable)
    );
}

/// A drain closes the hub only when nothing is open, in the same step that
/// counts, and a closed hub opens nothing until it is reopened.
#[test]
fn a_hub_closes_only_when_idle_and_opens_nothing_until_reopened() {
    let (hub, _engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    assert!(!hub.close_if_idle());
    link.close(&id).unwrap();
    assert!(hub.close_if_idle());
    assert_eq!(
        link.open(request(&owner("p"), "r2"), "/bin/sh".into()),
        Err(TerminalError::Unavailable)
    );
    assert_eq!(hub.open_count(), 0);
    hub.reopen();
    link.open(request(&owner("p"), "r2"), "/bin/sh".into())
        .unwrap();
    assert_eq!(hub.open_count(), 1);
}

#[test]
fn a_retried_open_answers_the_first_terminal() {
    let (hub, _engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let first = link
        .open(request(&owner("p"), "r1"), "/bin/zsh".into())
        .unwrap();
    let again = link
        .open(request(&owner("p"), "r1"), "/bin/zsh".into())
        .unwrap();
    assert_eq!(first, again);
    assert_eq!(first.title, "zsh");
    assert_eq!(hub.list(&owner("p")).len(), 1);
}

#[test]
fn the_focused_view_sets_the_size_and_an_unowned_terminal_is_taken_by_the_next_view() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    // Nobody owns a new terminal: the first view to open takes it.
    link.attach(&id, "a", size(120, 40)).unwrap();
    link.attach(&id, "b", size(60, 20)).unwrap();
    assert_eq!(log(&engine), ["attach a", "resize 120x40", "attach b"]);
    assert_eq!(hub.size_of(&owner("p"), &id).unwrap().1, size(120, 40));

    // Another view's box changing only rescales that view.
    link.fit(&id, "b", size(70, 20)).unwrap();
    assert!(log(&engine).is_empty());
    // The owner's box changing resizes.
    link.fit(&id, "a", size(100, 40)).unwrap();
    assert_eq!(log(&engine), ["resize 100x40"]);
    // Focus moves the size to the other view's fit.
    link.focus(&id, "b", size(70, 20)).unwrap();
    assert_eq!(log(&engine), ["resize 70x20"]);
    // Focus again at the same fit changes nothing.
    link.focus(&id, "b", size(70, 20)).unwrap();
    assert!(log(&engine).is_empty());
    // The owner goes: the size stays, and nobody owns it.
    link.detach(&id, "b").unwrap();
    assert_eq!(log(&engine), ["detach b"]);
    assert_eq!(hub.size_of(&owner("p"), &id), Some((None, size(70, 20))));
    // The next box change takes it, as a pane laid out again does.
    link.fit(&id, "a", size(90, 30)).unwrap();
    assert_eq!(log(&engine), ["resize 90x30"]);
    // A view that comes back while another owns it does not take it.
    link.attach(&id, "c", size(40, 10)).unwrap();
    assert_eq!(log(&engine), ["attach c"]);
    // A pane laid out again (its old view gone, a new one opened) takes the
    // size on open, though another view is still open.
    link.detach(&id, "a").unwrap();
    link.attach(&id, "d", size(50, 25)).unwrap();
    assert_eq!(log(&engine), ["detach a", "attach d", "resize 50x25"]);
    assert_eq!(hub.size_of(&owner("p"), &id).unwrap().1, size(50, 25));
}

#[test]
fn a_rejected_resize_is_sent_again_for_the_same_fit() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    engine
        .recorded
        .2
        .store(1, std::sync::atomic::Ordering::SeqCst);
    assert!(link.attach(&id, "a", size(120, 40)).is_err());
    assert_eq!(hub.size_of(&owner("p"), &id).unwrap().1, size(80, 24));
    assert_eq!(log(&engine), ["attach a"]);
    link.fit(&id, "a", size(120, 40)).unwrap();
    assert_eq!(log(&engine), ["resize 120x40"]);
    assert_eq!(hub.size_of(&owner("p"), &id).unwrap().1, size(120, 40));
}

#[test]
fn a_closed_connection_takes_its_views_and_its_ownership() {
    let (hub, engine) = setup();
    let (first, _a) = hub.connect(owner("p"));
    let (second, _b) = hub.connect(owner("p"));
    let id = first
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    first.attach(&id, "same", size(80, 24)).unwrap();
    second.attach(&id, "same", size(80, 24)).unwrap();
    second.focus(&id, "same", size(100, 30)).unwrap();
    log(&engine);
    drop(second);
    assert_eq!(log(&engine), ["detach same"]);
    assert_eq!(hub.size_of(&owner("p"), &id), Some((None, size(100, 30))));
}

#[test]
fn another_person_cannot_reach_a_terminal() {
    let (hub, engine) = setup();
    let (mine, _a) = hub.connect(owner("p"));
    let (theirs, _b) = hub.connect(owner("q"));
    let id = mine
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    log(&engine);
    assert_eq!(
        theirs.attach(&id, "v", size(80, 24)),
        Err(TerminalError::NotFound)
    );
    assert_eq!(
        theirs.input(&id, b"ls\r".to_vec()),
        Err(TerminalError::NotFound)
    );
    assert_eq!(theirs.close(&id), Err(TerminalError::NotFound));
    assert!(theirs.list().unwrap().is_empty());
    assert!(log(&engine).is_empty());
}

#[test]
fn an_ended_program_is_listed_and_refuses_input() {
    let (hub, engine) = setup();
    let (link, mut out) = hub.connect(owner("p"));
    link.list().unwrap();
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    assert_eq!(out.try_recv(), Some(TerminalSignal::Listed));
    let events = engine.events.lock().unwrap().clone().unwrap();
    events.exited(&id, Some(3), None);
    assert_eq!(out.try_recv(), Some(TerminalSignal::Listed));
    let entry = &hub.list(&owner("p"))[0];
    assert_eq!(
        entry.ended,
        Some(TerminalEnd {
            status: Some(3),
            at_ms: 1_000
        })
    );
    assert_eq!(link.input(&id, b"x".to_vec()), Err(TerminalError::NotFound));
    link.close(&id).unwrap();
    assert!(hub.list(&owner("p")).is_empty());
}

#[test]
fn a_run_is_titled_by_its_first_line() {
    assert_eq!(run_title("\n  npm run dev  \nnext"), "npm run dev");
    assert_eq!(run_title(&"x".repeat(90)).chars().count(), 81);
}

#[test]
fn a_grid_outside_what_the_runtime_takes_is_refused() {
    assert!(GridSize::new(1, 10).is_none());
    assert!(GridSize::new(80, 0).is_none());
    assert!(GridSize::new(1001, 10).is_none());
    assert_eq!(GridSize::new(80, 24), Some(size(80, 24)));
}

#[test]
fn a_terminal_takes_the_name_its_person_gives_it() {
    let (hub, _engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    link.rename(&id, "build watcher".into()).unwrap();
    assert_eq!(hub.list(&owner("p"))[0].title, "build watcher");
    // Another person cannot name it.
    let (other, _o) = hub.connect(owner("q"));
    assert!(other.rename(&id, "mine".into()).is_err());
    assert_eq!(hub.list(&owner("p"))[0].title, "build watcher");
    // A name is trimmed, 1 to 80 characters, with no control characters.
    assert_eq!(super::named("  logs  ").as_deref(), Some("logs"));
    assert_eq!(super::named("   "), None);
    assert_eq!(super::named("a\u{7}b"), None);
    assert_eq!(super::named(&"x".repeat(81)), None);
    assert!(super::named(&"x".repeat(80)).is_some());
}

struct OrderedRename {
    entered: std::sync::atomic::AtomicUsize,
    release_first: Mutex<bool>,
    wake: std::sync::Condvar,
    titles: Mutex<Vec<String>>,
}

impl TerminalEngine for OrderedRename {
    fn start(
        &self,
        _id: &str,
        _spec: &StartSpec,
        _events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        Ok(Box::new(FakeRunning(Arc::new(Recorded::default()))))
    }

    fn rename_session(
        &self,
        _id: &str,
        title: &str,
    ) -> Result<Option<RecordedRename>, TerminalError> {
        self.titles.lock().unwrap().push(title.to_owned());
        let token = self
            .entered
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1;
        if token == 1 {
            let mut release = self.release_first.lock().unwrap();
            while !*release {
                release = self.wake.wait(release).unwrap();
            }
        }
        Ok(Some(RecordedRename {
            token: token as u64,
            title: title.to_owned(),
        }))
    }
}

#[test]
fn a_second_rename_runs_only_after_the_first_commits() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: vec![ResumeRule {
                program: "nvim".into(),
                folder: None,
                args: Vec::new(),
                action: RuleAction::Allow,
            }],
        })
        .unwrap();
    store.save(&kept_nvim()).unwrap();
    let gate = Arc::new(OrderedRename {
        entered: std::sync::atomic::AtomicUsize::new(0),
        release_first: Mutex::new(false),
        wake: std::sync::Condvar::new(),
        titles: Mutex::new(Vec::new()),
    });
    let hub = TerminalHub::with_resume(
        Some(gate.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    assert_eq!(hub.resume_saved(&Here), 1);
    let first = Arc::clone(&hub);
    let first_call =
        std::thread::spawn(move || first.rename(&owner("ana"), "t_kept", "logs".into()));
    while gate.entered.load(std::sync::atomic::Ordering::SeqCst) == 0 {
        std::thread::yield_now();
    }
    let second = Arc::clone(&hub);
    let second_call =
        std::thread::spawn(move || second.rename(&owner("ana"), "t_kept", "build".into()));
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(gate.entered.load(std::sync::atomic::Ordering::SeqCst), 1);
    *gate.release_first.lock().unwrap() = true;
    gate.wake.notify_all();
    assert!(first_call.join().unwrap().is_ok());
    assert!(second_call.join().unwrap().is_ok());
    assert_eq!(
        gate.titles.lock().unwrap().as_slice(),
        ["logs".to_owned(), "build".to_owned()]
    );
    assert_eq!(hub.list(&owner("ana"))[0].title, "build");
    assert_eq!(store.saved()[0].title, "build");
}

#[test]
fn a_retry_while_the_first_starts_answers_it_and_starts_nothing() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let retry = Arc::clone(&hub);
    let answered = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&answered);
    *engine.during_start.lock().unwrap() = Some(Box::new(move |_, _| {
        *seen.lock().unwrap() = Some(retry.open(request(&owner("p"), "r1"), "/bin/sh".into()));
    }));
    let first = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap();
    let retried = answered.lock().unwrap().take().unwrap().unwrap();
    assert_eq!(retried.id, first.id);
    assert_eq!(engine.starts.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(hub.list(&owner("p")).len(), 1);
}

#[test]
fn a_terminal_still_starting_counts_toward_the_limit() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    for n in 1..MAX_TERMINALS_PER_OWNER {
        link.open(request(&owner("p"), &format!("r{n}")), "/bin/sh".into())
            .unwrap();
    }
    let other = Arc::clone(&hub);
    let answered = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&answered);
    *engine.during_start.lock().unwrap() = Some(Box::new(move |_, _| {
        *seen.lock().unwrap() = Some(other.open(request(&owner("p"), "other"), "/bin/sh".into()));
    }));
    link.open(request(&owner("p"), "last"), "/bin/sh".into())
        .unwrap();
    assert_eq!(
        answered
            .lock()
            .unwrap()
            .take()
            .unwrap()
            .map(|entry| entry.id),
        Err(TerminalError::Limit)
    );
}

#[test]
fn an_exit_while_starting_is_kept() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    *engine.during_start.lock().unwrap() = Some(Box::new(|id, events| {
        events.exited(id, Some(0), None);
    }));
    link.open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap();
    assert_eq!(
        hub.list(&owner("p"))[0].ended,
        Some(TerminalEnd {
            status: Some(0),
            at_ms: 1_000
        })
    );
}

#[test]
fn a_full_output_queue_never_loses_a_list_change() {
    let (hub, engine) = setup();
    let (link, mut out) = hub.connect(owner("p"));
    link.list().unwrap();
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    assert_eq!(out.try_recv(), Some(TerminalSignal::Listed));
    link.attach(&id, "v1", size(80, 24)).unwrap();
    let sender = engine.recorded.1.lock().unwrap()[0].clone();
    while sender
        .try_send(TerminalSignal::Output {
            terminal_id: id.clone(),
            view_id: "v1".into(),
            message: String::new(),
        })
        .is_ok()
    {}
    link.rename(&id, "build".into()).unwrap();
    link.close(&id).unwrap();
    // Two changes while the queue was full: one word that the list changed.
    assert_eq!(out.try_recv(), Some(TerminalSignal::Listed));
    assert!(matches!(
        out.try_recv(),
        Some(TerminalSignal::Output { .. })
    ));
}

#[test]
fn a_start_that_panics_releases_its_reservation() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    *engine.during_start.lock().unwrap() = Some(Box::new(|_, _| panic!("start failed")));
    let opened = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        link.open(request(&owner("p"), "r1"), "/bin/sh".into())
    }));
    assert!(opened.is_err());
    assert_eq!(hub.size_of(&owner("p"), "anything"), None);
    let again = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap();
    assert_eq!(engine.starts.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert_eq!(hub.list(&owner("p"))[0].id, again.id);
}

#[test]
fn a_terminal_closed_while_starting_is_not_answered() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let closer = Arc::clone(&hub);
    *engine.during_start.lock().unwrap() = Some(Box::new(move |id, _| {
        closer.close(&owner("p"), id).unwrap();
    }));
    assert_eq!(
        link.open(request(&owner("p"), "r1"), "/bin/sh".into())
            .map(|entry| entry.id),
        Err(TerminalError::NotFound)
    );
    assert!(hub.list(&owner("p")).is_empty());
    assert_eq!(engine.recorded.0.lock().unwrap().as_slice(), ["close"]);
}

#[test]
fn a_close_during_start_waits_until_the_open_commits() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let release = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
    let started = Arc::new((Mutex::new(None), std::sync::Condvar::new()));
    let release_for_start = Arc::clone(&release);
    let started_for_start = Arc::clone(&started);
    *engine.during_start.lock().unwrap() = Some(Box::new(move |id, _| {
        {
            let (seen, wake) = &*started_for_start;
            *seen.lock().unwrap() = Some(id.to_owned());
            wake.notify_all();
        }
        let (go, wake) = &*release_for_start;
        let mut go = go.lock().unwrap();
        while !*go {
            go = wake.wait(go).unwrap();
        }
    }));
    let opening =
        std::thread::spawn(move || link.open(request(&owner("p"), "r1"), "/bin/sh".into()));
    let id = {
        let (seen, wake) = &*started;
        let mut seen = seen.lock().unwrap();
        while seen.is_none() {
            seen = wake.wait(seen).unwrap();
        }
        seen.clone().unwrap()
    };
    let closing = Arc::clone(&hub);
    let closing_id = id.clone();
    let closed = std::thread::spawn(move || closing.close(&owner("p"), &closing_id));
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(
        engine.recorded.0.lock().unwrap().is_empty(),
        "close reached the helper before open committed"
    );
    {
        let (go, wake) = &*release;
        *go.lock().unwrap() = true;
        wake.notify_all();
    }
    let opened = opening.join().unwrap().unwrap();
    assert!(closed.join().unwrap().is_ok());
    assert_eq!(opened.id, id);
    assert!(hub.list(&owner("p")).is_empty());
}

#[test]
fn program_status_updates_entry_and_announces_list() {
    let (hub, engine) = setup();
    let (link, mut out) = hub.connect(owner("p"));
    let entry = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap();
    let _ = link.list().unwrap();
    assert_eq!(out.try_recv(), None);

    let events = engine.events.lock().unwrap().clone().unwrap();
    let status = ProgramStatus {
        state: ProgramStatusState::Blocked,
        kind: Some(ProgramBlockedKind::Permission),
        progress: None,
        app: Some("claude-code".into()),
        title: None,
        msg: Some("Allow running tests?".into()),
    };
    events.program_status(&entry.id, Some(status.clone()));
    assert_eq!(out.try_recv(), Some(TerminalSignal::Listed));

    let listed = hub.list(&owner("p"));
    let stamped = listed[0].program_status.as_ref().expect("status set");
    assert_eq!(stamped.status, status);
    assert_eq!(stamped.updated_at_ms, 1_000);

    // Repeating the exact same status does not re-announce.
    events.program_status(&entry.id, Some(status));
    assert_eq!(out.try_recv(), None);

    // Clearing removes it and announces.
    events.program_status(&entry.id, None);
    assert_eq!(out.try_recv(), Some(TerminalSignal::Listed));
    assert_eq!(hub.list(&owner("p"))[0].program_status, None);

    // Exiting drops any live status atomically and preserves settled `done`.
    let done = ProgramStatus {
        state: ProgramStatusState::Done,
        kind: None,
        progress: None,
        app: Some("claude-code".into()),
        title: None,
        msg: Some("Finished".into()),
    };
    events.exited(&entry.id, Some(0), Some(done.clone()));
    assert_eq!(out.try_recv(), Some(TerminalSignal::Listed));
    assert_eq!(
        hub.list(&owner("p"))[0]
            .program_status
            .as_ref()
            .map(|s| &s.status),
        Some(&done)
    );

    // Post-exit live (working/blocked) status is ignored.
    events.program_status(
        &entry.id,
        Some(ProgramStatus {
            state: ProgramStatusState::Working,
            kind: None,
            progress: Some(50),
            app: Some("claude-code".into()),
            title: None,
            msg: None,
        }),
    );
    assert_eq!(out.try_recv(), None);
    assert_eq!(
        hub.list(&owner("p"))[0]
            .program_status
            .as_ref()
            .map(|s| &s.status),
        Some(&done)
    );
}

#[test]
fn open_clears_reservation_on_spawn_failure() {
    let (hub, engine) = setup();
    *engine.next_error.lock().unwrap() = Some(TerminalError::Spawn("shell missing".into()));
    let req = request(&owner("p"), "spawn-fail");
    let failed = hub.open(req.clone(), "/bin/sh".into());
    assert_eq!(failed, Err(TerminalError::Spawn("shell missing".into())));
    assert!(hub.list(&owner("p")).is_empty());

    // A later retry with the same request_id can now succeed.
    let retry = hub.open(req, "/bin/sh".into()).unwrap();
    assert_eq!(retry.request_id, "spawn-fail");
    assert_eq!(hub.list(&owner("p")).len(), 1);
}

struct OneAccount;
impl Processes for OneAccount {
    fn facts(&self, _pid: u32) -> Option<ProcessFacts> {
        None
    }
    fn own_uid(&self) -> u32 {
        501
    }
}

struct Here;
impl TerminalHost for Here {
    fn folder(&self, folder: &std::path::Path) -> Option<std::path::PathBuf> {
        Some(folder.to_path_buf())
    }
    fn login_shell(&self) -> std::path::PathBuf {
        "/bin/zsh".into()
    }
}

/// A store whose files cannot be removed.
#[derive(Default)]
struct Unremovable(MemoryResumeStore);
impl ResumeStore for Unremovable {
    fn settings(&self) -> ResumeSettings {
        self.0.settings()
    }
    fn record(&self) -> ResumeRecord {
        self.0.record()
    }
    fn save_settings(&self, settings: &ResumeSettings) -> Result<(), String> {
        self.0.save_settings(settings)
    }
    fn saved(&self) -> Vec<SavedTerminal> {
        self.0.saved()
    }
    fn save(&self, saved: &SavedTerminal) -> Result<(), String> {
        self.0.save(saved)
    }
    fn remove(&self, _id: &str) -> Result<(), String> {
        Err("read-only".into())
    }
    fn commit(&self, write: &ResumeWrite) -> Result<(), String> {
        if !write.remove.is_empty() {
            return Err("read-only".into());
        }
        self.0.commit(write)
    }
}

fn kept_nvim() -> SavedTerminal {
    SavedTerminal {
        id: "t_kept".into(),
        request_id: "r_kept".into(),
        title: "edit".into(),
        organization: "org".into(),
        principal: "ana".into(),
        channel_id: None,
        conversation_id: None,
        folder: "/tmp".into(),
        kind: SavedKind::Shell,
        cols: 80,
        rows: 24,
        record: SavedRecord {
            pid: 10,
            started: None,
            uid: 501,
            argv: vec!["nvim".into()],
            cwd: None,
            owner_cwd: None,
            time: 1,
            saved_at_ms: 1,
            resumed: false,
        },
        generation: 0,
    }
}

fn resuming(store: Arc<dyn ResumeStore>) -> (Arc<TerminalHub>, Arc<FakeEngine>) {
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: vec![ResumeRule {
                program: "nvim".into(),
                folder: None,
                args: Vec::new(),
                action: RuleAction::Allow,
            }],
        })
        .unwrap();
    store.save(&kept_nvim()).unwrap();
    let engine = Arc::new(FakeEngine::default());
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store,
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().expect("hook");
    hook(Vec::new(), Vec::new());
    (hub, engine)
}

#[test]
fn a_deferred_restore_does_not_bring_back_a_forget_or_a_disable() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, _engine) = resuming(store.clone());
    let during = Arc::clone(&hub);
    hub.arm_resume_window(move || {
        during.forget_saved(&owner("ana"), "t_kept").unwrap();
    });
    assert_eq!(hub.resume_saved(&Here), 0);
    assert!(store.saved().is_empty());
    assert!(hub.list(&owner("ana")).is_empty());
    assert!(hub.resume_settings().unwrap().enabled);

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, _engine) = resuming(store.clone());
    let during = Arc::clone(&hub);
    hub.arm_resume_window(move || {
        during
            .set_resume_settings(
                &owner("ana"),
                ResumeSettings {
                    enabled: false,
                    rules: vec![ResumeRule {
                        program: "nvim".into(),
                        folder: None,
                        args: Vec::new(),
                        action: RuleAction::Allow,
                    }],
                },
            )
            .unwrap();
    });
    assert_eq!(hub.resume_saved(&Here), 0);
    assert!(store.saved().is_empty());
    assert!(!hub.resume_settings().unwrap().enabled);
    assert!(hub.list(&owner("ana")).is_empty());
}

#[test]
fn a_forget_or_a_disable_after_revalidation_waits_for_admission() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    let waiting = Arc::clone(&hub);
    let started = Arc::clone(&engine);
    let still_kept = Arc::clone(&store);
    let arrived = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let finished = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let starts_at_forget = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let forget_outcome = Arc::new(std::sync::Mutex::new(None));
    let arrived_in_window = Arc::clone(&arrived);
    let finished_in_window = Arc::clone(&finished);
    let starts_for_forget = Arc::clone(&starts_at_forget);
    let forget_outcome_in_window = Arc::clone(&forget_outcome);
    hub.arm_admission_window(move || {
        let arrived = Arc::clone(&arrived_in_window);
        let finished = Arc::clone(&finished_in_window);
        let starts_for_forget = Arc::clone(&starts_for_forget);
        let forget_outcome = Arc::clone(&forget_outcome_in_window);
        std::thread::spawn(move || {
            arrived.store(true, std::sync::atomic::Ordering::SeqCst);
            let outcome = waiting.forget_saved(&owner("ana"), "t_kept");
            starts_for_forget.store(
                started.starts.load(std::sync::atomic::Ordering::SeqCst),
                std::sync::atomic::Ordering::SeqCst,
            );
            *forget_outcome.lock().unwrap() = Some(outcome);
            finished.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        while !arrived_in_window.load(std::sync::atomic::Ordering::SeqCst) {
            std::thread::yield_now();
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!finished_in_window.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(still_kept.saved().len(), 1);
    });
    assert_eq!(hub.resume_saved(&Here), 1);
    while !finished.load(std::sync::atomic::Ordering::SeqCst) {
        std::thread::yield_now();
    }
    assert_eq!(
        starts_at_forget.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    assert!(forget_outcome.lock().unwrap().take().unwrap().is_ok());
    assert!(store.saved().is_empty());
    assert_eq!(
        engine.forgotten.lock().unwrap().as_slice(),
        ["t_kept".to_owned()]
    );

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    let waiting = Arc::clone(&hub);
    let started = Arc::clone(&engine);
    let still_kept = Arc::clone(&store);
    let arrived = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let finished = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let starts_at_disable = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let disable_outcome = Arc::new(std::sync::Mutex::new(None));
    let arrived_in_window = Arc::clone(&arrived);
    let finished_in_window = Arc::clone(&finished);
    let starts_for_disable = Arc::clone(&starts_at_disable);
    let disable_outcome_in_window = Arc::clone(&disable_outcome);
    hub.arm_admission_window(move || {
        let arrived = Arc::clone(&arrived_in_window);
        let finished = Arc::clone(&finished_in_window);
        let starts_for_disable = Arc::clone(&starts_for_disable);
        let disable_outcome = Arc::clone(&disable_outcome_in_window);
        let during = Arc::clone(&waiting);
        std::thread::spawn(move || {
            arrived.store(true, std::sync::atomic::Ordering::SeqCst);
            let outcome = during.set_resume_settings(
                &owner("ana"),
                ResumeSettings {
                    enabled: false,
                    rules: vec![ResumeRule {
                        program: "nvim".into(),
                        folder: None,
                        args: Vec::new(),
                        action: RuleAction::Allow,
                    }],
                },
            );
            starts_for_disable.store(
                started.starts.load(std::sync::atomic::Ordering::SeqCst),
                std::sync::atomic::Ordering::SeqCst,
            );
            *disable_outcome.lock().unwrap() = Some(outcome);
            finished.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        while !arrived_in_window.load(std::sync::atomic::Ordering::SeqCst) {
            std::thread::yield_now();
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(!finished_in_window.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(still_kept.saved().len(), 1);
        assert!(waiting.resume_settings().unwrap().enabled);
    });
    assert_eq!(hub.resume_saved(&Here), 1);
    while !finished.load(std::sync::atomic::Ordering::SeqCst) {
        std::thread::yield_now();
    }
    assert_eq!(
        starts_at_disable.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    assert!(disable_outcome.lock().unwrap().take().unwrap().is_ok());
    assert!(store.saved().is_empty());
    assert!(!hub.resume_settings().unwrap().enabled);
    assert_eq!(
        engine.forgotten.lock().unwrap().as_slice(),
        ["t_kept".to_owned()]
    );
}

#[test]
fn a_report_made_as_a_resumed_program_starts_is_kept_over_the_old_record() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    *engine.during_start.lock().unwrap() = Some(Box::new(|id, events| {
        events.resume(
            id,
            ResumeChange::Saved(AcceptedRecord {
                pid: 20,
                started: None,
                uid: 501,
                argv: vec!["nvim".into(), "-S".into(), "s.vim".into()],
                cwd: None,
                owner_cwd: None,
                time: 2,
            }),
            0,
        );
    }));
    assert_eq!(hub.resume_saved(&Here), 1);
    // A rename saves what the terminal holds; that is the fresh report.
    hub.rename(&owner("ana"), "t_kept", "renamed".into())
        .unwrap();
    let saved = store.saved();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].title, "renamed");
    assert_eq!(saved[0].record.pid, 20);
    assert!(!saved[0].record.resumed);
}

#[test]
fn a_forget_the_helper_does_not_record_leaves_the_file() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    engine
        .refuse_forget
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.forget_saved(&owner("ana"), "t_kept"),
        Err(TerminalError::Unavailable)
    );
    assert_eq!(store.saved().len(), 1);
}

#[test]
fn forgetting_a_kept_program_whose_file_stays_is_refused() {
    let (hub, _engine) = resuming(Arc::new(Unremovable::default()));
    assert!(matches!(
        hub.forget_saved(&owner("ana"), "t_kept"),
        Err(TerminalError::Storage(_))
    ));
    assert_eq!(hub.saved_programs(&owner("ana")).len(), 1);
}

#[test]
fn a_terminal_started_by_run_comes_back_as_a_run() {
    let store = Arc::new(MemoryResumeStore::default());
    let mut kept = kept_nvim();
    kept.kind = SavedKind::Run {
        command: "nvim".into(),
    };
    let (hub, _engine) = resuming(store.clone());
    // Over the shell record `resuming` keeps.
    store.save(&kept).unwrap();
    assert_eq!(hub.resume_saved(&Here), 1);
    let listed = hub.list(&owner("ana"));
    assert_eq!(
        listed
            .iter()
            .find(|entry| entry.id == "t_kept")
            .map(|entry| &entry.kind),
        Some(&TerminalKind::Run {
            command: "nvim".into()
        })
    );
    // Saved again as it was: a Run.
    hub.rename(&owner("ana"), "t_kept", "renamed".into())
        .unwrap();
    assert_eq!(
        store.saved()[0].kind,
        SavedKind::Run {
            command: "nvim".into()
        }
    );
}

/// Opens `t_kept` and has its program report, so the store and the terminal
/// both hold a record. Answers the hub and where the engine reports.
fn kept_and_reported(store: Arc<MemoryResumeStore>) -> (Arc<TerminalHub>, Arc<dyn EngineEvents>) {
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let events = engine.events.lock().unwrap().clone().expect("started");
    events.resume(
        "t_kept",
        ResumeChange::Saved(AcceptedRecord {
            pid: 20,
            started: None,
            uid: 501,
            argv: vec!["nvim".into()],
            cwd: None,
            owner_cwd: None,
            time: 2,
        }),
        0,
    );
    assert_eq!(store.saved()[0].record.pid, 20);
    (hub, events)
}

/// Runs `change` on another thread while the write lock is held, lets it
/// reach the lock, then freezes and lets it go: a change that looked at the
/// freeze before waiting for the lock would act on a stale answer.
fn across_a_freeze(hub: &Arc<TerminalHub>, change: impl FnOnce() + Send + 'static) {
    let held = hub.hold_resume_writes();
    let waiting = std::thread::spawn(change);
    std::thread::sleep(std::time::Duration::from_millis(200));
    hub.mark_frozen();
    drop(held);
    waiting.join().unwrap();
}

#[test]
fn a_forget_waiting_on_the_lock_as_the_gateway_freezes_keeps_the_record() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, events) = kept_and_reported(store.clone());
    across_a_freeze(&hub, move || {
        events.resume("t_kept", ResumeChange::Forget, 0)
    });
    assert_eq!(store.saved().len(), 1);
}

#[test]
fn a_terminal_ending_as_the_gateway_freezes_keeps_its_record() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, events) = kept_and_reported(store.clone());
    across_a_freeze(&hub, move || events.exited("t_kept", Some(0), None));
    assert_eq!(store.saved().len(), 1);
}

#[test]
fn a_thread_ending_while_the_gateway_is_frozen_keeps_the_record_and_drops_the_row() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, events) = kept_and_reported(store.clone());
    across_a_freeze(&hub, move || events.thread_ended("t_kept"));
    assert_eq!(store.saved().len(), 1);
    assert!(hub
        .list(&owner("ana"))
        .iter()
        .all(|entry| entry.id != "t_kept"));
}

#[test]
fn a_thread_ending_forgets_a_kept_program_and_drops_the_row() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, events) = kept_and_reported(store.clone());
    events.thread_ended("t_kept");
    assert!(store.saved().is_empty());
    assert!(hub
        .list(&owner("ana"))
        .iter()
        .all(|entry| entry.id != "t_kept"));
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.cause, ResumeCause::Helper);
    assert_eq!(forget.initiator, "gateway");
    assert_eq!(forget.target, "t_kept");
    assert_eq!(forget.before, "saved");
    assert_eq!(forget.after, "gone");
}

#[test]
fn a_missing_terminal_does_not_keep_a_transaction_gate() {
    let (hub, _engine) = setup();
    for index in 0..32 {
        let id = format!("missing-{index}");
        let _ = hub.close(&owner("ana"), &id);
        let _ = hub.rename(&owner("ana"), &id, "logs".into());
    }
    assert_eq!(hub.gate_count(), 0);
}

#[test]
fn a_closed_terminal_does_not_keep_a_transaction_gate() {
    let (hub, _engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    assert_eq!(hub.gate_count(), 0);
    link.close(&id).unwrap();
    assert_eq!(hub.gate_count(), 0);
}

#[test]
fn a_forget_whose_commit_fails_leaves_the_file_without_an_audit() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    store
        .fail_audit
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        hub.forget_saved(&owner("ana"), "t_kept"),
        Err(TerminalError::Storage(_))
    ));
    assert_eq!(store.saved().len(), 1);
    assert!(store
        .audits()
        .iter()
        .all(|audit| audit.fact != ResumeFact::Forget));
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(
        vec![described(
            "t_kept",
            ipc::SessionLife::Running,
            ipc::InventoryResume::Forgotten,
        )],
        Vec::new(),
    );
    assert_eq!(store.saved().len(), 1);
    assert!(store
        .audits()
        .iter()
        .all(|audit| audit.fact != ResumeFact::Forget));
    store
        .fail_audit
        .store(false, std::sync::atomic::Ordering::SeqCst);
    hook(
        vec![described(
            "t_kept",
            ipc::SessionLife::Running,
            ipc::InventoryResume::Unset,
        )],
        Vec::new(),
    );
    assert_eq!(store.saved().len(), 1);
    hook(
        vec![described(
            "t_kept",
            ipc::SessionLife::Running,
            ipc::InventoryResume::Forgotten,
        )],
        Vec::new(),
    );
    assert!(store.saved().is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.cause, ResumeCause::Helper);
    assert_eq!(forget.initiator, "program");
}

#[test]
fn a_close_records_the_person_who_closed_it() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, _engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    hub.close(&owner("ana"), "t_kept").unwrap();
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.cause, ResumeCause::Person);
    assert_eq!(forget.initiator, "org:ana");
    assert_eq!(forget.target, "t_kept");
    assert_eq!(forget.before, "saved");
    assert_eq!(forget.after, "gone");
}

#[test]
fn a_close_whose_pump_ends_first_records_the_person() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let events = engine.events.lock().unwrap().clone().expect("started");
    engine
        .confirm_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    *engine.during_close.lock().unwrap() = Some(Box::new(move || {
        events.thread_ended("t_kept");
    }));
    hub.close(&owner("ana"), "t_kept").unwrap();
    let forgets: Vec<_> = store
        .audits()
        .into_iter()
        .filter(|audit| audit.fact == ResumeFact::Forget)
        .collect();
    assert_eq!(forgets.len(), 1);
    assert_eq!(forgets[0].cause, ResumeCause::Person);
    assert_eq!(forgets[0].initiator, "org:ana");
    assert!(store.saved().is_empty());
}

#[test]
fn a_close_whose_pump_ends_first_and_whose_commit_fails_leaves_the_file() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let events = engine.events.lock().unwrap().clone().expect("started");
    engine
        .confirm_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    *engine.during_close.lock().unwrap() = Some(Box::new(move || {
        events.thread_ended("t_kept");
    }));
    store
        .fail_audit
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Storage(_))
    ));
    assert_eq!(store.saved().len(), 1);
    assert!(store
        .audits()
        .iter()
        .all(|audit| audit.fact != ResumeFact::Forget));
    store
        .fail_audit
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), Vec::new());
    assert_eq!(store.saved().len(), 1);
    assert!(store.record().pending.is_empty());
    assert!(store
        .audits()
        .iter()
        .all(|audit| audit.fact != ResumeFact::Forget));
}

#[test]
fn a_failed_forget_commit_is_not_a_pending_entry() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let events = engine.events.lock().unwrap().clone().expect("started");
    store
        .fail_audit
        .store(true, std::sync::atomic::Ordering::SeqCst);
    events.resume("t_kept", ResumeChange::Forget, 4);
    assert_eq!(store.saved().len(), 1);
    assert!(store.record().pending.is_empty());
    store
        .fail_audit
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let mut session = described(
        "t_kept",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Forgotten,
    );
    session.resume_revision = 4;
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(vec![session], Vec::new());
    assert!(store.saved().is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.cause, ResumeCause::Helper);
    assert_eq!(forget.initiator, "program");
}

#[test]
fn a_close_whose_file_delete_fails_writes_no_pending_entry() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    store
        .fail_audit
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Storage(_))
    ));
    assert!(store
        .audits()
        .iter()
        .all(|audit| audit.fact != ResumeFact::Forget));
    assert_eq!(store.saved().len(), 1);
    store
        .fail_audit
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), Vec::new());
    assert_eq!(store.saved().len(), 1);
    assert!(store.record().pending.is_empty());
    assert!(store
        .audits()
        .iter()
        .all(|audit| audit.fact != ResumeFact::Forget));
}

#[test]
fn a_close_waits_for_the_resume_lock_before_it_reaches_the_engine() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let held = hub.hold_resume_writes();
    let closing = Arc::clone(&hub);
    let done = std::thread::spawn(move || closing.close(&owner("ana"), "t_kept").unwrap());
    let start = std::time::Instant::now();
    let mut sent = false;
    while start.elapsed() < std::time::Duration::from_millis(500) {
        if engine
            .recorded
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|line| line == "close")
        {
            sent = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        !sent,
        "close reached the engine while the resume lock was held"
    );
    assert_eq!(store.saved().len(), 1);
    assert!(hub
        .list(&owner("ana"))
        .iter()
        .any(|entry| entry.id == "t_kept"));
    drop(held);
    done.join().unwrap();
    assert!(store.saved().is_empty());
}

struct Idle;

impl RunningTerminal for Idle {
    fn send(&self, _command: EngineCommand) -> Result<(), TerminalError> {
        Ok(())
    }
}

struct SnapshotEngine {
    sessions: Mutex<Vec<ipc::InventorySession>>,
    omitted: Mutex<Vec<String>>,
    starts: std::sync::atomic::AtomicUsize,
    hook: Mutex<Option<ipc::InventoryHook>>,
    bound: Mutex<Vec<(String, Arc<dyn EngineEvents>)>>,
    refuse_rename: std::sync::atomic::AtomicBool,
    refuse_forget: std::sync::atomic::AtomicBool,
    retain: std::sync::atomic::AtomicBool,
    refuse_retention: std::sync::atomic::AtomicBool,
    unknown_retention: std::sync::atomic::AtomicBool,
}

impl TerminalEngine for SnapshotEngine {
    fn start(
        &self,
        _id: &str,
        _spec: &StartSpec,
        _events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        self.starts
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(Box::new(Idle))
    }

    fn inventory(&self) -> Option<Vec<ipc::InventorySession>> {
        Some(self.sessions.lock().unwrap().clone())
    }

    fn omitted(&self) -> Vec<String> {
        self.omitted.lock().unwrap().clone()
    }

    fn on_inventory(&self, hook: ipc::InventoryHook) {
        *self.hook.lock().unwrap() = Some(hook);
    }

    fn wait_ready(&self, _limit: std::time::Duration) -> bool {
        true
    }

    fn bind(
        &self,
        id: &str,
        events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        self.bound.lock().unwrap().push((id.to_owned(), events));
        Ok(Box::new(Idle))
    }

    fn rename_session(
        &self,
        id: &str,
        title: &str,
    ) -> Result<Option<RecordedRename>, TerminalError> {
        if self.refuse_rename.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(TerminalError::Unavailable);
        }
        let mut sessions = self.sessions.lock().unwrap();
        let Some(session) = sessions.iter_mut().find(|session| session.id == id) else {
            return Err(TerminalError::Unavailable);
        };
        let Some(identity) = session.spec.identity.as_mut() else {
            return Err(TerminalError::Unavailable);
        };
        identity.title = title.to_owned();
        Ok(None)
    }

    fn forget_resume(&self, id: &str, revision: Option<u64>) -> Result<(), TerminalError> {
        if self.refuse_forget.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(TerminalError::Unavailable);
        }
        let mut sessions = self.sessions.lock().unwrap();
        if let Some(session) = sessions.iter_mut().find(|session| session.id == id) {
            let newer = revision.is_some_and(|expected| session.resume_revision != expected);
            if !newer {
                session.resume = ipc::InventoryResume::Forgotten;
            }
        }
        Ok(())
    }

    fn set_retention(&self, enabled: bool) -> Result<(), TerminalError> {
        if self
            .unknown_retention
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return Err(TerminalError::Unknown);
        }
        if self
            .refuse_retention
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return Err(TerminalError::Refused);
        }
        self.retain
            .store(enabled, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }
}

impl SnapshotEngine {
    fn note_save(&self, id: &str, record: AcceptedRecord) {
        if !self.retain.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let mut sessions = self.sessions.lock().unwrap();
        let Some(session) = sessions.iter_mut().find(|session| session.id == id) else {
            return;
        };
        session.resume = ipc::InventoryResume::Saved { record };
    }
}

fn described(
    id: &str,
    life: ipc::SessionLife,
    resume: ipc::InventoryResume,
) -> ipc::InventorySession {
    ipc::InventorySession {
        id: id.into(),
        spec: StartSpec {
            folder: "/tmp".into(),
            shell: "/bin/zsh".into(),
            kind: TerminalKind::Shell,
            size: size(80, 24),
            resume_token: None,
            resume: None,
            identity: Some(SessionIdentity {
                organization: "org".into(),
                principal: "ana".into(),
                request_id: format!("r_{id}"),
                title: id.into(),
                channel_id: None,
                conversation_id: None,
                runs_on: "here".into(),
                started_at_ms: 1,
            }),
        },
        life,
        program_status: None,
        resume,
        resume_revision: 0,
    }
}

#[test]
fn an_inventory_snapshot_registers_rows_before_resume_starts_anything() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: vec![ResumeRule {
                program: "nvim".into(),
                folder: None,
                args: Vec::new(),
                action: RuleAction::Allow,
            }],
        })
        .unwrap();
    for id in ["t_live", "t_exited", "t_held"] {
        let mut saved = kept_nvim();
        saved.id = id.into();
        saved.request_id = format!("r_{id}");
        store.save(&saved).unwrap();
    }
    let resume = AcceptedRecord {
        pid: 20,
        started: None,
        uid: 501,
        argv: vec!["nvim".into(), "notes".into()],
        cwd: None,
        owner_cwd: None,
        time: 2,
    };
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![
            described(
                "t_live",
                ipc::SessionLife::Running,
                ipc::InventoryResume::Saved {
                    record: resume.clone(),
                },
            ),
            described(
                "t_exited",
                ipc::SessionLife::Exited { status: Some(0) },
                ipc::InventoryResume::Unset,
            ),
        ]),
        omitted: Mutex::new(vec!["t_held".into()]),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(false),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(
        engine.sessions.lock().unwrap().clone(),
        engine.omitted.lock().unwrap().clone(),
    );
    let listed = hub.list(&owner("ana"));
    let live = listed.iter().find(|entry| entry.id == "t_live").unwrap();
    assert!(live.ended.is_none());
    assert_eq!(live.resume_command.as_deref(), Some("nvim notes"));
    let exited = listed.iter().find(|entry| entry.id == "t_exited").unwrap();
    assert!(exited.ended.is_some());
    assert!(listed.iter().all(|entry| entry.id != "t_held"));
    let saved = store.saved();
    assert!(saved
        .iter()
        .any(|saved| saved.id == "t_live" && saved.record.argv == ["nvim", "notes"]));
    assert!(saved.iter().all(|saved| saved.id != "t_exited"));
    assert!(saved.iter().any(|saved| saved.id == "t_held"));
    assert_eq!(hub.resume_saved(&Here), 0);
    assert_eq!(engine.starts.load(std::sync::atomic::Ordering::SeqCst), 0);
    *engine.sessions.lock().unwrap() = vec![described(
        "t_live",
        ipc::SessionLife::Exited { status: None },
        ipc::InventoryResume::Saved { record: resume },
    )];
    hook(engine.sessions.lock().unwrap().clone(), Vec::new());
    let listed = hub.list(&owner("ana"));
    assert!(listed
        .iter()
        .find(|entry| entry.id == "t_live")
        .unwrap()
        .ended
        .is_some());
    assert!(listed.iter().all(|entry| entry.id != "t_exited"));
    assert!(store.saved().iter().all(|saved| saved.id != "t_live"));
}

#[test]
fn a_cleared_program_status_is_gone_after_the_next_inventory() {
    let mut session = described(
        "t_live",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Unset,
    );
    session.program_status = Some(ProgramStatus {
        state: ProgramStatusState::Working,
        kind: None,
        progress: None,
        app: Some("nvim".into()),
        title: None,
        msg: None,
    });
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![session.clone()]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(false),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::new(Some(engine.clone()), Arc::new(Fixed));
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(vec![session.clone()], Vec::new());
    assert_eq!(
        hub.list(&owner("ana"))[0]
            .program_status
            .as_ref()
            .map(|status| status.status.state),
        Some(ProgramStatusState::Working)
    );
    session.program_status = None;
    hook(vec![session], Vec::new());
    assert_eq!(hub.list(&owner("ana"))[0].program_status, None);
}

#[test]
fn a_pump_that_ended_is_not_adopted_again() {
    let session = described(
        "t_live",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Unset,
    );
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![session.clone()]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(false),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::new(Some(engine.clone()), Arc::new(Fixed));
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(vec![session], Vec::new());
    assert_eq!(hub.list(&owner("ana"))[0].id, "t_live");
    let events = engine
        .bound
        .lock()
        .unwrap()
        .iter()
        .find(|(id, _)| id == "t_live")
        .map(|(_, events)| Arc::clone(events))
        .expect("bound");
    events.thread_ended("t_live");
    assert!(hub.list(&owner("ana")).is_empty());
    hook(Vec::new(), Vec::new());
    assert!(hub
        .list(&owner("ana"))
        .iter()
        .all(|entry| entry.id != "t_live"));
    let exited = described(
        "t_screen",
        ipc::SessionLife::Exited { status: Some(0) },
        ipc::InventoryResume::Unset,
    );
    hook(vec![exited], Vec::new());
    let listed = hub.list(&owner("ana"));
    assert!(listed.iter().all(|entry| entry.id != "t_live"));
    let screen = listed.iter().find(|entry| entry.id == "t_screen").unwrap();
    assert!(screen.ended.is_some());
}

fn snapshot_of(sessions: Vec<ipc::InventorySession>) -> Arc<SnapshotEngine> {
    Arc::new(SnapshotEngine {
        sessions: Mutex::new(sessions),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(false),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    })
}

fn kept_hub(engine: Arc<SnapshotEngine>) -> (Arc<TerminalHub>, Arc<MemoryResumeStore>) {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: vec![ResumeRule {
                program: "nvim".into(),
                folder: None,
                args: Vec::new(),
                action: RuleAction::Allow,
            }],
        })
        .unwrap();
    let hub = TerminalHub::with_resume(
        Some(engine),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    (hub, store)
}

#[test]
fn a_pump_that_ends_before_restore_is_not_adopted_again() {
    let record = AcceptedRecord {
        pid: 20,
        started: None,
        uid: 501,
        argv: vec!["nvim".into()],
        cwd: None,
        owner_cwd: None,
        time: 2,
    };
    let session = described(
        "t_live",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Saved { record },
    );
    let engine = snapshot_of(vec![session.clone()]);
    let (hub, store) = kept_hub(engine.clone());
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(vec![session], Vec::new());
    assert_eq!(hub.open_count(), 1);
    assert_eq!(store.saved().len(), 1);
    let events = engine
        .bound
        .lock()
        .unwrap()
        .iter()
        .find(|(id, _)| id == "t_live")
        .map(|(_, events)| Arc::clone(events))
        .expect("bound");
    events.thread_ended("t_live");
    assert_eq!(hub.open_count(), 0);
    assert!(store.saved().is_empty());
    assert!(hub.restore_when_ready(std::time::Duration::from_secs(1)));
    assert!(hub.restore());
    assert!(hub.list(&owner("ana")).is_empty());
    assert_eq!(hub.open_count(), 0);
    assert!(store.saved().is_empty());
    assert_eq!(engine.bound.lock().unwrap().len(), 1);
    assert_eq!(hub.resume_saved(&Here), 0);
    assert_eq!(engine.starts.load(std::sync::atomic::Ordering::SeqCst), 0);
}

#[test]
fn restore_adopts_a_snapshot_once() {
    let session = described(
        "t_live",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Unset,
    );
    let engine = snapshot_of(vec![session]);
    let hub = TerminalHub::new(Some(engine.clone()), Arc::new(Fixed));
    assert!(hub.restore());
    assert_eq!(hub.list(&owner("ana"))[0].id, "t_live");
    assert_eq!(hub.open_count(), 1);
    let events = Arc::clone(&engine.bound.lock().unwrap()[0].1);
    events.thread_ended("t_live");
    assert!(hub.list(&owner("ana")).is_empty());
    assert!(hub.restore());
    assert!(hub.list(&owner("ana")).is_empty());
    assert_eq!(hub.open_count(), 0);
    assert_eq!(engine.bound.lock().unwrap().len(), 1);
}

#[test]
fn a_later_snapshot_replaces_the_size_and_the_title() {
    let mut session = described(
        "t_live",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Unset,
    );
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![session.clone()]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(false),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::new(Some(engine.clone()), Arc::new(Fixed));
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(vec![session.clone()], Vec::new());
    assert_eq!(
        hub.size_of(&owner("ana"), "t_live"),
        Some((None, size(80, 24)))
    );
    assert_eq!(hub.list(&owner("ana"))[0].title, "t_live");
    session.spec.size = size(120, 30);
    session.spec.identity.as_mut().unwrap().title = "logs".into();
    hook(vec![session], Vec::new());
    assert_eq!(
        hub.size_of(&owner("ana"), "t_live"),
        Some((None, size(120, 30)))
    );
    assert_eq!(hub.list(&owner("ana"))[0].title, "logs");
}

#[test]
fn a_rename_the_record_refuses_leaves_the_row() {
    let session = described(
        "t_live",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Unset,
    );
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![session.clone()]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(true),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(false),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::new(Some(engine.clone()), Arc::new(Fixed));
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(vec![session], Vec::new());
    assert_eq!(
        hub.rename(&owner("ana"), "t_live", "logs".into()),
        Err(TerminalError::Unavailable)
    );
    assert_eq!(hub.list(&owner("ana"))[0].title, "t_live");
    engine
        .refuse_rename
        .store(false, std::sync::atomic::Ordering::SeqCst);
    hub.rename(&owner("ana"), "t_live", "logs".into()).unwrap();
    assert_eq!(hub.list(&owner("ana"))[0].title, "logs");
    assert_eq!(
        engine.sessions.lock().unwrap()[0]
            .spec
            .identity
            .as_ref()
            .unwrap()
            .title,
        "logs"
    );
}

#[test]
fn turning_resume_off_forgets_the_record_before_the_file_can_return() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: vec![ResumeRule {
                program: "nvim".into(),
                folder: None,
                args: Vec::new(),
                action: RuleAction::Allow,
            }],
        })
        .unwrap();
    let mut kept = kept_nvim();
    kept.id = "t_live".into();
    kept.request_id = "r_t_live".into();
    store.save(&kept).unwrap();
    let mut closed = kept_nvim();
    closed.id = "t_closed".into();
    closed.request_id = "r_t_closed".into();
    store.save(&closed).unwrap();
    let resume = AcceptedRecord {
        pid: 20,
        started: None,
        uid: 501,
        argv: vec!["nvim".into(), "notes".into()],
        cwd: None,
        owner_cwd: None,
        time: 2,
    };
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![described(
            "t_live",
            ipc::SessionLife::Running,
            ipc::InventoryResume::Saved {
                record: resume.clone(),
            },
        )]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(false),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(engine.sessions.lock().unwrap().clone(), Vec::new());
    assert!(store.saved().iter().any(|saved| saved.id == "t_live"));
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: false,
            rules: Vec::new(),
        },
    )
    .unwrap();
    assert!(store.saved().is_empty());
    assert!(matches!(
        engine.sessions.lock().unwrap()[0].resume,
        ipc::InventoryResume::Forgotten
    ));
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: true,
            rules: vec![ResumeRule {
                program: "nvim".into(),
                folder: None,
                args: Vec::new(),
                action: RuleAction::Allow,
            }],
        },
    )
    .unwrap();
    hook(engine.sessions.lock().unwrap().clone(), Vec::new());
    assert!(store.saved().is_empty());
}

#[test]
fn a_forget_resume_off_does_not_take_leaves_the_file() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    let mut kept = kept_nvim();
    kept.id = "t_live".into();
    kept.request_id = "r_t_live".into();
    store.save(&kept).unwrap();
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![described(
            "t_live",
            ipc::SessionLife::Running,
            ipc::InventoryResume::Saved {
                record: AcceptedRecord {
                    pid: 20,
                    started: None,
                    uid: 501,
                    argv: vec!["nvim".into()],
                    cwd: None,
                    owner_cwd: None,
                    time: 2,
                },
            },
        )]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(true),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(true),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(engine.sessions.lock().unwrap().clone(), Vec::new());
    assert_eq!(
        hub.set_resume_settings(
            &owner("ana"),
            ResumeSettings {
                enabled: false,
                rules: Vec::new(),
            },
        ),
        Err(ResumeSettingsError::Rejected)
    );
    assert!(hub.resume_settings().unwrap().enabled);
    assert!(store.saved().iter().any(|saved| saved.id == "t_live"));
    assert!(matches!(
        engine.sessions.lock().unwrap()[0].resume,
        ipc::InventoryResume::Saved { .. }
    ));
}

#[test]
fn enabling_resume_before_inventory_keeps_the_next_save() {
    let saved = |argv: &str| {
        ResumeChange::Saved(AcceptedRecord {
            pid: 30,
            started: None,
            uid: 501,
            argv: vec![argv.into()],
            cwd: None,
            owner_cwd: None,
            time: 4,
        })
    };
    let store = Arc::new(MemoryResumeStore::default());
    let engine = Arc::new(FakeEngine::default());
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let (link, _out) = hub.connect(owner("ana"));
    let id = link
        .open(request(&owner("ana"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    let events = engine.events.lock().unwrap().clone().expect("started");
    events.resume(&id, saved("nvim"), 0);
    assert!(store.saved().is_empty());
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        },
    )
    .unwrap();
    events.resume(&id, saved("vim"), 0);
    assert_eq!(store.saved().len(), 1);
    assert_eq!(store.saved()[0].id, id);
    assert_eq!(store.saved()[0].record.argv, vec!["vim".to_owned()]);
    let audit = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Saved)
        .expect("save");
    assert_eq!(audit.target, id);
    assert_eq!(audit.cause, ResumeCause::Helper);
    assert_eq!(audit.initiator, "program");

    let store = Arc::new(MemoryResumeStore::default());
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(Vec::new()),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(false),
        refuse_retention: std::sync::atomic::AtomicBool::new(false),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let (link, _out) = hub.connect(owner("ana"));
    let id = link
        .open(request(&owner("ana"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        },
    )
    .unwrap();
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(
        vec![described(
            &id,
            ipc::SessionLife::Running,
            ipc::InventoryResume::Saved {
                record: AcceptedRecord {
                    pid: 31,
                    started: None,
                    uid: 501,
                    argv: vec!["nvim".into()],
                    cwd: None,
                    owner_cwd: None,
                    time: 5,
                },
            },
        )],
        Vec::new(),
    );
    assert_eq!(store.saved().len(), 1);
    assert_eq!(store.saved()[0].id, id);
    assert_eq!(store.saved()[0].record.argv, vec!["nvim".to_owned()]);
    assert!(engine.retain.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn a_save_after_resume_is_off_stays_gone_when_resume_comes_back() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: vec![ResumeRule {
                program: "nvim".into(),
                folder: None,
                args: Vec::new(),
                action: RuleAction::Allow,
            }],
        })
        .unwrap();
    let mut kept = kept_nvim();
    kept.id = "t_live".into();
    kept.request_id = "r_t_live".into();
    store.save(&kept).unwrap();
    let record = AcceptedRecord {
        pid: 20,
        started: None,
        uid: 501,
        argv: vec!["nvim".into(), "notes".into()],
        cwd: None,
        owner_cwd: None,
        time: 2,
    };
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![described(
            "t_live",
            ipc::SessionLife::Running,
            ipc::InventoryResume::Saved {
                record: record.clone(),
            },
        )]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(false),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(engine.sessions.lock().unwrap().clone(), Vec::new());
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: false,
            rules: Vec::new(),
        },
    )
    .unwrap();
    engine.note_save("t_live", record);
    assert!(matches!(
        engine.sessions.lock().unwrap()[0].resume,
        ipc::InventoryResume::Forgotten
    ));
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: true,
            rules: vec![ResumeRule {
                program: "nvim".into(),
                folder: None,
                args: Vec::new(),
                action: RuleAction::Allow,
            }],
        },
    )
    .unwrap();
    hook(engine.sessions.lock().unwrap().clone(), Vec::new());
    assert!(store.saved().is_empty());
}

#[test]
fn a_refused_disable_leaves_resume_on_until_the_helper_accepts() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    let mut kept = kept_nvim();
    kept.id = "t_live".into();
    kept.request_id = "r_t_live".into();
    store.save(&kept).unwrap();
    let record = AcceptedRecord {
        pid: 21,
        started: None,
        uid: 501,
        argv: vec!["nvim".into()],
        cwd: None,
        owner_cwd: None,
        time: 3,
    };
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![described(
            "t_live",
            ipc::SessionLife::Running,
            ipc::InventoryResume::Saved {
                record: record.clone(),
            },
        )]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(true),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    let initial = engine.sessions.lock().unwrap().clone();
    hook(initial, Vec::new());
    assert_eq!(
        hub.set_resume_settings(
            &owner("ana"),
            ResumeSettings {
                enabled: false,
                rules: Vec::new(),
            },
        ),
        Err(ResumeSettingsError::Rejected)
    );
    assert!(hub.resume_settings().unwrap().enabled);
    assert!(store.saved().iter().any(|saved| saved.id == "t_live"));
    engine
        .refuse_retention
        .store(false, std::sync::atomic::Ordering::SeqCst);
    engine
        .retain
        .store(false, std::sync::atomic::Ordering::SeqCst);
    hook(engine.sessions.lock().unwrap().clone(), Vec::new());
    assert!(engine.retain.load(std::sync::atomic::Ordering::SeqCst));
    assert!(hub.resume_settings().unwrap().enabled);
    assert!(store.saved().iter().any(|saved| saved.id == "t_live"));
}

#[test]
fn an_enabled_settings_update_cannot_outrun_a_disable() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(Vec::new()),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(false),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let hold = hub.arm_settings_hold();
    let keeping = Arc::clone(&hub);
    let keep = std::thread::spawn(move || {
        keeping
            .set_resume_settings(
                &owner("ana"),
                ResumeSettings {
                    enabled: true,
                    rules: Vec::new(),
                },
            )
            .unwrap();
    });
    hold.wait_entered();
    let disabling = Arc::clone(&hub);
    let turn_off = std::thread::spawn(move || {
        disabling
            .set_resume_settings(
                &owner("ana"),
                ResumeSettings {
                    enabled: false,
                    rules: Vec::new(),
                },
            )
            .unwrap();
    });
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!(
        hold.arrivals(),
        1,
        "the disable ran during the enable input"
    );
    assert!(hub.resume_settings().unwrap().enabled);
    assert!(engine.retain.load(std::sync::atomic::Ordering::SeqCst));
    hold.release();
    keep.join().unwrap();
    turn_off.join().unwrap();
    assert_eq!(
        hub.resume_settings().unwrap().enabled,
        engine.retain.load(std::sync::atomic::Ordering::SeqCst)
    );
}

#[test]
fn closing_while_the_gateway_is_frozen_still_forgets_the_record() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, _) = kept_and_reported(store.clone());
    hub.mark_frozen();
    hub.close(&owner("ana"), "t_kept").unwrap();
    assert!(store.saved().is_empty());
}

#[test]
fn a_reconnect_turns_retention_on_when_settings_are_on() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    let engine = snapshot_of(Vec::new());
    engine
        .retain
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store,
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), Vec::new());
    assert!(engine.retain.load(std::sync::atomic::Ordering::SeqCst));
    assert!(hub.resume_settings().unwrap().enabled);
}

#[test]
fn a_reconnect_forgets_saves_when_settings_are_off() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: false,
            rules: Vec::new(),
        })
        .unwrap();
    let mut kept = kept_nvim();
    kept.id = "t_live".into();
    store.save(&kept).unwrap();
    let engine = snapshot_of(vec![described(
        "t_live",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Saved {
            record: AcceptedRecord {
                pid: 20,
                started: None,
                uid: 501,
                argv: vec!["nvim".into()],
                cwd: None,
                owner_cwd: None,
                time: 2,
            },
        },
    )]);
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    let sessions = engine.sessions.lock().unwrap().clone();
    hook(sessions, Vec::new());
    assert!(!engine.retain.load(std::sync::atomic::Ordering::SeqCst));
    assert!(store.saved().is_empty());
    assert!(!hub.resume_settings().unwrap().enabled);
}

#[test]
fn an_unknown_retention_tell_is_reconciled_from_the_stored_settings() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    let engine = snapshot_of(Vec::new());
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store,
            processes: Arc::new(OneAccount),
        }),
    );
    engine
        .unknown_retention
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.set_resume_settings(
            &owner("ana"),
            ResumeSettings {
                enabled: false,
                rules: Vec::new(),
            },
        ),
        Err(ResumeSettingsError::Unknown)
    );
    assert!(hub.resume_settings().unwrap().enabled);
    engine
        .unknown_retention
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), Vec::new());
    assert!(!engine.retain.load(std::sync::atomic::Ordering::SeqCst));
    assert!(!hub.resume_settings().unwrap().enabled);
}

#[test]
fn a_settings_commit_whose_audit_fails_leaves_the_mirror() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    store.save(&kept_nvim()).unwrap();
    let engine = snapshot_of(vec![described(
        "t_kept",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Saved {
            record: AcceptedRecord {
                pid: 10,
                started: None,
                uid: 501,
                argv: vec!["nvim".into()],
                cwd: None,
                owner_cwd: None,
                time: 1,
            },
        },
    )]);
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    store
        .fail_audit
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        hub.set_resume_settings(
            &owner("ana"),
            ResumeSettings {
                enabled: false,
                rules: Vec::new(),
            },
        ),
        Err(ResumeSettingsError::Storage(_))
    ));
    assert!(hub.resume_settings().unwrap().enabled);
    assert!(store.settings().enabled);
    assert!(store.saved().iter().any(|saved| saved.id == "t_kept"));
    assert!(matches!(
        engine.sessions.lock().unwrap()[0].resume,
        ipc::InventoryResume::Saved { .. }
    ));
    assert!(engine.retain.load(std::sync::atomic::Ordering::SeqCst));
    assert!(store.audits().is_empty());
}

#[test]
fn a_close_whose_file_commit_fails_is_not_success() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    store
        .fail_audit
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Storage(_))
    ));
    assert_eq!(store.saved().len(), 1);
    assert!(hub
        .list(&owner("ana"))
        .iter()
        .all(|entry| entry.id != "t_kept"));
    store
        .fail_audit
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), Vec::new());
    assert_eq!(store.saved().len(), 1);
    assert!(store.record().pending.is_empty());
}

#[test]
fn a_save_after_a_failed_forget_is_not_deleted_on_reconnect() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let events = engine.events.lock().unwrap().clone().expect("started");
    store
        .fail_audit
        .store(true, std::sync::atomic::Ordering::SeqCst);
    events.resume("t_kept", ResumeChange::Forget, 0);
    assert_eq!(store.saved().len(), 1);
    store
        .fail_audit
        .store(false, std::sync::atomic::Ordering::SeqCst);
    events.resume(
        "t_kept",
        ResumeChange::Saved(AcceptedRecord {
            pid: 21,
            started: None,
            uid: 501,
            argv: vec!["vim".into()],
            cwd: None,
            owner_cwd: None,
            time: 3,
        }),
        0,
    );
    assert_eq!(store.saved()[0].record.argv, vec!["vim".to_owned()]);
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), vec!["t_kept".into()]);
    assert_eq!(store.saved().len(), 1);
    assert_eq!(store.saved()[0].record.argv, vec!["vim".to_owned()]);
}

#[test]
fn a_save_committed_during_a_forget_keeps_the_newer_file() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let events = engine.events.lock().unwrap().clone().expect("started");
    let saving = events.clone();
    *engine.during_forget.lock().unwrap() = Some(Box::new(move || {
        saving.resume(
            "t_kept",
            ResumeChange::Saved(AcceptedRecord {
                pid: 22,
                started: None,
                uid: 501,
                argv: vec!["vim".into()],
                cwd: None,
                owner_cwd: None,
                time: 4,
            }),
            4,
        );
    }));
    hub.forget_saved(&owner("ana"), "t_kept").unwrap();
    assert_eq!(store.saved().len(), 1);
    assert_eq!(store.saved()[0].generation, 4);
    assert_eq!(store.saved()[0].record.argv, vec!["vim".to_owned()]);
    let facts: Vec<_> = store.audits().iter().map(|audit| audit.fact).collect();
    assert_eq!(facts.last().copied(), Some(ResumeFact::Saved));
}

#[test]
fn a_rename_whose_file_commit_fails_restores_the_helper_title() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    store
        .fail_audit
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        hub.rename(&owner("ana"), "t_kept", "logs".into()),
        Err(TerminalError::Storage(_))
    ));
    assert_eq!(
        engine.renames.lock().unwrap().as_slice(),
        ["logs".to_owned(), "edit".to_owned()]
    );
    assert_eq!(hub.list(&owner("ana"))[0].title, "edit");
    assert_eq!(store.saved()[0].title, "edit");
}

#[test]
fn a_title_reconcile_does_not_overwrite_a_rename_that_committed() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    *engine.fail_rename_call.lock().unwrap() = Some(1);
    store
        .fail_commits
        .store(1, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        hub.rename(&owner("ana"), "t_kept", "logs".into()),
        Err(TerminalError::Storage(_))
    ));
    *engine.fail_rename_call.lock().unwrap() = None;
    let pause = Arc::new(RenamePause {
        entered: std::sync::atomic::AtomicUsize::new(0),
        release: Mutex::new(false),
        wake: std::sync::Condvar::new(),
    });
    *engine.rename_pause.lock().unwrap() = Some(Arc::clone(&pause));
    let renaming = Arc::clone(&hub);
    let rename =
        std::thread::spawn(move || renaming.rename(&owner("ana"), "t_kept", "build".into()));
    while pause.entered.load(std::sync::atomic::Ordering::SeqCst) == 0 {
        std::thread::yield_now();
    }
    let reached = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = Arc::clone(&reached);
    hub.arm_title_reconcile(Box::new(move || {
        flag.store(true, std::sync::atomic::Ordering::SeqCst);
    }));
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    let reconcile = std::thread::spawn(move || {
        hook(
            vec![described(
                "t_kept",
                ipc::SessionLife::Running,
                ipc::InventoryResume::Unset,
            )],
            Vec::new(),
        );
    });
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(
        !reached.load(std::sync::atomic::Ordering::SeqCst),
        "inventory ran during the rename"
    );
    *pause.release.lock().unwrap() = true;
    pause.wake.notify_all();
    assert!(rename.join().unwrap().is_ok());
    reconcile.join().unwrap();
    let titles = engine.renames.lock().unwrap().clone();
    assert_eq!(titles.last().map(String::as_str), Some("build"));
    assert!(titles
        .iter()
        .skip_while(|title| title.as_str() != "build")
        .all(|title| title == "build"));
    assert_eq!(store.saved()[0].title, "build");
    assert_eq!(hub.list(&owner("ana"))[0].title, "build");
}

#[test]
fn record_copies_follow_one_generation() {
    let forget_rules = [(0, 0, true), (4, 1, false), (1, 4, true), (4, 4, true)];
    for (file, gap, applies) in forget_rules {
        assert_eq!(
            forget_still_applies(file, gap),
            applies,
            "forget file {file} gap {gap}"
        );
    }
    let save_rules = [(0, 1, true), (1, 1, false), (2, 1, false)];
    for (file, gap, applies) in save_rules {
        assert_eq!(
            save_still_applies(file, gap),
            applies,
            "save file {file} gap {gap}"
        );
    }

    let saved = |store: &MemoryResumeStore| store.saved();
    let saved_audit = |store: &MemoryResumeStore, fact: ResumeFact| {
        store
            .audits()
            .into_iter()
            .filter(|audit| audit.fact == fact)
            .collect::<Vec<_>>()
    };

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let events = engine.events.lock().unwrap().clone().expect("started");
    store
        .fail_audit
        .store(true, std::sync::atomic::Ordering::SeqCst);
    events.resume(
        "t_kept",
        ResumeChange::Saved(AcceptedRecord {
            pid: 30,
            started: None,
            uid: 501,
            argv: vec!["vim".into()],
            cwd: None,
            owner_cwd: None,
            time: 9,
        }),
        2,
    );
    assert_eq!(saved(&store)[0].record.argv, vec!["nvim".to_owned()]);
    assert!(saved_audit(&store, ResumeFact::Saved)
        .iter()
        .all(|audit| audit.after != "saved" || audit.initiator != "program"));
    store
        .fail_audit
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    let mut session = described(
        "t_kept",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Saved {
            record: AcceptedRecord {
                pid: 30,
                started: None,
                uid: 501,
                argv: vec!["vim".into()],
                cwd: None,
                owner_cwd: None,
                time: 9,
            },
        },
    );
    session.resume_revision = 2;
    hook(vec![session], Vec::new());
    assert_eq!(saved(&store)[0].record.argv, vec!["vim".to_owned()]);
    assert_eq!(saved(&store)[0].generation, 2);
    let program = saved_audit(&store, ResumeFact::Saved)
        .into_iter()
        .filter(|audit| audit.initiator == "program")
        .collect::<Vec<_>>();
    assert_eq!(program.len(), 1);
    assert_eq!(program[0].cause, ResumeCause::Helper);

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let mut newer = saved(&store).remove(0);
    newer.generation = 4;
    newer.record.argv = vec!["vim".into()];
    store.save(&newer).unwrap();
    let events = engine.events.lock().unwrap().clone().expect("started");
    events.resume("t_kept", ResumeChange::Forget, 1);
    assert_eq!(saved(&store)[0].generation, 4);
    assert!(saved_audit(&store, ResumeFact::Forget).is_empty());

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    engine
        .refuse_forget
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        hub.forget_saved(&owner("ana"), "t_kept"),
        Err(TerminalError::Unavailable)
    ));
    assert_eq!(saved(&store).len(), 1);
    assert!(saved_audit(&store, ResumeFact::Forget).is_empty());

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    engine
        .unknown_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Unknown)
    );
    assert_eq!(hub.list(&owner("ana"))[0].id, "t_kept");
    assert_eq!(saved(&store).len(), 1);
    assert!(saved_audit(&store, ResumeFact::Forget).is_empty());

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, _engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let before = saved(&store);
    let (link, _out) = hub.connect(owner("ana"));
    link.attach("t_kept", "pane", size(80, 24)).unwrap();
    link.detach("t_kept", "pane").unwrap();
    assert_eq!(saved(&store), before);
}

#[test]
fn a_save_during_a_retention_tell_lands_after_that_tell() {
    let store = Arc::new(MemoryResumeStore::default());
    let engine = Arc::new(FakeEngine::default());
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let (link, _out) = hub.connect(owner("ana"));
    let id = link
        .open(request(&owner("ana"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    let events = engine.events.lock().unwrap().clone().expect("started");
    let saving = events.clone();
    let terminal = id.clone();
    let during = Arc::clone(&store);
    let empty_during = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let flag = Arc::clone(&empty_during);
    *engine.during_retention.lock().unwrap() = Some(Box::new(move || {
        flag.store(
            during.saved().is_empty(),
            std::sync::atomic::Ordering::SeqCst,
        );
        saving.resume(
            &terminal,
            ResumeChange::Saved(AcceptedRecord {
                pid: 30,
                started: None,
                uid: 501,
                argv: vec!["nvim".into()],
                cwd: None,
                owner_cwd: None,
                time: 4,
            }),
            1,
        );
    }));
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        },
    )
    .unwrap();
    assert!(empty_during.load(std::sync::atomic::Ordering::SeqCst));
    assert_eq!(store.saved().len(), 1);
    assert_eq!(store.saved()[0].record.argv, vec!["nvim".to_owned()]);
    assert!(matches!(store.record().phase, ResumePhase::On));
    events.resume(
        &id,
        ResumeChange::Saved(AcceptedRecord {
            pid: 31,
            started: None,
            uid: 501,
            argv: vec!["vim".into()],
            cwd: None,
            owner_cwd: None,
            time: 5,
        }),
        2,
    );
    assert_eq!(store.saved().len(), 1);
    assert_eq!(store.saved()[0].record.argv, vec!["vim".to_owned()]);
}

#[test]
fn a_disable_asks_the_helper_about_a_save_pending() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    store
        .commit(&ResumeWrite {
            settings: None,
            phase: None,
            pending: Some(vec![PendingEntry {
                id: "t_owed".into(),
                pending: ResumePending::Save { generation: 1 },
            }]),
            save: Vec::new(),
            remove: Vec::new(),
            audits: Vec::new(),
        })
        .unwrap();
    let engine = Arc::new(FakeEngine::default());
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().expect("hook");
    hook(Vec::new(), Vec::new());
    assert!(matches!(
        store.record().pending.as_slice(),
        [PendingEntry {
            pending: ResumePending::Save { generation: 1 },
            ..
        }]
    ));
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: false,
            rules: Vec::new(),
        },
    )
    .unwrap();
    assert!(engine
        .forgotten
        .lock()
        .unwrap()
        .iter()
        .any(|id| id == "t_owed"));
    assert!(store.record().pending.is_empty());
    assert!(!hub.resume_settings().unwrap().enabled);
}

#[test]
fn a_title_whose_commits_all_fail_keeps_no_debt() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    *engine.fail_rename_call.lock().unwrap() = Some(1);
    store
        .fail_audit
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        hub.rename(&owner("ana"), "t_kept", "logs".into()),
        Err(TerminalError::Storage(_))
    ));
    assert!(store.record().pending.is_empty());
    assert_eq!(store.saved()[0].title, "edit");
}

#[test]
fn a_save_keeps_a_title_the_helper_has_not_taken_back() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    *engine.fail_rename_call.lock().unwrap() = Some(1);
    store
        .fail_commits
        .store(1, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        hub.rename(&owner("ana"), "t_kept", "logs".into()),
        Err(TerminalError::Storage(_))
    ));
    assert!(matches!(
        store.record().pending.as_slice(),
        [PendingEntry {
            pending: ResumePending::Title { generation: 0 },
            ..
        }]
    ));
    *engine.fail_rename_call.lock().unwrap() = None;
    assert_eq!(hub.list(&owner("ana"))[0].title, "edit");
    assert_eq!(store.saved()[0].title, "edit");
    let events = engine.events.lock().unwrap().clone().expect("started");
    events.resume(
        "t_kept",
        ResumeChange::Saved(AcceptedRecord {
            pid: 30,
            started: None,
            uid: 501,
            argv: vec!["nvim".into()],
            cwd: None,
            owner_cwd: None,
            time: 9,
        }),
        3,
    );
    assert_eq!(store.saved()[0].generation, 3);
    assert_eq!(store.saved()[0].title, "edit");
    let mut session = described(
        "t_kept",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Unset,
    );
    session.spec.identity.as_mut().expect("identity").title = "logs".into();
    session.resume_revision = 3;
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(vec![session], Vec::new());
    assert_eq!(hub.list(&owner("ana"))[0].title, "edit");
    assert_eq!(store.saved()[0].title, "edit");
    assert_eq!(
        engine.renames.lock().unwrap().last().map(String::as_str),
        Some("edit")
    );
}

#[test]
fn a_disable_forgets_a_committed_save_and_not_a_failed_one() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let (link, _out) = hub.connect(owner("ana"));
    let id = link
        .open(request(&owner("ana"), "r_new"), "/bin/sh".into())
        .unwrap()
        .id;
    let events = engine.events.lock().unwrap().clone().expect("started");
    store
        .fail_audit
        .store(true, std::sync::atomic::Ordering::SeqCst);
    events.resume(
        &id,
        ResumeChange::Saved(AcceptedRecord {
            pid: 31,
            started: None,
            uid: 501,
            argv: vec!["nvim".into()],
            cwd: None,
            owner_cwd: None,
            time: 10,
        }),
        1,
    );
    assert!(store.saved().iter().all(|saved| saved.id != id));
    assert!(hub
        .list(&owner("ana"))
        .iter()
        .any(|entry| entry.id == id && entry.resume_command.is_none()));
    assert!(store.record().pending.is_empty());
    store
        .fail_audit
        .store(false, std::sync::atomic::Ordering::SeqCst);
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: false,
            rules: Vec::new(),
        },
    )
    .unwrap();
    assert!(store.saved().is_empty());
    let audits = store.audits();
    let settings = audits
        .iter()
        .find(|audit| audit.fact == ResumeFact::Settings && audit.after == "off")
        .expect("settings");
    assert_eq!(settings.target, "gateway");
    assert_eq!(settings.before, "on");
    assert_eq!(settings.after, "off");
    assert_eq!(settings.cause, ResumeCause::Person);
    assert_eq!(settings.initiator, "org:ana");
    let forgotten_files: Vec<_> = audits
        .iter()
        .filter(|audit| audit.fact == ResumeFact::Forget)
        .collect();
    assert_eq!(forgotten_files.len(), 1);
    assert_eq!(forgotten_files[0].target, "t_kept");
    assert_eq!(forgotten_files[0].before, "saved");
    assert_eq!(forgotten_files[0].after, "gone");
    assert_eq!(forgotten_files[0].cause, ResumeCause::Person);
    assert_eq!(forgotten_files[0].initiator, "org:ana");
    assert!(audits.iter().all(|audit| audit.target != id));
    assert!(engine
        .forgotten
        .lock()
        .unwrap()
        .iter()
        .all(|forgotten| forgotten != &id));
    assert!(hub
        .list(&owner("ana"))
        .iter()
        .any(|entry| entry.id == id && entry.resume_command.is_none()));
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), Vec::new());
    assert!(store.saved().is_empty());
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        },
    )
    .unwrap();
    hook(Vec::new(), Vec::new());
    assert!(store.saved().is_empty());
}

#[test]
fn a_replacement_session_still_forgets_the_saved_file() {
    let kept_at = |generation: u64| {
        let mut kept = kept_nvim();
        kept.generation = generation;
        kept
    };
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, _engine) = resuming(store.clone());
    store.save(&kept_at(4)).unwrap();
    assert_eq!(hub.resume_saved(&Here), 1);
    assert_eq!(store.saved()[0].generation, 0);
    hub.forget_saved(&owner("ana"), "t_kept").unwrap();
    assert!(store.saved().is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.target, "t_kept");
    assert_eq!(forget.cause, ResumeCause::Person);
    assert_eq!(forget.initiator, "org:ana");

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, _engine) = resuming(store.clone());
    store.save(&kept_at(4)).unwrap();
    assert_eq!(hub.resume_saved(&Here), 1);
    hub.close(&owner("ana"), "t_kept").unwrap();
    assert!(store.saved().is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.cause, ResumeCause::Person);
    assert_eq!(forget.initiator, "org:ana");

    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    store.save(&kept_at(4)).unwrap();
    let hub = TerminalHub::with_resume(
        Some(Arc::new(FakeEngine::default())),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    assert_eq!(hub.resume_saved(&Here), 0);
    assert!(store.saved().is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.target, "t_kept");
    assert_eq!(forget.before, "saved");
    assert_eq!(forget.after, "gone");
    assert_eq!(forget.cause, ResumeCause::Reconnect);
    assert_eq!(forget.initiator, "gateway");
}

#[test]
fn a_program_clear_on_a_replacement_helper_removes_the_restored_file() {
    let mut kept = kept_nvim();
    kept.generation = 4;
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    store.save(&kept).unwrap();
    assert_eq!(hub.resume_saved(&Here), 1);
    assert_eq!(store.saved()[0].generation, 0);
    assert!(store.saved()[0].record.resumed);
    let events = engine.events.lock().unwrap().clone().expect("started");
    events.resume("t_kept", ResumeChange::Forget, 0);
    assert!(store.saved().is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.target, "t_kept");
    assert_eq!(forget.cause, ResumeCause::Helper);
    assert_eq!(forget.initiator, "program");
    assert!(hub
        .list(&owner("ana"))
        .iter()
        .any(|entry| entry.id == "t_kept" && entry.resume_command.is_none()));

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    store.save(&kept).unwrap();
    assert_eq!(hub.resume_saved(&Here), 1);
    let mut newer = store.saved().remove(0);
    newer.generation = 4;
    newer.record.resumed = false;
    newer.record.argv = vec!["vim".into()];
    store.save(&newer).unwrap();
    let events = engine.events.lock().unwrap().clone().expect("started");
    events.resume("t_kept", ResumeChange::Forget, 1);
    assert_eq!(store.saved()[0].generation, 4);
    assert_eq!(store.saved()[0].record.argv, vec!["vim".to_owned()]);
    assert!(store
        .audits()
        .iter()
        .all(|audit| audit.fact != ResumeFact::Forget));

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    store.save(&kept).unwrap();
    assert_eq!(hub.resume_saved(&Here), 1);
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(
        vec![described(
            "t_kept",
            ipc::SessionLife::Running,
            ipc::InventoryResume::Forgotten,
        )],
        Vec::new(),
    );
    assert!(store.saved().is_empty());
}

#[test]
fn an_unknown_close_is_audited_as_the_person_when_the_terminal_ends() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let events = engine.events.lock().unwrap().clone().expect("started");
    engine
        .unknown_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Unknown)
    );
    assert_eq!(store.saved().len(), 1);
    assert!(store
        .audits()
        .iter()
        .all(|audit| audit.fact != ResumeFact::Forget));
    assert!(matches!(
        store.record().pending.as_slice(),
        [PendingEntry {
            pending: ResumePending::Forget {
                cause: ResumeCause::Person,
                initiator,
                ..
            },
            ..
        }] if initiator == "org:ana"
    ));
    events.thread_ended("t_kept");
    assert!(store.saved().is_empty());
    assert!(store.record().pending.is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.cause, ResumeCause::Person);
    assert_eq!(forget.initiator, "org:ana");

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    engine
        .unknown_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Unknown)
    );
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), Vec::new());
    assert!(store.saved().is_empty());
    assert!(store.record().pending.is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.cause, ResumeCause::Person);
    assert_eq!(forget.initiator, "org:ana");

    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let events = engine.events.lock().unwrap().clone().expect("started");
    engine
        .refuse_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Refused)
    );
    assert!(store.record().pending.is_empty());
    events.thread_ended("t_kept");
    assert!(store.saved().is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.cause, ResumeCause::Helper);
    assert_eq!(forget.initiator, "gateway");
}

#[test]
fn an_explicit_forget_removes_the_generation_it_read() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let generation = store.saved()[0].generation;
    hub.forget_saved(&owner("ana"), "t_kept").unwrap();
    assert!(store.saved().is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.cause, ResumeCause::Person);
    assert_eq!(forget.initiator, "org:ana");
    assert_eq!(
        engine.forget_times.lock().unwrap().as_slice(),
        [Some(generation)]
    );
}

#[test]
fn a_disable_clears_a_helper_save_the_file_commit_missed() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    let mut kept = kept_nvim();
    kept.generation = 1;
    store.save(&kept).unwrap();
    let mut session = described(
        "t_kept",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Saved {
            record: AcceptedRecord {
                pid: 10,
                started: None,
                uid: 501,
                argv: vec!["nvim".into()],
                cwd: None,
                owner_cwd: None,
                time: 2,
            },
        },
    );
    session.resume_revision = 2;
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![session]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        refuse_forget: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
        refuse_retention: std::sync::atomic::AtomicBool::new(false),
        unknown_retention: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), Vec::new());
    assert_eq!(store.saved()[0].generation, 1);
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: false,
            rules: Vec::new(),
        },
    )
    .unwrap();
    assert!(matches!(
        engine.sessions.lock().unwrap()[0].resume,
        ipc::InventoryResume::Forgotten
    ));
    assert!(store.saved().is_empty());
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        },
    )
    .unwrap();
    let sessions = engine.sessions.lock().unwrap().clone();
    hook(sessions, Vec::new());
    assert!(store.saved().is_empty());
    assert!(hub
        .list(&owner("ana"))
        .iter()
        .all(|entry| entry.resume_command.is_none()));
}

struct ExitOnReconcile {
    sessions: Mutex<Vec<ipc::InventorySession>>,
    hook: Mutex<Option<ipc::InventoryHook>>,
    bound: Mutex<Vec<(String, Arc<dyn EngineEvents>)>>,
    saw_row: std::sync::atomic::AtomicBool,
}

impl TerminalEngine for ExitOnReconcile {
    fn start(
        &self,
        _id: &str,
        _spec: &StartSpec,
        _events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        Ok(Box::new(Idle))
    }

    fn inventory(&self) -> Option<Vec<ipc::InventorySession>> {
        Some(self.sessions.lock().unwrap().clone())
    }

    fn on_inventory(&self, hook: ipc::InventoryHook) {
        *self.hook.lock().unwrap() = Some(hook);
    }

    fn bind(
        &self,
        id: &str,
        events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        self.bound.lock().unwrap().push((id.to_owned(), events));
        Ok(Box::new(Idle))
    }

    fn set_retention(&self, _enabled: bool) -> Result<(), TerminalError> {
        let bound = self.bound.lock().unwrap().clone();
        if !bound.is_empty() {
            self.saw_row
                .store(true, std::sync::atomic::Ordering::SeqCst);
        }
        for (id, events) in bound {
            events.exited(&id, Some(9), None);
        }
        Ok(())
    }
}

#[test]
fn an_exit_during_reconcile_marks_the_terminal_exited() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    let engine = Arc::new(ExitOnReconcile {
        sessions: Mutex::new(vec![described(
            "t_live",
            ipc::SessionLife::Running,
            ipc::InventoryResume::Unset,
        )]),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        saw_row: std::sync::atomic::AtomicBool::new(false),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    let sessions = engine.sessions.lock().unwrap().clone();
    std::thread::Builder::new()
        .name("terminal-helper-read".into())
        .spawn(move || hook(sessions, Vec::new()))
        .unwrap()
        .join()
        .unwrap();
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_secs(2) {
        if matches!(store.record().phase, ResumePhase::On) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(engine.saw_row.load(std::sync::atomic::Ordering::SeqCst));
    assert!(matches!(store.record().phase, ResumePhase::On));
    let live = hub
        .list(&owner("ana"))
        .into_iter()
        .find(|entry| entry.id == "t_live")
        .expect("row");
    assert!(live.ended.is_some());
}

#[test]
fn a_close_whose_outcome_is_unknown_leaves_the_row() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    engine
        .unknown_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(link.close(&id), Err(TerminalError::Unknown));
    assert_eq!(hub.list(&owner("p"))[0].id, id);
}

#[test]
fn a_refused_close_leaves_the_row() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    engine
        .refuse_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(link.close(&id), Err(TerminalError::Refused));
    assert_eq!(hub.list(&owner("p"))[0].id, id);
}

#[test]
fn two_fits_leave_the_size_of_the_later_commit() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    link.attach(&id, "v", size(80, 24)).unwrap();
    let one = Arc::clone(&hub);
    let two = Arc::clone(&hub);
    let id_one = id.clone();
    let id_two = id.clone();
    let first =
        std::thread::spawn(move || one.resize_for_test(&owner("p"), &id_one, size(100, 40)));
    let second =
        std::thread::spawn(move || two.resize_for_test(&owner("p"), &id_two, size(120, 50)));
    first.join().unwrap().unwrap();
    second.join().unwrap().unwrap();
    let recorded = engine.recorded.0.lock().unwrap().clone();
    let last = recorded
        .iter()
        .rev()
        .find(|line| line.starts_with("resize "))
        .unwrap();
    let size = hub.size_of(&owner("p"), &id).unwrap().1;
    let rendered = format!("resize {}x{}", size.cols, size.rows);
    assert_eq!(last, &rendered);
}

#[test]
fn two_attaches_both_commit() {
    let (hub, engine) = setup();
    let (link, _out) = hub.connect(owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    let left = Arc::clone(&hub);
    let right = Arc::clone(&hub);
    let id_left = id.clone();
    let id_right = id.clone();
    let first = std::thread::spawn(move || left.attach_for_test(&owner("p"), &id_left, "a"));
    let second = std::thread::spawn(move || right.attach_for_test(&owner("p"), &id_right, "b"));
    first.join().unwrap().unwrap();
    second.join().unwrap().unwrap();
    let recorded = engine.recorded.0.lock().unwrap().clone();
    assert!(recorded.iter().any(|line| line == "attach a"));
    assert!(recorded.iter().any(|line| line == "attach b"));
}

#[test]
fn two_adoptions_bind_the_session_once() {
    let engine = snapshot_of(vec![described(
        "t_live",
        ipc::SessionLife::Running,
        ipc::InventoryResume::Unset,
    )]);
    let hub = TerminalHub::new(Some(engine.clone()), Arc::new(Fixed));
    let left = Arc::clone(&hub);
    let right = Arc::clone(&hub);
    let first = std::thread::spawn(move || left.restore());
    let second = std::thread::spawn(move || right.restore());
    assert!(first.join().unwrap());
    assert!(second.join().unwrap());
    assert_eq!(engine.bound.lock().unwrap().len(), 1);
    assert_eq!(hub.list(&owner("ana")).len(), 1);
}
