use std::cell::RefCell;
use std::ptr;
use std::rc::Rc;
use std::time::{Duration, Instant};

use block2::{DynBlock, RcBlock};
use nessa_timer::clock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{define_class, msg_send, DeclaredClass, MainThreadOnly};
use objc2_app_kit::NSApplication;
use objc2_foundation::{
    ns_string, MainThreadMarker, NSDate, NSDefaultRunLoopMode, NSError, NSNumber, NSObjectProtocol,
    NSRect, NSRunLoop, NSString, NSURLRequest, NSURL,
};
use objc2_web_kit::{
    WKContentWorld, WKNavigation, WKNavigationDelegate, WKScriptMessage,
    WKScriptMessageHandlerWithReply, WKUserContentController, WKWebView, WKWebViewConfiguration,
    WKWebsiteDataStore,
};

use crate::page;

type Result<T> = std::result::Result<T, &'static str>;
type ReplyBlock = DynBlock<dyn Fn(*mut AnyObject, *mut NSString)>;
type HeldReply = RcBlock<dyn Fn(*mut AnyObject, *mut NSString)>;

#[derive(Default)]
enum ParkedReply {
    #[default]
    NotParked,
    Held(HeldReply),
    Released,
    Confirmed,
}

impl ParkedReply {
    fn release(&mut self) -> Option<HeldReply> {
        if !matches!(self, Self::Held(_)) {
            return None;
        }
        match std::mem::replace(self, Self::Released) {
            Self::Held(reply) => Some(reply),
            _ => unreachable!(),
        }
    }

    fn confirm(&mut self) -> bool {
        if !matches!(self, Self::Released) {
            return false;
        }
        *self = Self::Confirmed;
        true
    }
}

#[derive(Default)]
struct Round {
    epoch: u32,
    navigation: Option<usize>,
    committed: bool,
    ready: Option<(String, HeldReply)>,
    marker: Option<String>,
    acked: bool,
    subframe_marker: Option<String>,
    subframe_confirmed: bool,
    parked: ParkedReply,
    premature_receipt_refused: bool,
    stale_rejected: bool,
    stale_confirmed: bool,
}

struct State {
    view: usize,
    url: String,
    port: u16,
    round: Round,
    old_reply: Option<HeldReply>,
    old_marker: Option<String>,
    old_receipt_refused: bool,
    failure: Option<&'static str>,
    deadline: Instant,
}

enum Response {
    Held,
    Accepted,
    Refused(&'static str),
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = RefCell<State>]
    struct FixtureDelegate;

    unsafe impl NSObjectProtocol for FixtureDelegate {}

    unsafe impl WKNavigationDelegate for FixtureDelegate {
        #[unsafe(method(webView:didStartProvisionalNavigation:))]
        fn provisional(
            &self,
            view: &WKWebView,
            navigation: Option<&WKNavigation>,
        ) {
            let mut state = self.ivars().borrow_mut();
            if view_id(view) != state.view || state.round.navigation.is_some() {
                state.failure = Some("unexpected provisional navigation");
                return;
            }
            state.round.navigation = navigation.map(navigation_id);
            if state.round.navigation.is_none() {
                state.failure = Some("provisional navigation missing its native identity");
            }
        }

        #[unsafe(method(webView:didCommitNavigation:))]
        fn commit(
            &self,
            view: &WKWebView,
            navigation: Option<&WKNavigation>,
        ) {
            let mut state = self.ivars().borrow_mut();
            if view_id(view) != state.view
                || state.round.navigation.is_none()
                || state.round.navigation != navigation.map(navigation_id)
                || state.round.committed
            {
                state.failure = Some("commit did not match the native provisional navigation");
                return;
            }
            state.round.committed = true;
        }

        #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
        fn fail_provisional(
            &self,
            _view: &WKWebView,
            _navigation: Option<&WKNavigation>,
            _error: &NSError,
        ) {
            self.ivars().borrow_mut().failure = Some("native provisional navigation failed");
        }

        #[unsafe(method(webView:didFailNavigation:withError:))]
        fn fail_committed(
            &self,
            _view: &WKWebView,
            _navigation: Option<&WKNavigation>,
            _error: &NSError,
        ) {
            self.ivars().borrow_mut().failure = Some("native committed navigation failed");
        }

        #[unsafe(method(webViewWebContentProcessDidTerminate:))]
        fn process_terminated(&self, _view: &WKWebView) {
            self.ivars().borrow_mut().failure = Some("native web content process terminated");
        }
    }

