//! The page's viewport, held still while the window resizes around it.
//!
//! macOS runs the resize gesture itself, and it holds the edge opposite the one
//! being dragged exactly where it is: pull the top edge down and the bottom of
//! the window does not move by a pixel. The composer sits against that bottom
//! edge, so it should not move either. It moved — by up to 90pt, in a sawtooth
//! that reset every time the page caught up.
//!
//! The reason is in WebKit, and it rules out fixing this in the page. A
//! `WKWebView` renders out of process and hangs the last frame the web process
//! committed off an internal, flipped subview (`WebViewImpl.mm` calls it
//! `m_layerHostingView`). Two properties of that subview decide everything:
//!
//! * the committed frame is positioned from the view's **top left**, so
//!   anything the page lays out against the bottom of the viewport is drawn at
//!   *committed height* below that corner — not at the window's bottom edge;
//! * it is clipped to the view's **current** bounds, so a view that has already
//!   been shrunk cuts off whatever part of the older, taller frame has not
//!   caught up yet.
//!
//! AppKit resizes the view synchronously on every mouse event of the drag; the
//! web process answers some frames later. In between, the corner every drawn
//! pixel hangs from has moved and the pixels have not — which is the
//! displacement, exactly. No arrangement of the page avoids it, because the two
//! properties together mean the correction would have to be applied to content
//! that has already been committed: bottom-anchoring it in CSS just moves it to
//! *old* height minus offset, and any counter-transform the page applies
//! arrives in the same commit as the relayout it was meant to compensate for.
//!
//! So the view is not resized. It is given a frame as large as the work area,
//! pinned to the bottom right of the window, and left there. The window grows
//! and shrinks over the top of it while the page's viewport — and with it the
//! corner every committed frame hangs from — stays exactly where it was, so
//! nothing already drawn can be displaced by a resize, however far behind the
//! web process falls. The bottom right is the corner to pin because that is the
//! one the panel is anchored to: it is stood in the lower right of the screen
//! and dragged by its top and left edges, which are the edges macOS moves.
//!
//! What the page gives up is learning the window's size from its own viewport,
//! which no longer changes. It is told instead, over the size events it already
//! subscribes to, and draws the panel that size against the bottom right of the
//! viewport (see `src/panel/adapters/panel-frame.ts`). A slow relayout then shows as the
//! panel's *dragged* edge trailing the window's for a frame or two, at the edge
//! under the cursor, where it reads as the drag catching up rather than as the
//! contents coming loose.

use objc2_app_kit::NSWindow;

use crate::host::{self, PanelSize};
use crate::platform::current_monitor;

pub fn panel_size(window: &tauri::WebviewWindow) -> Result<PanelSize, String> {
    let handle = window.ns_window().map_err(|error| error.to_string())?;
    let ns_window: &NSWindow = unsafe { &*handle.cast::<NSWindow>() };
    let content = ns_window
        .contentView()
        .ok_or_else(|| String::from("the window has no content view"))?;
    size_of(&content).ok_or_else(|| String::from("the window has no size"))
}

fn size_of(content: &objc2_app_kit::NSView) -> Option<PanelSize> {
    let bounds = content.bounds();
    PanelSize::from_logical(bounds.size.width, bounds.size.height)
}

/// Sizes the webview to the stage and pins it to the window's bottom right.
///
/// Call this whenever the window may have gained room to grow into — at setup,
/// and on every show, since the panel can be summoned onto a different display
/// from the one it was last fitted for.
pub fn fit(window: &tauri::WebviewWindow) -> Result<(), String> {
    use objc2_app_kit::NSAutoresizingMaskOptions;
    use objc2_foundation::{NSPoint, NSRect, NSSize};

    let handle = window.ns_window().map_err(|error| error.to_string())?;
    let ns_window: &NSWindow = unsafe { &*handle.cast::<NSWindow>() };
    let Some(content) = ns_window.contentView() else {
        return Err(String::from("the window has no content view"));
    };
    let Some(webview) = webview_in(&content) else {
        return Err(String::from("no webview under the window's content view"));
    };

    let bounds = content.bounds();
    // The stage is the largest the panel can be — the work area — but never
    // smaller than the window currently is, so a drag that pulls the frame past
    // the work area still lands on a viewport that covers it rather than on a
    // strip of nothing along the edge being dragged.
    let mut width = bounds.size.width;
    let mut height = bounds.size.height;
    if let Some(monitor) = current_monitor(window)? {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        width = width.max(f64::from(area.size.width) / scale);
        height = height.max(f64::from(area.size.height) / scale);
    }

    // A view whose superview is flipped counts its margins from the other end,
    // and `WryWebViewParent` is a plain `NSView` today — but the whole point of
    // the frame is which corner it is pinned to, so it is asked rather than
    // assumed.
    let flipped = content.isFlipped();
    let origin = NSPoint::new(
        bounds.size.width - width,
        if flipped {
            bounds.size.height - height
        } else {
            0.0
        },
    );
    // Neither dimension is sizable: AppKit keeps the right and bottom margins it
    // is given — both zero — and lets the left and top ones absorb every resize,
    // which is what holds the pinned corner still without a line of per-frame
    // code.
    let mask = NSAutoresizingMaskOptions::ViewMinXMargin
        | if flipped {
            NSAutoresizingMaskOptions::ViewMinYMargin
        } else {
            NSAutoresizingMaskOptions::ViewMaxYMargin
        };

    webview.setAutoresizingMask(mask);
    webview.setFrame(NSRect::new(origin, NSSize::new(width, height)));

    // The page draws the panel from this, so it is sent with the placement
    // rather than left for the next resize: a panel summoned at a size it was
    // already at raises no resize at all.
    use tauri::Emitter;
    if let Some(size) = size_of(&content) {
        let _ = window.emit(host::PANEL_SIZED, size);
    }

    Ok(())
}

