use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use super::everyday::EverydayStores;

use serde::Serialize;
use tauri::{Emitter, WebviewWindow};
use wry::{
    dpi::{LogicalPosition, LogicalSize},
    NewWindowFeatures, NewWindowResponse, Rect, WebViewBuilder,
};

use nessa_browser_policy::{EnforcementGate, Surface};

use super::enforce::Refusals;
use super::enterprise::EnterpriseSession;
use super::profile::{sheet_rect, PaneRect};
use super::{website, Bounds, Browser, BrowserCommands, Request};

struct Popup {
    id: u64,
    view: Browser,
}

pub(super) struct Popups {
    window: WebviewWindow,
    key: String,
    sheet: Cell<Option<PaneRect>>,
    next: Cell<u64>,
    list: RefCell<Vec<Popup>>,
    suppressing: Cell<bool>,
    stores: Rc<RefCell<EverydayStores>>,
    private: bool,
    enterprise: EnterpriseSession,
    passkey: Rc<Cell<u32>>,
    gate: Rc<RefCell<EnforcementGate>>,
    refusals: Rc<Refusals>,
    commands: BrowserCommands,
    helper_hooks: RefCell<Option<(HelperHook, HelperHook)>>,
}

type HelperHook = Rc<dyn Fn(&str)>;

#[derive(Clone, Serialize)]
struct PopupNotice<'a> {
    key: &'a str,
    open: bool,
}

#[derive(Clone, Serialize)]
struct BlockedNotice<'a> {
    key: &'a str,
    message: &'a str,
    page: Option<&'a str>,
}

impl Popups {
    pub(super) fn new(
        window: WebviewWindow,
        key: String,
        bounds: Option<&super::Bounds>,
        stores: Rc<RefCell<EverydayStores>>,
        private: bool,
        enterprise: EnterpriseSession,
        gate: Rc<RefCell<EnforcementGate>>,
        commands: BrowserCommands,
    ) -> Rc<Self> {
        let popups = Rc::new(Self {
            window,
            key,
            sheet: Cell::new(None),
            next: Cell::new(1),
            list: RefCell::new(Vec::new()),
            suppressing: Cell::new(false),
            stores,
            private,
            enterprise,
            passkey: Rc::new(Cell::new(0)),
            gate,
            refusals: Rc::default(),
            commands,
            helper_hooks: RefCell::new(None),
        });
        popups.place(bounds);
        popups
    }

    pub(super) fn notifier(self: &Rc<Self>) -> impl Fn(&'static str) + 'static {
        let popups = sheet_owner(self);
        move |message| {
            if let Some(popups) = popups.upgrade() {
                popups.blocked(message, None);
            }
        }
    }

    fn blocked(&self, message: &str, page: Option<&str>) {
        let _ = self.window.emit(
            crate::host::BROWSER_BLOCKED,
            BlockedNotice {
                key: &self.key,
                message,
                page,
            },
        );
    }

    pub(super) fn refusals(&self) -> &Rc<Refusals> {
        &self.refusals
    }

    pub(super) fn on_refused(&self) -> impl Fn() + 'static {
        let (commands, key) = (self.commands.clone(), self.key.clone());
        move || commands.enqueue(Request::Refused(key.clone()))
    }

    pub(super) fn tell_refused(&self, page: Option<&str>) {
        if let Some(message) = self.refusals.take() {
            self.blocked(message, page);
        }
    }

    pub(super) fn close_id(&self, id: u64) {
        if self.suppressing.get() {
            return;
        }
        let Ok(mut list) = self.list.try_borrow_mut() else {
            return;
        };
        let Some(index) = list.iter().position(|popup| popup.id == id) else {
            return;
        };
        let popup = list.remove(index);
        drop(list);
        self.announce();
        drop(popup);
    }

    pub(super) fn place(&self, bounds: Option<&Bounds>) {
        self.sheet.set(bounds.and_then(pane_of));
        let sheet = self.sheet.get().and_then(sheet_rect);
        let Ok(list) = self.list.try_borrow() else {
            return;
        };
        for popup in list.iter() {
            if let Some(sheet) = sheet {
                place_view(&popup.view, as_rect(sheet));
                let _ = popup.view.set_visible(true);
            } else {
                let _ = popup.view.set_visible(false);
            }
        }
    }

    pub(super) fn close_one(&self) {
        self.suppressing.set(true);
        let removed = self.list.borrow_mut().pop();
        drop(removed);
        self.suppressing.set(false);
        self.announce();
    }

    pub(super) fn set_helper_hooks(&self, tab: HelperHook, popup: HelperHook) {
        *self.helper_hooks.borrow_mut() = Some((tab, popup));
    }

    pub(super) fn helper_hook(&self) -> Option<HelperHook> {
        self.helper_hooks
            .borrow()
            .as_ref()
            .map(|(tab, _)| Rc::clone(tab))
    }

