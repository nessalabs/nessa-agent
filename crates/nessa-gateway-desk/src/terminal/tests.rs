//! The hub's rules for several views of one terminal, against a fake engine
//! that records what it is asked. The same rules as the TLA+ model in
//! `docs/state/tla/services/desktop/workspace/share-a-terminal-between-views.tla`.
use super::*;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Recorded(
    Mutex<Vec<String>>,
    Mutex<Vec<ViewSender>>,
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
type FrameHook = std::sync::Arc<dyn Fn(u64, HelperMessage) + Send + Sync>;

#[derive(Default)]
struct FakeEngine {
    recorded: Arc<Recorded>,
    events: Mutex<Option<Arc<dyn EngineEvents>>>,
    starts: std::sync::atomic::AtomicUsize,
    during_start: Mutex<Option<DuringStart>>,
    next_error: Mutex<Option<TerminalError>>,
    refuse_close: std::sync::atomic::AtomicBool,
    unknown_close: std::sync::atomic::AtomicBool,
    renames: Mutex<Vec<String>>,
    hook: Mutex<Option<ipc::InventoryHook>>,
    during_close: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    during_rename: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    confirm_close: std::sync::atomic::AtomicBool,
    retried: Mutex<Vec<String>>,
    forgotten: Mutex<Vec<String>>,
    rename_calls: std::sync::atomic::AtomicUsize,
    fail_rename_call: Mutex<Option<usize>>,
    rename_pause: Mutex<Option<Arc<RenamePause>>>,
    unknown_rename: std::sync::atomic::AtomicBool,
    frames: Mutex<Option<FrameHook>>,
    applied_output: std::sync::atomic::AtomicUsize,
    applied_control: std::sync::atomic::AtomicUsize,
    acknowledged_clears: Mutex<Vec<(u64, String, u64)>>,
    saturated: std::sync::atomic::AtomicUsize,
    saturated_views: Mutex<Vec<(u64, String)>>,
    link_replaced: std::sync::atomic::AtomicBool,
}

struct RenamePause {
    entered: std::sync::atomic::AtomicUsize,
    release: Mutex<bool>,
    wake: std::sync::Condvar,
}

impl TerminalEngine for FakeEngine {
    fn is_current_frame(&self, epoch: u64) -> bool {
        epoch == 1 && !self.link_replaced.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn acknowledge_resume_clear(&self, epoch: u64, id: String, token: u64) {
        self.acknowledged_clears
            .lock()
            .unwrap()
            .push((epoch, id, token));
    }

    fn start(
        &self,
        id: &str,
        _spec: &StartSpec,
        events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        super::lane::refuse_wait()?;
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
        super::lane::refuse_wait()?;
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

    fn retry_close(&self, id: &str) {
        self.retried.lock().unwrap().push(id.to_owned());
    }

    fn rename_session(
        &self,
        _id: &str,
        title: &str,
    ) -> Result<Option<RecordedRename>, TerminalError> {
        super::lane::refuse_wait()?;
        if self
            .unknown_rename
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return Err(TerminalError::Unknown);
        }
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
        let during = self.during_rename.lock().unwrap().take();
        if let Some(during) = during {
            during();
        }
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

    fn on_frames(&self, hook: FrameHook) {
        *self.frames.lock().unwrap() = Some(hook);
    }

    fn apply_frame(&self, _epoch: u64, message: HelperMessage) {
        match message {
            HelperMessage::Output { .. } => {
                self.applied_output
                    .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
            HelperMessage::ThreadEnded { .. } => {
                self.applied_control
                    .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
            _ => {}
        }
    }

    fn mark_saturated(&self, _epoch: u64, _id: &str, connection: u64, view: &str) {
        self.saturated
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.saturated_views
            .lock()
            .unwrap()
            .push((connection, view.to_owned()));
    }
}

struct Fixed;
impl TerminalClock for Fixed {
    fn now_ms(&self) -> u64 {
        1_000
    }
}

static CONNECTIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn connect(hub: &TerminalHub, owner: TerminalOwner) -> (TerminalLink, TerminalSignals) {
    let connection = CONNECTIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    hub.connect(owner, connection)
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (first, _a) = connect(&hub, owner("p"));
    let (second, _b) = connect(&hub, owner("p"));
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
    let (mine, _a) = connect(&hub, owner("p"));
    let (theirs, _b) = connect(&hub, owner("q"));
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
    let (link, mut out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    link.rename(&id, "build watcher".into()).unwrap();
    assert_eq!(hub.list(&owner("p"))[0].title, "build watcher");
    // Another person cannot name it.
    let (other, _o) = connect(&hub, owner("q"));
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
        super::lane::refuse_wait()?;
        Ok(Box::new(FakeRunning(Arc::new(Recorded::default()))))
    }

    fn rename_session(
        &self,
        _id: &str,
        title: &str,
    ) -> Result<Option<RecordedRename>, TerminalError> {
        super::lane::refuse_wait()?;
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
fn a_kept_program_stays_kept_when_the_helper_went_away_as_it_started() {
    for (error, kept) in [
        (TerminalError::Unavailable, true),
        (TerminalError::Unknown, true),
        (TerminalError::Spawn("no such shell".into()), false),
        (TerminalError::StartUnsure("no answer".into()), true),
    ] {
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
        let engine = Arc::new(FakeEngine::default());
        *engine.next_error.lock().unwrap() = Some(error.clone());
        let hub = TerminalHub::with_resume(
            Some(engine),
            Arc::new(Fixed),
            Some(ResumeParts {
                store: store.clone(),
                processes: Arc::new(OneAccount),
            }),
        );
        assert_eq!(hub.resume_saved(&Here), 0);
        assert_eq!(store.saved().len(), usize::from(kept), "{error:?}");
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, mut out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, mut out) = connect(&hub, owner("p"));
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
    let (hub, _engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    assert!(hub.forget_saved(&owner("ana"), "t_kept").is_ok());
    assert!(store.saved().is_empty());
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
    across_a_freeze(&hub, move || events.resume("t_kept", ResumeChange::Forget));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (hub, _engine) = resuming(store.clone());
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
    store
        .fail_audit
        .store(false, std::sync::atomic::Ordering::SeqCst);
    hub.forget_saved(&owner("ana"), "t_kept").unwrap();
    assert!(store.saved().is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.cause, ResumeCause::Person);
    assert_eq!(forget.initiator, "org:ana");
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
    let (hub, _engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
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
    assert!(store.record().pending.is_empty());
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
    events.resume("t_kept", ResumeChange::Forget);
    assert_eq!(store.saved().len(), 1);
    assert!(store.record().pending.is_empty());
    store
        .fail_audit
        .store(false, std::sync::atomic::Ordering::SeqCst);
    events.resume("t_kept", ResumeChange::Forget);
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
    let (hub, _engine) = resuming(store.clone());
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
    assert!(store.record().pending.is_empty());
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
    retain: std::sync::atomic::AtomicBool,
}

impl TerminalEngine for SnapshotEngine {
    fn start(
        &self,
        _id: &str,
        _spec: &StartSpec,
        _events: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        super::lane::refuse_wait()?;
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
        super::lane::refuse_wait().is_ok()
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
        super::lane::refuse_wait()?;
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
}

impl SnapshotEngine {
    fn note_save(&self, id: &str, record: AcceptedRecord) {
        let _ = (id, record);
    }
}

fn described(id: &str, life: ipc::SessionLife) -> ipc::InventorySession {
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
    }
}

#[test]
fn a_cleared_program_status_is_gone_after_the_next_inventory() {
    let mut session = described("t_live", ipc::SessionLife::Running);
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
        retain: std::sync::atomic::AtomicBool::new(true),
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
fn an_ended_row_survives_the_next_helper_s_empty_inventory() {
    let session = described("t_live", ipc::SessionLife::Running);
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![session.clone()]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
    });
    let hub = TerminalHub::new(Some(engine.clone()), Arc::new(Fixed));
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(vec![session], Vec::new());
    let events = engine
        .bound
        .lock()
        .unwrap()
        .iter()
        .find(|(id, _)| id == "t_live")
        .map(|(_, events)| Arc::clone(events))
        .expect("bound");
    events.exited("t_live", None, None);
    assert!(hub.list(&owner("ana"))[0].ended.is_some());
    hook(Vec::new(), Vec::new());
    let listed = hub.list(&owner("ana"));
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, "t_live");
    assert!(listed[0].ended.is_some());
}

#[test]
fn a_pump_that_ended_is_not_adopted_again() {
    let session = described("t_live", ipc::SessionLife::Running);
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![session.clone()]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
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
    let exited = described("t_screen", ipc::SessionLife::Exited { status: Some(0) });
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
        retain: std::sync::atomic::AtomicBool::new(true),
    })
}

#[test]
fn restore_adopts_a_snapshot_once() {
    let session = described("t_live", ipc::SessionLife::Running);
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
    let mut session = described("t_live", ipc::SessionLife::Running);
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![session.clone()]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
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
    let session = described("t_live", ipc::SessionLife::Running);
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![session.clone()]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(true),
        retain: std::sync::atomic::AtomicBool::new(true),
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
fn an_accepted_rename_updates_an_exited_terminal_that_is_still_listed() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store);
    let person = owner("ana");
    let (link, _out) = connect(&hub, person.clone());
    let opened = link
        .open(request(&person, "r-live"), "/bin/sh".into())
        .unwrap();
    let events = engine.events.lock().unwrap().clone().unwrap();
    events.exited(&opened.id, Some(0), None);
    hub.finish_lane();
    assert!(hub.list(&person)[0].ended.is_some());
    link.rename(&opened.id, "logs".into()).unwrap();
    assert_eq!(hub.list(&person)[0].title, "logs");
}

#[test]
fn a_rename_from_the_lane_waits_before_committing_its_intent() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let concurrent = Arc::downgrade(&hub);
    let persisted = store.clone();
    *engine.during_rename.lock().unwrap() = Some(Box::new(move || {
        concurrent.upgrade().unwrap().run_on_lane(|hub| {
            hub.rename(&owner("ana"), "t_kept", "build".into()).unwrap();
        });
        assert_eq!(persisted.saved()[0].title, "logs");
    }));
    hub.rename(&owner("ana"), "t_kept", "logs".into()).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while engine.renames.lock().unwrap().len() < 2 && std::time::Instant::now() < deadline {
        std::thread::yield_now();
    }
    assert_eq!(engine.renames.lock().unwrap().as_slice(), ["logs", "build"]);
    assert_eq!(store.saved()[0].title, "build");
    assert_eq!(hub.list(&owner("ana"))[0].title, "build");
}

#[test]
fn a_first_save_during_rename_keeps_the_accepted_title_after_adoption() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let (hub, engine) = resuming(store.clone());
    store.remove("t_kept").unwrap();
    let person = owner("ana");
    let opened = hub
        .open(request(&person, "r-live"), "/bin/sh".into())
        .unwrap();
    let id = opened.id.clone();
    let events = engine.events.lock().unwrap().clone().unwrap();
    let while_waiting = store.clone();
    *engine.during_rename.lock().unwrap() = Some(Box::new(move || {
        events.resume(
            &id,
            ResumeChange::Saved(AcceptedRecord {
                pid: 9,
                started: None,
                uid: 501,
                argv: vec!["vim".into()],
                cwd: None,
                owner_cwd: None,
                time: 2,
            }),
        );
        assert_eq!(while_waiting.saved()[0].title, "sh");
    }));
    assert_eq!(hub.rename(&person, &opened.id, "logs".into()), Ok(()));
    assert_eq!(hub.list(&person)[0].title, "logs");
    drop(hub);
    drop(engine);

    let reopened = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    assert_eq!(reopened.saved()[0].title, "logs");
    assert_eq!(reopened.saved()[0].generation, 1);
    assert!(reopened.record().pending.is_empty());
    let log = std::fs::read_to_string(dir.path().join("audit.jsonl")).unwrap();
    let titles: Vec<ResumeAudit> = log
        .lines()
        .map(|line| serde_json::from_str::<ResumeAudit>(line).unwrap())
        .filter(|row| row.fact == ResumeFact::Title)
        .collect();
    assert_eq!(titles.len(), 1);
    assert_eq!(titles[0].target, opened.id);
    assert_eq!(titles[0].initiator, "org:ana");
    assert_eq!(titles[0].cause, ResumeCause::Person);
    assert_eq!(titles[0].before, "sh");
    assert_eq!(titles[0].after, "logs");

    let mut session = described(&opened.id, ipc::SessionLife::Running);
    session.spec.identity.as_mut().unwrap().title = "logs".into();
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![session]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: reopened.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    assert!(hub.restore());
    hub.finish_title_reconcile();
    assert_eq!(hub.list(&person)[0].title, "logs");
    assert_eq!(hub.resume_saved(&Here), 0);
    assert_eq!(engine.starts.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert!(reopened.record().pending.is_empty());
}

#[test]
fn a_late_rename_audit_failure_leaves_the_title_uncommitted() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let (hub, engine) = resuming(store.clone());
    store.remove("t_kept").unwrap();
    let person = owner("ana");
    let opened = hub
        .open(request(&person, "r-live"), "/bin/sh".into())
        .unwrap();
    let id = opened.id.clone();
    let events = engine.events.lock().unwrap().clone().unwrap();
    let audit = dir.path().join("audit.jsonl");
    let backup = dir.path().join("audit-backup");
    *engine.during_rename.lock().unwrap() = Some(Box::new({
        let audit = audit.clone();
        let backup = backup.clone();
        move || {
            events.resume(
                &id,
                ResumeChange::Saved(AcceptedRecord {
                    pid: 9,
                    started: None,
                    uid: 501,
                    argv: vec!["vim".into()],
                    cwd: None,
                    owner_cwd: None,
                    time: 2,
                }),
            );
            std::fs::rename(&audit, backup).unwrap();
            std::fs::create_dir(audit).unwrap();
        }
    }));
    assert!(matches!(
        hub.rename(&person, &opened.id, "logs".into()),
        Err(TerminalError::Storage(_))
    ));
    assert_eq!(hub.list(&person)[0].title, "sh");
    assert_eq!(store.saved()[0].title, "sh");
    std::fs::remove_dir(&audit).unwrap();
    std::fs::rename(backup, &audit).unwrap();
    let mut described = described(&opened.id, ipc::SessionLife::Running);
    described.spec.identity.as_mut().unwrap().title = "logs".into();
    let inventory = engine.hook.lock().unwrap().clone().unwrap();
    inventory(vec![described], Vec::new());
    hub.finish_title_reconcile();
    assert_eq!(engine.renames.lock().unwrap().as_slice(), ["logs", "sh"]);
    assert_eq!(store.saved()[0].title, "sh");
    assert!(store.record().pending.is_empty());

    hub.rename(&person, &opened.id, "logs".into()).unwrap();
    let log = std::fs::read_to_string(audit).unwrap();
    let titles: Vec<ResumeAudit> = log
        .lines()
        .map(|line| serde_json::from_str::<ResumeAudit>(line).unwrap())
        .filter(|row| row.fact == ResumeFact::Title)
        .collect();
    assert_eq!(titles.len(), 1);
    assert_eq!(titles[0].initiator, "org:ana");
    assert_eq!(titles[0].target, opened.id);
    assert_eq!(store.saved()[0].title, "logs");
}

#[test]
fn an_accepted_rename_does_not_recreate_a_file_cleared_while_waiting() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let events = engine.events.lock().unwrap().clone().unwrap();
    let during = store.clone();
    *engine.during_rename.lock().unwrap() = Some(Box::new(move || {
        assert_eq!(during.saved()[0].title, "logs");
        events.resume("t_kept", ResumeChange::Forget);
        assert!(during.saved().is_empty());
    }));
    assert_eq!(hub.rename(&owner("ana"), "t_kept", "logs".into()), Ok(()));
    assert_eq!(hub.list(&owner("ana"))[0].title, "logs");
    let reopened = FileResumeStore::new(dir.path().to_owned());
    assert!(reopened.saved().is_empty());
    assert!(reopened.record().pending.is_empty());
    let log = std::fs::read_to_string(dir.path().join("audit.jsonl")).unwrap();
    let titles: Vec<ResumeAudit> = log
        .lines()
        .map(|line| serde_json::from_str::<ResumeAudit>(line).unwrap())
        .filter(|row| row.fact == ResumeFact::Title)
        .collect();
    assert_eq!(titles.len(), 1);
    assert_eq!(titles[0].initiator, "org:ana");
    assert_eq!(titles[0].target, "t_kept");
}

#[test]
fn a_refused_live_rename_leaves_the_title_and_a_retry_asks_again() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store);
    let (link, _out) = connect(&hub, owner("ana"));
    let opened = link
        .open(request(&owner("ana"), "r-live"), "/bin/sh".into())
        .unwrap();
    assert_eq!(opened.title, "sh");
    *engine.fail_rename_call.lock().unwrap() = Some(0);
    assert_eq!(
        link.rename(&opened.id, "logs".into()),
        Err(TerminalError::Unavailable)
    );
    assert_eq!(
        hub.list(&owner("ana"))
            .iter()
            .find(|entry| entry.id == opened.id)
            .map(|entry| entry.title.as_str()),
        Some("sh")
    );
    assert!(engine.renames.lock().unwrap().is_empty());
    assert_eq!(
        engine
            .rename_calls
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    *engine.fail_rename_call.lock().unwrap() = None;
    link.rename(&opened.id, "logs".into()).unwrap();
    assert_eq!(
        hub.list(&owner("ana"))
            .iter()
            .find(|entry| entry.id == opened.id)
            .map(|entry| entry.title.as_str()),
        Some("logs")
    );
    assert_eq!(
        engine.renames.lock().unwrap().as_slice(),
        ["logs".to_owned()]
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
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![described("t_live", ipc::SessionLife::Running)]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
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
        sessions: Mutex::new(vec![described("t_live", ipc::SessionLife::Running)]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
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
    let engine = snapshot_of(vec![described("t_live", ipc::SessionLife::Running)]);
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
    assert!(store.saved().is_empty());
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
    let engine = snapshot_of(vec![described("t_kept", ipc::SessionLife::Running)]);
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
    assert!(engine.retain.load(std::sync::atomic::Ordering::SeqCst));
    assert!(store.audits().is_empty());
}

#[test]
fn a_close_whose_file_commit_fails_is_not_success() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, _engine) = resuming(store.clone());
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
        .any(|entry| entry.id == "t_kept"));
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
    events.resume("t_kept", ResumeChange::Forget);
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
    );
    assert_eq!(store.saved()[0].record.argv, vec!["vim".to_owned()]);
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), vec!["t_kept".into()]);
    assert_eq!(store.saved().len(), 1);
    assert_eq!(store.saved()[0].record.argv, vec!["vim".to_owned()]);
}

