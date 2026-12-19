use std::time::Duration;

use crate::permission_grant::application::Scheduler;

pub(crate) struct ThreadScheduler;

impl Scheduler for ThreadScheduler {
    fn every(&self, period: Duration, task: Box<dyn Fn() -> bool + Send + Sync>) {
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
