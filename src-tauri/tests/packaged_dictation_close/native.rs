use std::cell::{Cell, RefCell};
use std::mem;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::rc::Rc;
use std::sync::{mpsc, Arc, LazyLock, Mutex};
use std::time::Duration;

use block2::{DynBlock, RcBlock};
use nessa_timer::clock;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{define_class, DeclaredClass, MainThreadOnly};
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSWindow};
use objc2_foundation::{ns_string, MainThreadMarker, NSError, NSObjectProtocol, NSString};
use objc2_web_kit::{
    WKContentWorld, WKNavigation, WKScriptMessage, WKScriptMessageHandlerWithReply,
    WKUserContentController, WKUserScript, WKUserScriptInjectionTime, WKWebView,
};
use tauri::{
    webview::PageLoadEvent, Builder, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent, Wry,
};

use super::gate::{Admission, Flight, Gate, Sender, Settlement};

pub(super) mod controls;
mod dispatch;
mod driver;
use super::navigation::{NavigationEvent, NavigationObserver};
use dispatch::on_view;

type Result<T> = std::result::Result<T, String>;
type Reply = DynBlock<dyn Fn(*mut AnyObject, *mut NSString)>;
type Held = RcBlock<dyn Fn(*mut AnyObject, *mut NSString)>;

const LABEL: &str = "desktop";
const SCHEME: &str = "tauri";
const HOST: &str = "localhost";
const BOOTSTRAP_PATH: &str = "bootstrap.html";
const HANDLER: &str = "nessaPackagedCloseFixture";
const MARKER_BYTES: usize = 16;
const MARKER_PROPERTY: &str = "fixtureMarker";
const WAITING_PROPERTY: &str = "fixtureWaiting";
const READY_STATE_PROPERTY: &str = "fixtureReadySettlement";
const READY_WITNESS_PROPERTY: &str = "fixtureReadyWitness";
static BOOTSTRAP: LazyLock<String> = LazyLock::new(|| fixture_url(BOOTSTRAP_PATH));
static DOCUMENT: LazyLock<String> = LazyLock::new(|| fixture_url("desktop.html"));
static BLOCKED: LazyLock<String> = LazyLock::new(|| fixture_url("blocked.html"));
static CLOSE_SCRIPT: LazyLock<String> =
    LazyLock::new(|| fixture_script(include_str!("assets/close.js")));
static SUBFRAME_SCRIPT: LazyLock<String> =
    LazyLock::new(|| fixture_script(include_str!("assets/subframe.js")));
static MARKER_PROBE: LazyLock<String> = LazyLock::new(|| format!("window.{MARKER_PROPERTY}()"));
static WAITING_PROBE: LazyLock<String> = LazyLock::new(|| format!("window.{WAITING_PROPERTY}()"));
static READY_STATE_PROBE: LazyLock<String> =
    LazyLock::new(|| format!("window.{READY_STATE_PROPERTY}()"));
const LIMIT: Duration = Duration::from_secs(8);
const CLOSE_WAIT: Duration = Duration::from_secs(4);
const FIXTURE_EXIT_REQUEST: i32 = 70;
pub(super) const PASS_RECEIPT: &str = "packaged_dictation_close: PASS packaged-origin-and-policy verified-replacement native-close-timeout-fail-visible";
const READY_STOP_REASON: &str = "fixture stopped before document binding";
static HANDLER_PRESENT: LazyLock<String> =
    LazyLock::new(|| format!("typeof window.webkit?.messageHandlers?.['{HANDLER}']"));
static READY_REJECTED: LazyLock<String> = LazyLock::new(|| {
    format!(
        "return (await window.{READY_WITNESS_PROPERTY}()) + ':' + {}",
        HANDLER_PRESENT.as_str()
    )
});
static PAGE_WORLD_PROBE: LazyLock<String> = LazyLock::new(|| {
    format!(
        "typeof window.{MARKER_PROPERTY} + ':' + {}",
        HANDLER_PRESENT.as_str()
    )
});

fn fixture_url(path: &str) -> String {
    format!("{SCHEME}://{HOST}/{path}")
}

