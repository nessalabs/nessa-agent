use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth_ports::domain::PrincipalId;
use nessa_gateway_desk::{
    NotChanged, NotRead, OpenedPlace, PeoplesWindows, WhyNot, WindowChanged, WindowPlace,
    WindowsArea,
};
use nessa_gateway_frame::testing::{
    connected, person, KeptEnds, StandInConnection, StandInGate, StandInWire, Told,
};
use nessa_gateway_frame::{
    AdmittedAs, Caller, Connected, ConnectionIds, Happened, LaneSizes, Lanes, NotAdmitted,
    OnConnection, Opened, UntilItEnds, WayIn,
};
use nessa_protocol::protocol::LISTED_ROOM_BYTES;
use nessa_session_view::domain::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use nessa_workspace_windows::{
    ClickBy, ClickFound, ClickKind, OpenPlace, PublishedWindow, ScreenAnswer, ScreenArea,
    ScreenField, ScreenPicture, ScreenSpot, ScreenTold, WidgetRef, WindowAction, WindowAnswer,
    WindowCannot, WindowCommand, WindowPublished, WindowSide, WindowView, WorkspaceWindow,
};
use serde_json::{json, Value};
use tokio::sync::mpsc;

const CHAT: &str = "0b3b8f0e-6f43-4a51-9d55-0e7e4f7f8a11";
const WINDOW: &str = "7d9f2a4e-1b3c-4d5e-8f60-718293a4b5c6";

type Published = (String, u64, Option<WorkspaceWindow>);
type Answered = (String, u64, WindowAnswer);

#[derive(Default)]
struct Kept {
    published: Vec<Published>,
    answered: Vec<Answered>,
    commands: Vec<mpsc::Sender<WindowCommand>>,
    opened: Vec<(String, u64)>,
    open_now: usize,
    read_for: Vec<(String, String)>,
    changes: Vec<(Option<String>, WindowAction)>,
    screen: Vec<mpsc::Sender<ScreenTold>>,
    screen_answered: Vec<ScreenAnswer>,
}

struct Windows {
    chats_here: bool,
    kept: Arc<Mutex<Kept>>,
    open: Result<Vec<PublishedWindow>, NotRead>,
    change: Result<WindowChanged, NotChanged>,
}

struct Place(Arc<Mutex<Kept>>);

#[async_trait]
impl WindowPlace for Place {
    fn publish(&self, id: &str, revision: u64, window: Option<WorkspaceWindow>) -> WindowPublished {
        let mut kept = self.0.lock().unwrap();
        kept.published.push((id.into(), revision, window));
        WindowPublished {
            revision: revision.max(5),
            applied: revision >= 5,
        }
    }

    fn answer(&self, window_id: &str, command: u64, answer: WindowAnswer) -> bool {
        let mut kept = self.0.lock().unwrap();
        kept.answered.push((window_id.into(), command, answer));
        command == 7
    }

    async fn answer_screen(&self, _: &Caller, command: u64, answer: ScreenAnswer) -> bool {
        self.0.lock().unwrap().screen_answered.push(answer);
        command == 7
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.0.lock().unwrap().open_now -= 1;
    }
}

#[async_trait]
impl PeoplesWindows for Windows {
    fn open(&self, connection: &Opened) -> Option<OpenedPlace> {
        let (send, commands) = mpsc::channel(1);
        let (tell_screen, screen) = mpsc::channel(4);
        let mut kept = self.kept.lock().unwrap();
        let owner = connection.principal.as_str().to_owned();
        kept.opened.push((owner, connection.id.number()));
        self.chats_here.then(|| {
            kept.commands.push(send);
            kept.screen.push(tell_screen);
            kept.open_now += 1;
            OpenedPlace {
                place: Box::new(Place(self.kept.clone())),
                commands,
                screen,
            }
        })
    }

    async fn read(
        &self,
        caller: &Caller,
        owner: &PrincipalId,
    ) -> Result<Vec<PublishedWindow>, NotRead> {
        let asks = caller.principal().as_str().to_owned();
        let mut kept = self.kept.lock().unwrap();
        kept.read_for.push((asks, owner.as_str().to_owned()));
        self.open.clone()
    }

