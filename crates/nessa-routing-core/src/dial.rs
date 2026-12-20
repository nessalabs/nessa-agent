#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinnedDialRoute {
    Refused,
    DirectOnly,
    RelayOnly,
    RaceDirectThenRelay,
}

pub const fn select_pinned_route(has_direct: bool, has_relay: bool) -> PinnedDialRoute {
    match (has_direct, has_relay) {
        (false, false) => PinnedDialRoute::Refused,
        (true, false) => PinnedDialRoute::DirectOnly,
        (false, true) => PinnedDialRoute::RelayOnly,
        (true, true) => PinnedDialRoute::RaceDirectThenRelay,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialLeg {
    Direct,
    Relay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialFailureSource {
    Relay,
    Direct,
    TimedOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialRaceError {
    TimeOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialAction {
    Aborted,
    StartRelay { remaining_ms: u64 },
    Wait { wait_ms: u64 },
    Failed(DialFailureSource),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialRace {
    deadline_ms: u64,
    relay_at_ms: u64,
    running: u8,
    relay_pending: bool,
    direct_failed: bool,
    relay_failed: bool,
}

impl DialRace {
    pub fn new(
        started_ms: u64,
        timeout_ms: u64,
        head_start_ms: u64,
        has_direct: bool,
    ) -> Result<Self, DialRaceError> {
        let deadline_ms = started_ms
            .checked_add(timeout_ms)
            .ok_or(DialRaceError::TimeOverflow)?;
        let (running, relay_at_ms) = if has_direct {
            let capped_head_start = if head_start_ms < timeout_ms {
                head_start_ms
            } else {
                timeout_ms
            };
            (1, started_ms + capped_head_start)
        } else {
            (0, started_ms)
        };
        Ok(Self {
            deadline_ms,
            relay_at_ms,
            running,
            relay_pending: true,
            direct_failed: false,
            relay_failed: false,
        })
    }

    pub const fn deadline_ms(&self) -> u64 {
        self.deadline_ms
    }

    pub const fn relay_at_ms(&self) -> u64 {
        self.relay_at_ms
    }

    pub const fn running_legs(&self) -> u8 {
        self.running
    }

    pub const fn relay_pending(&self) -> bool {
        self.relay_pending
    }

    pub const fn failure_source(&self) -> DialFailureSource {
        if self.relay_failed {
            DialFailureSource::Relay
        } else if self.direct_failed {
            DialFailureSource::Direct
        } else {
            DialFailureSource::TimedOut
        }
    }

    pub fn poll(&mut self, now_ms: u64, stopped: bool, stop_slice_ms: u64) -> DialAction {
        if stopped {
            return DialAction::Aborted;
        }
        if now_ms >= self.deadline_ms {
            return DialAction::Failed(self.failure_source());
        }
        if self.relay_pending && now_ms >= self.relay_at_ms {
            self.relay_pending = false;
            self.running = self.running.saturating_add(1);
            return DialAction::StartRelay {
                remaining_ms: self.deadline_ms - now_ms,
            };
        }
        let slice_wake = now_ms.saturating_add(stop_slice_ms);
        let mut wake = self.deadline_ms.min(slice_wake);
        if self.relay_pending {
            wake = wake.min(self.relay_at_ms);
        }
        DialAction::Wait {
            wait_ms: wake.saturating_sub(now_ms),
        }
    }

    pub fn on_leg_failed(&mut self, leg: DialLeg, now_ms: u64) -> Option<DialFailureSource> {
        self.running = self.running.saturating_sub(1);
        match leg {
            DialLeg::Direct => {
                self.relay_at_ms = now_ms;
                self.direct_failed = true;
            }
            DialLeg::Relay => {
                self.relay_failed = true;
            }
        }
        if self.running == 0 && !self.relay_pending {
            Some(self.failure_source())
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_route_priority_covers_all_combinations() {
        assert_eq!(select_pinned_route(false, false), PinnedDialRoute::Refused);
        assert_eq!(
            select_pinned_route(true, false),
            PinnedDialRoute::DirectOnly
        );
        assert_eq!(select_pinned_route(false, true), PinnedDialRoute::RelayOnly);
        assert_eq!(
            select_pinned_route(true, true),
            PinnedDialRoute::RaceDirectThenRelay
        );
    }

    #[test]
    fn direct_failure_triggers_relay_before_head_start() {
        let mut race = DialRace::new(1_000, 10_000, 5_000, true).unwrap();
        assert_eq!(
            race.poll(1_000, false, 100),
            DialAction::Wait { wait_ms: 100 }
        );
        assert_eq!(race.on_leg_failed(DialLeg::Direct, 1_050), None);
        assert_eq!(
            race.poll(1_050, false, 100),
            DialAction::StartRelay {
                remaining_ms: 9_950
            }
        );
        assert_eq!(
            race.on_leg_failed(DialLeg::Relay, 1_100),
            Some(DialFailureSource::Relay)
        );
    }

    #[test]
    fn overflow_on_deadline_is_rejected() {
        assert_eq!(
            DialRace::new(u64::MAX, 1, 100, true),
            Err(DialRaceError::TimeOverflow)
        );
    }
}