    unsafe impl WKScriptMessageHandlerWithReply for FixtureDelegate {
        #[unsafe(method(userContentController:didReceiveScriptMessage:replyHandler:))]
        fn receive(
            &self,
            _controller: &WKUserContentController,
            message: &WKScriptMessage,
            reply: &ReplyBlock,
        ) {
            let response = self.ivars().borrow_mut().receive(message, reply);
            match response {
                Response::Held => {}
                Response::Accepted => reply.call((ptr::null_mut(), ptr::null_mut())),
                Response::Refused(reason) => reject(reply, reason),
            }
        }
    }
);

fn view_id(view: &WKWebView) -> usize {
    ptr::from_ref(view) as usize
}

fn navigation_id(navigation: &WKNavigation) -> usize {
    ptr::from_ref(navigation) as usize
}

fn reject(reply: &ReplyBlock, reason: &str) {
    let reason = NSString::from_str(reason);
    reply.call((ptr::null_mut(), Retained::as_ptr(&reason).cast_mut()));
}

impl State {
    fn receive(&mut self, message: &WKScriptMessage, reply: &ReplyBlock) -> Response {
        let metadata = unsafe {
            let frame = message.frameInfo();
            let origin = frame.securityOrigin();
            let url = frame.request().URL().and_then(|url| url.absoluteString());
            (
                message.webView().as_deref().map(view_id),
                frame.webView().as_deref().map(view_id),
                origin.protocol().to_string(),
                origin.host().to_string(),
                origin.port(),
                url.map(|url| url.to_string()),
                frame.isMainFrame(),
                message.body().downcast::<NSString>(),
            )
        };
        let (view, frame_view, scheme, host, port, url, main_frame, body) = metadata;
        if view != Some(self.view)
            || frame_view != Some(self.view)
            || scheme != "http"
            || host != "127.0.0.1"
            || u16::try_from(port) != Ok(self.port)
            || url.as_deref() != Some(self.url.as_str())
        {
            self.failure = Some("unexpected native sender view, origin or request URL");
            return Response::Refused("wrong-sender");
        }
        let Ok(body) = body else {
            self.failure = Some("message body is not a string");
            return Response::Refused("invalid-message");
        };
        let body = body.to_string();
        let mut fields = body.split(':');
        let parsed = match (fields.next(), fields.next(), fields.next(), fields.next()) {
            (Some(kind), Some(marker), Some(epoch), None)
                if marker.len() == 32 && marker.bytes().all(|byte| byte.is_ascii_hexdigit()) =>
            {
                epoch.parse::<u32>().ok().map(|epoch| (kind, marker, epoch))
            }
            _ => None,
        };
        let Some((kind, marker, epoch)) = parsed else {
            self.failure = Some("invalid fixture message");
            return Response::Refused("invalid-message");
        };
        if !main_frame {
            return match kind {
                "ready"
                    if epoch == 0 && self.round.acked && self.round.subframe_marker.is_none() =>
                {
                    self.round.subframe_marker = Some(marker.into());
                    Response::Refused("not-main-frame")
                }
                "frame-rejected"
                    if epoch == 0
                        && self.round.subframe_marker.as_deref() == Some(marker)
                        && !self.round.subframe_confirmed =>
                {
                    self.round.subframe_confirmed = true;
                    Response::Accepted
                }
                _ => {
                    self.failure = Some("unexpected same-URL subframe outcome");
                    Response::Refused("not-main-frame")
                }
            };
        }
        let current = self.round.marker.as_deref() == Some(marker);
        match kind {
            "ready" if epoch == 0 && self.round.ready.is_none() && self.round.marker.is_none() => {
                self.round.ready = Some((marker.into(), reply.copy()));
                Response::Held
            }
            "ack"
                if current
                    && epoch == self.round.epoch
                    && !self.round.acked
                    && (epoch == 1 || self.round.premature_receipt_refused) =>
            {
                self.round.acked = true;
                Response::Accepted
            }
            "ack"
                if current && self.round.epoch == 2 && epoch == 1 && !self.round.stale_rejected =>
            {
                self.round.stale_rejected = true;
                Response::Refused("stale-epoch")
            }
            "stale-rejected"
                if current
                    && epoch == 1
                    && self.round.stale_rejected
                    && !self.round.stale_confirmed =>
            {
                self.round.stale_confirmed = true;
                Response::Accepted
            }
            "park"
                if current
                    && epoch == self.round.epoch
                    && self.round.acked
                    && matches!(self.round.parked, ParkedReply::NotParked) =>
            {
                self.round.parked = ParkedReply::Held(reply.copy());
                Response::Held
            }
            "park-acked"
                if epoch == 1
                    && self.round.epoch == 2
                    && self.old_reply.is_none()
                    && self.old_marker.as_deref() == Some(marker)
                    && !self.old_receipt_refused =>
            {
                self.old_receipt_refused = true;
                Response::Refused("retired-document")
            }
            "park-acked"
                if current
                    && epoch == 2
                    && self.round.epoch == 2
                    && self.round.parked.confirm() =>
            {
                Response::Accepted
            }
            "park-acked"
                if current
                    && epoch == 2
                    && self.round.epoch == 2
                    && !self.round.acked
                    && !self.round.premature_receipt_refused
                    && matches!(self.round.parked, ParkedReply::NotParked) =>
            {
                self.round.premature_receipt_refused = true;
                Response::Refused("premature-park-receipt")
            }
            "early-park-unexpectedly-accepted"
            | "park-wrong-value"
            | "park-unexpectedly-rejected"
            | "stale-unexpectedly-accepted"
            | "initial-grant-rejected" => {
                self.failure = Some(match kind {
                    "early-park-unexpectedly-accepted" => {
                        "a parked receipt was accepted before Park"
                    }
                    "park-wrong-value" => "a parked Promise received another document's epoch",
                    "park-unexpectedly-rejected" => "a parked Promise was unexpectedly rejected",
                    "stale-unexpectedly-accepted" => "the replacement's stale Ack resolved",
                    _ => "the initial Ready or Ack was rejected",
                });
                Response::Refused("unexpected-promise-outcome")
            }
            _ => {
                self.failure = Some("unexpected main-frame dispatch or duplicate receipt");
                Response::Refused("unexpected-message")
            }
        }
    }
}