    async fn change(
        &self,
        _: &Caller,
        window: Option<&str>,
        action: WindowAction,
    ) -> Result<WindowChanged, NotChanged> {
        let mut kept = self.kept.lock().unwrap();
        kept.changes.push((window.map(str::to_owned), action));
        self.change.clone()
    }
}

struct Desk {
    area: Arc<WindowsArea>,
    kept: Arc<Mutex<Kept>>,
    connection: StandInConnection,
    until_it_ends: Option<UntilItEnds>,
}

fn windows() -> Windows {
    Windows {
        chats_here: true,
        kept: Arc::default(),
        open: Ok(Vec::new()),
        change: Ok(WindowChanged {
            window_id: WINDOW.into(),
            revision: 9,
            changed: true,
        }),
    }
}

fn desk(windows: Windows) -> Desk {
    let kept = windows.kept.clone();
    let area = WindowsArea::new(Arc::new(windows));
    let connection = StandInConnection::with_room_for(8, &ConnectionIds::default());
    let until_it_ends = Some(area.opened(connection.opened("ada", "acme")));
    Desk {
        area,
        kept,
        connection,
        until_it_ends,
    }
}

impl Desk {
    async fn asks_through(&self, gate: &StandInGate, method: &'static str, params: Value) -> Told {
        let way_in = WayIn::new(self.area.routes(), StandInWire::default());
        let lanes = Lanes::new(LaneSizes {
            requests: 1,
            controls: 1,
            record_reads: 1,
            upload_begins: 1,
            artifact_reads: 1,
            change_reads: 1,
            deletions: 1,
        });
        let caller = Connected {
            connection: self.connection.id(),
            ..connected(person("ada", "acme"))
        };
        let request = way_in
            .request(
                method,
                "frame".into(),
                params,
                caller,
                Arc::new(KeptEnds::default()),
            )
            .expect("the area answers the method");
        let Ok(admitted) = way_in.admit(&lanes, request) else {
            panic!("a place is free");
        };
        way_in.answer(admitted, gate).await
    }

    async fn ask(&self, method: &'static str, params: Value) -> Told {
        self.asks_through(&StandInGate::default(), method, params)
            .await
    }

    async fn answer(&self, method: &'static str, params: Value) -> Value {
        match self.ask(method, params).await {
            Told::Answer(answer) => answer,
            Told::Refusal(refusal) => panic!("{method} was refused: {}", refusal.code),
        }
    }

    async fn refusal(&self, method: &'static str, params: Value) -> (String, Happened) {
        refused(self.ask(method, params).await)
    }

    fn published(&self) -> Vec<Published> {
        self.kept.lock().unwrap().published.clone()
    }

    fn changes(&self) -> Vec<(Option<String>, WindowAction)> {
        std::mem::take(&mut self.kept.lock().unwrap().changes)
    }
}

fn refused(told: Told) -> (String, Happened) {
    match told {
        Told::Refusal(refusal) => (refusal.code.to_owned(), refusal.happened),
        Told::Answer(answer) => panic!("answered {answer}"),
    }
}

fn chat() -> ConversationId {
    ConversationId::new(CHAT).unwrap()
}

fn two_panes() -> Value {
    json!({
        "arrangement": "columns",
        "sidebar": false,
        "sessionList": true,
        "showing": "panes",
        "panel": { "open": false, "tabs": [] },
        "columns": [
            { "widthPercent": 50, "panes": [
                { "heightPercent": 100, "focused": false,
                  "item": { "kind": "session", "sessionId": CHAT } } ] },
            { "widthPercent": 50, "panes": [
                { "heightPercent": 100, "focused": true, "item": { "kind": "draft" } } ] }
        ]
    })
}

fn showing(change: impl FnOnce(&mut Value)) -> Value {
    let mut window = two_panes();
    change(&mut window);
    window
}

