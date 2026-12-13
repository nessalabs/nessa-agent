use crate::composition::HostDependencies;
use crate::platform::Host;
use lifecycle::{Children, NativeBrowser};
use profile::{refusal_code, refusal_message, ProfileRefusal};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc;
mod content_process;
mod download;
mod enforce;
mod enterprise;
mod lifecycle;
mod popup;
mod profile;
mod snapshot;
use content_process::ContentProcess;
use tauri::{Url, WebviewWindow};
use wry::{
    dpi::{LogicalPosition, LogicalSize},
    Rect, WebView, WebViewBuilder,
};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::Browser;
#[cfg(not(target_os = "linux"))]
type Browser = WebView;

enum Pending {
    Probe(tokio::sync::mpsc::Receiver<String>),
    Picture(tokio::sync::mpsc::Receiver<String>),
}

type Reply = (Option<Page>, Option<Pending>);

enum Request {
    Apply(
        Box<WebviewWindow>,
        String,
        Action,
        tokio::sync::oneshot::Sender<Result<Reply, String>>,
    ),
    Clear,
    UseProfile(PathBuf),
    Profile(ProfileQuery, tokio::sync::oneshot::Sender<ProfileAnswer>),
}

/// The Send half carries requests only. The Tauri event loop exclusively owns
/// the receiver, lifecycle and native children, including their final drop.
#[derive(Clone)]
pub struct BrowserCommands(mpsc::Sender<Request>);
pub struct BrowserLoop {
    requests: mpsc::Receiver<Request>,
    children: Children<WryBrowser>,
}

pub fn compose(host: &'static dyn Host) -> (BrowserCommands, BrowserLoop) {
    let (sender, requests) = mpsc::channel();
    (
        BrowserCommands(sender),
        BrowserLoop {
            requests,
            children: Children::new(WryBrowser::new(host)),
        },
    )
}

impl BrowserCommands {
    pub fn clear(&self) {
        let _ = self.0.send(Request::Clear);
    }

    pub fn use_profile(&self, root: PathBuf) {
        let _ = self.0.send(Request::UseProfile(root));
    }
}
impl BrowserLoop {
    pub fn drain(&mut self) {
        while let Ok(request) = self.requests.try_recv() {
            match request {
                Request::Apply(window, key, action, reply) => {
                    let _ = reply.send(self.children.apply(&window, key, action));
                }
                Request::Clear => self.clear(),
                Request::UseProfile(root) => self.children.backend_mut().use_root(root),
                Request::Profile(query, reply) => {
                    let _ = reply.send(self.answer(query));
                }
            }
        }
    }

