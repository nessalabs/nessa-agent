use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{
    class, define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly, Message,
};
use objc2_app_kit::NSWindow;
use objc2_foundation::{NSObject, NSRunLoopCommonModes};
use tauri::{AppHandle, Manager};

use super::main_thread::on_main;

type FrameTask = Box<dyn FnMut() -> bool + Send>;

thread_local! {
    static RUNNING: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "NessaFrameTarget"]
    #[ivars = RefCell<FrameTask>]
    struct FrameTarget;

    impl FrameTarget {
        #[unsafe(method(frame:))]
        fn frame(&self, link: &AnyObject) {
            let _kept = self.retain();
            let goes_on = match self.ivars().try_borrow_mut() {
                Ok(mut task) => task(),
                Err(_) => true,
            };
            if !goes_on {
                let _: () = unsafe { msg_send![link, invalidate] };
            }
        }
    }
);

fn link(app: &AppHandle, label: &str, mut task: FrameTask, marker: MainThreadMarker) -> Option<()> {
    if !task() {
        return Some(());
    }
    let handle = app.get_webview_window(label)?.ns_window().ok()?;
    let window = unsafe { handle.cast::<NSWindow>().as_ref() }?;
    let target = FrameTarget::alloc(marker).set_ivars(RefCell::new(task));
    let target: Retained<FrameTarget> = unsafe { msg_send![super(target), init] };
    let link: Option<Retained<AnyObject>> =
        unsafe { msg_send![window, displayLinkWithTarget: &*target, selector: sel!(frame:)] };
    let link = link?;
    let run_loop: Retained<AnyObject> = unsafe { msg_send![class!(NSRunLoop), mainRunLoop] };
    stop_frames();
    let _: () =
        unsafe { msg_send![&*link, addToRunLoop: &*run_loop, forMode: NSRunLoopCommonModes] };
    RUNNING.with(|running| running.replace(Some(link)));
    Some(())
}

pub(crate) fn stop_frames() {
    if let Some(link) = RUNNING.with(RefCell::take) {
        let _: () = unsafe { msg_send![&*link, invalidate] };
    }
}

pub(crate) fn each_frame(app: &AppHandle, label: &'static str, task: FrameTask) {
    let owner = app.clone();
    let linked = on_main(app, move |marker| link(&owner, label, task, marker));
    if linked.flatten().is_none() {
        tracing::warn!(label, "no display link for this window");
    }
}