fn every_shape() -> Vec<Value> {
    let tabs = json!([
        { "plugin": "subagents", "id": "chat" },
        { "plugin": "mcp:huddle", "id": "call-1" }
    ]);
    vec![
        two_panes(),
        showing(|window| {
            window["showing"] = json!("agents");
            window["arrangement"] = json!("sidebar");
            window["sessionList"] = json!(false);
        }),
        showing(|window| {
            window["showing"] = json!("widget");
            window["widget"] = json!({ "plugin": "files", "id": "recent" });
            window["panel"] = json!({ "open": true, "tabs": tabs, "front": { "plugin": "mcp:huddle", "id": "call-1" } });
            window["columns"][1]["panes"] = json!([
                { "heightPercent": 40, "focused": true, "item": { "kind": "terminal" } },
                { "heightPercent": 30, "focused": false,
                  "item": { "kind": "plugin", "plugin": { "pluginId": "notes", "view": "main" } } },
                { "heightPercent": 30, "focused": false,
                  "item": { "kind": "widget", "widget": { "plugin": "files", "id": "recent" } } }
            ]);
        }),
    ]
}

#[tokio::test]
async fn spec_appright_014_a_window_is_read_back_as_it_was_published() {
    let desk = desk(windows());
    for (revision, shown) in (5..).zip(every_shape()) {
        let params = json!({ "windowId": WINDOW, "revision": revision, "window": shown });
        assert_eq!(
            desk.answer("window.publish", params).await,
            json!({ "revision": revision, "applied": true })
        );
    }
    let open = desk
        .published()
        .into_iter()
        .map(|(id, revision, window)| PublishedWindow {
            id,
            revision,
            window: Arc::new(window.expect("a window was sent")),
        })
        .collect();
    let reader = self::desk(Windows {
        open: Ok(open),
        ..windows()
    });
    let sent: Vec<_> = (5..)
        .zip(every_shape())
        .map(|(revision, window)| json!({ "windowId": WINDOW, "revision": revision, "window": window }))
        .collect();
    assert_eq!(
        reader.answer("window.get", json!({})).await,
        json!({ "windows": sent, "complete": true })
    );
}

#[tokio::test]
async fn spec_appright_014_windows_past_one_message_are_left_out_and_said_so() {
    let first = desk(windows());
    let params = json!({ "windowId": WINDOW, "revision": 5, "window": two_panes() });
    first.answer("window.publish", params.clone()).await;
    let shown = first.published().remove(0).2.expect("a window was sent");
    let one = params.to_string().len() + 1;
    let fits = LISTED_ROOM_BYTES / one;
    for (open, kept, complete) in [(fits, fits, true), (fits + 1, fits, false)] {
        let window = PublishedWindow {
            id: WINDOW.into(),
            revision: 5,
            window: Arc::new(shown.clone()),
        };
        let reader = desk(Windows {
            open: Ok(vec![window; open]),
            ..windows()
        });
        let answer = reader.answer("window.get", json!({})).await;
        let listed = answer["windows"].as_array().unwrap().len();
        assert_eq!((listed, &answer["complete"]), (kept, &json!(complete)));
    }
}

#[tokio::test]
async fn a_window_that_shows_nothing_is_withdrawn_and_an_older_word_is_told_so() {
    let desk = desk(windows());
    let withdrawn = json!({ "windowId": WINDOW, "revision": 4 });
    assert_eq!(
        desk.answer("window.publish", withdrawn).await,
        json!({ "revision": 5, "applied": false })
    );
    assert_eq!(desk.published(), [(WINDOW.to_owned(), 4, None)]);
}

