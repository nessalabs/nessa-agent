use std::cell::{Cell, RefCell};
use std::ptr;
use std::rc::Rc;
use std::sync::{mpsc, Arc, Mutex};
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

mod driver;
use super::navigation::{NavigationEvent, NavigationObserver};

type Result<T> = std::result::Result<T, String>;
type Reply = DynBlock<dyn Fn(*mut AnyObject, *mut NSString)>;
type Held = RcBlock<dyn Fn(*mut AnyObject, *mut NSString)>;

const LABEL: &str = "desktop";
const BOOTSTRAP: &str = "tauri://localhost/bootstrap.html";
const DOCUMENT: &str = "tauri://localhost/desktop.html";
const BLOCKED: &str = "tauri://localhost/blocked.html";
const LIMIT: Duration = Duration::from_secs(8);
const CLOSE_WAIT: Duration = Duration::from_secs(4);
const FIXTURE_EXIT_REQUEST: i32 = 70;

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
                    .is_none_or(|url| url.to_string() != DOCUMENT)
                || origin.protocol().to_string() != "tauri"
                || origin.host().to_string() != "localhost"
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
        if marker.len() != 32 || !marker.bytes().all(|b| b.is_ascii_hexdigit()) {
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
    _navigation: NavigationObserver,
    controller: Retained<WKUserContentController>,
    worlds: Vec<Retained<WKContentWorld>>,
}

impl Drop for Installed {
    fn drop(&mut self) {
        let (ready, listeners) = {
            let mut state = self.state.borrow_mut();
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
            )
        };
        if let Some((_, held)) = ready {
            let reason = ns_string!("fixture stopped before document binding");
            held.call((ptr::null_mut(), ptr::from_ref(reason).cast_mut()));
        }
        for held in listeners.into_iter().flatten() {
            send(held, "retire");
        }
        for world in &self.worlds {
            unsafe {
                self.controller
                    .removeScriptMessageHandlerForName_contentWorld(
                        ns_string!("nessaPackagedCloseFixture"),
                        world,
                    )
            };
        }
    }
}

thread_local! {
    static INSTALLED: RefCell<Option<Installed>> = const { RefCell::new(None) };
}

fn on_view<T: Send + 'static>(
    window: &WebviewWindow,
    action: impl FnOnce(&WKWebView) -> Result<T> + Send + 'static,
) -> Result<T> {
    let (tx, rx) = mpsc::sync_channel(1);
    window
        .with_webview(move |platform| {
            let result = unsafe { platform.inner().cast::<WKWebView>().as_ref() }
                .ok_or_else(|| "missing WKWebView".into())
                .and_then(action);
            let _ = tx.send(result);
        })
        .map_err(|error| error.to_string())?;
    rx.recv_timeout(LIMIT).map_err(|error| error.to_string())?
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
            ns_string!("nessaPackagedCloseFixture"),
        );
    }
}

fn assign_channel(view: &WKWebView, sender: Sender) -> Result<()> {
    INSTALLED.with_borrow_mut(|slot| {
        let installed = slot.as_mut().ok_or("fixture was not installed")?;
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
        register_channel(
            main,
            &installed.controller,
            &world,
            installed.state.clone(),
            Some(sender),
        );
        installed.worlds.push(world);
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
    register_channel(main, &controller, &world, state.clone(), None);
    unsafe {
        let script = WKUserScript::initWithSource_injectionTime_forMainFrameOnly_inContentWorld(
            main.alloc(),
            &NSString::from_str(include_str!("assets/subframe.js")),
            WKUserScriptInjectionTime::AtDocumentEnd,
            false,
            &world,
        );
        controller.addUserScript(&script);
    }
    INSTALLED.with_borrow_mut(|slot| {
        *slot = Some(Installed {
            state,
            _navigation: navigation,
            controller,
            worlds: vec![world],
        })
    });
    Ok(())
}

fn evaluate_in_world(
    window: &WebviewWindow,
    script: &'static str,
    fixture_world: bool,
) -> Result<String> {
    let (tx, rx) = mpsc::sync_channel(1);
    on_view(window, move |view| {
        let callback = RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
            let value = if error.is_null() {
                unsafe { value.as_ref() }
                    .and_then(AnyObject::downcast_ref::<NSString>)
                    .map(NSString::to_string)
            } else {
                None
            };
            let _ = tx.send(value);
        });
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
        unsafe {
            view.evaluateJavaScript_inFrame_inContentWorld_completionHandler(
                &NSString::from_str(script),
                None,
                &world,
                Some(&callback),
            )
        };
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

pub(super) fn run() -> Result<()> {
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
                    (PageLoadEvent::Finished, BOOTSTRAP) => routes.booted = true,
                    (PageLoadEvent::Started, DOCUMENT) => routes.started += 1,
                    (PageLoadEvent::Finished, DOCUMENT) => routes.finished += 1,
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
            WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("bootstrap.html".into()))
                .title("Packaged Close fixture")
                .visible(false)
                .incognito(true)
                .on_navigation(move |url| {
                    if url.as_str() == BLOCKED {
                        if let Ok(mut routes) = policy_routes.lock() {
                            routes.denied = true;
                        }
                        return false;
                    }
                    matches!(url.as_str(), BOOTSTRAP | DOCUMENT)
                })
                .build()?;
            WebviewWindowBuilder::new(
                app,
                "fixture-talk-pill",
                WebviewUrl::App("bootstrap.html".into()),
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
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            ready_rx
                .recv_timeout(LIMIT)
                .map_err(|_| "Tauri did not publish Ready after setting up fixture windows")?;
            let window = app_handle
                .get_webview_window(LABEL)
                .ok_or("missing desktop fixture window")?;
            let pill = app_handle
                .get_webview_window("fixture-talk-pill")
                .ok_or("missing synthetic Talk pill")?;
            driver::exercise(&window, &pill, &routes)
        }))
        .unwrap_or_else(|_| Err("native fixture worker panicked".into()));
        app_handle.exit(FIXTURE_EXIT_REQUEST);
        result
    });
    let completion = Rc::new(Cell::new(None));
    let finalized = completion.clone();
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
            let installed = INSTALLED.with_borrow_mut(Option::take);
            let state = installed.as_ref().map(|installed| installed.state.clone());
            drop(installed);
            let teardown_failure = state.and_then(|state| state.borrow().failure);
            finalized.set(Some(teardown_failure));
            if let Some(failure) = teardown_failure {
                eprintln!("packaged_dictation_close: terminal native failure: {failure}");
            }
        }
        _ => {}
    });
    worker
        .join()
        .map_err(|_| "native fixture worker panicked")??;
    if let Some(failure) = completion
        .get()
        .ok_or("Tauri did not finalize fixture teardown")?
    {
        return Err(failure.into());
    }
    check(
        requested_exit.get() && exit == 0,
        &format!("unexpected Tauri exit code {exit}"),
    )?;
    println!("packaged_dictation_close: PASS packaged-origin-and-policy verified-replacement native-close-timeout-fail-visible");
    Ok(())
}
