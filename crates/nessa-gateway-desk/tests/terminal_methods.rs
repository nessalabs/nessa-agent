use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_contract_desk::methods::*;
use nessa_gateway_desk::terminal::{
    EngineCommand, EngineEvents, MemoryResumeStore, ProcessFacts, Processes, RecordedRename,
    ResumeParts, ResumeRecord, ResumeSettings, ResumeStore, ResumeWrite, RunningTerminal,
    SavedKind, SavedRecord, SavedTerminal, SessionClose, StartSpec, TerminalClock, TerminalEngine,
    TerminalError, TerminalHost, TerminalHub, TerminalSignal, ViewKey, ViewSender,
    MAX_TERMINALS_PER_OWNER, MAX_VIEWS_PER_TERMINAL,
};
use nessa_gateway_desk::{NoPlace, StartsIn, TerminalPlaces, TerminalsArea};
use nessa_gateway_frame::testing::{
    admitted, connected, owner_on, person, KeptEnds, StandInConnection, StandInGate, StandInWire,
    Told,
};
use nessa_gateway_frame::{
    AdmittedAs, Caller, ConnectionIds, Handle, Happened, LaneSizes, Lanes, NotAdmitted,
    OnConnection, Refused, UntilItEnds, WayIn,
};
use nessa_product_values::{ErrorCode, Method};
use nessa_timer::clock;
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};

const CHAT: &str = "6ba7b810-9dad-41d1-80b4-00c04fd430c8";

struct Now;

impl TerminalClock for Now {
    fn now_ms(&self) -> u64 {
        1_000
    }
}

struct NoProcesses;

impl Processes for NoProcesses {
    fn facts(&self, _: u32) -> Option<ProcessFacts> {
        None
    }

    fn own_uid(&self) -> u32 {
        501
    }
}

#[derive(Default)]
struct Store {
    kept: MemoryResumeStore,
    full: AtomicBool,
}

impl ResumeStore for Store {
    fn settings(&self) -> ResumeSettings {
        self.kept.settings()
    }

    fn record(&self) -> ResumeRecord {
        self.kept.record()
    }

    fn save_settings(&self, settings: &ResumeSettings) -> Result<(), String> {
        self.kept.save_settings(settings)
    }

    fn saved(&self) -> Vec<SavedTerminal> {
        self.kept.saved()
    }

    fn save(&self, terminal: &SavedTerminal) -> Result<(), String> {
        self.kept.save(terminal)
    }

    fn remove(&self, id: &str) -> Result<(), String> {
        self.kept.remove(id)
    }

    fn commit(&self, write: &ResumeWrite) -> Result<(), String> {
        if self.full.load(Ordering::SeqCst) {
            return Err("the disk is full".into());
        }
        self.kept.commit(write)
    }
}

#[derive(Default)]
struct Engine {
    started: Mutex<Vec<StartSpec>>,
    asked: Arc<Mutex<Vec<String>>>,
    views: Arc<Mutex<Vec<(ViewKey, ViewSender)>>>,
    next_start: Mutex<Option<TerminalError>>,
    next_close: Mutex<Option<TerminalError>>,
    next_rename: Mutex<Option<TerminalError>>,
    helper_gone: Arc<AtomicBool>,
}

struct Running {
    asked: Arc<Mutex<Vec<String>>>,
    views: Arc<Mutex<Vec<(ViewKey, ViewSender)>>>,
    helper_gone: Arc<AtomicBool>,
}

impl RunningTerminal for Running {
    fn send(&self, command: EngineCommand) -> Result<(), TerminalError> {
        if self.helper_gone.load(Ordering::SeqCst) {
            return Err(TerminalError::Unavailable);
        }
        let asked = match command {
            EngineCommand::Attach { key, out } => {
                let asked = format!("attach {}", key.view);
                self.views.lock().unwrap().push((key, out));
                asked
            }
            EngineCommand::Detach { key } => {
                self.views.lock().unwrap().retain(|(held, _)| held != &key);
                format!("detach {}", key.view)
            }
            EngineCommand::Input(bytes) => format!("input {}", String::from_utf8_lossy(&bytes)),
            EngineCommand::Resize(size) => format!("resize {}x{}", size.cols, size.rows),
            EngineCommand::History { key, start, count } => {
                format!("history {} {start} {count}", key.view)
            }
            EngineCommand::Close => "close".into(),
        };
        self.asked.lock().unwrap().push(asked);
        Ok(())
    }
}