#[tokio::test]
async fn spec_apppane_006_what_is_not_a_window_or_an_apps_view_is_refused_and_never_kept() {
    let desk = desk(windows());
    let item = |item: Value| showing(|window| window["columns"][1]["panes"][0]["item"] = item);
    let panel = |panel: Value| showing(|window| window["panel"] = panel);
    let tab = json!({ "plugin": "subagents", "id": "chat" });
    let many: Vec<_> = (0..17)
        .map(|index| json!({ "plugin": "subagents", "id": index.to_string() }))
        .collect();
    for window in [
        item(json!({ "kind": "draft", "sessionId": CHAT })),
        item(json!({ "kind": "plugin" })),
        item(json!({ "kind": "plugin", "plugin": { "pluginId": "nessa", "view": "main" } })),
        item(json!({ "kind": "plugin", "plugin": { "pluginId": "notes", "view": "Main" } })),
        item(json!({ "kind": "plugin", "plugin": { "appId": "notes" } })),
        item(json!({ "kind": "draft", "plugin": { "pluginId": "notes", "view": "main" } })),
        item(
            json!({ "kind": "plugin", "sessionId": CHAT, "plugin": { "pluginId": "notes", "view": "main" } }),
        ),
        showing(|window| window["columns"][0]["panes"][0]["focused"] = json!(true)),
        showing(|window| window["showing"] = json!("widget")),
        showing(|window| window["columns"] = json!([])),
        showing(|window| drop(window.as_object_mut().unwrap().remove("panel"))),
        panel(json!({ "open": true, "tabs": [tab] })),
        panel(
            json!({ "open": true, "tabs": [tab], "front": { "plugin": "mcp:huddle", "id": "call-1" } }),
        ),
        panel(json!({ "open": true, "tabs": [tab, tab], "front": tab })),
        panel(json!({ "open": true, "tabs": many, "front": { "plugin": "subagents", "id": "0" } })),
    ] {
        let params = json!({ "windowId": WINDOW, "revision": 6, "window": window });
        let told = desk.refusal("window.publish", params).await;
        assert_eq!(told, ("invalid_request".into(), Happened::No), "{window}");
    }
    for params in [
        json!({ "windowId": WINDOW, "revision": "one" }),
        json!({ "windowId": WINDOW, "revision": 1u64 << 53 }),
        json!({ "windowId": "not a window", "revision": 6 }),
        json!({ "windowId": WINDOW.to_uppercase(), "revision": 6 }),
        json!({ "windowId": WINDOW.replace('-', ""), "revision": 6 }),
        json!({ "revision": 6 }),
    ] {
        let told = desk.refusal("window.publish", params.clone()).await;
        assert_eq!(told.0, "invalid_request", "{params}");
    }
    assert_eq!(desk.published(), []);
}

#[tokio::test]
async fn a_change_reaches_its_window_and_only_a_whole_answer_settles_it() {
    let desk = desk(windows());
    let commands = desk.kept.lock().unwrap().commands[0].clone();
    let command = WindowCommand {
        id: 7,
        window_id: WINDOW.into(),
        action: WindowAction::Show {
            side: WindowSide::Panel,
            open: true,
        },
    };
    commands.send(command).await.unwrap();
    let told = nessa_timer::clock::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(event) = desk.connection.write() {
                return event;
            }
            tokio::task::yield_now().await;
        }
    });
    let told = told.await.expect("the window is told");
    assert_eq!(told.name, "window.asked");
    assert_eq!(
        told.payload,
        json!({ "windowId": WINDOW, "commandId": 7, "action": { "kind": "panel", "open": true } })
    );

    let with = |rest: Value| {
        let mut params = json!({ "windowId": WINDOW, "commandId": 7 });
        let all = params.as_object_mut().unwrap();
        all.extend(rest.as_object().unwrap().clone());
        params
    };
    for part in [
        json!({ "outcome": "applied" }),
        json!({ "outcome": "applied", "revision": 1u64 << 53 }),
        json!({ "outcome": "applied", "revision": 2, "code": "no_room" }),
        json!({ "outcome": "refused", "revision": 2 }),
        json!({ "outcome": "refused", "code": "no_room", "revision": 2 }),
        json!({ "outcome": "refused", "code": "made_up" }),
        json!({ "outcome": "applied", "revision": 2, "extra": 1 }),
        json!({ "outcome": "refused", "code": "no_room", "windowId": WINDOW.to_uppercase() }),
        json!({ "outcome": "refused", "code": "no_room", "commandId": 1u64 << 53 }),
    ] {
        let told = desk.refusal("window.answer", with(part.clone())).await;
        assert_eq!(told, ("invalid_request".into(), Happened::No), "{part}");
    }
    assert_eq!(desk.kept.lock().unwrap().answered, []);

    let mut expected = Vec::new();
    for (code, cannot) in [
        ("session_not_listed", WindowCannot::ConversationNotListed),
        ("not_on_screen", WindowCannot::NotOnScreen),
        ("tab_not_found", WindowCannot::TabNotFound),
        ("no_session_list", WindowCannot::NoSessionList),
        ("no_session_focused", WindowCannot::NoChatFocused),
        ("no_room", WindowCannot::NoRoom),
        ("covered", WindowCannot::Covered),
    ] {
        expected.push((
            json!({ "outcome": "refused", "code": code }),
            WindowAnswer::Refused(cannot),
        ));
    }
    expected.push((
        json!({ "outcome": "applied", "revision": 2 }),
        WindowAnswer::Applied { revision: 2 },
    ));
    expected.push((
        json!({ "outcome": "unchanged", "revision": 1 }),
        WindowAnswer::Unchanged { revision: 1 },
    ));
    for (part, heard) in expected {
        let settled = desk.answer("window.answer", with(part)).await;
        assert_eq!(settled, json!({ "settled": true }));
        let last = desk.kept.lock().unwrap().answered.pop();
        assert_eq!(last, Some((WINDOW.to_owned(), 7, heard)));
    }
    let another = with(json!({ "commandId": 8, "outcome": "applied", "revision": 2 }));
    assert_eq!(
        desk.answer("window.answer", another).await,
        json!({ "settled": false })
    );
}