    fn popup_helper_hook(&self) -> Option<HelperHook> {
        self.helper_hooks
            .borrow()
            .as_ref()
            .map(|(_, popup)| Rc::clone(popup))
    }

    pub(super) fn reload_on(&self, hosts: &[nessa_browser_policy::HelperHost]) {
        let Ok(list) = self.list.try_borrow() else {
            return;
        };
        for popup in list.iter() {
            if super::cookie_helper::on_host(popup.view.url().ok(), hosts) {
                let _ = popup.view.reload();
            }
        }
    }

    pub(super) fn passkey_asks(&self) -> u32 {
        self.passkey.get()
    }

    pub(super) fn secure<'a>(&self, builder: WebViewBuilder<'a>) -> WebViewBuilder<'a> {
        self.secure_page(builder, |_| {})
    }

    pub(super) fn secure_page<'a>(
        &self,
        builder: WebViewBuilder<'a>,
        on_page: impl Fn(wry::http::Request<String>) + 'static,
    ) -> WebViewBuilder<'a> {
        super::enterprise::secure(
            super::capture::rules(builder, &self.stores, self.private),
            &self.enterprise,
            &self.passkey,
            &self.window,
            &self.key,
            on_page,
        )
    }

    #[cfg(windows)]
    pub(super) fn negotiate<'a>(&self, builder: WebViewBuilder<'a>) -> WebViewBuilder<'a> {
        super::enterprise::with_negotiate(builder, &self.enterprise)
    }

    pub(super) fn release(&self) {
        self.suppressing.set(true);
        self.list.borrow_mut().clear();
    }

    fn announce(&self) {
        let open = self
            .list
            .try_borrow()
            .map(|list| !list.is_empty())
            .unwrap_or(false);
        let _ = self.window.emit(
            crate::host::BROWSER_POPUP,
            PopupNotice {
                key: &self.key,
                open,
            },
        );
    }
}

impl Drop for Popups {
    fn drop(&mut self) {
        self.release();
    }
}

fn sheet_owner<T>(owner: &Rc<T>) -> Weak<T> {
    Rc::downgrade(owner)
}

pub(super) fn accept(
    popups: &Rc<Popups>,
    url: String,
    features: NewWindowFeatures,
) -> NewWindowResponse {
    let decision = popups
        .gate
        .borrow_mut()
        .navigation_allowed(Surface::Popup, &url);
    if !decision.allowed() {
        if !decision.message().is_empty() {
            popups.blocked(decision.message(), None);
        }
        return NewWindowResponse::Deny;
    }
    if website(&url).is_err() {
        return NewWindowResponse::Deny;
    }
    let Some(sheet) = popups.sheet.get().and_then(sheet_rect) else {
        return NewWindowResponse::Deny;
    };
    let Ok(mut list) = popups.list.try_borrow_mut() else {
        return NewWindowResponse::Deny;
    };
    let id = popups.next.get();
    popups.next.set(id.wrapping_add(1));
    let Ok(view) = build(popups, features, sheet, id) else {
        return NewWindowResponse::Deny;
    };
    watch_page_close(&view, popups, id);
    let response = created(&view);
    list.push(Popup { id, view });
    drop(list);
    popups.announce();
    response
}

fn pane_of(bounds: &Bounds) -> Option<PaneRect> {
    bounds.rect().ok()?;
    Some(PaneRect {
        left: bounds.left,
        top: bounds.top,
        width: bounds.width,
        height: bounds.height,
    })
}

fn as_rect(pane: PaneRect) -> Rect {
    Rect {
        position: LogicalPosition::new(pane.left, pane.top).into(),
        size: LogicalSize::new(pane.width, pane.height).into(),
    }
}

#[cfg(target_os = "linux")]
fn bounds_of(pane: PaneRect) -> Bounds {
    Bounds {
        left: pane.left,
        top: pane.top,
        width: pane.width,
        height: pane.height,
    }
}

