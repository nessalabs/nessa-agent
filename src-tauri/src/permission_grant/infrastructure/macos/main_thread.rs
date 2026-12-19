use std::sync::mpsc;
use std::time::Duration;

use objc2_foundation::MainThreadMarker;
use tauri::AppHandle;

const MAIN_THREAD_WAIT: Duration = Duration::from_secs(2);

pub(super) fn on_main<T: Send + 'static>(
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

pub(super) fn primary_height(marker: MainThreadMarker) -> Option<f64> {
    objc2_app_kit::NSScreen::screens(marker)
        .firstObject()
        .map(|screen| screen.frame().size.height)
}