fn wait(
    delegate: &FixtureDelegate,
    ready: impl Fn(&State) -> bool,
    timeout: &'static str,
) -> Result<()> {
    loop {
        {
            let state = delegate.ivars().borrow();
            if let Some(reason) = state.failure {
                return Err(reason);
            }
            if clock::os::now() >= state.deadline {
                return Err(timeout);
            }
            if ready(&state) {
                return Ok(());
            }
        }
        pump();
    }
}

fn pump() {
    objc2::rc::autoreleasepool(|_| {
        let deadline = NSDate::dateWithTimeIntervalSinceNow(0.01);
        unsafe { NSRunLoop::currentRunLoop().runMode_beforeDate(NSDefaultRunLoopMode, &deadline) };
    });
}

fn evaluate(view: &WKWebView, delegate: &FixtureDelegate, source: &str) -> Result<String> {
    let result = Rc::new(RefCell::new(None));
    let received = result.clone();
    let callback = RcBlock::new(move |value: *mut AnyObject, error: *mut NSError| {
        let value = if error.is_null() {
            unsafe { value.as_ref() }
                .and_then(AnyObject::downcast_ref::<NSString>)
                .map(NSString::to_string)
        } else {
            None
        };
        *received.borrow_mut() = Some(value);
    });
    unsafe {
        view.evaluateJavaScript_completionHandler(&NSString::from_str(source), Some(&callback));
    }
    wait(
        delegate,
        |_| result.borrow().is_some(),
        "native current-document probe timed out",
    )?;
    let value = result.borrow_mut().take().flatten();
    value.ok_or("native current-document probe returned no marker")
}

fn grant(
    view: &WKWebView,
    delegate: &FixtureDelegate,
    expected_navigation: &WKNavigation,
    epoch: u32,
) -> Result<()> {
    wait(
        delegate,
        |state| state.round.committed && state.round.ready.is_some(),
        "timed out waiting for native commit and main-frame Ready",
    )?;
    let current = evaluate(view, delegate, "window.closeFixtureMarker()")?;
    let held = {
        let mut state = delegate.ivars().borrow_mut();
        if state.round.navigation != Some(navigation_id(expected_navigation)) {
            return Err("commit did not identify the requested native navigation");
        }
        let (marker, held) = state
            .round
            .ready
            .take()
            .ok_or("missing originating reply")?;
        if current != marker
            || state.old_marker.as_deref() == Some(marker.as_str())
            || state.round.epoch != epoch
        {
            return Err("Ready did not match the current committed document");
        }
        state.round.marker = Some(marker);
        held
    };
    send_epoch(held, epoch);
    wait(
        delegate,
        |state| {
            state.round.acked
                && state.round.subframe_confirmed
                && matches!(state.round.parked, ParkedReply::Held(_))
        },
        "timed out waiting for exact Ack, same-URL subframe refusal, or parked reply",
    )
}

fn send_epoch(reply: HeldReply, epoch: u32) {
    let number = NSNumber::numberWithUnsignedInt(epoch);
    reply.call((Retained::as_ptr(&number).cast_mut().cast(), ptr::null_mut()));
}

