use std::time::Duration;

pub const FIRST_WAIT: Duration = Duration::from_secs(2);
pub const LONGEST_WAIT: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Waits {
    failed: u32,
}

impl Waits {
    pub fn failed(&mut self) -> Duration {
        let wait = wait_after(self.failed);
        self.failed = self.failed.saturating_add(1);
        wait
    }

    pub fn went_well(&mut self) {
        self.failed = 0;
    }
}

pub fn wait_after(failed: u32) -> Duration {
    let doubled = 1u32.checked_shl(failed).unwrap_or(u32::MAX);
    FIRST_WAIT.saturating_mul(doubled).min(LONGEST_WAIT)
}