#[test]
fn a_rename_whose_file_commit_fails_does_not_touch_the_helper() {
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
    assert!(engine.renames.lock().unwrap().is_empty());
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
            vec![described("t_kept", ipc::SessionLife::Running)],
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
    hub.finish_title_reconcile();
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
fn a_disable_forgets_a_committed_save_and_not_a_failed_one() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let (link, _out) = connect(&hub, owner("ana"));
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

fn unknown_person_close(store: Arc<MemoryResumeStore>) -> (Arc<TerminalHub>, Arc<FakeEngine>) {
    let (hub, engine) = resuming(store);
    assert_eq!(hub.resume_saved(&Here), 1);
    engine
        .unknown_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Unknown)
    );
    (hub, engine)
}

fn person_forget(store: &MemoryResumeStore) -> ResumeAudit {
    store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget")
}

#[test]
fn an_exited_frame_after_a_person_close_keeps_that_person() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = unknown_person_close(store.clone());
    let events = engine.events.lock().unwrap().clone().expect("started");
    events.exited("t_kept", Some(0), None);
    hub.finish_lane();
    assert!(store.saved().is_empty());
    assert!(store.record().pending.is_empty());
    let forget = person_forget(&store);
    assert_eq!(forget.cause, ResumeCause::Person);
    assert_eq!(forget.initiator, "org:ana");
    assert_eq!(forget.target, "t_kept");
}

