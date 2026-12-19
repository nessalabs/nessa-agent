//! Pure webhook delivery, registration lifecycle, and cursor advancement state
//! transitions.

/// Five POSTs at most, with retry delays 1, 2, 4 and 8 seconds. No retry
/// extends a POST's own deadline.
pub const MAX_ATTEMPTS: u8 = 5;

/// A saved delivery state. The store appends each transition with its audit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Queued,
    Sending,
    Retry { due_at_ms: u64 },
    Terminal(Outcome),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    NotSent,
    TimedOut,
    Unknown,
}

/// A transport observation, without response text, endpoint or key material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Observation {
    Success,
    Retryable,
    Rejected,
    TimedOut,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryError {
    NotReady,
    WrongEpoch,
    InvalidTransition,
    TimeOverflow,
}

/// Exponential backoff delay in milliseconds for attempt `1..MAX_ATTEMPTS`:
/// 1_000, 2_000, 4_000, 8_000 ms.
pub const fn retry_delay_ms(attempts: u8) -> Option<u64> {
    if attempts == 0 || attempts >= MAX_ATTEMPTS {
        None
    } else {
        Some(1000u64 << (attempts - 1))
    }
}

/// Pure, ID-free delivery state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeliveryState {
    epoch: u64,
    phase: Phase,
    attempts: u8,
    timestamp_ms: Option<u64>,
}

impl DeliveryState {
    /// Restore the current durable shape through live-transition invariants.
    /// Infrastructure refuses a malformed row rather than resetting it.
    pub fn restore(
        epoch: u64,
        phase: Phase,
        attempts: u8,
        timestamp_ms: Option<u64>,
    ) -> Result<Self, DeliveryError> {
        let valid = attempts <= MAX_ATTEMPTS
            && match phase {
                Phase::Queued => attempts == 0 && timestamp_ms.is_none(),
                Phase::Sending => attempts > 0 && timestamp_ms.is_some(),
                Phase::Retry { due_at_ms } => {
                    matches!(retry_delay_ms(attempts), Some(min_delay) if due_at_ms >= min_delay)
                        && timestamp_ms.is_some()
                }
                Phase::Terminal(Outcome::NotSent) => (attempts == 0) == timestamp_ms.is_none(),
                Phase::Terminal(_) => attempts > 0 && timestamp_ms.is_some(),
            };
        if !valid {
            return Err(DeliveryError::InvalidTransition);
        }
        Ok(Self {
            epoch,
            phase,
            attempts,
            timestamp_ms,
        })
    }

    pub const fn queued(epoch: u64) -> Self {
        Self {
            epoch,
            phase: Phase::Queued,
            attempts: 0,
            timestamp_ms: None,
        }
    }

    pub const fn epoch(&self) -> u64 {
        self.epoch
    }

    pub const fn phase(&self) -> Phase {
        self.phase
    }

    pub const fn attempts(&self) -> u8 {
        self.attempts
    }

    pub const fn timestamp_ms(&self) -> Option<u64> {
        self.timestamp_ms
    }

    /// Admit a queued or due retry delivery into `Sending` for `current_epoch`.
    pub fn admit(&self, current_epoch: u64, now_ms: u64) -> Result<Self, DeliveryError> {
        if current_epoch != self.epoch {
            return Err(DeliveryError::WrongEpoch);
        }
        match self.phase {
            Phase::Queued => {}
            Phase::Retry { due_at_ms } if due_at_ms <= now_ms => {}
            _ => return Err(DeliveryError::NotReady),
        }
        if self.attempts >= MAX_ATTEMPTS {
            return Err(DeliveryError::InvalidTransition);
        }
        Ok(Self {
            phase: Phase::Sending,
            attempts: self.attempts + 1,
            timestamp_ms: Some(self.timestamp_ms.unwrap_or(now_ms)),
            ..*self
        })
    }

