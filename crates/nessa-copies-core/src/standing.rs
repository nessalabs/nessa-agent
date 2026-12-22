use std::time::Duration;

pub const REQUEST_REMEMBERED: Duration = Duration::from_secs(6 * 24 * 60 * 60);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    Off,
    Starting,
    On,
    Stopping,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LastStart {
    None,
    Unanswered { asked_at_ms: u64 },
    Answered { run: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Standing {
    pub phase: Phase,
    pub start: LastStart,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StandingStep {
    Rest,
    BecomeOwed,
    Start,
    LearnFromShelf,
    Stop,
    Follow { run: u64 },
}

impl Standing {
    pub const OFF: Self = Self {
        phase: Phase::Off,
        start: LastStart::None,
    };

    pub fn next(&self, signed_in: bool, now_ms: u64) -> StandingStep {
        match (self.phase, signed_in) {
            (Phase::Off, _) | (Phase::Stopping, false) => StandingStep::Rest,
            (Phase::Starting | Phase::On, false) => StandingStep::BecomeOwed,
            (Phase::Starting | Phase::Stopping, true) if self.is_unanswered() => {
                if self.may_repeat(now_ms) {
                    StandingStep::Start
                } else {
                    StandingStep::LearnFromShelf
                }
            }
            (Phase::Stopping, true) => StandingStep::Stop,
            (Phase::Starting | Phase::On, true) => match self.start {
                LastStart::Answered { run } => StandingStep::Follow { run },
                LastStart::None | LastStart::Unanswered { .. } => StandingStep::LearnFromShelf,
            },
        }
    }

    fn is_unanswered(&self) -> bool {
        matches!(self.start, LastStart::Unanswered { .. })
    }

    fn may_repeat(&self, now_ms: u64) -> bool {
        let LastStart::Unanswered { asked_at_ms } = self.start else {
            return false;
        };
        now_ms
            .checked_sub(asked_at_ms)
            .is_some_and(|age| u128::from(age) < REQUEST_REMEMBERED.as_millis())
    }

    pub fn turned_on(self, now_ms: u64) -> Option<Self> {
        (self.phase == Phase::Off).then_some(Self::asking(now_ms))
    }

    fn asking(now_ms: u64) -> Self {
        Self {
            phase: Phase::Starting,
            start: LastStart::Unanswered {
                asked_at_ms: now_ms,
            },
        }
    }

    pub fn turned_off(self) -> Option<Self> {
        matches!(self.phase, Phase::Starting | Phase::On).then_some(Self {
            phase: Phase::Stopping,
            ..self
        })
    }

    pub fn started(self, run: u64) -> Self {
        let phase = match self.phase {
            Phase::Starting => Phase::On,
            other => other,
        };
        Self {
            phase,
            start: LastStart::Answered { run },
        }
    }

    pub fn learned(self, open_run: Option<u64>) -> Self {
        open_run.map_or(Self::OFF, |run| self.started(run))
    }

    pub fn refused(self, open_run: Option<u64>, now_ms: u64) -> Self {
        match (self.phase, self.start, open_run) {
            (Phase::On, LastStart::Answered { run }, Some(open)) if run == open => self,
            (Phase::On, _, Some(_)) => Self::asking(now_ms),
            (Phase::On, _, None) => Self::OFF,
            _ => self,
        }
    }

    pub fn stopped(self) -> Self {
        Self::OFF
    }
}
