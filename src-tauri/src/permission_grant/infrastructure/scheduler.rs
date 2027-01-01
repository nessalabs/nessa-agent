use std::time::Duration;

use tauri::AppHandle;

use crate::permission_grant::application::Scheduler;

pub(crate) struct AppScheduler {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    app: AppHandle,
}

impl AppScheduler {
    pub(crate) fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl Scheduler for AppScheduler {
    #[cfg(target_os = "macos")]
    fn each_frame(&self, task: Box<dyn FnMut() -> bool + Send>) {
        crate::platform::each_frame(&self.app, task);
    }

    #[cfg(not(target_os = "macos"))]
    fn each_frame(&self, _: Box<dyn FnMut() -> bool + Send>) {}

    fn every(&self, period: Duration, mut task: Box<dyn FnMut() -> bool + Send>) {
        std::thread::spawn(move || loop {
            nessa_timer::clock::os::sleep(period);
            if !task() {
                break;
            }
        });
    }

    fn after(&self, delay: Duration, task: Box<dyn FnOnce() + Send>) {
        std::thread::spawn(move || {
            nessa_timer::clock::os::sleep(delay);
            task();
        });
    }
}