fn fixture_script(script: &str) -> String {
    script
        .replace("__FIXTURE_URL__", DOCUMENT.as_str())
        .replace("__FIXTURE_HANDLER__", HANDLER)
        .replace("__MARKER_BYTES__", &MARKER_BYTES.to_string())
        .replace("__MARKER_PROPERTY__", MARKER_PROPERTY)
        .replace("__WAITING_PROPERTY__", WAITING_PROPERTY)
        .replace("__READY_STATE_PROPERTY__", READY_STATE_PROPERTY)
        .replace("__READY_WITNESS_PROPERTY__", READY_WITNESS_PROPERTY)
}

#[derive(Default)]
struct Routes {
    booted: bool,
    denied: bool,
    started: usize,
    finished: usize,
}

#[derive(Default)]
struct Document {
    expected: Option<Retained<WKNavigation>>,
    provisional: Option<usize>,
    committed: bool,
    ready: Option<(String, Held)>,
    source: Option<Sender>,
    bound: Option<(String, Sender)>,
    listening: Option<Held>,
    parked_ack: Option<(Flight, Held)>,
    child: Option<String>,
    child_refused: bool,
}

struct Retired {
    binding: (String, Sender),
    navigation: Retained<WKNavigation>,
    waiting: Option<Held>,
    flight: Flight,
    observed: Vec<(Flight, String)>,
}

struct State {
    view: usize,
    window: Weak<NSWindow>,
    gate: Gate,
    document: Document,
    retired: Option<Retired>,
    close: Option<Flight>,
    settlement: Option<Settlement>,
    tray: bool,
    failure: Option<&'static str>,
}

enum Response {
    Hold,
    Accept,
    Refuse(&'static str),
}

struct HandlerContext {
    state: Rc<RefCell<State>>,
    source: Option<Sender>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NessaPackagedDictationCloseBridgeHandler"]
    #[ivars = HandlerContext]
    struct Handler;

    unsafe impl NSObjectProtocol for Handler {}

    unsafe impl WKScriptMessageHandlerWithReply for Handler {
        #[unsafe(method(userContentController:didReceiveScriptMessage:replyHandler:))]
        fn receive(
            &self,
            _controller: &WKUserContentController,
            message: &WKScriptMessage,
            reply: &Reply,
        ) {
            let context = self.ivars();
            let response = context
                .state
                .borrow_mut()
                .receive(context.source, message, reply);
            match response {
                Response::Hold => {}
                Response::Accept => reply.call((ptr::null_mut(), ptr::null_mut())),
                Response::Refuse(reason) => {
                    let reason = NSString::from_str(reason);
                    reply.call((ptr::null_mut(), Retained::as_ptr(&reason).cast_mut()));
                }
            }
        }
    }
);

fn send(reply: Held, value: &str) {
    let text = NSString::from_str(value);
    reply.call((Retained::as_ptr(&text).cast_mut().cast(), ptr::null_mut()));
}

fn address<T>(object: &T) -> usize {
    ptr::from_ref(object) as usize
}

fn encode(flight: Flight) -> String {
    format!("{}:{}:{}", flight.document, flight.opened, flight.close)
}

fn decode(value: &str) -> Option<Flight> {
    let mut fields = value.split(':');
    let flight = Flight {
        document: fields.next()?.parse().ok()?,
        opened: fields.next()?.parse().ok()?,
        close: fields.next()?.parse().ok()?,
    };
    fields.next().is_none().then_some(flight)
}

impl State {
    fn navigation(&mut self, event: NavigationEvent) {
        match event {
            NavigationEvent::Provisional { view, navigation }
                if view == self.view
                    && navigation.is_some()
                    && self.document.provisional.is_none() =>
            {
                self.gate.revoke();
                self.document.provisional = navigation;
            }
            NavigationEvent::Commit { view, navigation }
                if view == self.view
                    && navigation.is_some()
                    && !self.document.committed
                    && self.document.provisional == navigation =>
            {
                self.document.committed = true;
            }
            NavigationEvent::Failed { view, navigation }
                if view == self.view && self.document.provisional == navigation =>
            {
                self.gate.revoke();
                self.failure = Some("active packaged native navigation failed");
            }
            NavigationEvent::Terminated { view } if view == self.view => {
                self.gate.revoke();
                self.failure = Some("packaged WebView process terminated");
            }
            _ => {
                self.gate.revoke();
                self.failure = Some("unexpected, failed or terminated native navigation");
            }
        }
    }

