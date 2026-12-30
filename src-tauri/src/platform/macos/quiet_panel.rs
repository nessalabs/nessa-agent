use std::sync::atomic::{AtomicBool, Ordering};

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObjectProtocol};
use objc2::{define_class, msg_send, sel, ClassType, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSPanel, NSResponder, NSWindow, NSWindowStyleMask};
use objc2_foundation::NSObject;
use tauri::WebviewWindow;

static TAKES_KEYS: AtomicBool = AtomicBool::new(false);

define_class!(
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NessaQuietPanel"]
    struct QuietPanel;

    impl QuietPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            person_types_here()
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            false
        }
    }
);

pub(crate) fn person_types_here() -> bool {
    TAKES_KEYS.load(Ordering::SeqCst)
}

fn native(window: &WebviewWindow) -> Result<Retained<NSWindow>, String> {
    MainThreadMarker::new().ok_or("a window is only changed on the main thread")?;
    let handle = window.ns_window().map_err(|error| error.to_string())?;
    unsafe { Retained::retain(handle.cast()) }.ok_or_else(|| "the window is gone".into())
}

pub(super) fn take_keys(window: &WebviewWindow) -> Result<(), String> {
    let native = native(window)?;
    TAKES_KEYS.store(true, Ordering::SeqCst);
    native.makeKeyWindow();
    Ok(())
}

pub(super) fn has_keys(window: &WebviewWindow) -> bool {
    native(window).is_ok_and(|native| native.isKeyWindow())
}

pub(super) fn give_back_keys(window: &WebviewWindow) -> Result<(), String> {
    TAKES_KEYS.store(false, Ordering::SeqCst);
    let native = native(window)?;
    if native.isKeyWindow() {
        native.orderOut(None);
        native.orderFrontRegardless();
    }
    Ok(())
}

pub(super) fn take_clicks_quietly(window: &WebviewWindow) -> Result<(), String> {
    let native = native(window)?;
    let object: &AnyObject = native.as_ref();
    let quiet: &AnyClass = QuietPanel::class();
    let fits = quiet.instance_size() == NSWindow::class().instance_size()
        && quiet.instance_size() <= object.class().instance_size();
    if !fits {
        return Err("this macOS lays out its panels in another way".into());
    }
    unsafe { AnyObject::set_class(object, quiet) };
    native.setStyleMask(native.styleMask() | NSWindowStyleMask::NonactivatingPanel);
    if native.respondsToSelector(sel!(_setPreventsActivation:)) {
        let _: () = unsafe { msg_send![&*native, _setPreventsActivation: true] };
    }
    native.setHidesOnDeactivate(false);
    Ok(())
}