#[test]
fn an_exited_inventory_row_after_a_person_close_keeps_that_person() {
    let store = Arc::new(MemoryResumeStore::default());
    let (_hub, engine) = unknown_person_close(store.clone());
    let hook = engine.hook.lock().unwrap().clone().expect("inventory hook");
    hook(
        vec![described(
            "t_kept",
            ipc::SessionLife::Exited { status: Some(0) },
        )],
        Vec::new(),
    );
    assert!(store.saved().is_empty());
    assert!(store.record().pending.is_empty());
    let forget = person_forget(&store);
    assert_eq!(forget.cause, ResumeCause::Person);
    assert_eq!(forget.initiator, "org:ana");
    assert_eq!(forget.target, "t_kept");
}

#[test]
fn a_rename_racing_a_resume_disable_leaves_the_file_gone() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, _engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let disabling = Arc::clone(&hub);
    hub.arm_before_saved_write(move || {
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
    hub.rename(&owner("ana"), "t_kept", "logs".into()).unwrap();
    assert!(store.saved().is_empty());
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
    let session = described("t_kept", ipc::SessionLife::Running);
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![session]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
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

#[test]
fn a_close_whose_outcome_is_unknown_leaves_the_row() {
    let (hub, engine) = setup();
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let (link, _out) = connect(&hub, owner("p"));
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
    let engine = snapshot_of(vec![described("t_live", ipc::SessionLife::Running)]);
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

#[test]
fn a_close_records_the_person_before_the_shell_is_killed() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let seen = Arc::new(Mutex::new(None));
    let seen_in_close = Arc::clone(&seen);
    let store_in_close = Arc::clone(&store);
    *engine.during_close.lock().unwrap() = Some(Box::new(move || {
        *seen_in_close.lock().unwrap() = Some(store_in_close.record().pending.clone());
    }));
    hub.close(&owner("ana"), "t_kept").unwrap();
    let pending = seen.lock().unwrap().clone().expect("the close ran");
    assert!(matches!(
        pending.as_slice(),
        [PendingEntry {
            pending: ResumePending::Forget {
                cause: ResumeCause::Person,
                initiator,
                ..
            },
            ..
        }] if initiator == "org:ana"
    ));
}

#[test]
fn an_unanswered_close_keeps_that_person_and_is_retried() {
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
    let hook = engine.hook.lock().unwrap().clone().expect("hook");
    hook(
        vec![described("t_kept", ipc::SessionLife::Running)],
        Vec::new(),
    );
    assert_eq!(
        engine.retried.lock().unwrap().as_slice(),
        ["t_kept".to_owned()]
    );
    assert_eq!(store.saved().len(), 1);
}

#[test]
fn an_unresolved_close_refuses_a_rename_and_a_later_exit_keeps_that_person() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = unknown_person_close(store.clone());
    assert_eq!(
        hub.rename(&owner("ana"), "t_kept", "logs".into()),
        Err(TerminalError::Closing)
    );
    assert!(engine.renames.lock().unwrap().is_empty());
    assert_eq!(hub.list(&owner("ana"))[0].title, "edit");
    assert_eq!(store.saved()[0].title, "edit");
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
    let hook = engine.hook.lock().unwrap().clone().expect("inventory hook");
    hook(
        vec![described("t_kept", ipc::SessionLife::Running)],
        Vec::new(),
    );
    assert_eq!(
        engine.retried.lock().unwrap().as_slice(),
        ["t_kept".to_owned()]
    );
    assert!(matches!(
        store.record().pending.as_slice(),
        [PendingEntry {
            pending: ResumePending::Forget {
                cause: ResumeCause::Person,
                ..
            },
            ..
        }]
    ));
    let events = engine.events.lock().unwrap().clone().expect("started");
    events.exited("t_kept", Some(0), None);
    hub.finish_lane();
    assert!(store.saved().is_empty());
    let forget = person_forget(&store);
    assert_eq!(forget.cause, ResumeCause::Person);
    assert_eq!(forget.initiator, "org:ana");
    assert_eq!(forget.target, "t_kept");
}

#[test]
fn a_replayed_clear_with_a_failed_audit_fences_restore_until_commit() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let (hub, engine) = resuming(store.clone());
    let frames = engine.frames.lock().unwrap().clone().unwrap();
    let clear = || HelperMessage::ResumeClear {
        id: "t_kept".into(),
        token: 9,
    };
    let audit_path = dir.path().join("audit.jsonl");
    let original_audit = dir.path().join("original-audit.jsonl");
    std::fs::rename(&audit_path, &original_audit).unwrap();
    std::fs::create_dir(&audit_path).unwrap();

    frames(1, clear());
    hub.finish_lane();
    assert_eq!(store.saved().len(), 1);
    assert!(engine.acknowledged_clears.lock().unwrap().is_empty());
    assert_eq!(
        hub.resume_saved(&Here),
        0,
        "failed clear must fence an absent row"
    );

    std::fs::remove_dir(&audit_path).unwrap();
    std::fs::rename(original_audit, &audit_path).unwrap();
    frames(0, clear());
    hub.finish_lane();
    assert_eq!(
        store.saved().len(),
        1,
        "an old link cannot clear the record"
    );
    frames(1, clear());
    frames(1, clear());
    hub.finish_lane();
    assert!(store.saved().is_empty());
    assert_eq!(
        engine.acknowledged_clears.lock().unwrap().as_slice(),
        [(1, "t_kept".into(), 9), (1, "t_kept".into(), 9)]
    );
    let rows: Vec<ResumeAudit> = std::fs::read_to_string(audit_path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<ResumeAudit>(line).unwrap())
        .filter(|row| row.fact == ResumeFact::Forget)
        .collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].fact, ResumeFact::Forget);
    assert_eq!(rows[0].cause, ResumeCause::Helper);
    assert_eq!(rows[0].initiator, "program");
}

