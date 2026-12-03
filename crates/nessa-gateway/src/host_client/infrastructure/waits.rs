//! [`Waits`] on the one clock: a bounded number of fixed intervals.
use crate::host_client::application::Waits;
use std::cell::Cell;
use std::time::Duration;

pub struct ClockWaits {
    pub interval: Duration,
    pub left: Cell<u32>,
}

impl Waits for ClockWaits {
    fn wait(&self) -> bool {
        let left = self.left.get();
        if left == 0 {
            return false;
        }
        self.left.set(left - 1);
        nessa_timer::clock::os::sleep(self.interval);
        true
    }
}