    /// Resolve a live `Sending` attempt into a terminal outcome or scheduled retry.
    pub fn observed(&self, observation: Observation, now_ms: u64) -> Result<Self, DeliveryError> {
        if self.phase != Phase::Sending {
            return Err(DeliveryError::InvalidTransition);
        }
        let phase = match observation {
            Observation::Success => Phase::Terminal(Outcome::Sent),
            Observation::Rejected => Phase::Terminal(Outcome::NotSent),
            Observation::TimedOut => Phase::Terminal(Outcome::TimedOut),
            Observation::Unknown => Phase::Terminal(Outcome::Unknown),
            Observation::Retryable => match retry_delay_ms(self.attempts) {
                Some(delay) => Phase::Retry {
                    due_at_ms: now_ms
                        .checked_add(delay)
                        .ok_or(DeliveryError::TimeOverflow)?,
                },
                None => Phase::Terminal(Outcome::NotSent),
            },
        };
        Ok(Self { phase, ..*self })
    }

    /// Mark an admitted `Sending` attempt as never dispatched to transport.
    pub fn not_dispatched(&self) -> Result<Self, DeliveryError> {
        if self.phase != Phase::Sending {
            return Err(DeliveryError::InvalidTransition);
        }
        Ok(Self {
            phase: Phase::Terminal(Outcome::NotSent),
            ..*self
        })
    }

    /// Recover a delivery on restart: `Sending` becomes terminal `Unknown`.
    pub const fn recovered(&self) -> Self {
        match self.phase {
            Phase::Sending => Self {
                phase: Phase::Terminal(Outcome::Unknown),
                ..*self
            },
            _ => *self,
        }
    }

    /// Refuse work before dispatch (`Queued` or `Retry`).
    pub fn refused(&self) -> Result<Self, DeliveryError> {
        match self.phase {
            Phase::Queued | Phase::Retry { .. } => Ok(Self {
                phase: Phase::Terminal(Outcome::NotSent),
                ..*self
            }),
            _ => Err(DeliveryError::InvalidTransition),
        }
    }
}

/// Lifecycle phase of a webhook registration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegistrationPhase {
    Active,
    ExpiryObserved,
    Stopped,
}

impl RegistrationPhase {
    /// Whether a registration in this phase still retains queued deliveries.
    pub const fn retains_queued(self) -> bool {
        match self {
            Self::Active | Self::ExpiryObserved => true,
            Self::Stopped => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifecycleError {
    InvalidState,
    ObservationRequired,
}

/// Transition evidence emitted by [`RegistrationLifecycleCore`].
#[must_use]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LifecycleChangeCore<O> {
    before: RegistrationPhase,
    after: RegistrationPhase,
    observation: O,
}

impl<O> LifecycleChangeCore<O> {
    pub const fn before(&self) -> RegistrationPhase {
        self.before
    }

    pub const fn after(&self) -> RegistrationPhase {
        self.after
    }

    pub fn observation(&self) -> &O {
        &self.observation
    }

    pub fn into_parts(self) -> (RegistrationPhase, RegistrationPhase, O) {
        (self.before, self.after, self.observation)
    }
}

/// Pure, observation-generic registration lifecycle state machine.
///
/// Once a first stop observation is recorded, neither a repeated expiry read
/// nor a later revocation replaces it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistrationLifecycleCore<O> {
    phase: RegistrationPhase,
    observation: Option<O>,
}

impl<O: Clone> RegistrationLifecycleCore<O> {
    pub const fn active() -> Self {
        Self {
            phase: RegistrationPhase::Active,
            observation: None,
        }
    }

    pub fn restore(
        phase: RegistrationPhase,
        observation: Option<O>,
        is_expired_observation: impl FnOnce(&O) -> bool,
    ) -> Result<Self, LifecycleError> {
        match (phase, &observation) {
            (RegistrationPhase::Active, None) | (RegistrationPhase::Stopped, Some(_)) => {
                Ok(Self { phase, observation })
            }
            (RegistrationPhase::ExpiryObserved, Some(fact)) if is_expired_observation(fact) => {
                Ok(Self { phase, observation })
            }
            _ => Err(LifecycleError::InvalidState),
        }
    }