impl TerminalEngine for Engine {
    fn start(
        &self,
        _: &str,
        spec: &StartSpec,
        _: Arc<dyn EngineEvents>,
    ) -> Result<Box<dyn RunningTerminal>, TerminalError> {
        self.started.lock().unwrap().push(spec.clone());
        match self.next_start.lock().unwrap().take() {
            Some(error) => Err(error),
            None => Ok(Box::new(Running {
                asked: self.asked.clone(),
                views: self.views.clone(),
                helper_gone: self.helper_gone.clone(),
            })),
        }
    }

    fn close_session(&self, _: &str) -> Result<SessionClose, TerminalError> {
        match self.next_close.lock().unwrap().take() {
            Some(error) => Err(error),
            None => Ok(SessionClose::Confirmed),
        }
    }

    fn rename_session(&self, _: &str, _: &str) -> Result<Option<RecordedRename>, TerminalError> {
        match self.next_rename.lock().unwrap().take() {
            Some(error) => Err(error),
            None => Ok(None),
        }
    }
}

impl Engine {
    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }
}

struct Host;

impl TerminalHost for Host {
    fn folder(&self, folder: &Path) -> Option<PathBuf> {
        (folder != Path::new("/gone")).then(|| folder.to_path_buf())
    }

    fn login_shell(&self) -> PathBuf {
        "/bin/zsh".into()
    }
}

type Asked = (String, String, StartsIn);

struct Places {
    answer: Mutex<Result<PathBuf, NoPlace>>,
    asked: Mutex<Vec<Asked>>,
}

#[async_trait]
impl TerminalPlaces for Places {
    async fn folder(
        &self,
        caller: &Caller,
        request_id: &str,
        starts_in: StartsIn,
    ) -> Result<PathBuf, NoPlace> {
        self.asked.lock().unwrap().push((
            caller.principal().as_str().to_owned(),
            request_id.to_owned(),
            starts_in,
        ));
        self.answer.lock().unwrap().clone()
    }
}

struct Setup {
    area: Arc<TerminalsArea>,
    hub: Arc<TerminalHub>,
    engine: Arc<Engine>,
    places: Arc<Places>,
    store: Arc<Store>,
    ids: ConnectionIds,
}

