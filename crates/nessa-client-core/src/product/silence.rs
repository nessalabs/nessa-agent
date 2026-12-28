pub(super) const SILENCE_STEP_MS: u64 = 5_000;
const QUIET_STEPS_BEFORE_ASKING: u64 = 4;
const QUIET_STEPS_FOR_AN_ANSWER: u64 = 3;
const SLOWEST_BYTES_PER_STEP: u64 = 40_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quiet {
    Wait,
    Ask,
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Silence {
    step_ends_ms: u64,
    quiet_steps: u64,
    asked: bool,
}
impl Silence {
    pub(super) fn from(now_ms: u64) -> Self {
        Self {
            step_ends_ms: now_ms.saturating_add(SILENCE_STEP_MS),
            quiet_steps: 0,
            asked: false,
        }
    }

    pub(super) fn at(self, now_ms: u64, undelivered_bytes: u64) -> (Self, Quiet) {
        if now_ms < self.step_ends_ms {
            return (self, Quiet::Wait);
        }
        let next = Self {
            step_ends_ms: now_ms.saturating_add(SILENCE_STEP_MS),
            quiet_steps: self.quiet_steps.saturating_add(1),
            asked: self.asked,
        };
        if !next.asked && next.quiet_steps >= QUIET_STEPS_BEFORE_ASKING {
            let asked = Self {
                quiet_steps: 0,
                asked: true,
                ..next
            };
            return (asked, Quiet::Ask);
        }
        let patience = QUIET_STEPS_FOR_AN_ANSWER + undelivered_bytes / SLOWEST_BYTES_PER_STEP;
        if next.asked && next.quiet_steps >= patience {
            return (next, Quiet::Gone);
        }
        (next, Quiet::Wait)
    }
}

#[cfg(test)]
mod tests {
    use super::{Quiet, Silence, SILENCE_STEP_MS};

    fn told(silence: &mut Silence, now_ms: u64, undelivered: u64) -> Quiet {
        let (next, quiet) = silence.at(now_ms, undelivered);
        *silence = next;
        quiet
    }

    fn asked_at(now_ms: u64) -> Silence {
        let mut silence = Silence::from(now_ms - 4 * SILENCE_STEP_MS);
        for step in 1..4 {
            let at = now_ms - (4 - step) * SILENCE_STEP_MS;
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
                told(&mut silence, 20_000 + step * SILENCE_STEP_MS, upload),
                Quiet::Wait
            );
        }
        assert_eq!(told(&mut silence, 85_000, upload), Quiet::Gone);
    }
}
