pub const REST_MS: u64 = 5 * 60 * 1_000;
pub const FIRST_WAIT_MS: u64 = 5_000;
pub const LONGEST_WAIT_MS: u64 = REST_MS;
pub const APPROVAL_WAIT_MS: u64 = 3_000;
pub const LONGEST_ASKED_MS: u64 = 60 * 60 * 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Rested,
    WaitsForApproval,
    LeftWork,
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pace {
    failures: u8,
    starts_at_ms: u64,
}

impl Pace {
    #[cfg(kani)]
    pub(crate) fn any() -> Self {
        Self {
            failures: kani::any(),
            starts_at_ms: kani::any(),
        }
    }

    #[must_use]
    pub fn after(self, ended: Ended, now_ms: u64) -> Self {
        let (failures, wait_ms) = match ended {
            Ended::Rested => (0, REST_MS),
            Ended::WaitsForApproval => (0, APPROVAL_WAIT_MS),
            Ended::LeftWork => (0, FIRST_WAIT_MS),
            Ended::Failed => (self.failures.saturating_add(1), self.next_wait_ms()),
        };
        Self {
            failures,
            starts_at_ms: now_ms.saturating_add(wait_ms),
        }
    }

    #[must_use]
    pub fn wait_ms(self, signalled: bool, now_ms: u64) -> u64 {
        if signalled {
            0
        } else {
            self.starts_at_ms.saturating_sub(now_ms)
        }
    }

    fn next_wait_ms(self) -> u64 {
        if self.failures > 5 {
            LONGEST_WAIT_MS
        } else {
            FIRST_WAIT_MS << self.failures
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ServicePause {
    until_ms: u64,
}

impl ServicePause {
    #[cfg(kani)]
    pub(crate) fn any() -> Self {
        Self {
            until_ms: kani::any(),
        }
    }

    #[must_use]
    pub fn asked(self, ms: u64, now_ms: u64) -> Self {
        let until_ms = now_ms.saturating_add(ms.min(LONGEST_ASKED_MS));
        Self {
            until_ms: self.until_ms.max(until_ms),
        }
    }

    #[must_use]
    pub fn left_ms(self, now_ms: u64) -> u64 {
        self.until_ms.saturating_sub(now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_keyrun_003_each_failure_waits_twice_as_long_up_to_five_minutes() {
        let mut pace = Pace::default();
        let mut waits = Vec::new();
        for _ in 0..9 {
            pace = pace.after(Ended::Failed, 0);
            waits.push(pace.wait_ms(false, 0) / 1_000);
        }
        assert_eq!(waits, [5, 10, 20, 40, 80, 160, 300, 300, 300]);
        let rested = pace.after(Ended::Rested, 0).after(Ended::Failed, 0);
        assert_eq!(rested.wait_ms(false, 0), FIRST_WAIT_MS);
    }
}
