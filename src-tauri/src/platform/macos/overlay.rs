use objc2_app_kit::{
    NSApplication, NSFloatingWindowLevel, NSNormalWindowLevel, NSWindow, NSWindowCollectionBehavior,
};
use objc2_foundation::{MainThreadMarker, NSPoint};
use tauri::WebviewWindow;

pub fn place(window: &WebviewWindow) {
    let handle = match window.ns_window() {
        Ok(handle) => handle,
        Err(error) => {
            crate::host_log::warn(format!("could not place setup window: {error}"));
            return;
        }
    };
    let Some(native) = (unsafe { handle.cast::<NSWindow>().as_ref() }) else {
        return;
    };

    native.setLevel(if native.isKeyWindow() {
        NSNormalWindowLevel
    } else {
        NSFloatingWindowLevel
    });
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

pub fn reveal(window: &WebviewWindow) {
    let handle = match window.ns_window() {
        Ok(handle) => handle,
        Err(error) => {
            crate::host_log::warn(format!("could not bring setup to the front: {error}"));
            return;
        }
    };
    let Some(native) = (unsafe { handle.cast::<NSWindow>().as_ref() }) else {
        return;
    };

    if let Some(marker) = MainThreadMarker::new() {
        NSApplication::sharedApplication(marker).activate();
    }
    native.makeKeyAndOrderFront(None);
    native.orderFrontRegardless();
}

pub fn settle(window: &WebviewWindow) {
    let Ok(handle) = window.ns_window() else {
        return;
    };
    let Some(native) = (unsafe { handle.cast::<NSWindow>().as_ref() }) else {
        return;
    };
    native.setLevel(NSNormalWindowLevel);
}

pub fn set_above_overlay(window: &WebviewWindow, _above: bool) {
    let handle = match window.ns_window() {
        Ok(handle) => handle,
        Err(error) => {
            crate::host_log::warn(format!("could not restack the panel: {error}"));
            return;
        }
    };
    let Some(native) = (unsafe { handle.cast::<NSWindow>().as_ref() }) else {
        return;
    };
    native.setLevel(NSFloatingWindowLevel);
}
