//! GTK places browser children in the desktop window's coordinate system on
//! both Wayland and X11. The primary webview stays two levels below GtkWindow
//! because Tauri's undecorated resize handler depends on that hierarchy.

use gtk::{glib::Cast, prelude::*, OverlaySignals};
use std::{cell::Cell, ops::Deref, rc::Rc};
use tauri::WebviewWindow;
use wry::{WebView, WebViewBuilderExtUnix, WebViewExtUnix};

use super::Bounds;

pub(super) struct Browser {
    view: Option<WebView>,
    overlay: gtk::Overlay,
    position: Rc<Cell<(i32, i32, i32, i32)>>,
    signal: Option<gtk::glib::SignalHandlerId>,
}

impl Deref for Browser {
    type Target = WebView;
    fn deref(&self) -> &WebView {
        self.view.as_ref().expect("browser view")
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        if let Some(signal) = self.signal.take() {
            self.overlay.disconnect(signal);
        }
    }
}

pub(super) fn attach(
    window: &WebviewWindow,
    builder: wry::WebViewBuilder<'_>,
    bounds: Option<Bounds>,
) -> Result<Browser, String> {
    let window = window.gtk_window().map_err(|err| err.to_string())?;
    let root = window.child().ok_or("Desktop window has no content")?;
    let overlay = if let Some(existing) = root.downcast_ref::<gtk::Overlay>() {
        existing.clone()
    } else {
        let container = root
            .downcast_ref::<gtk::Box>()
            .ok_or("Unexpected desktop window container")?;
        let children = container.children();
        let [desktop] = children.as_slice() else {
            return Err("Unexpected desktop window contents".into());
        };
        if !desktop.is::<webkit2gtk::WebView>() {
            return Err("Desktop webview is unavailable".into());
        }
        let overlay = gtk::Overlay::new();
        container.remove(desktop);
        window.remove(container);
        overlay.add(desktop);
        window.add(&overlay);
        overlay.show();
        overlay
    };
    let visible = bounds.is_some();
    let rect = bounds
        .as_ref()
        .map(Bounds::rect)
        .transpose()?
        .unwrap_or_default();
    let staging = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let view = builder.build_gtk(&staging).map_err(|err| err.to_string())?;
    let widget = view.webview();
    staging.remove(&widget);
    overlay.add_overlay(&widget);
    let position = Rc::new(Cell::new((0, 0, 1, 1)));
    let child_position = Rc::clone(&position);
    let child_widget = widget.downgrade();
    let signal = overlay.connect_get_child_position(move |_, child| {
        let widget = child_widget.upgrade()?;
        if child != widget.upcast_ref::<gtk::Widget>() {
            return None;
        }
        let (x, y, w, h) = child_position.get();
        Some(gtk::gdk::Rectangle::new(x, y, w, h))
    });
    let browser = Browser {
        view: Some(view),
        overlay,
        position,
        signal: Some(signal),
    };
    place(&browser, rect);
    widget.set_visible(visible);
    Ok(browser)
}

pub(super) fn release_destroyed(mut browser: Browser) {
    if let Some(signal) = browser.signal.take() {
        browser.overlay.disconnect(signal);
    }
    if let Some(view) = browser.view.take() {
        std::mem::forget(view);
    }
}

pub(super) fn place(browser: &Browser, rect: wry::Rect) {
    let position = rect.position.to_logical::<i32>(1.0);
    let size = rect.size.to_logical::<i32>(1.0);
    browser.position.set((
        position.x,
        position.y,
        size.width.max(1),
        size.height.max(1),
    ));
    browser.overlay.queue_allocate();
}
