//! Browser panes have a separate webview and ephemeral website data. The
//! desktop owns the toolbar. Pages in the child receive no IPC handler or
//! Nessa URI schemes, including when they navigate between sites.

use crate::composition::HostDependencies;
use crate::platform::Host;
use lifecycle::{Children, NativeBrowser};
use serde::{Deserialize, Serialize};
use std::sync::mpsc;
mod content_process;
mod lifecycle;
use content_process::ContentProcess;
use tauri::{Url, WebviewWindow};
use wry::{
    dpi::{LogicalPosition, LogicalSize},
    NewWindowResponse, Rect, WebView, WebViewBuilder,
};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux::Browser;
#[cfg(not(target_os = "linux"))]
type Browser = WebView;

type Reply = (Option<Page>, Option<tokio::sync::mpsc::Receiver<String>>);

enum Request {
    Apply(
        Box<WebviewWindow>,
        String,
        Action,
        tokio::sync::oneshot::Sender<Result<Reply, String>>,
    ),
    Clear,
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
            children: Children::new(WryBrowser(host)),
        },
    )
}

impl BrowserCommands {
    pub fn clear(&self) {
        let _ = self.0.send(Request::Clear);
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
    Back,
    Forward,
    Reload,
    OpenInBrowser,
    Close,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    url: String,
    favicon: Option<String>,
    favicon_settled: bool,
    can_go_back: bool,
    can_go_forward: bool,
}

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
    let (mut page, icon) = result
        .await
        .map_err(|_| "Desktop window closed".to_owned())??;
    if let (Some(page), Some(mut icon)) = (&mut page, icon) {
        if let Ok(Some(json)) =
            tokio::time::timeout(std::time::Duration::from_millis(350), icon.recv()).await
        {
            // A navigation can finish between reading the URL and querying
            // the document. Never label the new page with the old site's icon.
            if json.len() <= 16_384 {
                if let Ok((url, png, settled)) =
                    serde_json::from_str::<(String, Option<String>, bool)>(&json)
                {
                    if url == page.url {
                        page.favicon_settled = settled;
                        page.favicon = png
                            .filter(|icon| icon.starts_with("data:image/png;base64,iVBORw0KGgo"));
                    }
                }
            }
        }
    }
    Ok(page)
}
/// Wry reports a script result on the UI thread. The command waits off-thread
/// so page navigation or destruction cannot block the native event loop.
fn favicon(view: &WebView) -> Option<tokio::sync::mpsc::Receiver<String>> {
    let (sender, receiver) = tokio::sync::mpsc::channel(1);
    view.evaluate_script_with_callback(include_str!("browser-favicon.js"), move |json| {
        let _ = sender.try_send(json);
    })
    .ok()?;
    Some(receiver)
}

fn browser_builder<'a>(url: &str, rect: Rect, visible: bool) -> WebViewBuilder<'a> {
    WebViewBuilder::new()
        .with_incognito(true)
        .with_visible(visible)
        .with_bounds(rect)
        .with_url(url)
        .with_navigation_handler(|target| website(&target).is_ok())
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
}

struct WryBrowser(&'static dyn Host);
struct BrowserChild {
    view: Browser,
    process: ContentProcess,
}
impl NativeBrowser for WryBrowser {
    type View = BrowserChild;
    type Parent = WebviewWindow;

    fn create(
        &self,
        window: &WebviewWindow,
        url: &Url,
        bounds: Option<Bounds>,
    ) -> Result<BrowserChild, String> {
        let process = ContentProcess::default();
        #[cfg(target_os = "linux")]
        let view = linux::create(window, url.as_str(), bounds)?;
        #[cfg(not(target_os = "linux"))]
        let view = {
            let builder = browser_builder(
                url.as_str(),
                bounds
                    .as_ref()
                    .map(Bounds::rect)
                    .transpose()?
                    .unwrap_or_default(),
                bounds.is_some(),
            );
            #[cfg(target_os = "macos")]
            let builder = process.observe(builder);
            builder
                .build_as_child(window)
                .map_err(|err| err.to_string())?
        };
        #[cfg(any(target_os = "linux", windows))]
        process.observe(&view)?;
        Ok(BrowserChild { view, process })
    }

    fn navigate(&self, child: &BrowserChild, url: &Url) -> Result<(), String> {
        child.process.check()?;
        child
            .view
            .load_url(url.as_str())
            .map_err(|err| err.to_string())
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
            Action::Reload => view.reload(),
            Action::OpenInBrowser => {
                let url = website(&current_url(view)?)?;
                self.0.open_externally(url.as_str())?;
                return Ok((None, None));
            }
            Action::Read | Action::Back | Action::Forward => {
                let (can_go_back, can_go_forward) = history(view, &action);
                let url = current_url(view)?;
                let icon = if matches!(action, Action::Read) {
                    favicon(view)
                } else {
                    None
                };
                return Ok((
                    Some(Page {
                        url,
                        favicon: None,
                        favicon_settled: false,
                        can_go_back,
                        can_go_forward,
                    }),
                    icon,
                ));
            }
            Action::Navigate { .. } | Action::Show { .. } | Action::Close => unreachable!(),
        }
        .map_err(|e| e.to_string())?;
        Ok((None, None))
    }
}
