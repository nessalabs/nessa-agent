use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::permission_grant::application::GuideSurface;
use crate::permission_grant::domain::{GuideView, Rect};

pub(crate) const GUIDE_LABEL: &str = "permission-guide";
const TARGET_LABEL: &str = "permission-target";

pub(crate) struct WindowSurface {
    app: AppHandle,
}

impl WindowSurface {
    pub(crate) fn new(app: AppHandle) -> Self {
        Self { app }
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

    fn page(self) -> &'static str {
        match self {
            Surface::Guide => "grant.html?surface=guide",
            Surface::Target => "grant.html?surface=target",
        }
    }
}

fn window(app: &AppHandle, surface: Surface, frame: Rect) -> Result<WebviewWindow, String> {
    if let Some(window) = app.get_webview_window(surface.label()) {
        return Ok(window);
    }
    let window =
        WebviewWindowBuilder::new(app, surface.label(), WebviewUrl::App(surface.page().into()))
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

fn place(app: &AppHandle, surface: Surface, frame: Option<Rect>) -> Result<(), String> {
    let Some(frame) = frame else {
        if let Some(window) = app.get_webview_window(surface.label()) {
            window.hide().map_err(|error| error.to_string())?;
        }
        return Ok(());
    };
    let window = window(app, surface, frame)?;
    window
        .set_size(LogicalSize::new(frame.width, frame.height))
        .map_err(|error| error.to_string())?;
    window
        .set_position(LogicalPosition::new(frame.x, frame.y))
        .map_err(|error| error.to_string())?;
    window.show().map_err(|error| error.to_string())
}

fn render(app: &AppHandle, view: Option<GuideView>) {
    let card = view.and_then(|view| view.card);
    let target = view.and_then(|view| view.target_area);
    for (surface, frame) in [(Surface::Guide, card), (Surface::Target, target)] {
        if let Err(error) = place(app, surface, frame) {
            eprintln!(
                "[nessa] could not place the permission {}: {error}",
                surface.label()
            );
        }
    }
}

impl GuideSurface for WindowSurface {
    fn show(&self, view: Option<GuideView>) {
        let app = self.app.clone();
        if let Err(error) = self.app.run_on_main_thread(move || render(&app, view)) {
            eprintln!("[nessa] could not reach the main thread for the permission guide: {error}");
        }
        if let Err(error) = self.app.emit(
            crate::host::PERMISSION_GRANT_VIEW,
            view.map(super::wire::WireGuideView::from),
        ) {
            eprintln!("[nessa] could not announce the permission guide: {error}");
        }
    }
}