#[tokio::test]
async fn spec_onscreen_008_an_answer_about_the_screen_says_one_thing() {
    let desk = desk(windows());
    let field = json!({
        "app": "Mail", "reading": 2, "before": "See you ", "selected": "", "after": "",
        "isCut": false, "lines": "several",
    });
    let digest = format!("sha256:{}", "a".repeat(64));
    let picture = json!({ "digest": digest, "mediaType": "image/jpeg", "size": 9 });
    let mut with_safe = picture.clone();
    with_safe["safe"] = json!({ "from": { "x": 0, "y": 40 }, "to": { "x": 700, "y": 930 } });
    let mut turned = with_safe.clone();
    turned["safe"]["to"]["x"] = json!(0);
    let with = |part: Value| {
        let mut answer = json!({ "requestId": "answer-1", "commandId": 7 });
        let part = part.as_object().unwrap().clone();
        answer.as_object_mut().unwrap().extend(part);
        answer
    };
    for part in [
        json!({ "outcome": "read" }),
        json!({ "outcome": "typed", "field": field, "code": "changed" }),
        json!({ "outcome": "refused" }),
        json!({ "outcome": "refused", "code": "made_up" }),
        json!({ "outcome": "unsure", "field": field }),
        json!({ "outcome": "clicked" }),
        json!({ "outcome": "clicked", "click": { "name": "Send", "kind": "changes" } }),
        json!({ "outcome": "shown", "click": { "name": "Send", "kind": "changes" } }),
        json!({ "outcome": "looked" }),
        json!({ "outcome": "shown", "picture": picture }),
        json!({ "outcome": "looked", "picture": picture, "code": "over" }),
        json!({ "outcome": "looked", "picture": turned }),
        json!({ "outcome": "looked", "picture": { "digest": digest, "mediaType": "image/jpeg", "size": 2_000_001 } }),
        json!({ "outcome": "looked", "picture": { "digest": digest, "mediaType": "image/png", "size": 9 } }),
    ] {
        let told = desk
            .refusal("window.answerScreen", with(part.clone()))
            .await;
        assert_eq!(told, ("invalid_request".into(), Happened::No), "{part}");
    }
    assert_eq!(desk.kept.lock().unwrap().screen_answered, []);
    let read = ScreenField {
        app: "Mail".into(),
        reading: 2,
        before: "See you ".into(),
        selected: String::new(),
        after: String::new(),
        is_cut: false,
        lines: "several",
    };
    for (part, heard) in [
        (
            json!({ "outcome": "read", "field": field }),
            ScreenAnswer::Read(read.clone()),
        ),
        (
            json!({ "outcome": "typed", "field": field }),
            ScreenAnswer::Typed(read),
        ),
        (
            json!({ "outcome": "refused", "code": "changed" }),
            ScreenAnswer::Refused {
                code: "changed",
                found: None,
            },
        ),
        (
            json!({ "outcome": "unsure" }),
            ScreenAnswer::Unsure { found: None },
        ),
        (json!({ "outcome": "shown" }), ScreenAnswer::Shown),
        (
            json!({ "outcome": "looked", "picture": picture }),
            ScreenAnswer::Looked(ScreenPicture {
                digest: digest.clone(),
                media_type: "image/jpeg".into(),
                size: 9,
                safe: None,
            }),
        ),
        (
            json!({ "outcome": "looked", "picture": with_safe }),
            ScreenAnswer::Looked(ScreenPicture {
                digest: digest.clone(),
                media_type: "image/jpeg".into(),
                size: 9,
                safe: Some(ScreenArea {
                    from: ScreenSpot { x: 0, y: 40 },
                    to: ScreenSpot { x: 700, y: 930 },
                }),
            }),
        ),
        (
            json!({ "outcome": "clicked", "click": { "name": "Send", "kind": "changes", "by": "person" } }),
            ScreenAnswer::Clicked(ClickFound {
                name: "Send".into(),
                kind: ClickKind::Changes,
                by: Some(ClickBy::Person),
            }),
        ),
        (
            json!({ "outcome": "refused", "code": "stopped", "click": { "name": "Next", "kind": "unsure" } }),
            ScreenAnswer::Refused {
                code: "stopped",
                found: Some(ClickFound {
                    name: "Next".into(),
                    kind: ClickKind::Unsure,
                    by: None,
                }),
            },
        ),
    ] {
        let settled = desk.answer("window.answerScreen", with(part)).await;
        assert_eq!(settled, json!({ "settled": true }));
        let last = desk.kept.lock().unwrap().screen_answered.pop();
        assert_eq!(last, Some(heard));
    }
}