    fn receive(
        &mut self,
        source: Option<Sender>,
        message: &WKScriptMessage,
        reply: &Reply,
    ) -> Response {
        if self.failure.is_some() {
            return Response::Refuse("fixture already failed");
        }
        let (view, top, body) = unsafe {
            let Some(view) = message.webView() else {
                return Response::Refuse("no message view");
            };
            let frame = message.frameInfo();
            let origin = frame.securityOrigin();
            if address(&*view) != self.view
                || frame.webView().as_deref().map(address) != Some(self.view)
                || frame
                    .request()
                    .URL()
                    .and_then(|url| url.absoluteString())
                    .is_none_or(|url| url.to_string() != DOCUMENT.as_str())
                || origin.protocol().to_string() != SCHEME
                || origin.host().to_string() != HOST
                || origin.port() != 0
            {
                self.failure = Some("unexpected packaged sender metadata");
                return Response::Refuse("wrong sender");
            }
            (
                view,
                frame.isMainFrame(),
                message.body().downcast::<NSString>(),
            )
        };
        let Ok(body) = body else {
            return Response::Refuse("invalid body");
        };
        let body = body.to_string();
        let mut fields = body.split('|');
        let (Some(kind), Some(marker), Some(payload), None) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            return Response::Refuse("malformed body");
        };
        if marker.len() != MARKER_BYTES * 2 || !marker.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Response::Refuse("malformed marker");
        }
        if !top {
            return match kind {
                "child" if source.is_none() && self.document.child.is_none() => {
                    self.document.child = Some(marker.into());
                    Response::Refuse("not top-level")
                }
                "child-refused"
                    if source.is_none()
                        && self.document.child.as_deref() == Some(marker)
                        && !self.document.child_refused =>
                {
                    self.document.child_refused = true;
                    Response::Accept
                }
                _ => {
                    self.failure = Some("unexpected subframe result");
                    Response::Refuse("not top-level")
                }
            };
        }
        if kind == "ready"
            && source.is_some()
            && source == self.document.source
            && self.document.ready.is_none()
            && self.document.bound.is_none()
        {
            self.document.ready = Some((marker.into(), reply.copy()));
            return Response::Hold;
        }
        let current = self
            .document
            .bound
            .as_ref()
            .filter(|(bound, sender)| bound == marker && source == Some(*sender))
            .map(|(_, sender)| *sender);
        if kind == "listen" && current.is_some() && self.document.listening.is_none() {
            self.document.listening = Some(reply.copy());
            return Response::Hold;
        }
        if let ("prepared", Some(sender), Some(flight)) = (kind, current, decode(payload)) {
            return if self.gate.prepared(sender, flight) {
                Response::Accept
            } else {
                Response::Refuse("not the current Prepare")
            };
        }
        if let ("park-ack", Some(sender), Some(flight)) = (kind, current, decode(payload)) {
            if self.document.parked_ack.is_none() && self.gate.prepared(sender, flight) {
                self.document.parked_ack = Some((flight, reply.copy()));
                return Response::Hold;
            }
            return Response::Refuse("could not park the original Ack");
        }
        if let ("ack", Some(flight)) = (kind, decode(payload)) {
            if let Some(retired) = self
                .retired
                .as_mut()
                .filter(|retired| source == Some(retired.binding.1))
            {
                let outcome = self
                    .gate
                    .ack(retired.binding.1, flight, clock::os::now(), || {
                        self.failure = Some("old sender invoked hide");
                        false
                    });
                if outcome != Settlement::Ignored
                    || retired.observed.iter().any(|(seen, _)| *seen == flight)
                {
                    self.failure = Some("retired acknowledgment was not uniquely refused");
                }
                retired.observed.push((flight, marker.into()));
                return Response::Refuse("retired sender");
            }
            if let Some(sender) = current {
                let tray = self.tray;
                let window = self.window.load();
                let mut dock_settled = true;
                let outcome = self.gate.ack(sender, flight, clock::os::now(), || {
                    let Some(window) = window else {
                        return false;
                    };
                    if !window.isVisible() {
                        return false;
                    }
                    window.orderOut(None);
                    if window.isVisible() {
                        return false;
                    }
                    if tray {
                        dock_settled =
                            NSApplication::sharedApplication(MainThreadMarker::from(&*view))
                                .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
                    }
                    true
                });
                if !dock_settled {
                    self.failure =
                        Some("tray dismissal hid the window but could not remove Dock presence");
                }
                self.settlement = Some(outcome);
                return if outcome == Settlement::Hidden {
                    Response::Accept
                } else {
                    Response::Refuse("close not confirmed")
                };
            }
        }
        self.failure = Some("unexpected main-document message");
        Response::Refuse("unexpected message")
    }
}

