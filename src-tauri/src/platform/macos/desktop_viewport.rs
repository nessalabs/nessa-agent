//! Keeps the desktop window's `WKWebView` synced with its content view bounds
//! across resize, maximize, and full-screen transitions on macOS.
//!
//! `WKWebView` renders out of process and anchors its last committed frame to
//! the view's top-left corner, clipped to the current bounds. During rapid
//! resizes, maximize/restore animations, or startup while the WebContent
//! process is still busy, AppKit and `WKWebView` can drift or miss the final
//! layout commit, leaving the native window background visible along the right
//! and bottom edges (when growing) or leaving centered content stuck at the
//! previous viewport's center (when shrinking).
//!
//! Observing AppKit's window resize and transition notifications lets the host
//! reconcile `webview.frame()` against `contentView.bounds()` immediately and,
//! once a live resize or transition settles, kick WebKit's layout and dispatch
//! a DOM `resize` event on the next turn of the main queue.

use std::sync::atomic::{AtomicBool, Ordering};

use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSWindow, NSWindowDidChangeScreenNotification, NSWindowDidDeminiaturizeNotification,
    NSWindowDidEndLiveResizeNotification, NSWindowDidEnterFullScreenNotification,
    NSWindowDidExitFullScreenNotification, NSWindowDidResizeNotification,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSOperationQueue, NSRect};
use tauri::WebviewWindow;

use super::viewport;

/// Below this tolerance (in points), two frames are treated as identical so
/// syncing does not trigger redundant AppKit frame-change work.
const SAME: f64 = 0.01;

/// Syncs the desktop webview's frame now, and watches the window for future
/// resizes and transitions. Watching starts once, however often the window is
/// hidden and reopened.
pub fn watch(window: &WebviewWindow) -> Result<(), String> {
    static WATCHING: AtomicBool = AtomicBool::new(false);

    sync_frame(window)?;
    if WATCHING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }

    let handle = window.ns_window().map_err(|error| error.to_string())?;
    let ns_window: &AnyObject = unsafe { &*handle.cast::<AnyObject>() };
    let center = NSNotificationCenter::defaultCenter();

    // Live resize fires `NSWindowDidResizeNotification` on every mouse step;
    // only reconcile the frame synchronously during a drag and defer the
    // follow-up WebKit layout kick until the drag ends (or when the resize is
    // discrete, such as maximize/zoom/tiling).
    let resize_target = window.clone();
    let resize_block = block2::RcBlock::new(move |_: core::ptr::NonNull<NSNotification>| {
        let _ = sync_frame(&resize_target);
        if !in_live_resize(&resize_target) {
            schedule_settled_sync(resize_target.clone());
        }
    });
    let resize_token = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(NSWindowDidResizeNotification),
            Some(ns_window),
            None,
            &resize_block,
        )
    };
    core::mem::forget(resize_token);

    let settled_events = unsafe {
        [
            NSWindowDidEndLiveResizeNotification,
            NSWindowDidEnterFullScreenNotification,
            NSWindowDidExitFullScreenNotification,
            NSWindowDidDeminiaturizeNotification,
            NSWindowDidChangeScreenNotification,
        ]
    };
    for notification in settled_events {
        let target = window.clone();
        let block = block2::RcBlock::new(move |_: core::ptr::NonNull<NSNotification>| {
            let _ = sync_frame(&target);
            schedule_settled_sync(target.clone());
        });
        let token = unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(notification),
                Some(ns_window),
                None,
                &block,
            )
        };
        // The desktop window lives for the app's lifetime; dropping the token
        // would unregister the observer immediately.
        core::mem::forget(token);
    }

    Ok(())
}

fn in_live_resize(window: &WebviewWindow) -> bool {
    let Ok(handle) = window.ns_window() else {
        return false;
    };
    let ns_window: &NSWindow = unsafe { &*handle.cast::<NSWindow>() };
    ns_window.inLiveResize()
}

/// Schedules a final frame reconciliation and WebKit layout pass on the next
/// turn of the main queue, after AppKit finishes its transition layout.
fn schedule_settled_sync(window: WebviewWindow) {
    let block = block2::RcBlock::new(move || {
        let _ = sync_frame(&window);
        if let Ok(handle) = window.ns_window() {
            let ns_window: &NSWindow = unsafe { &*handle.cast::<NSWindow>() };
            if let Some(content) = ns_window.contentView() {
                if let Some(webview) = viewport::webview_in(&content) {
                    webview.layoutSubtreeIfNeeded();
                }
            }
        }
        let _ = window.eval("window.dispatchEvent(new Event('resize'));");
    });
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) };
}

fn sync_frame(window: &WebviewWindow) -> Result<(), String> {
    let handle = window.ns_window().map_err(|error| error.to_string())?;
    let ns_window: &NSWindow = unsafe { &*handle.cast::<NSWindow>() };
    let Some(content) = ns_window.contentView() else {
        return Err(String::from("the window has no content view"));
    };
    let Some(webview) = viewport::webview_in(&content) else {
        return Err(String::from("no webview under the window's content view"));
    };

    let target: NSRect = content.bounds();
    let current: NSRect = webview.frame();
    if frame_drifted(rect_tuple(current), rect_tuple(target)) {
        webview.setFrame(target);
    }
    webview.setNeedsLayout(true);
    webview.setNeedsDisplay(true);
    Ok(())
}

fn rect_tuple(rect: NSRect) -> (f64, f64, f64, f64) {
    (
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    )
}

/// Whether `current` differs from `target` by more than [`SAME`] on any axis.
fn frame_drifted(current: (f64, f64, f64, f64), target: (f64, f64, f64, f64)) -> bool {
    (current.0 - target.0).abs() > SAME
        || (current.1 - target.1).abs() > SAME
        || (current.2 - target.2).abs() > SAME
        || (current.3 - target.3).abs() > SAME
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_or_subpixel_frames_are_not_considered_drifted() {
        assert!(!frame_drifted(
            (0.0, 0.0, 1100.0, 760.0),
            (0.0, 0.0, 1100.0, 760.0)
        ));
        assert!(!frame_drifted(
            (0.0, 0.0, 1100.0, 760.0),
            (0.005, 0.0, 1100.005, 760.0)
        ));
    }

    #[test]
    fn origin_or_size_mismatch_is_detected_as_drifted() {
        assert!(frame_drifted(
            (0.0, 0.0, 1100.0, 760.0),
            (0.0, 0.0, 1440.0, 900.0)
        ));
        assert!(frame_drifted(
            (0.0, 0.0, 1440.0, 900.0),
            (0.0, 0.0, 1100.0, 760.0)
        ));
        assert!(frame_drifted(
            (1.0, 0.0, 1100.0, 760.0),
            (0.0, 0.0, 1100.0, 760.0)
        ));
    }
}
