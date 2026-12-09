//! Placing and revealing the first-run setup window on macOS.
//!
//! Setup is its own centered, borderless window rather than a screen-covering
//! takeover: everything outside its rounded card stays clickable and the card
//! itself can be dragged anywhere on screen.

use objc2_app_kit::{NSApplication, NSWindow, NSWindowCollectionBehavior};
use objc2_foundation::{MainThreadMarker, NSPoint};
use tauri::WebviewWindow;

/// Center the setup window on the active screen's visible frame without
/// showing it yet.
///
/// The window stays hidden until its own page finishes its first rendered
/// frame and calls [`reveal`], so nothing flashes unpainted at launch.
pub fn place(window: &WebviewWindow) {
    let handle = match window.ns_window() {
        Ok(handle) => handle,
        Err(error) => {
            eprintln!("[nessa] could not place setup window: {error}");
            return;
        }
    };
    // Runs on the main thread during setup; the live WebviewWindow owns this
    // NSWindow, so it is only borrowed for this configuration.
    let native = unsafe { &*handle.cast::<NSWindow>() };

    native.setLevel(0);
    if let Some(screen) = native.screen() {
        let visible = screen.visibleFrame();
        let frame = native.frame();
        let origin = NSPoint::new(
            visible.origin.x + (visible.size.width - frame.size.width) * 0.5,
            visible.origin.y + (visible.size.height - frame.size.height) * 0.5,
        );
        native.setFrameOrigin(origin);
    }
    native.setCollectionBehavior(
        native.collectionBehavior() | NSWindowCollectionBehavior::MoveToActiveSpace,
    );
}

/// Bring the setup window to the front and make it the key window.
pub fn reveal(window: &WebviewWindow) {
    let handle = match window.ns_window() {
        Ok(handle) => handle,
        Err(error) => {
            eprintln!("[nessa] could not bring setup to the front: {error}");
            return;
        }
    };
    let native = unsafe { &*handle.cast::<NSWindow>() };

    if let Some(marker) = MainThreadMarker::new() {
        NSApplication::sharedApplication(marker).activate();
    }
    native.makeKeyAndOrderFront(None);
}

/// Keep the floating panel at its standard floating window level.
///
/// Setup now sits at normal window level instead of above the menu bar, so the
/// floating panel (`NSFloatingWindowLevel` = 3) already renders above it
/// without needing to rise above the menu bar.
pub fn set_above_overlay(window: &WebviewWindow, _above: bool) {
    let handle = match window.ns_window() {
        Ok(handle) => handle,
        Err(error) => {
            eprintln!("[nessa] could not restack the panel: {error}");
            return;
        }
    };
    let native = unsafe { &*handle.cast::<NSWindow>() };
    native.setLevel(3);
}
