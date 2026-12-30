use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObjectProtocol};
use objc2::{define_class, msg_send, sel, ClassType, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSPanel, NSResponder, NSWindow, NSWindowStyleMask};
use objc2_foundation::NSObject;
use tauri::WebviewWindow;

define_class!(
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NessaQuietPanel"]
    struct QuietPanel;

    impl QuietPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            false
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            false
        }
    }
);

pub(super) fn take_clicks_quietly(window: &WebviewWindow) -> Result<(), String> {
    MainThreadMarker::new().ok_or("a window is only changed on the main thread")?;
    let handle = window.ns_window().map_err(|error| error.to_string())?;
    let native: Retained<NSWindow> =
        unsafe { Retained::retain(handle.cast()) }.ok_or("the window is gone")?;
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