struct Installed {
    state: Rc<RefCell<State>>,
    navigation: NavigationObserver,
    controller: Retained<WKUserContentController>,
    worlds: Vec<Retained<WKContentWorld>>,
}

impl Installed {
    fn finalize(self, view: &WKWebView) -> Result<Cleanup> {
        let (ready, listeners, failure) = {
            let mut state = self.state.borrow_mut();
            let failure = state.failure;
            state.failure = Some("fixture is stopping");
            state.gate.revoke();
            (
                state.document.ready.take(),
                [
                    state.document.listening.take(),
                    state.document.parked_ack.take().map(|(_, held)| held),
                    state
                        .retired
                        .as_mut()
                        .and_then(|retired| retired.waiting.take()),
                ],
                failure,
            )
        };
        let was_ready = ready.is_some();
        if let Some((_, held)) = ready {
            let reason = NSString::from_str(READY_STOP_REASON);
            held.call((ptr::null_mut(), Retained::as_ptr(&reason).cast_mut()));
        }
        for held in listeners.into_iter().flatten() {
            send(held, "retire");
        }
        for world in &self.worlds {
            unsafe {
                self.controller
                    .removeScriptMessageHandlerForName_contentWorld(
                        &NSString::from_str(HANDLER),
                        world,
                    )
            };
        }
        self.navigation.restore()?;
        let (tx, witnesses) = mpsc::channel();
        for (index, world) in self.worlds.iter().enumerate() {
            let ready_world = was_ready && index + 1 == self.worlds.len();
            let (script, expected) = if ready_world {
                (
                    READY_REJECTED.as_str(),
                    format!("rejected:{READY_STOP_REASON}:undefined"),
                )
            } else {
                (HANDLER_PRESENT.as_str(), "undefined".into())
            };
            let tx = tx.clone();
            evaluate_native(view, world, script, ready_world, move |value| {
                let _ = tx.send(value.as_deref() == Some(expected.as_str()));
            });
        }
        Ok(Cleanup {
            witnesses,
            worlds: self.worlds.len(),
            ready: was_ready,
            failure,
        })
    }
}

struct Cleanup {
    witnesses: mpsc::Receiver<bool>,
    worlds: usize,
    ready: bool,
    failure: Option<&'static str>,
}

pub(super) fn cleanup_receipt(ready: bool) -> String {
    format!("packaged_dictation_close: live-cleanup delegate-restored handlers-absent ready-rejected={ready}")
}

impl Cleanup {
    fn verify(self, needs_ready: bool) -> Result<()> {
        check(self.worlds > 0, "cleanup did not inspect any content world")?;
        check(
            !needs_ready || self.ready,
            "control did not leave Ready parked",
        )?;
        let deadline = clock::os::now() + LIMIT;
        for _ in 0..self.worlds {
            check(
                self.witnesses
                    .recv_timeout(dispatch::remaining(deadline))
                    .map_err(|_| "cleanup witness did not arrive")?,
                "cleanup did not observe handler removal or the exact Ready rejection",
            )?;
        }
        if let Some(failure) = self.failure {
            return Err(failure.into());
        }
        println!("{}", cleanup_receipt(self.ready));
        Ok(())
    }
}

