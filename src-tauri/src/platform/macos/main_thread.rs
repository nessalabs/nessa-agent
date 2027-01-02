use std::cell::Cell;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2_core_foundation::{kCFRunLoopDefaultMode, CFRunLoop};
use objc2_foundation::MainThreadMarker;
use tauri::AppHandle;

const MAIN_THREAD_WAIT: Duration = Duration::from_secs(2);

pub(crate) fn on_main<T: Send + 'static>(
    app: &AppHandle,
    work: impl FnOnce(MainThreadMarker) -> T + Send + 'static,
) -> Option<T> {
    if let Some(marker) = MainThreadMarker::new() {
        return Some(work(marker));
    }
    let (answer, answered) = mpsc::channel();
    app.run_on_main_thread(move || {
        if let Some(marker) = MainThreadMarker::new() {
            let _ = answer.send(work(marker));
        }
    })
    .ok()?;
    answered.recv_timeout(MAIN_THREAD_WAIT).ok()
}

pub(super) fn after_this_event(work: Box<dyn FnOnce()>) {
    let Some(run_loop) = CFRunLoop::main().filter(|_| MainThreadMarker::new().is_some()) else {
        tracing::warn!(target: "nessa.browser", "work for the main thread came from another one");
        return;
    };
    let work = Cell::new(Some(work));
    let block = RcBlock::new(move || {
        if let Some(work) = work.take() {
            work();
        }
    });
    unsafe {
        run_loop.perform_block(
            kCFRunLoopDefaultMode.map(|mode| mode.as_ref()),
            Some(&block),
        );
    }
    run_loop.wake_up();
}

pub(crate) fn primary_height(marker: MainThreadMarker) -> Option<f64> {
    objc2_app_kit::NSScreen::screens(marker)
        .firstObject()
        .map(|screen| screen.frame().size.height)
}