pub(crate) fn run() -> Result<()> {
    let main = MainThreadMarker::new().ok_or("not on the macOS process main thread")?;
    let _app = NSApplication::sharedApplication(main);
    let port = page::serve().map_err(|_| "could not start the loopback fixture")?;
    let url = format!("http://127.0.0.1:{port}{}", page::PATH);
    let request_url =
        NSURL::URLWithString(&NSString::from_str(&url)).ok_or("invalid fixture URL")?;
    let configuration = unsafe { WKWebViewConfiguration::new(main) };
    let (view, controller, world) = unsafe {
        configuration.setWebsiteDataStore(&WKWebsiteDataStore::nonPersistentDataStore(main));
        (
            WKWebView::initWithFrame_configuration(
                WKWebView::alloc(main),
                NSRect::ZERO,
                &configuration,
            ),
            configuration.userContentController(),
            WKContentWorld::pageWorld(main),
        )
    };
    let delegate = main
        .alloc::<FixtureDelegate>()
        .set_ivars(RefCell::new(State {
            view: view_id(&view),
            url,
            port,
            round: Round {
                epoch: 1,
                ..Round::default()
            },
            old_reply: None,
            old_marker: None,
            old_receipt_refused: false,
            failure: None,
            deadline: clock::os::now() + Duration::from_secs(12),
        }));
    let delegate: Retained<FixtureDelegate> = unsafe { msg_send![super(delegate), init] };
    let name = ns_string!("nessaCloseFixture");
    unsafe {
        view.setNavigationDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        controller.addScriptMessageHandlerWithReply_contentWorld_name(
            ProtocolObject::from_ref(&*delegate),
            &world,
            name,
        );
    }
    let result = exercise(&view, &delegate, &request_url);
    unsafe {
        view.stopLoading();
        view.setNavigationDelegate(None);
        controller.removeScriptMessageHandlerForName_contentWorld(name, &world);
    }
    result
}

fn exercise(view: &WKWebView, delegate: &FixtureDelegate, request_url: &NSURL) -> Result<()> {
    let first_navigation = unsafe { view.loadRequest(&NSURLRequest::requestWithURL(request_url)) }
        .ok_or("native first load returned no navigation")?;
    grant(view, delegate, &first_navigation, 1)?;
    println!(
        "dictation_close_acceptance: epoch=1 originating-reply-acked same-url-subframe-refused"
    );
    {
        let mut state = delegate.ivars().borrow_mut();
        state.old_marker = state.round.marker.take();
        state.old_reply = state.round.parked.release();
        state.round = Round {
            epoch: 2,
            ..Round::default()
        };
    }
    let next_navigation = unsafe { view.reload() }.ok_or("native reload returned no navigation")?;
    if Retained::as_ptr(&next_navigation) == Retained::as_ptr(&first_navigation) {
        return Err("reload reused the native navigation identity");
    }
    grant(view, delegate, &next_navigation, 2)?;
    println!(
        "dictation_close_acceptance: epoch=2 same-view same-url fresh-marker originating-reply-acked same-url-subframe-refused premature-park-receipt-refused"
    );

    let old_reply = delegate
        .ivars()
        .borrow_mut()
        .old_reply
        .take()
        .ok_or("missing parked old-document reply")?;
    send_epoch(old_reply, 1);
    let still_pending = evaluate(view, delegate, "window.closeFixturePendingParkMarker()")?;
    let current_reply = {
        let mut state = delegate.ivars().borrow_mut();
        if state.round.marker.as_deref() != Some(still_pending.as_str()) {
            return Err("replacement's parked Promise settled before its own native reply");
        }
        state
            .round
            .parked
            .release()
            .ok_or("missing parked replacement-document reply")?
    };
    send_epoch(current_reply, 2);
    let current = evaluate(
        view,
        delegate,
        "window.closeFixtureStale(1); window.closeFixtureMarker()",
    )?;
    wait(
        delegate,
        |state| state.round.stale_confirmed && matches!(state.round.parked, ParkedReply::Confirmed),
        "timed out confirming stale-epoch refusal and replacement's originating reply",
    )?;
    let state = delegate.ivars().borrow();
    if state.round.marker.as_deref() != Some(current.as_str()) {
        return Err("replacement lost its active document marker");
    }
    println!(
        "dictation_close_acceptance: PASS old-reply-released replacement-promise-stayed-pending replacement-marker-intact replacement-stale-epoch-refused retired-receipt-refused={}",
        state.old_receipt_refused
    );
    Ok(())
}