#[derive(Default)]
enum Installation {
    #[default]
    Empty,
    Live(Installed),
    Stopped(Option<Result<Cleanup>>),
}

impl Installation {
    fn as_ref(&self) -> Option<&Installed> {
        match self {
            Self::Live(installed) => Some(installed),
            _ => None,
        }
    }
}

thread_local! {
    static INSTALLED: RefCell<Installation> = const { RefCell::new(Installation::Empty) };
}

fn finalize(view: &WKWebView) {
    let installed = INSTALLED.with_borrow_mut(|slot| {
        if matches!(slot, Installation::Stopped(_)) {
            return None;
        }
        Some(mem::replace(slot, Installation::Stopped(None)))
    });
    if let Some(installed) = installed {
        let cleanup = match installed {
            Installation::Live(installed) => {
                catch_unwind(AssertUnwindSafe(|| installed.finalize(view)))
                    .unwrap_or_else(|_| Err("native fixture cleanup panicked".into()))
            }
            _ => Err("fixture was not installed before cleanup".into()),
        };
        INSTALLED.with_borrow_mut(|slot| *slot = Installation::Stopped(Some(cleanup)));
    }
}

fn take_cleanup(view: &WKWebView) -> Result<Cleanup> {
    finalize(view);
    INSTALLED.with_borrow_mut(|slot| match slot {
        Installation::Stopped(cleanup) => cleanup.take().ok_or("missing cleanup evidence")?,
        _ => Err("fixture cleanup was not initiated".into()),
    })
}

fn with_state<T>(action: impl FnOnce(&Rc<RefCell<State>>) -> Result<T>) -> Result<T> {
    let state = INSTALLED
        .with_borrow(|slot| slot.as_ref().map(|installed| installed.state.clone()))
        .ok_or("native fixture is not installed")?;
    let failure = state.borrow().failure;
    if let Some(failure) = failure {
        return Err(failure.into());
    }
    action(&state)
}

fn register_channel(
    main: MainThreadMarker,
    controller: &WKUserContentController,
    world: &WKContentWorld,
    state: Rc<RefCell<State>>,
    source: Option<Sender>,
) {
    let handler = main
        .alloc::<Handler>()
        .set_ivars(HandlerContext { state, source });
    let handler: Retained<Handler> = unsafe { objc2::msg_send![super(handler), init] };
    unsafe {
        controller.addScriptMessageHandlerWithReply_contentWorld_name(
            ProtocolObject::from_ref(&*handler),
            world,
            &NSString::from_str(HANDLER),
        );
    }
}

fn assign_channel(view: &WKWebView, sender: Sender) -> Result<()> {
    INSTALLED.with_borrow_mut(|slot| {
        let Installation::Live(installed) = slot else {
            return Err("fixture was not installed".into());
        };
        {
            let mut state = installed.state.borrow_mut();
            check(
                state.failure.is_none() && state.view == address(view),
                "reply channel requested after failure or for another WebView",
            )?;
            let document = &mut state.document;
            check(
                document.committed
                    && document.expected.as_deref().map(address) == document.provisional
                    && document.source.is_none(),
                "reply channel did not target an unbound committed navigation",
            )?;
            document.source = Some(sender);
        }
        let main = MainThreadMarker::from(view);
        let name = NSString::from_str(&format!("NessaPackagedCloseDocument{}", sender.0));
        let world = unsafe { WKContentWorld::worldWithName(&name, main) };
        installed.worlds.push(world.clone());
        register_channel(
            main,
            &installed.controller,
            &world,
            installed.state.clone(),
            Some(sender),
        );
        Ok(())
    })
}

