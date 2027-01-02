use std::time::{Duration, Instant};

const ASK_EVERY: Duration = Duration::from_secs(5);
const ANSWER_WITHIN: Duration = Duration::from_secs(30);
const LONGEST_STEP: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    Well,
    Ask,
    Silent,
}

pub(super) struct Watch {
    pub(super) ask_every: Duration,
    pub(super) answer_within: Duration,
    owed: bool,
    quiet: Duration,
    looked: Option<Instant>,
}

impl Watch {
    pub(super) fn new() -> Self {
        Self {
            ask_every: ASK_EVERY,
            answer_within: ANSWER_WITHIN,
            owed: true,
            quiet: Duration::ZERO,
            looked: None,
        }
    }

    pub(super) fn linked(&mut self) {
        self.owed = true;
        self.quiet = Duration::ZERO;
        self.looked = None;
    }

    pub(super) fn answered(&mut self) {
        self.owed = false;
        self.quiet = Duration::ZERO;
    }

    pub(super) fn look(&mut self, now: Instant, reading: bool) -> Look {
        let step = self
            .looked
            .replace(now)
            .map_or(Duration::ZERO, |before| {
                now.saturating_duration_since(before)
            })
            .min(LONGEST_STEP);
        if !reading {
            return Look::Well;
        }
        self.quiet += step;
        if self.owed {
            if self.quiet >= self.answer_within {
                return Look::Silent;
            }
        } else if self.quiet >= self.ask_every {
            self.owed = true;
            self.quiet = Duration::ZERO;
            return Look::Ask;
        }
        Look::Well
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_timer::clock;

    fn look_for(
        watch: &mut Watch,
        from: Instant,
        seconds: u64,
        reading: bool,
    ) -> (Instant, Vec<Look>) {
        let mut now = from;
        let mut seen = Vec::new();
        for _ in 0..seconds {
            now += Duration::from_secs(1);
            let look = watch.look(now, reading);
            if look != Look::Well {
                seen.push(look);
            }
        }
        (now, seen)
    }

    #[test]
    fn a_helper_that_answers_is_asked_again_and_never_called_silent() {
        let mut watch = Watch::new();
        let mut now = clock::os::now();
        watch.look(now, true);
        watch.answered();
        for _ in 0..20 {
            let (after, seen) = look_for(&mut watch, now, 5, true);
            assert_eq!(seen, vec![Look::Ask]);
            watch.answered();
            now = after;
        }
    }

    #[test]
    fn a_link_that_never_says_ready_is_silent_after_the_limit() {
        let mut watch = Watch::new();
        watch.linked();
        let now = clock::os::now();
        watch.look(now, true);
        let (now, seen) = look_for(&mut watch, now, 29, true);
        assert!(seen.is_empty());
        let (_, seen) = look_for(&mut watch, now, 1, true);
        assert_eq!(seen, vec![Look::Silent]);
    }

    #[test]
    fn a_server_that_slept_does_not_blame_the_helper() {
        let mut watch = Watch::new();
        let now = clock::os::now();
        watch.look(now, true);
        assert_eq!(
            watch.look(now + Duration::from_secs(3600), true),
            Look::Well
        );
    }

    #[test]
    fn time_the_server_spends_on_a_frame_does_not_count() {
        let mut watch = Watch::new();
        let now = clock::os::now();
        watch.look(now, false);
        let (_, seen) = look_for(&mut watch, now, 600, false);
        assert!(seen.is_empty());
    }
}