#[test]
fn a_save_after_an_acknowledged_program_forget_stays() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let frames = engine.frames.lock().unwrap().clone().unwrap();
    let events = engine.events.lock().unwrap().clone().expect("started");
    let clear = |token| HelperMessage::ResumeClear {
        id: "t_kept".into(),
        token,
    };

    frames(1, clear(9));
    hub.finish_lane();
    assert!(store.saved().is_empty());
    assert_eq!(
        engine.acknowledged_clears.lock().unwrap().as_slice(),
        [(1, "t_kept".into(), 9)]
    );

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
    );
    assert_eq!(store.saved()[0].record.argv, vec!["vim".to_owned()]);

    frames(0, clear(9));
    hub.finish_lane();
    assert_eq!(
        store.saved()[0].record.argv,
        vec!["vim".to_owned()],
        "an old link's clear must not remove a save accepted after the acknowledgement"
    );

    frames(1, clear(10));
    hub.finish_lane();
    assert!(
        store.saved().is_empty(),
        "a later program forget removes it"
    );
    let forgets = store
        .audits()
        .into_iter()
        .filter(|audit| audit.fact == ResumeFact::Forget)
        .count();
    assert_eq!(forgets, 2);
}

#[test]
fn a_clear_held_during_restore_is_dropped_once_its_link_is_replaced() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    let frames = engine.frames.lock().unwrap().clone().unwrap();
    let during = Arc::clone(&engine);
    *engine.during_start.lock().unwrap() = Some(Box::new(move |_, _| {
        frames(
            1,
            HelperMessage::ResumeClear {
                id: "t_kept".into(),
                token: 9,
            },
        );
        during
            .link_replaced
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }));
    assert_eq!(hub.resume_saved(&Here), 1);
    hub.finish_lane();
    assert_eq!(
        store.saved().len(),
        1,
        "a clear from a replaced link must not run when the restore finishes"
    );
    assert!(engine.acknowledged_clears.lock().unwrap().is_empty());
}