    fn answer(&mut self, query: ProfileQuery) -> ProfileAnswer {
        match query {
            ProfileQuery::SignIns => self.children.backend_mut().sign_ins(),
            ProfileQuery::SignOut => {
                let open =
                    usize::from(self.children.close_all().is_err() || !self.children.is_clear());
                if let Err(refusal) = profile::sign_out_allowed(open, 0) {
                    return refused(refusal);
                }
                self.children.backend_mut().wipe()
            }
        }
    }
    pub fn clear(&mut self) {
        if let Err(error) = self.children.close_all() {
            tracing::warn!(%error,"could not close browser children");
        }
    }
}
#[derive(Deserialize)]
pub struct Bounds {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}
impl Bounds {
    fn rect(&self) -> Result<Rect, String> {
        if ![self.left, self.top, self.width, self.height]
            .iter()
            .all(|&n| n.is_finite() && (0.0..=65536.0).contains(&n))
        {
            return Err("Invalid browser pane bounds".into());
        }
        Ok(Rect {
            position: LogicalPosition::new(self.left, self.top).into(),
            size: LogicalSize::new(self.width, self.height).into(),
        })
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Show { url: String, bounds: Option<Bounds> },
    Navigate { url: String },
    Place { bounds: Option<Bounds> },
    Read,
    Snapshot,
    Back,
    Forward,
    Reload,
    OpenInBrowser,
    Close,
    ClosePopup,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProfileQuery {
    SignIns,
    SignOut,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProfileAnswer {
    Kept,
    NoneSignedIn,
    Wiped,
    Refused {
        code: &'static str,
        message: &'static str,
    },
}

fn refused(refusal: ProfileRefusal) -> ProfileAnswer {
    ProfileAnswer::Refused {
        code: refusal_code(refusal),
        message: refusal_message(refusal),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    url: String,
    favicon: Option<String>,
    favicon_settled: bool,
    title: Option<String>,
    audible: bool,
    snapshot: Option<String>,
    can_go_back: bool,
    can_go_forward: bool,
    passkey_fallback: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    blocked: Option<String>,
}

impl Page {
    fn at(
        url: String,
        (can_go_back, can_go_forward): (bool, bool),
        passkey_fallback: bool,
    ) -> Self {
        Page {
            url,
            favicon: None,
            favicon_settled: false,
            title: None,
            audible: false,
            snapshot: None,
            can_go_back,
            can_go_forward,
            passkey_fallback,
            blocked: None,
        }
    }

    fn blocked(url: String, message: &'static str) -> Self {
        let mut page = Self::at(url, (false, false), false);
        page.blocked = Some(message.to_owned());
        page
    }
}

const PICTURE_PREFIXES: [&str; 2] = ["data:image/png;base64,", "data:image/jpeg;base64,"];
const PICTURE_LIMIT: usize = 8 << 20;

fn website(text: &str) -> Result<Url, String> {
    Url::parse(text)
        .ok()
        .filter(|url| {
            matches!(url.scheme(), "https" | "http")
                && url.host().is_some()
                && url.username().is_empty()
                && url.password().is_none()
        })
        .ok_or_else(|| "Enter an HTTP or HTTPS address".into())
}

// WKWebView has no URL until the first navigation commits. Wry 0.55's
// url() unwraps that nullable value, which terminates the desktop on a slow page.
#[cfg(target_os = "macos")]
fn current_url(view: &WebView) -> Result<String, String> {
    use wry::WebViewExtMacOS;
    Ok(
        unsafe { view.webview().URL().and_then(|url| url.absoluteString()) }
            .map(|url| url.to_string())
            .unwrap_or_default(),
    )
}

#[cfg(not(target_os = "macos"))]
fn current_url(view: &WebView) -> Result<String, String> {
    view.url().map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
fn history(view: &WebView, action: &Action) -> (bool, bool) {
    use wry::WebViewExtMacOS;
    let web = view.webview();
    // Native navigation stays authoritative even if the page shadows history.back.
    unsafe {
        match action {
            Action::Back => {
                web.goBack();
            }
            Action::Forward => {
                web.goForward();
            }
            _ => {}
        }
        (web.canGoBack(), web.canGoForward())
    }
}
#[cfg(target_os = "linux")]
fn history(view: &WebView, action: &Action) -> (bool, bool) {
    use webkit2gtk::WebViewExt;
    use wry::WebViewExtUnix;
    let web = view.webview();
    match action {
        Action::Back => web.go_back(),
        Action::Forward => web.go_forward(),
        _ => {}
    }
    (web.can_go_back(), web.can_go_forward())
}
#[cfg(windows)]
fn history(view: &WebView, action: &Action) -> (bool, bool) {
    use wry::WebViewExtWindows;
    let web = view.webview();
    unsafe {
        match action {
            Action::Back => {
                let _ = web.GoBack();
            }
            Action::Forward => {
                let _ = web.GoForward();
            }
            _ => {}
        }
        let (mut back, mut forward) = (Default::default(), Default::default());
        let _ = web.CanGoBack(&mut back);
        let _ = web.CanGoForward(&mut forward);
        (back.as_bool(), forward.as_bool())
    }
}
#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn history(_: &WebView, _: &Action) -> (bool, bool) {
    (false, false)
}

#[tauri::command]
pub async fn browser_profile(
    window: WebviewWindow,
    deps: tauri::State<'_, HostDependencies>,
    query: ProfileQuery,
) -> Result<ProfileAnswer, String> {
    if window.label() != crate::desktop_window::DESKTOP_WINDOW {
        return Ok(refused(ProfileRefusal::NotReady));
    }
    let (reply, result) = tokio::sync::oneshot::channel();
    let commands = deps.browser_commands.clone();
    window
        .run_on_main_thread(move || {
            let _ = commands.0.send(Request::Profile(query, reply));
        })
        .map_err(|err| err.to_string())?;
    result.await.map_err(|_| "Desktop window closed".to_owned())
}

#[tauri::command]
pub async fn preview_pane(
    window: WebviewWindow,
    deps: tauri::State<'_, HostDependencies>,
    key: String,
    action: Action,
) -> Result<Option<Page>, String> {
    if window.label() != crate::desktop_window::DESKTOP_WINDOW || key.len() > 64 {
        return Err("Browser pane requires the desktop window".into());
    }
    let (reply, result) = tokio::sync::oneshot::channel();
    let commands = deps.browser_commands.clone();
    let parent = window.clone();
    // The scheduled event wakes an idle desktop. Processing at the end of
    // this event-loop turn keeps all Wry handles on their creating thread.
    window
        .run_on_main_thread(move || {
            let _ = commands
                .0
                .send(Request::Apply(Box::new(parent), key, action, reply));
        })
        .map_err(|err| err.to_string())?;
    let (mut page, pending) = result
        .await
        .map_err(|_| "Desktop window closed".to_owned())??;
    match (&mut page, pending) {
        (Some(page), Some(Pending::Probe(mut probe))) => {
            if let Ok(Some(json)) =
                nessa_timer::clock::timeout(std::time::Duration::from_millis(350), probe.recv())
                    .await
            {
                // A navigation can finish between reading the URL and querying
                // the document. Never label the new page with the old site's icon.
                if json.len() <= 16_384 {
                    if let Ok((url, png, settled, title)) =
                        serde_json::from_str::<(String, Option<String>, bool, String)>(&json)
                    {
                        if url == page.url {
                            page.favicon_settled = settled;
                            page.favicon = png.filter(|icon| {
                                icon.starts_with("data:image/png;base64,iVBORw0KGgo")
                            });
                            page.title = Some(title.chars().take(300).collect())
                                .filter(|title: &String| !title.is_empty());
                        }
                    }
                }
            }
        }
        (Some(page), Some(Pending::Picture(mut picture))) => {
            if let Ok(Some(image)) =
                nessa_timer::clock::timeout(std::time::Duration::from_millis(2_000), picture.recv())
                    .await
            {
                if image.len() <= PICTURE_LIMIT
                    && PICTURE_PREFIXES
                        .iter()
                        .any(|prefix| image.starts_with(prefix))
                {
                    page.snapshot = Some(image);
                }
            }
        }
        _ => {}
    }
    Ok(page)
}
/// Wry reports a script result on the UI thread. The command waits off-thread
/// so page navigation or destruction cannot block the native event loop.
fn probe(view: &WebView) -> Option<Pending> {
    let (sender, receiver) = tokio::sync::mpsc::channel(1);
    view.evaluate_script_with_callback(include_str!("browser-probe.js"), move |json| {
        let _ = sender.try_send(json);
    })
    .ok()?;
    Some(Pending::Probe(receiver))
}

fn decide_started(url: String, destination: &mut PathBuf) -> bool {
    if website(&url).is_err() {
        return false;
    }
    let Some(path) = download::choose_save_path(&download::suggested_download_name(&url)) else {
        return false;
    };
    match download::decide_download(&url, Some(path)) {
        download::DownloadDecision::Save(path) => {
            *destination = path;
            true
        }
        download::DownloadDecision::Cancel => false,
    }
}

fn with_rules<'a>(
    builder: WebViewBuilder<'a>,
    popups: &std::rc::Rc<popup::Popups>,
    gate: &std::rc::Rc<std::cell::RefCell<nessa_browser_policy::EnforcementGate>>,
) -> WebViewBuilder<'a> {
    let opened = std::rc::Rc::downgrade(popups);
    let builder = popups.secure(builder);
    enforce::navigation_rules(builder, gate, popups.notifier(), || {}).with_new_window_req_handler(
        move |url, features| {
            let Some(popups) = opened.upgrade() else {
                return wry::NewWindowResponse::Deny;
            };
            popup::accept(&popups, url, features)
        },
    )
}

fn host_os() -> profile::HostOs {
    #[cfg(target_os = "macos")]
    {
        profile::HostOs::Macos(macos_major())
    }
    #[cfg(target_os = "linux")]
    {
        profile::HostOs::Linux
    }
    #[cfg(windows)]
    {
        profile::HostOs::Windows
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        profile::HostOs::Other
    }
}

#[cfg(target_os = "macos")]
fn macos_major() -> u32 {
    use objc2_foundation::NSProcessInfo;
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    u32::try_from(version.majorVersion).unwrap_or(0)
}

struct InstallProfile {
    root: Option<PathBuf>,
    known_empty: bool,
    #[cfg(any(target_os = "linux", windows))]
    context: Option<wry::WebContext>,
    #[cfg(windows)]
    environment: Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment>,
}

impl InstallProfile {
    fn sign_ins(&self) -> ProfileAnswer {
        if self.known_empty {
            ProfileAnswer::NoneSignedIn
        } else {
            ProfileAnswer::Kept
        }
    }

    fn use_root(&mut self, root: PathBuf) {
        if std::fs::create_dir_all(&root).is_err() {
            return;
        }
        self.root = Some(root);
    }

    fn wipe(&mut self) -> ProfileAnswer {
        if let Err(refusal) = profile::open_browser(host_os()) {
            return refused(refusal);
        }
        #[cfg(target_os = "macos")]
        {
            match remove_store() {
                Ok(()) => {
                    self.known_empty = true;
                    ProfileAnswer::Wiped
                }
                Err(refusal) => refused(refusal),
            }
        }
        #[cfg(any(target_os = "linux", windows))]
        {
            let Some(root) = self.root.clone() else {
                return refused(ProfileRefusal::NotReady);
            };
            self.context.take();
            #[cfg(windows)]
            {
                self.environment.take();
            }
            let removed = match std::fs::remove_dir_all(&root) {
                Ok(()) => true,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
                Err(_) => false,
            };
            if !removed || std::fs::create_dir_all(&root).is_err() {
                self.context = Some(wry::WebContext::new(Some(root)));
                refused(ProfileRefusal::NotCleared)
            } else {
                self.context = Some(wry::WebContext::new(Some(root)));
                self.known_empty = true;
                ProfileAnswer::Wiped
            }
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
        {
            refused(ProfileRefusal::NotReady)
        }
    }
}

#[cfg(target_os = "macos")]
fn remove_store() -> Result<(), ProfileRefusal> {
    use objc2_core_foundation::{kCFRunLoopDefaultMode, CFRunLoop};
    use wry::WebViewExtDarwin;
    let (sender, receiver) = std::sync::mpsc::channel();
    WebView::remove_data_store(&profile::BROWSER_STORE_ID, move |result| {
        let _ = sender.send(result.is_ok());
    });
    let started = nessa_timer::clock::os::now();
    loop {
        match receiver.try_recv() {
            Ok(true) => return Ok(()),
            Ok(false) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return Err(ProfileRefusal::NotCleared);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                if nessa_timer::clock::os::now() - started > std::time::Duration::from_secs(5) {
                    return Err(ProfileRefusal::NotCleared);
                }
                let mode = unsafe { kCFRunLoopDefaultMode };
                let _ = CFRunLoop::run_in_mode(mode, 0.05, true);
            }
        }
    }
}

struct WryBrowser {
    host: &'static dyn Host,
    profile: std::cell::RefCell<InstallProfile>,
    enterprise: enterprise::EnterpriseSession,
    gate: std::rc::Rc<std::cell::RefCell<nessa_browser_policy::EnforcementGate>>,
}

impl WryBrowser {
    fn new(host: &'static dyn Host) -> Self {
        Self {
            host,
            gate: enforce::gate(),
            profile: std::cell::RefCell::new(InstallProfile {
                root: None,
                known_empty: false,
                #[cfg(any(target_os = "linux", windows))]
                context: None,
                #[cfg(windows)]
                environment: None,
            }),
            enterprise: enterprise::EnterpriseSession::new(),
        }
    }

    fn use_root(&self, root: PathBuf) {
        enforce::reload(&self.gate, &root);
        self.profile.borrow_mut().use_root(root.clone());
        if self.profile.borrow().root.as_ref() == Some(&root) {
            self.enterprise.reload(&root);
        }
    }

    fn sign_ins(&self) -> ProfileAnswer {
        self.profile.borrow().sign_ins()
    }

    fn wipe(&self) -> ProfileAnswer {
        let answer = self.profile.borrow_mut().wipe();
        if let Some(root) = self.profile.borrow().root.clone() {
            enforce::reload(&self.gate, &root);
            self.enterprise.reload(&root);
        }
        answer
    }
}
struct BrowserChild {
    popups: std::rc::Rc<popup::Popups>,
    view: Browser,
    process: ContentProcess,
    blocked: std::cell::Cell<Option<&'static str>>,
}

impl Drop for BrowserChild {
    fn drop(&mut self) {
        self.popups.release();
    }
}
impl NativeBrowser for WryBrowser {
    type View = BrowserChild;
    type Parent = WebviewWindow;

    fn create(
        &self,
        window: &WebviewWindow,
        key: &str,
        url: &Url,
        bounds: Option<Bounds>,
    ) -> Result<BrowserChild, String> {
        profile::open_browser(host_os()).map_err(|refusal| refusal_message(refusal).to_owned())?;
        let mut profile = self.profile.borrow_mut();
        if profile.root.is_none() {
            return Err(refusal_message(ProfileRefusal::NotReady).to_owned());
        }
        let process = ContentProcess::default();
        let popups = popup::Popups::new(
            window.clone(),
            key.to_owned(),
            bounds.as_ref(),
            self.enterprise.clone(),
            std::rc::Rc::clone(&self.gate),
        );
        let rect = bounds
            .as_ref()
            .map(Bounds::rect)
            .transpose()?
            .unwrap_or_default();
        #[cfg(not(target_os = "linux"))]
        let visible = bounds.is_some();
        #[cfg(target_os = "linux")]
        let view = {
            if profile.context.is_none() {
                let root = profile.root.clone();
                profile.context = Some(wry::WebContext::new(root));
            }
            let context = profile.context.as_mut().expect("browser profile");
            let builder = with_rules(
                WebViewBuilder::new_with_web_context(context)
                    .with_visible(false)
                    .with_bounds(rect),
                &popups,
                &self.gate,
            );
            linux::attach(window, builder, bounds)?
        };
        #[cfg(windows)]
        let view = {
            use wry::WebViewBuilderExtWindows;
            if let Some(environment) = profile.environment.clone() {
                with_rules(
                    WebViewBuilder::new()
                        .with_environment(environment)
                        .with_visible(visible)
                        .with_bounds(rect),
                    &popups,
                    &self.gate,
                )
                .build_as_child(window)
                .map_err(|err| err.to_string())?
            } else {
                if profile.context.is_none() {
                    let root = profile.root.clone();
                    profile.context = Some(wry::WebContext::new(root));
                }
                let view = {
                    let context = profile.context.as_mut().expect("browser profile");
                    with_rules(
                        popups.negotiate(
                            WebViewBuilder::new_with_web_context(context)
                                .with_visible(visible)
                                .with_bounds(rect),
                        ),
                        &popups,
                        &self.gate,
                    )
                    .build_as_child(window)
                    .map_err(|err| err.to_string())?
                };
                profile.environment = Some(view.environment());
                view
            }
        };
        #[cfg(target_os = "macos")]
        let view = {
            use wry::WebViewBuilderExtDarwin;
            let builder = with_rules(
                WebViewBuilder::new()
                    .with_data_store_identifier(profile::BROWSER_STORE_ID)
                    .with_visible(visible)
                    .with_bounds(rect),
                &popups,
                &self.gate,
            );
            let builder = process.observe(builder);
            builder
                .build_as_child(window)
                .map_err(|err| err.to_string())?
        };
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let view = {
            let _ = (rect, visible, &popups);
            return Err(refusal_message(ProfileRefusal::NotReady).to_owned());
        };
        #[cfg(any(target_os = "linux", windows))]
        process.observe(&view)?;
        let blocked = {
            let decision = self
                .gate
                .borrow_mut()
                .navigation_allowed(nessa_browser_policy::Surface::Navigate, url.as_str());
            if decision.allowed() {
                None
            } else {
                Some(decision.message())
            }
        };
        if blocked.is_some() {
            enforce::show_blocked(&view)?;
        } else {
            view.load_url(url.as_str()).map_err(|err| err.to_string())?;
        }
        profile.known_empty = false;
        drop(profile);
        Ok(BrowserChild {
            popups,
            view,
            process,
            blocked: std::cell::Cell::new(blocked),
        })
    }

    fn refusal(&self, view: &BrowserChild) -> Option<&'static str> {
        view.blocked.get()
    }

    fn navigate(&self, child: &BrowserChild, url: &Url) -> Result<Reply, String> {
        child.process.check()?;
        child.popups.clear_passkey();
        let decision = self
            .gate
            .borrow_mut()
            .navigation_allowed(nessa_browser_policy::Surface::Navigate, url.as_str());
        if !decision.allowed() {
            enforce::show_blocked(&child.view)?;
            child.blocked.set(Some(decision.message()));
            return Ok((
                Some(Page::blocked(url.to_string(), decision.message())),
                None,
            ));
        }
        child.blocked.set(None);
        child
            .view
            .load_url(url.as_str())
            .map_err(|err| err.to_string())?;
        Ok((None, None))
    }

    fn close(&self, view: BrowserChild) -> Result<(), (BrowserChild, String)> {
        drop(view);
        Ok(())
    }

    fn perform(&self, child: &BrowserChild, action: Action) -> Result<Reply, String> {
        if !matches!(action, Action::Place { bounds: None }) {
            child.process.check()?;
        }
        let view = &child.view;
        match action {
            Action::Place { bounds } => {
                child.popups.place(bounds.as_ref());
                if let Some(bounds) = bounds {
                    #[cfg(target_os = "linux")]
                    linux::place(view, bounds.rect()?);
                    #[cfg(not(target_os = "linux"))]
                    view.set_bounds(bounds.rect()?)
                        .map_err(|err| err.to_string())?;
                    view.set_visible(true)
                } else {
                    view.set_visible(false)
                }
            }
            Action::ClosePopup => {
                child.popups.close_one();
                return Ok((None, None));
            }
            Action::Reload => view.reload(),
            Action::OpenInBrowser => {
                let live = current_url(view)?;
                if live == nessa_browser_policy::blocked_page_url() {
                    return Err(nessa_browser_policy::BLOCKED_SITE.to_owned());
                }
                let url = website(&live)?;
                self.host.open_externally(url.as_str())?;
                return Ok((None, None));
            }
            Action::Read | Action::Back | Action::Forward => {
                let mut page = Page::at(
                    current_url(view)?,
                    history(view, &action),
                    child.popups.passkey_fallback(),
                );
                let pending = if matches!(action, Action::Read) {
                    page.audible = snapshot::playing_audio(view);
                    probe(view)
                } else {
                    None
                };
                return Ok((Some(page), pending));
            }
            Action::Snapshot => {
                let page = Page::at(
                    current_url(view)?,
                    history(view, &action),
                    child.popups.passkey_fallback(),
                );
                return Ok((Some(page), snapshot::take(view).map(Pending::Picture)));
            }
            Action::Navigate { .. } | Action::Show { .. } | Action::Close => unreachable!(),
        }
        .map_err(|e| e.to_string())?;
        Ok((None, None))
    }
}