    pub const fn phase(&self) -> RegistrationPhase {
        self.phase
    }

    pub fn observation(&self) -> Option<&O> {
        self.observation.as_ref()
    }

    pub const fn retains_queued(&self) -> bool {
        self.phase.retains_queued()
    }

    pub fn stopped(&self) -> Option<&O> {
        match self.phase {
            RegistrationPhase::Active | RegistrationPhase::ExpiryObserved => None,
            RegistrationPhase::Stopped => self.observation.as_ref(),
        }
    }

    /// Record the first expiry observation; repeated calls are no-ops.
    pub fn observe_expiry(
        &self,
        make_observation: impl FnOnce() -> O,
    ) -> (Self, Option<LifecycleChangeCore<O>>) {
        match self.phase {
            RegistrationPhase::Active => {
                self.changed(RegistrationPhase::ExpiryObserved, make_observation())
            }
            RegistrationPhase::ExpiryObserved | RegistrationPhase::Stopped => (self.clone(), None),
        }
    }

    /// Transition to `Stopped` from revocation, preserving any prior expiry
    /// observation if already in `ExpiryObserved`.
    pub fn stop_revoked(
        &self,
        make_observation: impl FnOnce() -> O,
    ) -> (Self, Option<LifecycleChangeCore<O>>) {
        match self.phase {
            RegistrationPhase::Active => self.changed(RegistrationPhase::Stopped, make_observation()),
            RegistrationPhase::ExpiryObserved => self.finish_observed(),
            RegistrationPhase::Stopped => (self.clone(), None),
        }
    }

    /// Complete a stop after an acknowledged expiry observation.
    pub fn stop_observed(&self) -> Result<(Self, Option<LifecycleChangeCore<O>>), LifecycleError> {
        match self.phase {
            RegistrationPhase::Active => Err(LifecycleError::ObservationRequired),
            RegistrationPhase::ExpiryObserved => Ok(self.finish_observed()),
            RegistrationPhase::Stopped => Ok((self.clone(), None)),
        }
    }

    fn finish_observed(&self) -> (Self, Option<LifecycleChangeCore<O>>) {
        let fact = self
            .observation
            .as_ref()
            .expect("validated observed lifecycle retains its fact");
        self.changed(RegistrationPhase::Stopped, fact.clone())
    }

    fn changed(
        &self,
        after: RegistrationPhase,
        observation: O,
    ) -> (Self, Option<LifecycleChangeCore<O>>) {
        (
            Self {
                phase: after,
                observation: Some(observation.clone()),
            },
            Some(LifecycleChangeCore {
                before: self.phase,
                after,
                observation,
            }),
        )
    }
}

/// Pure representation of a stored outbox cursor for position and source checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorState {
    pub position: u64,
    pub reset_required: bool,
}

/// Pure outbox cursor/position decision error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorError {
    Invalid,
    Conflict,
    ResetRequired,
    Capacity,
}

/// Decision for `source_after` given the current cursor and whether the observed
/// source matches the cursor's source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceAfterDecision {
    ResumeAt(u64),
    ObserveSourceReset,
}

/// Pre-dedup cursor decision for queueing a record: either continue to the
/// idempotent-delivery lookup, or freeze the cursor by observing a source reset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorSourceDecision {
    Continue,
    ObserveSourceReset,
}

/// Post-dedup cursor advance decision for a new (non-duplicate) delivery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorAdvance {
    pub next_position: u64,
    pub is_new_cursor: bool,
}

/// Validate that `position` is the contiguous successor of `expected_after`
/// without wrapping or allowing position 0.
pub const fn check_queue_position(expected_after: u64, position: u64) -> Result<(), CursorError> {
    if position == 0 {
        return Err(CursorError::Invalid);
    }
    match expected_after.checked_add(1) {
        Some(next) if next == position => Ok(()),
        _ => Err(CursorError::Invalid),
    }
}

