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
    let mut width = bounds.size.width;
    let mut height = bounds.size.height;
    if let Some(monitor) = current_monitor(window)? {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        width = width.max(f64::from(area.size.width) / scale);
        height = height.max(f64::from(area.size.height) / scale);
    }

    let flipped = content.isFlipped();
    let origin = NSPoint::new(
        bounds.size.width - width,
        if flipped {
            bounds.size.height - height
        } else {
            0.0
        },
    );
    let mask = NSAutoresizingMaskOptions::ViewMinXMargin
        | if flipped {
            NSAutoresizingMaskOptions::ViewMinYMargin
        } else {
            NSAutoresizingMaskOptions::ViewMaxYMargin
        };

    webview.setAutoresizingMask(mask);
    webview.setFrame(NSRect::new(origin, NSSize::new(width, height)));

    use tauri::Emitter;
    if let Some(size) = size_of(&content) {
        let _ = window.emit(host::PANEL_SIZED, size);
    }

    Ok(())
}

pub fn watch(window: &tauri::WebviewWindow) -> Result<(), String> {
    use objc2::runtime::AnyObject;
    use objc2_app_kit::NSWindowDidResizeNotification;
    use objc2_foundation::NSNotificationCenter;

    let handle = window.ns_window().map_err(|error| error.to_string())?;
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

            use tauri::Emitter;
            if let Some(size) = size_of(&content) {
                let _ = target.emit(host::PANEL_SIZED, size);
            }

            let stage = webview.frame().size;
            let window = content.bounds().size;
            if window.width <= stage.width && window.height <= stage.height {
                return;
            }

            if let Err(error) = fit(&target) {
                crate::host_log::warn(format!("could not re-fit the panel's viewport: {error}"));
            }
        },
    );

    let token = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWindowDidResizeNotification),
            Some(ns_window),
            None,
            &block,
        )
    };
    core::mem::forget(token);

    Ok(())
}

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