fn install(view: &WKWebView, window: &NSWindow) -> Result<()> {
    let state = Rc::new(RefCell::new(State {
        view: address(view),
        window: Weak::new(window),
        gate: Gate::new(CLOSE_WAIT),
        document: Document::default(),
        retired: None,
        close: None,
        settlement: None,
        tray: false,
        failure: None,
    }));
    let observe = Rc::downgrade(&state);
    let navigation = NavigationObserver::install(
        view,
        Rc::new(move |event| {
            if let Some(observe) = observe.upgrade() {
                observe.borrow_mut().navigation(event);
            }
        }),
    )?;
    let main = MainThreadMarker::from(view);
    let world =
        unsafe { WKContentWorld::worldWithName(ns_string!("NessaPackagedCloseSubframes"), main) };
    let controller = unsafe { view.configuration().userContentController() };
    INSTALLED.with_borrow_mut(|slot| {
        *slot = Installation::Live(Installed {
            state: state.clone(),
            navigation,
            controller: controller.clone(),
            worlds: vec![world.clone()],
        })
    });
    register_channel(main, &controller, &world, state, None);
    unsafe {
        let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
            main.alloc(),
            &NSString::from_str(SUBFRAME_SCRIPT.as_str()),
            WKUserScriptInjectionTime::AtDocumentEnd,
            false,
            &world,
        );
        controller.addUserScript(&script);
    }
    Ok(())
}

fn evaluate_native(
    view: &WKWebView,
    world: &WKContentWorld,
    script: &'static str,
    asynchronous: bool,
    observe: impl Fn(Option<String>) + 'static,
) {
    let callback = RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
        let value = if error.is_null() {
            unsafe { value.as_ref() }
                .and_then(AnyObject::downcast_ref::<NSString>)
                .map(NSString::to_string)
        } else {
            None
        };
        observe(value);
    });
    let script = NSString::from_str(script);
    if asynchronous {
        unsafe {
            view.callAsyncJavaScript_arguments_inFrame_inContentWorld_completionHandler(
                &script,
                None,
                None,
                world,
                Some(&callback),
            )
        };
    } else {
        unsafe {
            view.evaluateJavaScript_inFrame_inContentWorld_completionHandler(
                &script,
                None,
                world,
                Some(&callback),
            )
        };
    }
}

fn evaluate_in_world(
    window: &WebviewWindow,
    script: &'static str,
    fixture_world: bool,
) -> Result<String> {
    let (tx, rx) = mpsc::sync_channel(1);
    on_view(window, move |view| {
        let world = if fixture_world {
            INSTALLED
                .with_borrow(|slot| {
                    slot.as_ref()
                        .and_then(|installed| installed.worlds.last().cloned())
                })
                .ok_or("missing fixture world")?
        } else {
            unsafe { WKContentWorld::pageWorld(MainThreadMarker::from(view)) }
        };
        evaluate_native(view, &world, script, false, move |value| {
            let _ = tx.send(value);
        });
        Ok(())
    })?;
    rx.recv_timeout(LIMIT)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "native marker evaluation failed".into())
}

fn evaluate(window: &WebviewWindow, script: &'static str) -> Result<String> {
    evaluate_in_world(window, script, true)
}

fn until(mut condition: impl FnMut() -> Result<bool>, reason: &str) -> Result<()> {
    let deadline = clock::os::now() + LIMIT;
    while clock::os::now() < deadline {
        if condition()? {
            return Ok(());
        }
        clock::os::sleep(Duration::from_millis(10));
    }
    Err(reason.into())
}

fn check(case: bool, reason: &str) -> Result<()> {
    if case {
        Ok(())
    } else {
        Err(reason.into())
    }
}