/// Decide the `source_after` outcome from the current cursor state.
pub const fn evaluate_source_after(
    current: Option<CursorState>,
    same_source: bool,
) -> Result<SourceAfterDecision, CursorError> {
    match current {
        None => Ok(SourceAfterDecision::ResumeAt(0)),
        Some(prior) if prior.reset_required => Err(CursorError::ResetRequired),
        Some(prior) if same_source => Ok(SourceAfterDecision::ResumeAt(prior.position)),
        Some(_) => Ok(SourceAfterDecision::ObserveSourceReset),
    }
}

/// Phase 1 (pre-dedup) cursor check when queueing a record: enforces
/// `reset_required`, capture/reset correlation, and source-replacement detection.
pub const fn evaluate_cursor_source_for_queue(
    current: Option<CursorState>,
    same_source: bool,
    expected_matches_current_source: bool,
    capture_matches_reset: bool,
    has_capture: bool,
) -> Result<CursorSourceDecision, CursorError> {
    match current {
        Some(prior) => {
            if prior.reset_required {
                return Err(CursorError::ResetRequired);
            }
            if !capture_matches_reset || (!same_source && !expected_matches_current_source) {
                return Err(CursorError::Conflict);
            }
            if !same_source {
                return Ok(CursorSourceDecision::ObserveSourceReset);
            }
            Ok(CursorSourceDecision::Continue)
        }
        None => {
            if has_capture {
                return Err(CursorError::Conflict);
            }
            Ok(CursorSourceDecision::Continue)
        }
    }
}

/// Phase 2 (post-dedup) cursor check when inserting a new delivery: verifies
/// contiguous position progression (`expected_after + 1 == position`), CAS
/// against the prior cursor position (or 0 for a new cursor), and cursor
/// capacity when creating a new cursor.
pub const fn evaluate_cursor_advance_for_queue(
    current: Option<CursorState>,
    expected_after: u64,
    position: u64,
    current_cursor_count: usize,
    max_cursors: usize,
) -> Result<CursorAdvance, CursorError> {
    if let Err(err) = check_queue_position(expected_after, position) {
        return Err(err);
    }
    match current {
        Some(prior) => {
            if prior.reset_required {
                return Err(CursorError::ResetRequired);
            }
            if prior.position != expected_after {
                return Err(CursorError::Conflict);
            }
            Ok(CursorAdvance {
                next_position: position,
                is_new_cursor: false,
            })
        }
        None => {
            if expected_after != 0 {
                return Err(CursorError::Conflict);
            }
            if current_cursor_count >= max_cursors {
                return Err(CursorError::Capacity);
            }
            Ok(CursorAdvance {
                next_position: position,
                is_new_cursor: true,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivery_retry_backoff_and_exhaustion() {
        let mut d = DeliveryState::queued(7);
        for expected_delay in [1_000u64, 2_000, 4_000, 8_000] {
            let now = match d.phase() {
                Phase::Queued => 10_000,
                Phase::Retry { due_at_ms } => due_at_ms,
                _ => unreachable!(),
            };
            d = d.admit(7, now).unwrap();
            d = d.observed(Observation::Retryable, now).unwrap();
            assert_eq!(
                d.phase(),
                Phase::Retry {
                    due_at_ms: now + expected_delay
                }
            );
        }
        let Phase::Retry { due_at_ms } = d.phase() else {
            unreachable!()
        };
        d = d.admit(7, due_at_ms).unwrap();
        assert_eq!(d.attempts(), MAX_ATTEMPTS);
        d = d.observed(Observation::Retryable, due_at_ms).unwrap();
        assert_eq!(d.phase(), Phase::Terminal(Outcome::NotSent));
    }

    #[test]
    fn cursor_rejects_overflow_and_non_contiguous_position() {
        assert_eq!(check_queue_position(u64::MAX, 0), Err(CursorError::Invalid));
        assert_eq!(check_queue_position(0, 2), Err(CursorError::Invalid));
        assert_eq!(check_queue_position(0, 1), Ok(()));
    }
}