#[test]
fn a_resume_clear_after_an_unknown_close_keeps_that_close() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = unknown_person_close(store.clone());
    let events = engine.events.lock().unwrap().clone().expect("started");
    events.resume("t_kept", ResumeChange::Forget);
    assert!(store.saved().is_empty());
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
    let hook = engine.hook.lock().unwrap().clone().expect("inventory hook");
    hook(
        vec![described("t_kept", ipc::SessionLife::Running)],
        Vec::new(),
    );
    assert_eq!(
        engine.retried.lock().unwrap().as_slice(),
        ["t_kept".to_owned()]
    );
    assert!(matches!(
        store.record().pending.as_slice(),
        [PendingEntry {
            pending: ResumePending::Forget {
                cause: ResumeCause::Person,
                ..
            },
            ..
        }]
    ));
    events.exited("t_kept", Some(0), None);
    hub.finish_lane();
    assert!(store.record().pending.is_empty());
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Close && audit.cause == ResumeCause::Person)
        .expect("person");
    assert_eq!(forget.initiator, "org:ana");
    assert_eq!(forget.target, "t_kept");
}

#[test]
fn forgetting_a_saved_command_keeps_the_close_and_its_attribution() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    engine
        .unknown_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Unknown)
    );
    hub.forget_saved(&owner("ana"), "t_kept").unwrap();
    assert!(store.saved().is_empty());
    assert_eq!(store.record().pending.len(), 1);
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), vec!["t_kept".into()]);
    assert_eq!(store.record().pending.len(), 1);
    hook(Vec::new(), Vec::new());
    assert!(store.record().pending.is_empty());
    let rows: Vec<ResumeAudit> = std::fs::read_to_string(dir.path().join("audit.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let changes: Vec<_> = rows
        .iter()
        .filter(|audit| {
            audit.target == "t_kept" && matches!(audit.fact, ResumeFact::Forget | ResumeFact::Close)
        })
        .collect();
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0].fact, ResumeFact::Forget);
    assert_eq!(changes[1].fact, ResumeFact::Close);
    assert_eq!(changes[1].cause, ResumeCause::Person);
    assert_eq!(changes[1].initiator, "org:ana");
}

#[test]
fn disabling_resume_preserves_an_unknown_close_in_the_file_store() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    engine
        .unknown_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Unknown)
    );
    let pending = store.record().pending;
    hub.set_resume_settings(&owner("ana"), ResumeSettings::default())
        .unwrap();
    let reopened = FileResumeStore::new(dir.path().to_owned());
    assert!(!reopened.settings().enabled);
    assert!(reopened.saved().is_empty());
    assert_eq!(reopened.record().pending, pending);
    assert_eq!(reopened.record().pending.len(), 1);
}

#[test]
fn refusing_a_later_attempt_does_not_discharge_an_unknown_close() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = unknown_person_close(store.clone());
    engine
        .unknown_close
        .store(false, std::sync::atomic::Ordering::SeqCst);
    engine
        .refuse_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Refused)
    );
    let inventory = engine.hook.lock().unwrap().clone().unwrap();
    inventory(
        vec![described("t_kept", ipc::SessionLife::Running)],
        Vec::new(),
    );
    assert_eq!(engine.retried.lock().unwrap().as_slice(), ["t_kept"]);
    engine
        .events
        .lock()
        .unwrap()
        .clone()
        .unwrap()
        .thread_ended("t_kept");
    assert_eq!(person_forget(&store).initiator, "org:ana");
    assert!(store.record().pending.is_empty());
}