pub(super) fn run(control: Option<controls::Control>) -> Result<()> {
    let routes = Arc::new(Mutex::new(Routes::default()));
    let page_routes = routes.clone();
    let policy_routes = routes.clone();
    let app = Builder::<Wry>::default()
        .on_page_load(move |view, payload| {
            if view.label() != LABEL {
                return;
            }
            if let Ok(mut routes) = page_routes.lock() {
                match (payload.event(), payload.url().as_str()) {
                    (PageLoadEvent::Finished, url) if url == BOOTSTRAP.as_str() => {
                        routes.booted = true
                    }
                    (PageLoadEvent::Started, url) if url == DOCUMENT.as_str() => {
                        routes.started += 1
                    }
                    (PageLoadEvent::Finished, url) if url == DOCUMENT.as_str() => {
                        routes.finished += 1
                    }
                    _ => {}
                }
            }
        })
        .on_window_event(|window, event| {
            if window.label() != LABEL {
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = with_state(|state| {
                    let mut state = state.borrow_mut();
                    match state.gate.request(clock::os::now()) {
                        Admission::Waiting(flight) => state.close = Some(flight),
                        Admission::Duplicate => {}
                        Admission::Refused => {
                            state.failure = Some("native Close had no live binding")
                        }
                    }
                    Ok(())
                });
            }
            if matches!(event, WindowEvent::Destroyed) {
                let _ = with_state(|state| {
                    let mut state = state.borrow_mut();
                    state.gate.revoke();
                    state.failure = Some("fixture window was destroyed instead of hidden");
                    Ok(())
                });
            }
        })
        .setup(move |app| {
            WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(BOOTSTRAP_PATH.into()))
                .title("Packaged Close fixture")
                .visible(false)
                .incognito(true)
                .on_navigation(move |url| {
                    if url.as_str() == BLOCKED.as_str() {
                        if let Ok(mut routes) = policy_routes.lock() {
                            routes.denied = true;
                        }
                        return false;
                    }
                    url.as_str() == BOOTSTRAP.as_str() || url.as_str() == DOCUMENT.as_str()
                })
                .build()?;
            WebviewWindowBuilder::new(
                app,
                "fixture-talk-pill",
                WebviewUrl::App(BOOTSTRAP_PATH.into()),
            )
            .title("Synthetic Talk pill")
            .inner_size(200.0, 80.0)
            .focused(false)
            .incognito(true)
            .build()?;
            Ok(())
        })
        .build(tauri::generate_context!(
            "tests/packaged_dictation_close/tauri.conf.json"
        ))
        .map_err(|error| error.to_string())?;
    let app_handle = app.handle().clone();
    let (ready_tx, ready_rx) = mpsc::sync_channel(1);
    let worker = std::thread::spawn(move || {
        let result = catch_unwind(AssertUnwindSafe(|| {
            ready_rx
                .recv_timeout(LIMIT)
                .map_err(|_| "Tauri did not publish Ready after setting up fixture windows")?;
            let window = app_handle
                .get_webview_window(LABEL)
                .ok_or("missing desktop fixture window")?;
            let pill = app_handle
                .get_webview_window("fixture-talk-pill")
                .ok_or("missing synthetic Talk pill")?;
            match control {
                Some(control) => control.exercise(&window, &routes),
                None => driver::exercise(&window, &pill, &routes),
            }
        }))
        .unwrap_or_else(|_| Err("native fixture worker panicked".into()));
        let cleanup = app_handle
            .get_webview_window(LABEL)
            .ok_or("fixture view unavailable for live cleanup".into())
            .and_then(|window| dispatch::finish(&window))
            .and_then(|cleanup| cleanup.verify(control.is_some()));
        if let Err(failure) = &cleanup {
            eprintln!("packaged_dictation_close: live cleanup failed: {failure}");
        }
        app_handle.exit(FIXTURE_EXIT_REQUEST);
        result.and(cleanup)
    });
    let observed_exit = Rc::new(Cell::new(false));
    let exited = observed_exit.clone();
    let requested_exit = Rc::new(Cell::new(false));
    let observed_exit_request = requested_exit.clone();
    let exit = app.run_return(move |_, event| match event {
        tauri::RunEvent::Ready => {
            let _ = ready_tx.try_send(());
        }
        tauri::RunEvent::ExitRequested {
            code: Some(FIXTURE_EXIT_REQUEST),
            ..
        } => {
            observed_exit_request.set(true);
        }
        tauri::RunEvent::Exit => {
            exited.set(true);
        }
        _ => {}
    });
    worker
        .join()
        .map_err(|_| "native fixture worker panicked")??;
    check(
        requested_exit.get() && observed_exit.get() && exit == FIXTURE_EXIT_REQUEST,
        &format!("unexpected Tauri exit code {exit}"),
    )?;
    if let Some(control) = control {
        println!("{}", control.exit_receipt());
    } else {
        println!("{PASS_RECEIPT}");
    }
    Ok(())
}