#[tokio::test]
async fn each_kind_of_change_takes_exactly_its_own_fields() {
    let desk = desk(windows());
    let open = |place| WindowAction::Open {
        conversation: chat(),
        place,
    };
    let show = |side, open| WindowAction::Show { side, open };
    let widget = WidgetRef::new("files".into(), "recent".into()).unwrap();
    for (action, meant) in [
        (
            json!({ "kind": "sidebar", "open": false }),
            show(WindowSide::Sidebar, false),
        ),
        (
            json!({ "kind": "session_list", "open": true }),
            show(WindowSide::SessionList, true),
        ),
        (
            json!({ "kind": "panel", "open": true }),
            show(WindowSide::Panel, true),
        ),
        (
            json!({ "kind": "panel_tab", "widget": { "plugin": "files", "id": "recent" } }),
            WindowAction::PanelTab(widget),
        ),
        (
            json!({ "kind": "show", "view": "agents" }),
            WindowAction::View(WindowView::Agents),
        ),
        (
            json!({ "kind": "show", "view": "panes" }),
            WindowAction::View(WindowView::Panes),
        ),
        (
            json!({ "kind": "open_session", "sessionId": CHAT }),
            open(OpenPlace::Beside),
        ),
        (
            json!({ "kind": "open_session", "sessionId": CHAT, "place": "right" }),
            open(OpenPlace::Right),
        ),
        (
            json!({ "kind": "open_session", "sessionId": CHAT, "place": "below" }),
            open(OpenPlace::Below),
        ),
        (
            json!({ "kind": "open_session", "sessionId": CHAT, "place": "here" }),
            open(OpenPlace::Here),
        ),
        (
            json!({ "kind": "focus_pane", "sessionId": CHAT }),
            WindowAction::Focus(chat()),
        ),
    ] {
        let params = json!({ "windowId": WINDOW, "action": action });
        assert_eq!(
            desk.answer("window.arrange", params).await,
            json!({ "windowId": WINDOW, "revision": 9, "changed": true })
        );
        assert_eq!(desk.changes(), [(Some(WINDOW.to_owned()), meant)]);
    }
    desk.answer("window.closePane", json!({ "sessionId": CHAT }))
        .await;
    assert_eq!(desk.changes(), [(None, WindowAction::Close(chat()))]);

    for action in [
        json!({ "kind": "sidebar" }),
        json!({ "kind": "sidebar", "open": true, "view": "panes" }),
        json!({ "kind": "panel_tab", "widget": { "plugin": "", "id": "recent" } }),
        json!({ "kind": "show" }),
        json!({ "kind": "open_session" }),
        json!({ "kind": "open_session", "sessionId": "not-an-id" }),
        json!({ "kind": "focus_pane", "sessionId": CHAT, "place": "here" }),
        json!({ "kind": "close_pane", "sessionId": CHAT }),
    ] {
        let told = desk
            .refusal("window.arrange", json!({ "action": action }))
            .await;
        assert_eq!(told, ("invalid_request".into(), Happened::No), "{action}");
    }
    let named = json!({ "windowId": "main", "action": { "kind": "sidebar", "open": true } });
    let told = desk.refusal("window.arrange", named).await;
    assert_eq!(told.0, "invalid_request");
    for params in [
        json!({ "sessionId": "not-an-id" }),
        json!({ "sessionId": CHAT, "windowId": "main" }),
        json!({}),
    ] {
        let told = desk.refusal("window.closePane", params).await;
        assert_eq!(told.0, "invalid_request");
    }
    assert_eq!(desk.changes(), []);
}