#[test]
fn restart_retries_a_natural_end_whose_audit_failed() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let audit = dir.path().join("audit.jsonl");
    let original = dir.path().join("audit-original.jsonl");
    std::fs::rename(&audit, &original).unwrap();
    std::fs::create_dir(&audit).unwrap();
    engine
        .events
        .lock()
        .unwrap()
        .clone()
        .unwrap()
        .thread_ended("t_kept");
    assert!(hub.list(&owner("ana")).is_empty());
    assert_eq!(store.saved().len(), 1);
    assert!(matches!(
        store.record().pending.as_slice(),
        [PendingEntry {
            pending: ResumePending::Forget {
                cause: ResumeCause::Helper,
                ..
            },
            ..
        }]
    ));
    drop(hub);
    drop(engine);

    std::fs::remove_dir(&audit).unwrap();
    std::fs::rename(original, &audit).unwrap();
    let reopened = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let next = Arc::new(FakeEngine::default());
    let hub = TerminalHub::with_resume(
        Some(next.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: reopened.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    next.hook.lock().unwrap().clone().unwrap()(Vec::new(), Vec::new());
    assert!(reopened.record().pending.is_empty());
    assert!(reopened.saved().is_empty());
    assert_eq!(hub.resume_saved(&Here), 0);
    let log = std::fs::read_to_string(audit).unwrap();
    let forgets: Vec<ResumeAudit> = log
        .lines()
        .map(|line| serde_json::from_str::<ResumeAudit>(line).unwrap())
        .filter(|row| row.fact == ResumeFact::Forget)
        .collect();
    assert_eq!(forgets.len(), 1);
    assert_eq!(forgets[0].target, "t_kept");
    assert_eq!(forgets[0].cause, ResumeCause::Helper);
    assert_eq!(forgets[0].initiator, "gateway");
}

#[test]
fn a_live_inventory_row_without_a_binding_blocks_saved_restore() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    let saved = kept_nvim();
    store.save(&saved).unwrap();
    let mut row = described("t_kept", ipc::SessionLife::Running);
    row.spec.identity = None;
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![row]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    assert!(hub.restore());
    assert_eq!(hub.resume_saved(&Here), 0);
    assert_eq!(engine.starts.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert_eq!(store.saved(), vec![saved]);
}

#[test]
fn an_absent_shell_settles_its_close_even_if_the_saved_generation_advanced() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    engine
        .unknown_close
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.close(&owner("ana"), "t_kept"),
        Err(TerminalError::Unknown)
    );
    let events = engine.events.lock().unwrap().clone().unwrap();
    events.resume(
        "t_kept",
        ResumeChange::Saved(AcceptedRecord {
            pid: 9,
            started: None,
            uid: 501,
            argv: vec!["vim".into()],
            cwd: None,
            owner_cwd: None,
            time: 2,
        }),
    );
    assert!(store.saved()[0].generation > 0);
    drop(hub);
    drop(engine);

    let reopened = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let next = Arc::new(FakeEngine::default());
    let hub = TerminalHub::with_resume(
        Some(next.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: reopened.clone(),
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = next.hook.lock().unwrap().clone().unwrap();
    hook(Vec::new(), Vec::new());
    assert!(reopened.record().pending.is_empty());
    assert!(reopened.saved().is_empty());
    assert_eq!(hub.resume_saved(&Here), 0);
    let log = std::fs::read_to_string(dir.path().join("audit.jsonl")).unwrap();
    let forgets: Vec<ResumeAudit> = log
        .lines()
        .map(|line| serde_json::from_str::<ResumeAudit>(line).unwrap())
        .filter(|row| row.fact == ResumeFact::Forget)
        .collect();
    assert_eq!(forgets.len(), 1);
    assert_eq!(forgets[0].target, "t_kept");
    assert_eq!(forgets[0].cause, ResumeCause::Person);
    assert_eq!(forgets[0].initiator, "org:ana");
}

#[test]
fn a_title_retry_rechecks_the_file_after_getting_the_terminal_gate() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(FileResumeStore::new(dir.path().to_owned()));
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    engine
        .unknown_rename
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.rename(&owner("ana"), "t_kept", "logs".into()),
        Err(TerminalError::Unknown)
    );
    engine
        .unknown_rename
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let setting_hub = Arc::downgrade(&hub);
    hub.arm_title_reconcile(Box::new(move || {
        setting_hub
            .upgrade()
            .unwrap()
            .set_resume_settings(&owner("ana"), ResumeSettings::default())
            .unwrap();
    }));
    let hook = engine.hook.lock().unwrap().clone().unwrap();
    hook(
        vec![described("t_kept", ipc::SessionLife::Running)],
        Vec::new(),
    );
    hub.finish_title_reconcile();
    assert!(engine.renames.lock().unwrap().is_empty());
    assert!(store.saved().is_empty());
    assert!(store.record().pending.is_empty());
}

#[test]
fn a_disable_records_the_person_in_the_same_commit_as_the_files() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, _engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: false,
            rules: Vec::new(),
        },
    )
    .unwrap();
    assert!(store.saved().is_empty());
    assert!(!store.settings().enabled);
    let settings = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Settings && audit.after == "off")
        .expect("settings");
    assert_eq!(settings.initiator, "org:ana");
    assert_eq!(settings.cause, ResumeCause::Person);
    let forget = store
        .audits()
        .into_iter()
        .find(|audit| audit.fact == ResumeFact::Forget)
        .expect("forget");
    assert_eq!(forget.initiator, "org:ana");
    assert_eq!(forget.cause, ResumeCause::Person);
}

#[test]
fn a_failed_save_leaves_no_file_and_nothing_on_the_helper() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    store
        .fail_commits
        .store(1, std::sync::atomic::Ordering::SeqCst);
    let changes = hub.changes();
    let events = engine.events.lock().unwrap().clone().expect("started");
    events.resume(
        "t_kept",
        ResumeChange::Saved(AcceptedRecord {
            pid: 9,
            started: None,
            uid: 501,
            argv: vec!["vim".into()],
            cwd: None,
            owner_cwd: None,
            time: 2,
        }),
    );
    assert!(!changes.has_changed().unwrap());
    assert_eq!(store.saved()[0].record.argv, vec!["nvim".to_owned()]);
    assert!(store
        .audits()
        .iter()
        .all(|audit| audit.fact != ResumeFact::Saved || audit.after != "saved"));
    hub.set_resume_settings(
        &owner("ana"),
        ResumeSettings {
            enabled: false,
            rules: Vec::new(),
        },
    )
    .unwrap();
    assert!(store.saved().is_empty());
}

#[test]
fn a_close_on_the_lane_does_not_hold_the_resume_lock_across_the_helper() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let probe = Arc::clone(&hub);
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    *engine.during_close.lock().unwrap() = Some(Box::new(move || {
        let probe = Arc::clone(&probe);
        let done_tx = done_tx.clone();
        std::thread::spawn(move || {
            probe.probe_resume_unlocked();
            let _ = done_tx.send(());
        });
        assert!(
            done_rx
                .recv_timeout(std::time::Duration::from_secs(2))
                .is_ok(),
            "close held the resume lock across close_session"
        );
    }));
    let closing = Arc::clone(&hub);
    std::thread::spawn(move || {
        closing.run_on_lane(|hub| hub.close(&owner("ana"), "t_kept").unwrap());
    })
    .join()
    .unwrap();
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(2) {
        hub.finish_lane();
        if store.saved().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(store.saved().is_empty());
    assert!(hub
        .list(&owner("ana"))
        .iter()
        .all(|entry| entry.id != "t_kept"));
}

#[test]
fn a_lane_job_cannot_wait_for_the_helper() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store);
    let engine = Arc::clone(&engine);
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        hub.run_on_lane(move |_| {
            let _ = engine.rename_session("t_kept", "logs");
        });
    }));
    assert!(panicked.is_err());
}

#[test]
fn restoring_does_not_hold_the_resume_lock_across_open() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store);
    let probe = Arc::clone(&hub);
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let done_rx = Arc::new(Mutex::new(Some(done_rx)));
    *engine.during_start.lock().unwrap() = Some(Box::new(move |_id, events| {
        let probe = Arc::clone(&probe);
        let done_tx = done_tx.clone();
        std::thread::spawn(move || {
            probe.probe_resume_unlocked();
            events.resume("t_kept", ResumeChange::Forget);
            let _ = done_tx.send(());
        });
        let waiting = done_rx.lock().unwrap().take().expect("one open");
        assert!(
            waiting
                .recv_timeout(std::time::Duration::from_secs(2))
                .is_ok(),
            "restoration held the resume lock across open"
        );
    }));
    assert_eq!(hub.resume_saved(&Here), 1);
}

