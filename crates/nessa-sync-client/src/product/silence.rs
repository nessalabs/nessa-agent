#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Cadence {
    step_ms: u64,
    before_ask: u64,
    for_answer: u64,
}

pub(super) const STANDARD: Cadence = Cadence {
    step_ms: 5_000,
    before_ask: 4,
    for_answer: 3,
};
pub(super) const DIRECT: Cadence = Cadence {
    step_ms: 200,
    before_ask: 3,
    for_answer: 5,
};
const UPLOAD_BYTES_PER_MS: u64 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quiet {
    Wait,
    Ask,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Silence {
    cadence: Cadence,
    step_ends_ms: u64,
    quiet_steps: u64,
    asked: bool,
}
impl Silence {
    pub(super) fn new(now_ms: u64, cadence: Cadence) -> Self {
        Self {
            cadence,
            step_ends_ms: now_ms.saturating_add(cadence.step_ms),
            quiet_steps: 0,
            asked: false,
        }
    }

    pub(super) fn path_changed(&mut self, now_ms: u64) {
        if !self.asked {
            self.quiet_steps = self.cadence.before_ask - 1;
            self.step_ends_ms = now_ms;
        }
    }

    pub(super) fn wait_ms(self, now_ms: u64, longest_ms: u64) -> u64 {
        self.step_ends_ms
            .saturating_sub(now_ms)
            .clamp(1, longest_ms.max(1))
    }

    pub(super) fn at(self, now_ms: u64, undelivered_bytes: u64) -> (Self, Quiet) {
        if now_ms < self.step_ends_ms {
            return (self, Quiet::Wait);
        }
        let next = Self {
            cadence: self.cadence,
            step_ends_ms: now_ms.saturating_add(self.cadence.step_ms),
            quiet_steps: self.quiet_steps.saturating_add(1),
            asked: self.asked,
        };
        if !next.asked && next.quiet_steps >= self.cadence.before_ask {
            let asked = Self {
                quiet_steps: 0,
                asked: true,
                ..next
            };
            return (asked, Quiet::Ask);
        }
        let patience = self.cadence.for_answer
            + undelivered_bytes / (UPLOAD_BYTES_PER_MS * self.cadence.step_ms);
        if next.asked && next.quiet_steps >= patience {
            return (next, Quiet::Gone);
        }
        (next, Quiet::Wait)
    }
}

#[cfg(test)]
#[path = "../../tests/product/heartbeat.rs"]
mod tests;
