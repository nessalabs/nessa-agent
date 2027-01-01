use std::sync::{Arc, Mutex};

use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::permission_grant::application::{GuideSurface, ShownView};
use crate::permission_grant::infrastructure::wire::{WireGuideView, WireShownView};
use nessa_permission_grant_core::{Rect, CARD_HEIGHT, CARD_WIDTH};

pub(crate) const GUIDE_LABEL: &str = "permission-guide";
const TARGET_LABEL: &str = "permission-target";

pub(crate) struct WindowSurface {
    app: AppHandle,
    name: Arc<str>,
    placed: Arc<Mutex<Placed>>,
    told: Mutex<Option<WireGuideView>>,
}

impl WindowSurface {
    pub(crate) fn new(app: AppHandle, name: String) -> Self {
        Self {
            app,
            name: name.into(),
            placed: Arc::new(Mutex::new(Placed::default())),
            told: Mutex::new(None),
        }
    }
}

#[derive(Default)]
struct Placed {
    revision: u64,
    guide: Option<Rect>,
    target: Option<Rect>,
}

impl Placed {
    fn of(&mut self, surface: Surface) -> &mut Option<Rect> {
        match surface {
            Surface::Guide => &mut self.guide,
            Surface::Target => &mut self.target,
        }
    }
}

#[derive(Clone, Copy)]
enum Surface {
    Guide,
    Target,
}

impl Surface {
    fn label(self) -> &'static str {
        match self {
            Surface::Guide => GUIDE_LABEL,
            Surface::Target => TARGET_LABEL,
        }
    }

    fn page(self, app_name: &str) -> String {
        let surface = match self {
            Surface::Guide => "guide",
            Surface::Target => "target",
        };
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("surface", surface)
            .append_pair("app", app_name)
            .finish();
        format!("grant.html?{query}")
    }
}

fn window(
    app: &AppHandle,
    name: &str,
    surface: Surface,
    frame: Rect,
) -> Result<WebviewWindow, String> {
    if let Some(window) = app.get_webview_window(surface.label()) {
        return Ok(window);
    }
    let page = surface.page(name);
    let window = WebviewWindowBuilder::new(app, surface.label(), WebviewUrl::App(page.into()))
        .title("Nessa")
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .focused(false)
        .accept_first_mouse(true)
        .visible(false)
        .inner_size(frame.width, frame.height)
        .position(frame.x, frame.y)
        .build()
        .map_err(|error| error.to_string())?;
    if let Surface::Target = surface {
        window
            .set_ignore_cursor_events(true)
            .map_err(|error| error.to_string())?;
    }
    Ok(window)
}

fn place(
    app: &AppHandle,
    name: &str,
    surface: Surface,
    frame: Option<Rect>,
    placed: &mut Option<Rect>,
) -> Result<(), String> {
    let Some(frame) = frame else {
        if placed.take().is_some() {
            if let Some(window) = app.get_webview_window(surface.label()) {
                window.hide().map_err(|error| error.to_string())?;
            }
        }
        return Ok(());
    };
    let window = window(app, name, surface, frame)?;
    let was = placed.replace(frame);
    if was.map(|was| (was.width, was.height)) != Some((frame.width, frame.height)) {
        window
            .set_size(LogicalSize::new(frame.width, frame.height))
            .map_err(|error| error.to_string())?;
    }
    if was.map(|was| (was.x, was.y)) != Some((frame.x, frame.y)) {
        window
            .set_position(LogicalPosition::new(frame.x, frame.y))
            .map_err(|error| error.to_string())?;
    }
    if was.is_none() {
        crate::platform::current().show_quietly(&window)?;
    }
    Ok(())
}

fn render(app: &AppHandle, name: &str, shown: ShownView, placed: &Mutex<Placed>) {
    let mut placed = placed
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !shown.newer_than(placed.revision) {
        return;
    }
    placed.revision = shown.revision;
    #[cfg(target_os = "macos")]
    if shown.view.is_none() {
        crate::platform::stop_frames();
    }
    let card = shown.view.and_then(|view| view.card);
    let target = shown.view.and_then(|view| view.target_area);
    for (surface, frame) in [(Surface::Guide, card), (Surface::Target, target)] {
        if let Err(error) = place(app, name, surface, frame, placed.of(surface)) {
            tracing::warn!(
                target: "nessa.permission_grant",
                surface = surface.label(),
                %error,
                "could not place the permission guide"
            );
        }
    }
}

impl GuideSurface for WindowSurface {
    #[cfg(target_os = "macos")]
    fn each_frame(&self, task: Box<dyn FnMut() -> bool + Send>) {
        crate::platform::each_frame(&self.app, GUIDE_LABEL, task);
    }

    #[cfg(not(target_os = "macos"))]
    fn each_frame(&self, _: Box<dyn FnMut() -> bool + Send>) {}

    fn prepare(&self) {
        let (app, name) = (self.app.clone(), self.name.clone());
        let prepared = self.app.run_on_main_thread(move || {
            let unplaced = Rect::new(0.0, 0.0, CARD_WIDTH, CARD_HEIGHT);
            for surface in [Surface::Guide, Surface::Target] {
                if let Err(error) = window(&app, &name, surface, unplaced) {
                    tracing::warn!(
                        target: "nessa.permission_grant",
                        surface = surface.label(),
                        %error,
                        "could not prepare the permission guide"
                    );
                }
            }
        });
        if let Err(error) = prepared {
            tracing::warn!(target: "nessa.permission_grant", %error, "could not reach the main thread");
        }
    }

    fn show(&self, shown: ShownView) {
        let app = self.app.clone();
        let name = self.name.clone();
        let placed = self.placed.clone();
        if let Err(error) = self
            .app
            .run_on_main_thread(move || render(&app, &name, shown, &placed))
        {
            tracing::warn!(target: "nessa.permission_grant", %error, "could not reach the main thread");
        }
        let mut told = self
            .told
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(news) = WireShownView::from(shown).told_apart_from(*told) else {
            return;
        };
        *told = news.view();
        if let Err(error) = self.app.emit(crate::host::PERMISSION_GRANT_VIEW, news) {
            tracing::warn!(target: "nessa.permission_grant", %error, "could not announce the guide view");
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/permission_grant/surface.rs"]
mod tests;