#[test]
fn an_unknown_rename_keeps_the_title_intent_until_inventory() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    engine
        .unknown_rename
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        hub.rename(&owner("ana"), "t_kept", "logs".into()),
        Err(TerminalError::Unknown)
    );
    assert_eq!(store.saved()[0].title, "logs");
    assert!(matches!(
        store.record().pending.as_slice(),
        [PendingEntry {
            pending: ResumePending::Title { .. },
            ..
        }]
    ));
    engine
        .unknown_rename
        .store(false, std::sync::atomic::Ordering::SeqCst);
    let hook = engine.hook.lock().unwrap().clone().expect("hook");
    hook(
        vec![described("t_kept", ipc::SessionLife::Running)],
        Vec::new(),
    );
    hub.finish_title_reconcile();
    assert!(store.record().pending.is_empty());
    assert_eq!(
        engine.renames.lock().unwrap().as_slice(),
        ["logs".to_owned()]
    );
}

#[test]
fn an_adopted_session_keeps_its_saved_record() {
    let store = Arc::new(MemoryResumeStore::default());
    store
        .save_settings(&ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        })
        .unwrap();
    store.save(&kept_nvim()).unwrap();
    let engine = Arc::new(SnapshotEngine {
        sessions: Mutex::new(vec![described("t_kept", ipc::SessionLife::Running)]),
        omitted: Mutex::new(Vec::new()),
        starts: std::sync::atomic::AtomicUsize::new(0),
        hook: Mutex::new(None),
        bound: Mutex::new(Vec::new()),
        refuse_rename: std::sync::atomic::AtomicBool::new(false),
        retain: std::sync::atomic::AtomicBool::new(true),
    });
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Fixed),
        Some(ResumeParts {
            store: Arc::clone(&store) as Arc<dyn ResumeStore>,
            processes: Arc::new(OneAccount),
        }),
    );
    let hook = engine.hook.lock().unwrap().clone().expect("hook");
    hook(
        vec![described("t_kept", ipc::SessionLife::Running)],
        Vec::new(),
    );
    hub.finish_title_reconcile();
    let listed = hub.list(&owner("ana"));
    assert_eq!(listed[0].resume_command.as_deref(), Some("nvim"));
    assert_eq!(hub.rename(&owner("ana"), "t_kept", "logs".into()), Ok(()));
    assert_eq!(store.saved()[0].title, "logs");
    assert!(store
        .audits()
        .iter()
        .any(|audit| audit.fact == ResumeFact::Title));
}

