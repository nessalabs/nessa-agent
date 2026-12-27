use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSWindowDidEndLiveResizeNotification, NSWindowWillStartLiveResizeNotification,
};
use objc2_foundation::NSNotificationCenter;
use tauri::Emitter;

use crate::host;

pub fn watch(window: &tauri::WebviewWindow) -> Result<(), String> {
    let handle = window.ns_window().map_err(|error| error.to_string())?;
    let ns_window: &AnyObject = unsafe { &*handle.cast::<AnyObject>() };
    let center = NSNotificationCenter::defaultCenter();

    for (notification, event) in [
        (
            unsafe { NSWindowWillStartLiveResizeNotification },
            host::RESIZE_STARTED,
        ),
        (
            unsafe { NSWindowDidEndLiveResizeNotification },
            host::RESIZE_ENDED,
        ),
    ] {
        let target = window.clone();
        let block = block2::RcBlock::new(
            move |_: core::ptr::NonNull<objc2_foundation::NSNotification>| {
                let _ = target.emit(event, ());
            },
        );
        let token = unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(notification),
                Some(ns_window),
                None,
                &block,
            )
        };
        core::mem::forget(token);
    }

    Ok(())
}
