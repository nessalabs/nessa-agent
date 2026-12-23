pub const SHORTEST_WAIT_MS: u64 = 500;
pub const LONGEST_WAIT_MS: u64 = 8_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patience {
    tries: u8,
    within_ms: u64,
}

impl Patience {
    #[must_use]
    pub const fn new(tries: u8, within_ms: u64) -> Option<Self> {
        if tries == 0 || tries == u8::MAX {
            None
        } else {
            Some(Self { tries, within_ms })
        }
    }

    #[must_use]
    pub const fn with_more_time(self, ms: u64) -> Self {
        Self {
            tries: self.tries,
            within_ms: self.within_ms.saturating_add(ms),
        }
    }

    #[must_use]
    pub const fn tries(self) -> u8 {
        self.tries
    }

    #[must_use]
    pub const fn within_ms(self) -> u64 {
        self.within_ms
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    NeverLeft,
    NoAnswer,
    Unavailable,
    ClockOff,
    SlowDown { after_ms: u64 },
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    NotReached,
    NoAnswer,
    Unavailable,
    ClockOff,
    SlowDown { after_ms: u64 },
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    SetTheClock,
    Wait { ms: u64 },
    Stop(End),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Applied {
    No,
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Call {
    tries: u8,
    clock_set: bool,
    unanswered: bool,
}

impl Call {
    #[cfg(kani)]
    pub(crate) fn any(patience: Patience) -> Self {
        let tries: u8 = kani::any();
        let clock_set: bool = kani::any();
        kani::assume(tries < patience.tries() + u8::from(clock_set));
        Self {
            tries,
            clock_set,
            unanswered: kani::any(),
        }
    }

    #[must_use]
    pub const fn tries(self) -> u8 {
        self.tries
    }

    #[must_use]
    pub const fn applied(self) -> Applied {
        if self.unanswered {
            Applied::Unknown
        } else {
            Applied::No
        }
    }

    #[must_use]
    pub fn after(
        self,
        heard: Heard,
        elapsed_ms: u64,
        chance: u64,
        patience: Patience,
    ) -> (Self, Next) {
        let call = Self {
            tries: self.tries.saturating_add(1),
            clock_set: self.clock_set || heard == Heard::ClockOff,
            unanswered: self.unanswered || matches!(heard, Heard::NoAnswer | Heard::Unavailable),
        };
        let next = match heard {
            Heard::Refused => Next::Stop(End::Refused),
            Heard::ClockOff if self.clock_set => Next::Stop(End::ClockOff),
            Heard::ClockOff => Next::SetTheClock,
            Heard::SlowDown { after_ms } => {
                call.wait_or(after_ms, End::SlowDown { after_ms }, elapsed_ms, patience)
            }
            Heard::NeverLeft => {
                call.wait_or(call.pause_ms(chance), End::NotReached, elapsed_ms, patience)
            }
            Heard::NoAnswer => {
                call.wait_or(call.pause_ms(chance), End::NoAnswer, elapsed_ms, patience)
            }
            Heard::Unavailable => call.wait_or(
                call.pause_ms(chance),
                End::Unavailable,
                elapsed_ms,
                patience,
            ),
        };
        (call, next)
    }

    fn wait_or(self, ms: u64, end: End, elapsed_ms: u64, patience: Patience) -> Next {
        let allowed = patience.tries.saturating_add(u8::from(self.clock_set));
        let left_ms = patience.within_ms.checked_sub(elapsed_ms);
        if self.tries < allowed && left_ms.is_some_and(|left_ms| ms <= left_ms) {
            Next::Wait { ms }
        } else {
            Next::Stop(end)
        }
    }

    fn pause_ms(self, chance: u64) -> u64 {
        let doublings = u32::from(self.tries.saturating_sub(1).min(5));
        let most = ((2 * SHORTEST_WAIT_MS) << doublings).min(LONGEST_WAIT_MS);
        most / 2 + chance % (most / 2 + 1)
    }
}