#[test]
fn queued_output_is_capped_and_lifecycle_frames_are_kept() {
    let engine = Arc::new(FakeEngine::default());
    let hub = TerminalHub::new(Some(engine.clone()), Arc::new(Fixed));
    let frames = engine.frames.lock().unwrap().clone().expect("frames");
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let held = Arc::clone(&hub);
    let holding = std::thread::spawn(move || {
        held.run_on_lane(move |_| {
            let _ = entered_tx.send(());
            let _ = release_rx.recv();
        });
    });
    entered_rx.recv().expect("lane held");
    super::lane::run_as_reader(|| {
        frames(
            1,
            HelperMessage::Output {
                id: "t1".into(),
                connection: 1,
                view: "main".into(),
                messages: vec![serde_json::json!("x".repeat(super::lane::QUEUED_OUTPUT_CAP))],
            },
        );
        frames(
            1,
            HelperMessage::Output {
                id: "t1".into(),
                connection: 1,
                view: "main".into(),
                messages: vec![serde_json::json!("more")],
            },
        );
        frames(1, HelperMessage::ThreadEnded { id: "t1".into() });
    });
    let _ = release_tx.send(());
    holding.join().expect("lane released");
    hub.finish_lane();
    assert_eq!(
        engine
            .applied_output
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    assert_eq!(
        engine.saturated.load(std::sync::atomic::Ordering::SeqCst),
        1
    );
    assert_eq!(
        engine
            .applied_control
            .load(std::sync::atomic::Ordering::SeqCst),
        1
    );
}

#[test]
fn two_views_that_overflow_each_get_a_redraw() {
    let engine = Arc::new(FakeEngine::default());
    let hub = TerminalHub::new(Some(engine.clone()), Arc::new(Fixed));
    let frames = engine.frames.lock().unwrap().clone().expect("frames");
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let held = Arc::clone(&hub);
    let holding = std::thread::spawn(move || {
        held.run_on_lane(move |_| {
            let _ = entered_tx.send(());
            let _ = release_rx.recv();
        });
    });
    entered_rx.recv().expect("lane held");
    super::lane::run_as_reader(|| {
        frames(
            1,
            HelperMessage::Output {
                id: "t1".into(),
                connection: 1,
                view: "main".into(),
                messages: vec![serde_json::json!("x".repeat(super::lane::QUEUED_OUTPUT_CAP))],
            },
        );
        frames(
            1,
            HelperMessage::Output {
                id: "t1".into(),
                connection: 1,
                view: "side".into(),
                messages: vec![serde_json::json!("more")],
            },
        );
        frames(
            1,
            HelperMessage::Output {
                id: "t1".into(),
                connection: 1,
                view: "main".into(),
                messages: vec![serde_json::json!("more")],
            },
        );
    });
    let _ = release_tx.send(());
    holding.join().expect("lane released");
    hub.finish_lane();
    let mut views = engine.saturated_views.lock().unwrap().clone();
    views.sort();
    assert_eq!(views, vec![(1, "main".to_owned()), (1, "side".to_owned())]);
}

struct Printed {
    lines: Vec<String>,
    screen: Mutex<Option<(String, super::ViewSender)>>,
    asked: Mutex<Vec<String>>,
    lose: std::sync::atomic::AtomicBool,
}

struct PrintedRunning(Arc<Printed>);

impl PrintedRunning {
    fn say(&self, message: serde_json::Value) {
        if let Some((view, out)) = &*self.0.screen.lock().unwrap() {
            out.try_send(TerminalSignal::Output {
                terminal_id: "t".into(),
                view_id: view.clone(),
                message: message.to_string(),
            })
            .unwrap();
        }
    }
}

impl RunningTerminal for PrintedRunning {
    fn send(&self, command: EngineCommand) -> Result<(), TerminalError> {
        let total = self.0.lines.len();
        let asked = match command {
            EngineCommand::Attach { key, out } => {
                *self.0.screen.lock().unwrap() = Some((key.view, out));
                self.say(serde_json::json!({ "type": "ready", "v": 1, "cols": 4, "rows": 24 }));
                self.say(serde_json::json!({ "type": "frame", "rows": [], "total": total }));
                "attach"
            }
            EngineCommand::History { .. }
                if self.0.lose.swap(false, std::sync::atomic::Ordering::SeqCst) =>
            {
                "lost"
            }
            EngineCommand::History { start, count, .. } => {
                let from = (start as usize).min(total);
                let rows: Vec<_> = self.0.lines[from..]
                    .iter()
                    .take(usize::from(count).min(55))
                    .map(|line| {
                        let mut cells: Vec<_> = line
                            .chars()
                            .map(|each| match each {
                                ' ' => serde_json::json!(["", 1, 0]),
                                each => serde_json::json!([each, 1, 0]),
                            })
                            .collect();
                        cells.push(serde_json::json!(["", 0, 0]));
                        cells.push(serde_json::json!([" ", 1, 0]));
                        serde_json::json!({ "y": 0, "cells": cells })
                    })
                    .collect();
                self.say(
                    serde_json::json!({ "type": "history", "start": from, "rows": rows, "total": total }),
                );
                "history"
            }
            EngineCommand::Detach { .. } => "detach",
            EngineCommand::Resize(_) => "resize",
            _ => "other",
        };
        self.0.asked.lock().unwrap().push(asked.into());
        Ok(())
    }
}

struct PrintedEngine(Arc<Printed>);

impl TerminalEngine for PrintedEngine {
    fn start(
        &self,
        _: &str,
        _: &StartSpec,
        _: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        Ok(Box::new(PrintedRunning(self.0.clone())))
    }
}

fn printed(lines: Vec<String>) -> (Arc<TerminalHub>, Arc<Printed>, String) {
    let printed = Arc::new(Printed {
        lines,
        screen: Mutex::default(),
        asked: Mutex::default(),
        lose: std::sync::atomic::AtomicBool::new(false),
    });
    let engine = Arc::new(PrintedEngine(printed.clone()));
    let hub = TerminalHub::new(Some(engine), Arc::new(Fixed));
    let (link, _out) = connect(&hub, owner("p"));
    let id = link
        .open(request(&owner("p"), "r1"), "/bin/sh".into())
        .unwrap()
        .id;
    (hub, printed, id)
}

#[tokio::test]
async fn spec_appright_017_the_newest_lines_are_read_as_text() {
    let mut lines: Vec<String> = (0..700).map(|n| format!("line {n}")).collect();
    lines.extend(std::iter::repeat_n(String::new(), 600));
    let (hub, printed, id) = printed(lines);

    let newest = read(&hub, owner("p"), &id, None, 3).await.unwrap();
    assert_eq!(newest.lines, ["line 697", "line 698", "line 699"]);
    assert_eq!((newest.start, newest.total), (697, 1300));
    let from = read(&hub, owner("p"), &id, Some(698), 4).await.unwrap();
    assert_eq!(from.lines, ["line 698", "line 699", "", ""]);
    assert_eq!(from.start, 698);
    let past = read(&hub, owner("p"), &id, Some(5000), 4).await.unwrap();
    assert_eq!((past.start, past.lines.len()), (1300, 0));

    assert_eq!(
        read(&hub, owner("q"), &id, None, 3).await,
        Err(TerminalError::NotFound)
    );
    let asked = printed.asked.lock().unwrap().clone();
    assert!(!asked.contains(&"resize".to_owned()), "{asked:?}");
    let count = |what: &str| asked.iter().filter(|each| *each == what).count();
    assert_eq!(count("attach"), 3);
    assert_eq!(count("detach"), 3);
    assert_eq!(hub.size_of(&owner("p"), &id), Some((None, size(80, 24))));
}

#[tokio::test]
async fn spec_appright_017_a_lost_answer_is_asked_for_again() {
    let (hub, printed, id) = printed((0..100).map(|n| format!("line {n}")).collect());
    printed
        .lose
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let newest = read(&hub, owner("p"), &id, None, 2).await.unwrap();
    assert_eq!(newest.lines, ["line 98", "line 99"]);
    assert!(printed.asked.lock().unwrap().contains(&"lost".to_owned()));
}

#[tokio::test]
async fn spec_appright_017_a_line_past_one_message_is_cut_and_not_left_out() {
    let (hub, _printed, id) = printed(vec!["é".repeat(40_000), "next".into()]);
    let read = read(&hub, owner("p"), &id, Some(0), 1).await.unwrap();
    assert_eq!(read.lines.len(), 1);
    assert!(read.lines[0].len() > 20_000 && read.lines[0].len() <= 48 * 1024);
}

#[test]
fn spec_appright_017_a_change_is_recorded_as_the_plugins() {
    let store = Arc::new(MemoryResumeStore::default());
    let (hub, _engine) = resuming(store.clone());
    assert_eq!(hub.resume_saved(&Here), 1);
    let (link, _out) = hub.connect_as(owner("ana"), owner("app:notes"));
    link.rename("t_kept", "Plugin's name".into()).unwrap();
    link.close("t_kept").unwrap();
    let audits = store.audits();
    for fact in [ResumeFact::Title, ResumeFact::Forget] {
        let audit = audits.iter().find(|audit| audit.fact == fact).unwrap();
        assert_eq!(audit.initiator, "org:app:notes", "{fact:?}");
    }
}

#[tokio::test]
async fn spec_appright_017_an_empty_terminal_reads_as_no_lines() {
    let (hub, _printed, id) = printed(vec![String::new(); 24]);
    let read = read(&hub, owner("p"), &id, None, 10).await.unwrap();
    assert_eq!((read.lines.len(), read.total), (0, 24));
}

#[tokio::test]
async fn spec_appright_017_lines_past_one_message_are_left_out() {
    let wide = |n: usize| format!("{n:03}{}", "\u{1}".repeat(200));
    let (hub, _printed, id) = printed((0..500).map(wide).collect());
    let newest = read(&hub, owner("p"), &id, None, 500).await.unwrap();
    let kept = newest.lines.len();
    assert!((30..60).contains(&kept), "{kept}");
    assert_eq!(newest.lines[kept - 1], wide(499));
    assert_eq!(newest.start, 500 - kept as u64);
    let oldest = read(&hub, owner("p"), &id, Some(0), 500).await.unwrap();
    assert_eq!(oldest.lines.len(), kept);
    assert_eq!((oldest.start, &oldest.lines[0]), (0, &wide(0)));
    assert!(serde_json::to_string(&oldest.lines).unwrap().len() < 50 * 1024);
}
