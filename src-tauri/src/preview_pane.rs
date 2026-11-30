//! Browser panes have a separate webview and ephemeral website data. The
//! desktop owns the toolbar. Pages in the child receive no IPC handler or
//! Nessa URI schemes, including when they navigate between sites.

use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::HashMap};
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

thread_local! {
    // AppKit and GTK webviews must be created, queried and dropped on the UI thread.
    static PANES: RefCell<HashMap<String, Browser>> = RefCell::default();
}

/// A fresh desktop document has no owners for the previous document’s child views.
pub fn close_all() {
    PANES.with_borrow_mut(HashMap::clear);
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
    key: String,
    action: Action,
) -> Result<Option<Page>, String> {
    if window.label() != crate::desktop_window::DESKTOP_WINDOW || key.len() > 64 {
        return Err("Browser pane requires the desktop window".into());
    }
    let (reply, result) = tokio::sync::oneshot::channel();
    let parent = window.clone();
    window
        .run_on_main_thread(move || {
            let reading = matches!(action, Action::Read);
            let outcome = apply(&parent, key.clone(), action).map(|page| {
                let icon = if reading { favicon(&key) } else { None };
                (page, icon)
            });
            let _ = reply.send(outcome);
        })
        .map_err(|e| e.to_string())?;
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
fn favicon(key: &str) -> Option<tokio::sync::mpsc::Receiver<String>> {
    PANES.with_borrow(|panes| {
        let view = panes.get(key)?;
        let (sender, receiver) = tokio::sync::mpsc::channel(1);
        view.evaluate_script_with_callback(include_str!("browser-favicon.js"), move |json| {
            let _ = sender.try_send(json);
        })
        .ok()?;
        Some(receiver)
    })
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

fn apply(window: &WebviewWindow, key: String, action: Action) -> Result<Option<Page>, String> {
    PANES.with_borrow_mut(|panes| {
        match action {
            Action::Close => {
                panes.remove(&key);
                return Ok(None);
            }
            Action::Show { url, bounds } => {
                if panes.contains_key(&key) {
                    return Err("Browser view already exists".into());
                }
                let url = website(&url)?;
                #[cfg(target_os = "linux")]
                let view = linux::create(window, url.as_str(), bounds)?;
                #[cfg(not(target_os = "linux"))]
                let view = browser_builder(
                    url.as_str(),
                    bounds
                        .as_ref()
                        .map(Bounds::rect)
                        .transpose()?
                        .unwrap_or_default(),
                    bounds.is_some(),
                )
                .build_as_child(window)
                .map_err(|err| err.to_string())?;
                panes.insert(key, view);
                return Ok(None);
            }
            _ => {}
        }
        let view = panes.get(&key).ok_or("Browser pane closed")?;
        match action {
            Action::Navigate { url } => view.load_url(website(&url)?.as_str()),
            Action::Place { bounds } => {
                if let Some(bounds) = bounds {
                    #[cfg(target_os = "linux")]
                    linux::place(view, bounds.rect()?);
                    #[cfg(not(target_os = "linux"))]
                    view.set_bounds(bounds.rect()?).map_err(|e| e.to_string())?;
                    view.set_visible(true)
                } else {
                    view.set_visible(false)
                }
            }
            Action::Reload => view.reload(),
            Action::OpenInBrowser => {
                let url = website(&view.url().map_err(|e| e.to_string())?)?;
                crate::platform::current().open_externally(url.as_str())?;
                return Ok(None);
            }
            Action::Read | Action::Back | Action::Forward => {
                let (can_go_back, can_go_forward) = history(view, &action);
                let url = view.url().map_err(|e| e.to_string())?;
                return Ok(Some(Page {
                    url,
                    favicon: None,
                    favicon_settled: false,
                    can_go_back,
                    can_go_forward,
                }));
            }
            Action::Close | Action::Show { .. } => unreachable!(),
        }
        .map_err(|e| e.to_string())?;
        Ok(None)
    })
}