/// Carries the window's size to the page on every resize, and re-fits the stage
/// if the window is ever dragged past it.
///
/// The stage is sized for the work area, which is as large as the panel is ever
/// summoned; macOS will nonetheless let a drag pull the frame past it, and a
/// window larger than its own viewport draws nothing along the edge that
/// overhangs. Growing the stage costs one relayout, so it is done only when the
/// window has actually outgrown it — never on an ordinary resize step, which is
/// the case this whole module exists to leave alone.
pub fn watch(window: &tauri::WebviewWindow) -> Result<(), String> {
    use objc2::runtime::AnyObject;
    use objc2_app_kit::NSWindowDidResizeNotification;
    use objc2_foundation::NSNotificationCenter;

    let handle = window.ns_window().map_err(|error| error.to_string())?;
    // Filtered to this one window, so the panel does not react to any other
    // window the app may come to own.
    let ns_window: &AnyObject = unsafe { &*handle.cast::<AnyObject>() };

    let target = window.clone();
    let block = block2::RcBlock::new(
        move |_: core::ptr::NonNull<objc2_foundation::NSNotification>| {
            let Ok(handle) = target.ns_window() else {
                return;
            };
            let ns_window: &NSWindow = unsafe { &*handle.cast::<NSWindow>() };
            let Some(content) = ns_window.contentView() else {
                return;
            };
            let Some(webview) = webview_in(&content) else {
                return;
            };

            // Every step, because this is the page's only account of the
            // window's size while it is being dragged.
            use tauri::Emitter;
            if let Some(size) = size_of(&content) {
                let _ = target.emit(host::PANEL_SIZED, size);
            }

            let stage = webview.frame().size;
            let window = content.bounds().size;
            if window.width <= stage.width && window.height <= stage.height {
                return;
            }

            // Losing the stage costs the edge being dragged, not the drag, so a
            // failure here is reported rather than fatal — and reported from
            // inside an AppKit callback, where a panic would take the app with
            // it.
            if let Err(error) = fit(&target) {
                eprintln!("[nessa] could not re-fit the panel's viewport: {error}");
            }
        },
    );

    // AppKit posts on the main thread, which is where the notification is
    // observed from, so no queue is asked for.
    let token = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWindowDidResizeNotification),
            Some(ns_window),
            None,
            &block,
        )
    };
    // The observer lives as long as the window, which lives as long as the app;
    // holding the token only to drop it at the end of `setup` would unregister
    // it immediately.
    core::mem::forget(token);

    Ok(())
}

/// The webview under the window's content view.
///
/// It is found by walking rather than indexing: the frosted surface puts an
/// `NSVisualEffectView` under the webview (see `vibrancy.rs` in this folder), so which subview
/// comes first depends on whether the surface is currently frosted.
///
/// The class is looked up by name rather than by depending on `objc2-web-kit`.
/// It is certainly registered — wry built the view out of it — and naming the
/// crate for one `isKindOfClass` would add two more to the build that nothing
/// else in the binary needs.
pub(super) fn webview_in(
    content: &objc2_app_kit::NSView,
) -> Option<objc2::rc::Retained<objc2_app_kit::NSView>> {
    use objc2::runtime::{AnyClass, NSObjectProtocol};

    let class = AnyClass::get(c"WKWebView")?;
    let subviews = content.subviews();
    (0..subviews.count())
        .map(|index| subviews.objectAtIndex(index))
        .find(|view| view.isKindOfClass(class))
}
