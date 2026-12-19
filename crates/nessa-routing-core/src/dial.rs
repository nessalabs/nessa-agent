//! Pure pinned-dial route selection and direct-vs-relay race state transitions.

/// How a pinned dial proceeds given the available direct and relay routes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinnedDialRoute {
    /// Neither a direct address nor a relay route exists; refuse without dialing.
    Refused,
    /// Only a direct address exists; dial it directly without a relay race.
    DirectOnly,
    /// Only a relay route exists; dial the relay immediately with no head start.
    RelayOnly,
    /// Both routes exist; start the direct dial first and race the relay after
    /// the head-start window or immediately upon a direct refusal.
    RaceDirectThenRelay,
}

/// Select the pinned-dial route purely from route availability.
pub const fn select_pinned_route(has_direct: bool, has_relay: bool) -> PinnedDialRoute {
    match (has_direct, has_relay) {
        (false, false) => PinnedDialRoute::Refused,
        (true, false) => PinnedDialRoute::DirectOnly,
        (false, true) => PinnedDialRoute::RelayOnly,
        (true, true) => PinnedDialRoute::RaceDirectThenRelay,
    }
}

/// Which leg of a direct-vs-relay race produced a result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialLeg {
    Direct,
    Relay,
}

/// Which error source wins when a race ends without a connection.
///
/// The relay's error takes precedence when the relay ran and failed, else the
/// direct leg's error, else a timeout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialFailureSource {
    Relay,
    Direct,
    TimedOut,
}

/// Pure error when constructing a [`DialRace`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialRaceError {
    /// `started_ms + timeout_ms` is not representable as `u64`.
    TimeOverflow,
}

/// Next action for the race coordinator at a given instant `now_ms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialAction {
    /// The caller asked to stop the dial.
    Aborted,
    /// Start the relay leg now with the remaining budget `remaining_ms`.
    StartRelay { remaining_ms: u64 },
    /// Wait up to `wait_ms` for an in-flight leg to report or a timer to fire.
    Wait { wait_ms: u64 },
    /// The race has terminated without connecting.
    Failed(DialFailureSource),
}

/// Pure state machine for the direct-vs-relay connection race.
///
/// All time inputs are monotonic milliseconds supplied by the caller.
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
    /// Create a race starting at `started_ms` with total budget `timeout_ms`.
    ///
    /// When `has_direct` is true, the direct leg is assumed already started
    /// (`running = 1`) and the relay leg waits until `started_ms + min(head_start_ms, timeout_ms)`
    /// unless the direct leg fails sooner. When `has_direct` is false, the relay
    /// is due immediately at `started_ms`.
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

    /// Which failure source wins if the race fails in its current state.
    pub const fn failure_source(&self) -> DialFailureSource {
        if self.relay_failed {
            DialFailureSource::Relay
        } else if self.direct_failed {
            DialFailureSource::Direct
        } else {
            DialFailureSource::TimedOut
        }
    }

    /// Advance the race clock to `now_ms` and return the next action.
    ///
    /// Callers loop: if [`DialAction::StartRelay`] is returned, spawn the relay
    /// leg with `remaining_ms` and call [`Self::poll`] again to obtain the wait
    /// duration.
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

    /// Record that `leg` failed at `now_ms`.
    ///
    /// A direct failure clears the head-start delay immediately (`relay_at_ms = now_ms`).
    /// Returns `Some(source)` when no leg remains running and the relay is no
    /// longer pending.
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
        assert_eq!(race.poll(1_000, false, 100), DialAction::Wait { wait_ms: 100 });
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