#[tokio::test]
async fn each_refused_change_says_whether_the_window_may_have_made_it() {
    let own = [
        (WhyNot::ChatNotFound, "session_not_found"),
        (WhyNot::NotWrittenDown, "audit_unavailable"),
        (WhyNot::NoWindow, "window_unavailable"),
        (WhyNot::Busy, "window_busy"),
        (WhyNot::NotAnswering, "window_not_answering"),
        (WhyNot::NoChatsHere, "not_supported"),
        (WhyNot::NotAllowed, "not_allowed"),
        (WhyNot::Unavailable, "unavailable"),
    ];
    let the_windows = [
        WindowCannot::ConversationNotListed,
        WindowCannot::NotOnScreen,
        WindowCannot::TabNotFound,
        WindowCannot::NoSessionList,
        WindowCannot::NoChatFocused,
        WindowCannot::NoRoom,
        WindowCannot::Covered,
    ]
    .map(|cannot| (WhyNot::Window(cannot), cannot.code()));
    for (why, code) in own.into_iter().chain(the_windows) {
        for (error, happened) in [
            (NotChanged::No(why), Happened::No),
            (NotChanged::Unsure(why), Happened::Unknown),
        ] {
            let desk = desk(Windows {
                change: Err(error),
                ..windows()
            });
            for (method, params) in [
                (
                    "window.arrange",
                    json!({ "action": { "kind": "sidebar", "open": true } }),
                ),
                ("window.closePane", json!({ "sessionId": CHAT })),
            ] {
                let told = desk.refusal(method, params).await;
                assert_eq!(told, (code.to_owned(), happened), "{method} {error:?}");
            }
        }
    }
}

#[tokio::test]
async fn each_refused_read_says_why() {
    for (why, code) in [
        (NotRead::NoChatsHere, "not_supported"),
        (NotRead::NotAllowed, "not_allowed"),
        (NotRead::Unavailable, "unavailable"),
    ] {
        let desk = desk(Windows {
            open: Err(why),
            ..windows()
        });
        let told = desk.refusal("window.get", json!({})).await;
        assert_eq!(told, (code.to_owned(), Happened::No));
    }
    let told = desk(windows())
        .refusal("window.get", json!({ "all": true }))
        .await;
    assert_eq!(told.0, "invalid_request");
}