fn kept(id: &str, principal: &str) -> SavedTerminal {
    SavedTerminal {
        id: id.into(),
        request_id: "kept".into(),
        title: "edit".into(),
        organization: "acme".into(),
        principal: principal.into(),
        channel_id: None,
        conversation_id: None,
        folder: "/work".into(),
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

struct Window {
    connection: StandInConnection,
    until_it_ends: Option<UntilItEnds>,
    caller: Caller,
}

impl Window {
    fn close(&mut self) {
        self.connection.end();
        self.until_it_ends = None;
    }

    async fn told(&self) -> (String, Value) {
        for _ in 0..200 {
            if let Some(event) = self.connection.write() {
                return (event.name.to_owned(), event.payload);
            }
            clock::sleep(Duration::from_millis(5)).await;
        }
        panic!("the window was told nothing");
    }
}

fn setup() -> Setup {
    keeping(&[])
}

fn keeping(programs: &[(&str, &str)]) -> Setup {
    let engine = Arc::new(Engine::default());
    let store = Arc::new(Store::default());
    if !programs.is_empty() {
        let settings = ResumeSettings {
            enabled: true,
            rules: Vec::new(),
        };
        store.save_settings(&settings).unwrap();
    }
    for (id, principal) in programs {
        store.save(&kept(id, principal)).unwrap();
    }
    let hub = TerminalHub::with_resume(
        Some(engine.clone()),
        Arc::new(Now),
        Some(ResumeParts {
            store: store.clone(),
            processes: Arc::new(NoProcesses),
        }),
    );
    let places = Arc::new(Places {
        answer: Mutex::new(Ok("/work".into())),
        asked: Mutex::default(),
    });
    Setup {
        area: TerminalsArea::new(hub.clone(), Arc::new(Host), places.clone()),
        hub,
        engine,
        places,
        store,
        ids: ConnectionIds::default(),
    }
}

impl Setup {
    fn window(&self, principal: &str) -> Window {
        self.window_with_room_for(8, principal)
    }

    fn window_with_room_for(&self, events: usize, principal: &str) -> Window {
        let connection = StandInConnection::with_room_for(events, &self.ids);
        Window {
            until_it_ends: Some(self.area.opened(connection.opened(principal, "acme"))),
            caller: owner_on(&connection, person(principal, "acme")),
            connection,
        }
    }

    async fn call<M>(&self, window: &Window, params: Value) -> Result<Value, Refused<M::Error>>
    where
        M: Method,
        TerminalsArea: Handle<M>,
    {
        let params = serde_json::from_value(params).expect("the params read");
        let answer = Handle::<M>::handle(self.area.as_ref(), &window.caller, params).await?;
        Ok(serde_json::to_value(answer).unwrap())
    }

    async fn open(&self, window: &Window, request: &str) -> String {
        let opened = self
            .call::<TerminalsOpen>(window, shell(request))
            .await
            .unwrap();
        opened["terminal"]["terminalId"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    async fn attached(&self, window: &Window, request: &str) -> String {
        let id = self.open(window, request).await;
        self.call::<TerminalsAttach>(window, view(&id, "pane"))
            .await
            .unwrap();
        self.engine.asked();
        id
    }
}

fn shell(request: &str) -> Value {
    json!({ "requestId": request, "cols": 80, "rows": 24 })
}

fn view(id: &str, view: &str) -> Value {
    json!({ "terminalId": id, "viewId": view, "cols": 80, "rows": 24 })
}

fn code<E: ErrorCode>(refused: Refused<E>) -> (&'static str, Happened) {
    match refused {
        Refused::Because(error) => (error.code(), Happened::No),
        Refused::Shared(error) => (error.code(), Happened::No),
        Refused::Unknown(error) => (error.code(), Happened::Unknown),
        Refused::UnknownShared(error) => (error.code(), Happened::Unknown),
    }
}

const NO: Happened = Happened::No;
const UNKNOWN: Happened = Happened::Unknown;

async fn refused<M>(setup: &Setup, window: &Window, params: Value) -> (&'static str, Happened)
where
    M: Method,
    TerminalsArea: Handle<M>,
{
    code(setup.call::<M>(window, params).await.unwrap_err())
}

#[tokio::test]
async fn opens_a_shell_in_the_channels_folder() {
    let setup = setup();
    let window = setup.window("ada");
    let params = json!({ "requestId": "ask-1", "projectId": "design", "cols": 80, "rows": 24 });
    let opened = setup.call::<TerminalsOpen>(&window, params).await.unwrap();
    let terminal = &opened["terminal"];
    assert_eq!(terminal["kind"], "shell");
    assert_eq!(terminal["folder"], "/work");
    assert_eq!(terminal["projectId"], "design");
    assert_eq!(terminal["requestId"], "ask-1");
    assert_eq!(terminal["runsOn"], "here");
    assert_eq!(terminal["state"], "running");
    assert_eq!(
        *setup.places.asked.lock().unwrap(),
        [(
            "ada".to_owned(),
            "ask-1".to_owned(),
            StartsIn::Channel(Some("design".into()))
        )]
    );
}

#[tokio::test]
async fn runs_a_command_where_its_chat_works() {
    let setup = setup();
    let window = setup.window("ada");
    let params = json!({
        "requestId": "run", "sessionId": CHAT, "command": "make", "cols": 80, "rows": 24,
    });
    let opened = setup.call::<TerminalsOpen>(&window, params).await.unwrap();
    assert_eq!(opened["terminal"]["kind"], "run");
    assert_eq!(opened["terminal"]["sessionId"], CHAT);
    assert!(matches!(
        setup.places.asked.lock().unwrap()[0].2,
        StartsIn::Conversation(_)
    ));
}

#[tokio::test]
async fn an_open_asked_again_answers_the_same_terminal() {
    let setup = setup();
    let first = setup.window("ada");
    let id = setup.open(&first, "ask-1").await;
    let after_reconnecting = setup.window("ada");
    assert_eq!(setup.open(&after_reconnecting, "ask-1").await, id);
    assert_eq!(setup.engine.started.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn an_open_that_names_no_one_place_starts_nothing() {
    let setup = setup();
    let window = setup.window("ada");
    for odd in [
        json!({ "requestId": "r", "cols": 0, "rows": 24 }),
        json!({ "requestId": "r", "cols": 80, "rows": 100_000 }),
        json!({ "requestId": "r", "cols": 80, "rows": 24, "command": "make" }),
        json!({ "requestId": "r", "cols": 80, "rows": 24, "sessionId": CHAT }),
        json!({ "requestId": "r", "cols": 80, "rows": 24, "sessionId": CHAT, "command": " " }),
        json!({ "requestId": "r", "cols": 80, "rows": 24, "sessionId": CHAT, "command": "a\u{0}" }),
        json!({ "requestId": "r", "cols": 80, "rows": 24, "sessionId": "odd", "command": "a" }),
        json!({
            "requestId": "r", "cols": 80, "rows": 24,
            "projectId": "design", "sessionId": CHAT, "command": "make",
        }),
    ] {
        assert_eq!(
            refused::<TerminalsOpen>(&setup, &window, odd.clone()).await,
            ("invalid_request", NO),
            "{odd}"
        );
    }
    assert!(setup.places.asked.lock().unwrap().is_empty());
    assert!(setup.engine.started.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_open_with_no_place_starts_nothing() {
    let setup = setup();
    let window = setup.window("ada");
    for (place, code) in [
        (Err(NoPlace::Unreadable), "invalid_request"),
        (Err(NoPlace::ChannelNotFound), "project_not_found"),
        (Err(NoPlace::ConversationNotFound), "session_not_found"),
        (Err(NoPlace::Unavailable), "unavailable"),
        (Ok("/gone".into()), "terminal_folder_missing"),
    ] {
        *setup.places.answer.lock().unwrap() = place;
        assert_eq!(
            refused::<TerminalsOpen>(&setup, &window, shell("r")).await,
            (code, NO)
        );
    }
    assert!(setup.engine.started.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_open_says_nothing_happened_only_when_no_program_may_have_run() {
    let setup = setup();
    let window = setup.window("ada");
    for (error, code, happened) in [
        (TerminalError::Unavailable, "unavailable", NO),
        (
            TerminalError::Spawn("no shell".into()),
            "terminal_start_failed",
            NO,
        ),
        (
            TerminalError::StartUnsure("no answer".into()),
            "terminal_start_failed",
            UNKNOWN,
        ),
        (TerminalError::Unknown, "unavailable", UNKNOWN),
        (TerminalError::NotFound, "terminal_not_found", UNKNOWN),
    ] {
        *setup.engine.next_start.lock().unwrap() = Some(error.clone());
        assert_eq!(
            refused::<TerminalsOpen>(&setup, &window, shell("r")).await,
            (code, happened),
            "{error:?}"
        );
    }
    assert!(setup.hub.list(&owner("ada")).is_empty());
}

fn owner(principal: &str) -> nessa_gateway_desk::terminal::TerminalOwner {
    nessa_gateway_desk::terminal::TerminalOwner {
        organization: "acme".into(),
        principal: principal.into(),
    }
}

#[tokio::test]
async fn a_person_holds_only_so_many_terminals_and_a_terminal_so_many_views() {
    let setup = setup();
    let window = setup.window("ada");
    let mut id = String::new();
    for number in 0..MAX_TERMINALS_PER_OWNER {
        id = setup.open(&window, &format!("r{number}")).await;
    }
    assert_eq!(
        refused::<TerminalsOpen>(&setup, &window, shell("more")).await,
        ("terminal_limit_reached", NO)
    );
    for number in 0..MAX_VIEWS_PER_TERMINAL {
        let shown = view(&id, &format!("pane-{number}"));
        setup.call::<TerminalsAttach>(&window, shown).await.unwrap();
    }
    assert_eq!(
        refused::<TerminalsAttach>(&setup, &window, view(&id, "more")).await,
        ("terminal_limit_reached", NO)
    );
}

#[tokio::test]
async fn a_view_is_shown_sized_typed_in_scrolled_and_put_away() {
    let setup = setup();
    let window = setup.window("ada");
    let id = setup.open(&window, "r").await;
    let sized = |cols: u64| json!({ "terminalId": id, "viewId": "pane", "cols": cols, "rows": 24 });
    setup
        .call::<TerminalsAttach>(&window, sized(80))
        .await
        .unwrap();
    setup
        .call::<TerminalsFit>(&window, sized(90))
        .await
        .unwrap();
    setup
        .call::<TerminalsFocus>(&window, sized(100))
        .await
        .unwrap();
    let typed = json!({ "terminalId": id, "data": "bHM=" });
    setup.call::<TerminalsWrite>(&window, typed).await.unwrap();
    let scrolled = json!({ "terminalId": id, "viewId": "pane", "start": 3, "count": 9_000 });
    setup
        .call::<TerminalsGetHistory>(&window, scrolled)
        .await
        .unwrap();
    let put_away = json!({ "terminalId": id, "viewId": "pane" });
    let answer = setup.call::<TerminalsDetach>(&window, put_away).await;
    assert_eq!(answer.unwrap(), json!({}));
    assert_eq!(
        setup.engine.asked(),
        [
            "attach pane",
            "resize 90x24",
            "resize 100x24",
            "input ls",
            "history pane 3 500",
            "detach pane"
        ]
    );
}

#[tokio::test]
async fn what_a_view_asks_of_a_helper_that_is_gone_is_not_known_to_have_failed() {
    let setup = setup();
    let window = setup.window("ada");
    let id = setup.attached(&window, "r").await;
    setup.engine.helper_gone.store(true, Ordering::SeqCst);
    let lost = ("unavailable", UNKNOWN);
    let fit = json!({ "terminalId": id, "viewId": "pane", "cols": 90, "rows": 24 });
    let typed = json!({ "terminalId": id, "data": "bHM=" });
    let scrolled = json!({ "terminalId": id, "viewId": "pane", "start": 0, "count": 1 });
    let put_away = json!({ "terminalId": id, "viewId": "pane" });
    let next = view(&id, "next");
    assert_eq!(
        refused::<TerminalsAttach>(&setup, &window, next).await,
        lost
    );
    assert_eq!(
        refused::<TerminalsFocus>(&setup, &window, fit.clone()).await,
        lost
    );
    assert_eq!(refused::<TerminalsFit>(&setup, &window, fit).await, lost);
    assert_eq!(
        refused::<TerminalsWrite>(&setup, &window, typed).await,
        lost
    );
    assert_eq!(
        refused::<TerminalsGetHistory>(&setup, &window, scrolled).await,
        lost
    );
    assert_eq!(
        refused::<TerminalsDetach>(&setup, &window, put_away).await,
        lost
    );
}

#[tokio::test]
async fn a_view_of_an_odd_size_or_typing_that_is_not_base64_is_refused() {
    let setup = setup();
    let window = setup.window("ada");
    let id = setup.attached(&window, "r").await;
    let odd = json!({ "terminalId": id, "viewId": "pane", "cols": 1, "rows": 24 });
    let refusal = ("invalid_request", NO);
    assert_eq!(
        refused::<TerminalsAttach>(&setup, &window, odd.clone()).await,
        refusal
    );
    assert_eq!(
        refused::<TerminalsFocus>(&setup, &window, odd.clone()).await,
        refusal
    );
    assert_eq!(refused::<TerminalsFit>(&setup, &window, odd).await, refusal);
    let typed = json!({ "terminalId": id, "data": "*" });
    assert_eq!(
        refused::<TerminalsWrite>(&setup, &window, typed).await,
        refusal
    );
    let unnamed = json!({ "terminalId": id, "title": " " });
    assert_eq!(
        refused::<TerminalsRename>(&setup, &window, unnamed).await,
        refusal
    );
    assert!(setup.engine.asked().is_empty());
}

macro_rules! each_on_a_terminal {
    ($setup:expr, $window:expr, $id:expr, $expected:expr) => {{
        let id = $id;
        let size = view(id, "pane");
        let pane = json!({ "terminalId": id, "viewId": "pane" });
        let only = json!({ "terminalId": id });
        let typed = json!({ "terminalId": id, "data": "bHM=" });
        let scrolled = json!({ "terminalId": id, "viewId": "pane", "start": 0, "count": 1 });
        let named = json!({ "terminalId": id, "title": "logs" });
        for (method, got) in [
            ("attach", refused::<TerminalsAttach>($setup, $window, size.clone()).await),
            ("focus", refused::<TerminalsFocus>($setup, $window, size.clone()).await),
            ("fit", refused::<TerminalsFit>($setup, $window, size).await),
            ("detach", refused::<TerminalsDetach>($setup, $window, pane).await),
            ("input", refused::<TerminalsWrite>($setup, $window, typed).await),
            ("history", refused::<TerminalsGetHistory>($setup, $window, scrolled).await),
            ("close", refused::<TerminalsClose>($setup, $window, only.clone()).await),
            ("rename", refused::<TerminalsRename>($setup, $window, named).await),
            ("forgetSaved", refused::<TerminalsDeleteSaved>($setup, $window, only).await),
        ] {
            assert_eq!(got, $expected, "{method}");
        }
    }};
}

#[tokio::test]
async fn another_persons_terminal_is_not_found() {
    let setup = keeping(&[("t_kept", "ada")]);
    let ada = setup.window("ada");
    let id = setup.attached(&ada, "r").await;
    let grace = setup.window("grace");
    each_on_a_terminal!(&setup, &grace, &id, ("terminal_not_found", NO));
    each_on_a_terminal!(&setup, &grace, "t_kept", ("terminal_not_found", NO));
    let hers = setup.call::<TerminalsList>(&grace, json!({})).await;
    assert_eq!(hers.unwrap(), json!({ "terminals": [] }));
    assert!(setup.engine.asked().is_empty());
    assert_eq!(setup.store.saved().len(), 1);
}

#[tokio::test]
async fn a_view_belongs_to_the_window_that_shows_it() {
    let setup = setup();
    let first = setup.window("ada");
    let id = setup.attached(&first, "r").await;
    let second = setup.window("ada");
    let not_found = ("terminal_not_found", NO);
    let size = view(&id, "pane");
    let scrolled = json!({ "terminalId": id, "viewId": "pane", "start": 0, "count": 1 });
    assert_eq!(
        refused::<TerminalsFocus>(&setup, &second, size.clone()).await,
        not_found
    );
    assert_eq!(
        refused::<TerminalsFit>(&setup, &second, size).await,
        not_found
    );
    assert_eq!(
        refused::<TerminalsGetHistory>(&setup, &second, scrolled).await,
        not_found
    );
}

#[tokio::test]
async fn nothing_is_asked_for_a_window_that_has_gone() {
    let setup = keeping(&[("t_kept", "ada")]);
    let mut window = setup.window("ada");
    let id = setup.open(&window, "r").await;
    window.close();
    setup.engine.asked();
    let gone = ("unavailable", NO);
    each_on_a_terminal!(&setup, &window, &id, gone);
    let settings = json!({ "enabled": false, "rules": [] });
    assert_eq!(
        refused::<TerminalsOpen>(&setup, &window, shell("s")).await,
        gone
    );
    assert_eq!(
        refused::<TerminalsList>(&setup, &window, json!({})).await,
        gone
    );
    assert_eq!(
        refused::<TerminalsGetResumeSettings>(&setup, &window, json!({})).await,
        gone
    );
    assert_eq!(
        refused::<TerminalsSetResumeSettings>(&setup, &window, settings).await,
        gone
    );
    assert!(setup.engine.asked().is_empty());
    assert_eq!(setup.engine.started.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_window_is_told_what_its_views_show_and_that_the_list_changed() {
    let setup = setup();
    let window = setup.window("ada");
    let id = setup.attached(&window, "r").await;
    let (key, out) = setup.engine.views.lock().unwrap()[0].clone();
    out.try_send(TerminalSignal::Output {
        terminal_id: id.clone(),
        view_id: key.view,
        message: "{}".into(),
    })
    .unwrap();
    let shown = json!({ "terminalId": id, "viewId": "pane", "message": "{}" });
    assert_eq!(
        window.told().await,
        ("terminals.outputAdded".to_owned(), shown)
    );

    let listed = setup
        .call::<TerminalsList>(&window, json!({}))
        .await
        .unwrap();
    assert_eq!(listed["terminals"][0]["terminalId"], json!(id));
    let named = json!({ "terminalId": id, "title": " logs " });
    setup.call::<TerminalsRename>(&window, named).await.unwrap();
    let (name, payload) = window.told().await;
    assert_eq!(name, "terminals.listChanged");
    assert_eq!(payload["terminals"][0]["title"], "logs");
}

#[tokio::test]
async fn a_window_with_no_room_gets_its_output_later_and_in_order() {
    let setup = setup();
    let window = setup.window_with_room_for(1, "ada");
    let id = setup.attached(&window, "r").await;
    let (key, out) = setup.engine.views.lock().unwrap()[0].clone();
    for message in ["one", "two", "three"] {
        out.try_send(TerminalSignal::Output {
            terminal_id: id.clone(),
            view_id: key.view.clone(),
            message: message.into(),
        })
        .unwrap();
    }
    let mut told = Vec::new();
    for _ in 0..3 {
        told.push(window.told().await.1["message"].clone());
    }
    assert_eq!(told, ["one", "two", "three"]);
}

#[tokio::test]
async fn a_window_that_goes_takes_its_views_and_leaves_its_terminals() {
    let setup = setup();
    let mut window = setup.window("ada");
    let id = setup.attached(&window, "r").await;
    window.close();
    assert_eq!(setup.engine.asked(), ["detach pane"]);
    let next = setup.window("ada");
    let listed = setup.call::<TerminalsList>(&next, json!({})).await.unwrap();
    assert_eq!(listed["terminals"][0]["terminalId"], json!(id));
}

#[tokio::test]
async fn a_close_ends_the_terminal_or_says_what_is_known() {
    let setup = setup();
    let window = setup.window("ada");
    let id = setup.open(&window, "r").await;
    let only = json!({ "terminalId": id });
    for (error, happened) in [
        (TerminalError::Refused, NO),
        (TerminalError::Unknown, UNKNOWN),
        (TerminalError::Unavailable, UNKNOWN),
    ] {
        *setup.engine.next_close.lock().unwrap() = Some(error.clone());
        assert_eq!(
            refused::<TerminalsClose>(&setup, &window, only.clone()).await,
            ("unavailable", happened),
            "{error:?}"
        );
        assert_eq!(setup.hub.list(&owner("ada")).len(), 1);
    }
    setup.call::<TerminalsClose>(&window, only).await.unwrap();
    assert!(setup.hub.list(&owner("ada")).is_empty());
}

#[tokio::test]
async fn a_rename_the_helper_did_not_confirm_is_not_known() {
    let setup = setup();
    let window = setup.window("ada");
    let id = setup.open(&window, "r").await;
    let named = json!({ "terminalId": id, "title": "logs" });
    for error in [
        TerminalError::Refused,
        TerminalError::Unknown,
        TerminalError::Unavailable,
    ] {
        *setup.engine.next_rename.lock().unwrap() = Some(error);
        assert_eq!(
            refused::<TerminalsRename>(&setup, &window, named.clone()).await,
            ("unavailable", UNKNOWN)
        );
    }
}

#[tokio::test]
async fn settings_and_kept_programs_are_read_changed_and_forgotten() {
    let setup = keeping(&[("t_kept", "ada"), ("t_hers", "grace")]);
    let window = setup.window("ada");
    let read = setup
        .call::<TerminalsGetResumeSettings>(&window, json!({}))
        .await;
    let read = read.unwrap();
    assert_eq!(read["settings"]["enabled"], true);
    assert_eq!(read["saved"].as_array().unwrap().len(), 1);
    assert_eq!(read["saved"][0]["terminalId"], "t_kept");

    let rules = json!([{ "program": "nvim", "action": "allow" }]);
    let wanted = json!({ "enabled": true, "rules": rules });
    let set = setup
        .call::<TerminalsSetResumeSettings>(&window, wanted.clone())
        .await;
    assert_eq!(set.unwrap()["settings"], wanted);

    let kept = json!({ "terminalId": "t_kept" });
    let forgotten = setup.call::<TerminalsDeleteSaved>(&window, kept).await;
    assert_eq!(forgotten.unwrap()["saved"], json!([]));
    assert_eq!(setup.store.saved().len(), 1);
}

#[tokio::test]
async fn a_rule_that_can_not_match_says_which_part() {
    let setup = setup();
    let window = setup.window("ada");
    for (rule, part) in [
        (json!({ "program": " ", "action": "allow" }), "program"),
        (
            json!({ "program": "x", "folder": "here", "action": "allow" }),
            "folder",
        ),
        (
            json!({ "program": "x", "args": vec!["a"; 17], "action": "allow" }),
            "args",
        ),
    ] {
        let settings = json!({ "enabled": true, "rules": [rule] });
        let refusal = setup
            .call::<TerminalsSetResumeSettings>(&window, settings)
            .await
            .unwrap_err();
        let Refused::Because(error) = refusal else {
            panic!("{refusal:?}");
        };
        assert_eq!(error.code(), "terminal_resume_rule_invalid");
        assert_eq!(error.details(), Some(json!({ "field": part })));
    }
    let many =
        json!({ "enabled": true, "rules": vec![json!({ "program": "x", "action": "allow" }); 65] });
    assert_eq!(
        refused::<TerminalsSetResumeSettings>(&setup, &window, many).await,
        ("terminal_resume_rule_limit_reached", NO)
    );
}

#[tokio::test]
async fn a_disk_that_fails_leaves_it_unsure_what_is_kept() {
    let setup = keeping(&[("t_kept", "ada")]);
    let window = setup.window("ada");
    setup.store.full.store(true, Ordering::SeqCst);
    let unsure = ("terminal_resume_unavailable", UNKNOWN);
    let settings = json!({ "enabled": false, "rules": [] });
    let kept = json!({ "terminalId": "t_kept" });
    assert_eq!(
        refused::<TerminalsSetResumeSettings>(&setup, &window, settings).await,
        unsure
    );
    assert_eq!(
        refused::<TerminalsDeleteSaved>(&setup, &window, kept).await,
        unsure
    );
}

#[tokio::test]
async fn a_gateway_without_terminals_says_so() {
    let hub = TerminalHub::new(None, Arc::new(Now));
    let mut setup = setup();
    setup.area = TerminalsArea::new(hub, Arc::new(Host), setup.places.clone());
    let window = setup.window("ada");
    let none = ("unavailable", NO);
    let settings = json!({ "enabled": true, "rules": [] });
    let kept = json!({ "terminalId": "t_kept" });
    each_on_a_terminal!(&setup, &window, "t_kept", none);
    assert_eq!(
        refused::<TerminalsOpen>(&setup, &window, shell("r")).await,
        none
    );
    assert_eq!(
        refused::<TerminalsList>(&setup, &window, json!({})).await,
        none
    );
    assert_eq!(
        refused::<TerminalsGetResumeSettings>(&setup, &window, json!({})).await,
        none
    );
    assert_eq!(
        refused::<TerminalsSetResumeSettings>(&setup, &window, settings).await,
        none
    );
    assert_eq!(
        refused::<TerminalsDeleteSaved>(&setup, &window, kept).await,
        none
    );
}

#[tokio::test]
async fn a_caller_cedar_refuses_reaches_no_terminal() {
    let setup = keeping(&[("t_kept", "ada")]);
    let window = setup.window("ada");
    let id = setup.attached(&window, "r").await;
    let way_in = WayIn::new(setup.area.routes(), StandInWire::default());
    let lanes = Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    });
    let mut gate = StandInGate::default();
    gate.refuses = Some(NotAdmitted {
        code: "not_allowed",
    });
    let methods = [
        "open",
        "list",
        "attach",
        "focus",
        "fit",
        "detach",
        "input",
        "history",
        "close",
        "rename",
        "resumeSettings",
        "setResumeSettings",
        "forgetSaved",
    ];
    for method in methods {
        let mut from = connected(person("ada", "acme"));
        from.connection = window.connection.id();
        let request = way_in
            .request(
                &format!("terminal.{method}"),
                "frame".into(),
                json!({ "terminalId": id }),
                from,
                Arc::new(KeptEnds::default()),
            )
            .expect("the area answers the method");
        let Ok(admitted) = way_in.admit(&lanes, request) else {
            panic!("a place is free");
        };
        let Told::Refusal(refusal) = way_in.answer(admitted, &gate).await else {
            panic!("{method} was let in");
        };
        assert_eq!((refusal.code, refusal.happened), ("not_allowed", NO));
    }
    assert!(setup.engine.asked().is_empty());
    assert!(setup.places.asked.lock().unwrap().len() == 1);
    assert_eq!(setup.store.saved().len(), 1);
}

#[tokio::test]
async fn spec_appright_017_a_plugin_works_on_its_persons_terminals_under_its_own_name() {
    let setup = keeping(&[("t_kept", "ada")]);
    let window = setup.window("ada");
    let app = |person: &str| {
        let session = nessa_gateway_frame::testing::person("app:notes", "acme");
        let admitted_as = AdmittedAs::App {
            app: ExtensionAppId::new("notes").unwrap(),
            person: nessa_auth::domain::PrincipalId::new(person).unwrap(),
            project: None,
        };
        let mut place = setup.window("app:notes");
        place.caller = admitted(session, admitted_as);
        place
    };
    let (notes, strangers) = (app("ada"), app("bob"));
    let id = setup.open(&notes, "r").await;
    let listed = setup
        .call::<TerminalsList>(&window, json!({}))
        .await
        .unwrap();
    assert_eq!(listed["terminals"][0]["terminalId"], id);
    let named = json!({ "terminalId": id, "title": "Notes" });
    let not_found = ("terminal_not_found", NO);
    assert_eq!(
        refused::<TerminalsRename>(&setup, &strangers, named.clone()).await,
        not_found
    );
    let read = json!({ "terminalId": id, "count": 5 });
    assert_eq!(
        refused::<TerminalsGetText>(&setup, &strangers, read).await,
        not_found
    );
    setup
        .call::<TerminalsAttach>(&window, view(&id, "pane"))
        .await
        .unwrap();
    setup.engine.asked();
    setup.call::<TerminalsRename>(&notes, named).await.unwrap();
    let typed = json!({ "terminalId": id, "data": "bHM=" });
    setup.call::<TerminalsWrite>(&notes, typed).await.unwrap();
    assert_eq!(setup.engine.asked(), ["input ls"]);
    setup
        .call::<TerminalsClose>(&notes, json!({ "terminalId": id }))
        .await
        .unwrap();
    let audits = setup.store.kept.audits();
    assert!(!audits.is_empty());
    for audit in audits {
        assert_eq!(audit.initiator, "acme:app:notes", "{audit:?}");
    }
}