fn build(
    popups: &Rc<Popups>,
    features: NewWindowFeatures,
    sheet: PaneRect,
    id: u64,
) -> Result<Browser, String> {
    let nested = sheet_owner(popups);
    let builder = WebViewBuilder::new()
        .with_incognito(popups.private)
        .with_bounds(as_rect(sheet))
        .with_visible(true);
    #[cfg(target_os = "linux")]
    let builder = {
        use wry::WebViewBuilderExtUnix;
        builder.with_related_view(features.opener.webview)
    };
    #[cfg(windows)]
    let builder = {
        use wry::WebViewBuilderExtWindows;
        builder.with_environment(features.opener.environment)
    };
    #[cfg(target_os = "macos")]
    let builder = {
        use objc2::MainThreadMarker;
        use objc2_web_kit::WKUserContentController;
        use wry::WebViewBuilderExtMacos;
        let main = MainThreadMarker::new().ok_or("Not on the main thread")?;
        let configuration = features.opener.target_configuration;
        unsafe {
            configuration.setUserContentController(&WKUserContentController::new(main));
        }
        builder.with_webview_configuration(configuration)
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    let _ = features;
    let stores_started = Rc::clone(&popups.stores);
    let window_started = popups.window.clone();
    let stores_finished = Rc::clone(&popups.stores);
    let window_finished = popups.window.clone();
    let private = popups.private;
    let gate = Rc::clone(&popups.gate);
    let download_notice = popups.notifier();
    let close_owner = sheet_owner(popups);
    let helper = popups.popup_helper_hook();
    let builder = popups.secure(builder);
    let builder = super::enforce::navigation_rules(
        builder,
        &popups.gate,
        popups.refusals(),
        popups.on_refused(),
        popups.notifier(),
        move || {
            if let Some(popups) = close_owner.upgrade() {
                popups.close_id(id);
            }
        },
        move |url| {
            if let Some(hook) = &helper {
                hook(url);
            }
        },
    )
    .with_download_started_handler(move |url, destination| {
        if !super::enforce::download_allowed(&gate, &url, &download_notice) {
            return false;
        }
        super::everyday::begin_download(&stores_started, &window_started, private, url, destination)
    })
    .with_download_completed_handler(move |url, _path, success| {
        super::everyday::end_download(&stores_finished, &window_finished, &url, success);
    })
    .with_new_window_req_handler(move |url, features| {
        let Some(popups) = nested.upgrade() else {
            return NewWindowResponse::Deny;
        };
        accept(&popups, url, features)
    });
    #[cfg(target_os = "linux")]
    {
        super::linux::attach(&popups.window, builder, Some(bounds_of(sheet)))
    }
    #[cfg(not(target_os = "linux"))]
    {
        builder
            .build_as_child(&popups.window)
            .map_err(|error| error.to_string())
    }
}

fn place_view(view: &Browser, rect: Rect) {
    #[cfg(target_os = "linux")]
    super::linux::place(view, rect);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = view.set_bounds(rect);
    }
}

fn created(view: &Browser) -> NewWindowResponse {
    #[cfg(target_os = "linux")]
    {
        use wry::WebViewExtUnix;
        NewWindowResponse::Create {
            webview: view.webview(),
        }
    }
    #[cfg(windows)]
    {
        use wry::WebViewExtWindows;
        NewWindowResponse::Create {
            webview: view.webview(),
        }
    }
    #[cfg(target_os = "macos")]
    {
        use objc2::rc::Retained;
        use wry::{WebViewExtMacOS, WryWebView};
        NewWindowResponse::Create {
            webview: Retained::<WryWebView>::into_super(view.webview()),
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = view;
        NewWindowResponse::Deny
    }
}

fn watch_page_close(view: &Browser, popups: &Rc<Popups>, id: u64) {
    #[cfg(target_os = "linux")]
    {
        use webkit2gtk::WebViewExt;
        use wry::WebViewExtUnix;
        let popups = sheet_owner(popups);
        view.webview().connect_close(move |_| {
            let Some(popups) = popups.upgrade() else {
                return;
            };
            popups.close_id(id);
        });
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (view, popups, id);
    }
}

#[cfg(test)]
mod tests {
    use super::sheet_owner;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn sheet_owner_does_not_keep_the_tab_alive() {
        let drops = Rc::new(Cell::new(0));
        struct Tab(Rc<Cell<u8>>);
        impl Drop for Tab {
            fn drop(&mut self) {
                self.0.set(self.0.get() + 1);
            }
        }
        let tab = Rc::new(Tab(Rc::clone(&drops)));
        let sheet = sheet_owner(&tab);
        assert!(sheet.upgrade().is_some());
        drop(tab);
        assert!(sheet.upgrade().is_none());
        assert_eq!(drops.get(), 1);
    }

    #[test]
    fn a_macos_popup_gets_its_own_scripts_before_its_view_is_made() {
        let (built, _) = include_str!("popup.rs")
            .split_once("mod tests")
            .expect("the code above the tests");
        let fresh = built
            .find("setUserContentController(&WKUserContentController::new(main))")
            .expect("a controller of its own");
        let used = built
            .find("with_webview_configuration(configuration)")
            .expect("the opener's configuration");
        assert!(fresh < used);
    }

    #[test]
    fn a_sheet_handler_does_not_store_a_strong_owner() {
        let source = include_str!("popup.rs");
        let strong = format!("{}{}", "Rc::clone", "(popups)");
        assert!(!source.contains(&strong));
        assert!(source.contains(".with_incognito(popups.private)"));
        let linux = include_str!("linux.rs");
        let forgotten = format!("{}{}", "mem::", "forget");
        assert!(!linux.contains(&forgotten));
    }
}
