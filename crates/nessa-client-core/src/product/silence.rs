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
mod tests {
    use super::{Quiet, Silence, DIRECT, STANDARD};

    fn told(silence: &mut Silence, now_ms: u64, undelivered: u64) -> Quiet {
        let (next, quiet) = silence.at(now_ms, undelivered);
        *silence = next;
        quiet
    }

    fn asked_at(now_ms: u64) -> Silence {
        let mut silence = Silence::new(now_ms - 4 * STANDARD.step_ms, STANDARD);
        for step in 1..4 {
            let at = now_ms - (4 - step) * STANDARD.step_ms;
            assert_eq!(told(&mut silence, at, 0), Quiet::Wait);
        }
        assert_eq!(told(&mut silence, now_ms, 0), Quiet::Ask);
        silence
    }

    #[test]
    fn spec_call_012_gone_gateway_is_asked_first() {
        let mut silence = asked_at(20_000);
        let answers =
            [25_000, 29_999, 30_000, 34_999, 35_000].map(|now_ms| told(&mut silence, now_ms, 0));
        assert_eq!(
            answers,
            [
                Quiet::Wait,
                Quiet::Wait,
                Quiet::Wait,
                Quiet::Wait,
                Quiet::Gone
            ]
        );
    }

    #[test]
    fn spec_call_012_slept() {
        let mut silence = asked_at(20_000);
        let woke = 3_600_000;
        assert_eq!(told(&mut silence, woke, 0), Quiet::Wait);
        assert_eq!(told(&mut silence, woke + 5_000, 0), Quiet::Wait);
        assert_eq!(told(&mut silence, woke + 9_999, 0), Quiet::Wait);
        assert_eq!(told(&mut silence, woke + 10_000, 0), Quiet::Gone);
    }

    #[test]
    fn spec_call_012_long_upload() {
        let mut silence = asked_at(20_000);
        let upload = 400_000;
        for step in 1..13 {
            assert_eq!(
                told(&mut silence, 20_000 + step * STANDARD.step_ms, upload),
                Quiet::Wait
            );
        }
        assert_eq!(told(&mut silence, 85_000, upload), Quiet::Gone);
    }

    #[test]
    fn fast_direct_heartbeat() {
        let mut silent = Silence::new(0, DIRECT);
        for now in [200, 400] {
            assert_eq!(told(&mut silent, now, 0), Quiet::Wait);
        }
        assert_eq!(told(&mut silent, 600, 0), Quiet::Ask);
        let mut upload = silent;
        for now in (800..1600).step_by(200) {
            silent.path_changed(now);
            assert_eq!(told(&mut silent, now, 0), Quiet::Wait);
            assert_eq!(told(&mut upload, now, 8_000), Quiet::Wait);
        }
        assert_eq!(told(&mut silent, 1600, 0), Quiet::Gone);
        for now in (1600..2600).step_by(200) {
            assert_eq!(told(&mut upload, now, 8_000), Quiet::Wait);
        }
        assert_eq!(told(&mut upload, 2600, 8_000), Quiet::Gone);

        let mut changed = Silence::new(0, DIRECT);
        changed.path_changed(1);
        assert_eq!(told(&mut changed, 1, 0), Quiet::Ask);
        assert_eq!(told(&mut changed, 60_000, 0), Quiet::Wait);
    }
}
