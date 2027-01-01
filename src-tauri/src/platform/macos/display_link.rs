use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::NSScreen;
use objc2_foundation::{NSObject, NSRunLoopCommonModes};
use tauri::AppHandle;

type FrameTask = Box<dyn FnMut() -> bool + Send>;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NessaFrameTarget"]
    #[ivars = RefCell<FrameTask>]
    struct FrameTarget;

    impl FrameTarget {
        #[unsafe(method(frame:))]
        fn frame(&self, link: &AnyObject) {
            let Ok(mut task) = self.ivars().try_borrow_mut() else {
                return;
            };
            if !task() {
                let _: () = unsafe { msg_send![link, invalidate] };
            }
        }
    }
);

fn link(marker: MainThreadMarker, task: FrameTask) -> Option<()> {
    let screen = NSScreen::mainScreen(marker)?;
    let target = FrameTarget::alloc(marker).set_ivars(RefCell::new(task));
    let target: Retained<FrameTarget> = unsafe { msg_send![super(target), init] };
    let link: Option<Retained<AnyObject>> =
        unsafe { msg_send![&*screen, displayLinkWithTarget: &*target, selector: sel!(frame:)] };
    let link = link?;
    let run_loop: Retained<AnyObject> = unsafe { msg_send![class!(NSRunLoop), mainRunLoop] };
    let _: () =
        unsafe { msg_send![&*link, addToRunLoop: &*run_loop, forMode: NSRunLoopCommonModes] };
    Some(())
}

pub(crate) fn each_frame(app: &AppHandle, task: FrameTask) {
    let linked = app.run_on_main_thread(move || {
        if MainThreadMarker::new()
            .and_then(|marker| link(marker, task))
            .is_none()
        {
            tracing::warn!("no display to keep time with");
        }
    });
    if let Err(error) = linked {
        tracing::warn!(%error, "could not reach the main thread");
    }
}