#[tokio::test]
async fn an_installed_app_reads_the_windows_of_the_person_it_acts_for() {
    let desk = desk(windows());
    let mut gate = StandInGate::default();
    gate.admits = Some(AdmittedAs::App {
        app: ExtensionAppId::new("notes".to_owned()).unwrap(),
        person: PrincipalId::new("grace").unwrap(),
        project: None,
    });
    desk.asks_through(&gate, "window.get", json!({})).await;
    desk.ask("window.get", json!({})).await;
    let read_for = desk.kept.lock().unwrap().read_for.clone();
    let pair = |asks: &str, owner: &str| (asks.to_owned(), owner.to_owned());
    assert_eq!(read_for, [pair("ada", "grace"), pair("ada", "ada")]);
}

#[tokio::test]
async fn a_windows_place_goes_with_its_connection() {
    let mut desk = desk(windows());
    let id = desk.connection.id().number();
    assert_eq!(desk.kept.lock().unwrap().opened, [("ada".to_owned(), id)]);
    assert_eq!(desk.kept.lock().unwrap().open_now, 1);
    desk.until_it_ends = None;
    assert_eq!(desk.kept.lock().unwrap().open_now, 0);
    let told = desk
        .refusal(
            "window.publish",
            json!({ "windowId": WINDOW, "revision": 6 }),
        )
        .await;
    assert_eq!(told, ("not_supported".into(), Happened::No));
}

#[tokio::test]
async fn a_gateway_without_chats_keeps_no_window() {
    let desk = desk(Windows {
        chats_here: false,
        ..windows()
    });
    for (method, params) in [
        (
            "window.publish",
            json!({ "windowId": WINDOW, "revision": 6 }),
        ),
        (
            "window.answer",
            json!({ "windowId": WINDOW, "commandId": 7, "outcome": "applied", "revision": 6 }),
        ),
    ] {
        let told = desk.refusal(method, params).await;
        assert_eq!(told, ("not_supported".into(), Happened::No));
    }
}

#[tokio::test]
async fn a_caller_cedar_refuses_reaches_no_window() {
    let desk = desk(windows());
    let mut gate = StandInGate::default();
    gate.refuses = Some(NotAdmitted {
        code: "not_allowed",
    });
    for (method, params) in [
        (
            "window.publish",
            json!({ "windowId": WINDOW, "revision": 6 }),
        ),
        (
            "window.answer",
            json!({ "windowId": WINDOW, "commandId": 7, "outcome": "applied", "revision": 6 }),
        ),
        (
            "window.arrange",
            json!({ "action": { "kind": "sidebar", "open": true } }),
        ),
        ("window.closePane", json!({ "sessionId": CHAT })),
        ("window.get", json!({})),
    ] {
        let told = refused(desk.asks_through(&gate, method, params).await);
        assert_eq!(told, ("not_allowed".into(), Happened::No), "{method}");
    }
    assert_eq!(desk.changes(), []);
    let kept = desk.kept.lock().unwrap();
    assert!(kept.published.is_empty() && kept.answered.is_empty() && kept.read_for.is_empty());
}

#[tokio::test]
async fn an_answer_too_large_for_the_wire_is_a_lost_one() {
    let desk = desk(windows());
    let way_in = WayIn::new(desk.area.routes(), StandInWire { largest: 4 });
    let lanes = Lanes::new(LaneSizes {
        requests: 1,
        controls: 1,
        record_reads: 1,
        upload_begins: 1,
        artifact_reads: 1,
        change_reads: 1,
        deletions: 1,
    });
    let request = way_in
        .request(
            "window.closePane",
            "frame".into(),
            json!({ "sessionId": CHAT }),
            connected(person("ada", "acme")),
            Arc::new(KeptEnds::default()),
        )
        .expect("the area answers the method");
    let Ok(admitted) = way_in.admit(&lanes, request) else {
        panic!("a place is free");
    };
    let told = refused(way_in.answer(admitted, &StandInGate::default()).await);
    assert_eq!(told.0, "too_large");
    assert_ne!(told.1, Happened::No);
}
