//! Pure single-entry run state machine, frame gating, stop tightening, and byte/sequence accounting.

pub const MAX_UNACKED_INPUT_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_KEPT_REPORTS: usize = 256;
pub const MAX_ABANDONED: usize = 64;
pub const MAX_MCP_CHANNELS: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum EntryKind {
    Turn,
    Task,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct StopAsk {
    pub grace_ms: u64,
    pub kill_ms: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Dropped {
    ForeignLink,
    UnknownRun,
    OtherEpoch,
    OtherKey,
    AfterEnd,
    Channel,
    Repeat,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum Refused {
    Exists,
    Unknown,
    NotOpen,
    Full,
    Closed,
    Closing,
    Busy,
    Draining,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum LostCore<C> {
    Unreachable,
    NotHeld,
    Killed(C),
    Superseded,
    OutputGap,
    NotSent,
    Unanswered,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum EndedCore<C, R, T> {
    NeverLaunched,
    Exited {
        cleanup: C,
        workspace_changed: bool,
    },
    Refused(R),
    Task(T),
    Lost(LostCore<C>),
}

impl<C, R, T> EndedCore<C, R, T> {
    #[must_use]
    pub fn is_abandonable_loss(&self) -> bool {
        matches!(
            self,
            Self::Lost(
                LostCore::Unreachable
                    | LostCore::OutputGap
                    | LostCore::NotSent
                    | LostCore::Superseded
                    | LostCore::Unanswered
            )
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum PhaseCore<E> {
    Unlaunched,
    Queued,
    Launching,
    Live,
    Stopping,
    Ended(E),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LaunchOutcome {
    Superseded,
    QueuedTask,
    Launching,
    Queued,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StopOutcome {
    NoChange,
    EndedNeverLaunched,
    Stopping(StopAsk),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LetGoOutcome {
    ForgetImmediately,
    Stop(StopOutcome),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EndTransition {
    pub abandoned: bool,
    pub forget: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct OutputSeqCore {
    pub next: u64,
    pub read: u64,
    pub closed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputDeliver {
    AfterEnd,
    Repeat { ack_to: Option<u64> },
    Gap,
    Delivered,
}

impl OutputSeqCore {
    /// Advance the reader acknowledgement cursor if `seq` is in `[read, next)`.
    pub fn advance_read(&mut self, seq: u64) -> bool {
        if seq >= self.next || seq < self.read {
            return false;
        }
        self.read = seq + 1;
        true
    }

    /// Process an incoming output sequence number, preserving monotonic `next` without overflow.
    pub fn deliver(&mut self, seq: u64) -> OutputDeliver {
        if self.closed {
            return OutputDeliver::AfterEnd;
        }
        if seq < self.next {
            let ack_to = (seq < self.read).then(|| self.read - 1);
            return OutputDeliver::Repeat { ack_to };
        }
        if seq > self.next {
            return OutputDeliver::Gap;
        }
        let Some(next) = self.next.checked_add(1) else {
            return OutputDeliver::Gap;
        };
        self.next = next;
        OutputDeliver::Delivered
    }
}

/// Returns whether adding `add_len` bytes keeps unacked input within `MAX_UNACKED_INPUT_BYTES`.
#[must_use]
pub fn can_buffer_input(current_bytes: u64, add_len: u64) -> bool {
    current_bytes.saturating_add(add_len) <= MAX_UNACKED_INPUT_BYTES
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct RunEntryCore<K, C, R, T> {
    pub kind: EntryKind,
    pub key: K,
    pub cmd_epoch: u64,
    pub phase: PhaseCore<EndedCore<C, R, T>>,
    pub started: bool,
    pub stop: Option<StopAsk>,
    pub stop_by_ms: Option<u64>,
    pub queued_since_ms: Option<u64>,
    pub let_go: bool,
    pub unacked_input_bytes: u64,
}

impl<K, C, R, T> RunEntryCore<K, C, R, T> {
    #[must_use]
    pub fn new(kind: EntryKind, key: K, cmd_epoch: u64) -> Self {
        Self {
            kind,
            key,
            cmd_epoch,
            phase: PhaseCore::Unlaunched,
            started: false,
            stop: None,
            stop_by_ms: None,
            queued_since_ms: None,
            let_go: false,
            unacked_input_bytes: 0,
        }
    }

    #[must_use]
    pub fn ended(&self) -> Option<&EndedCore<C, R, T>> {
        match &self.phase {
            PhaseCore::Ended(ended) => Some(ended),
            _ => None,
        }
    }

    #[must_use]
    pub fn is_ended(&self) -> bool {
        matches!(self.phase, PhaseCore::Ended(_))
    }

    #[must_use]
    pub fn launched(&self) -> bool {
        matches!(
            self.phase,
            PhaseCore::Launching | PhaseCore::Live | PhaseCore::Stopping
        )
    }

    #[must_use]
    pub fn serves_channels(&self) -> bool {
        self.started && matches!(self.phase, PhaseCore::Live | PhaseCore::Stopping)
    }

    /// Gate an incoming runner frame against this entry's key, epoch, and active phase.
    pub fn gate_frame(&self, frame_key: &K, frame_epoch: u64) -> Result<(), Dropped>
    where
        K: PartialEq,
    {
        if self.key != *frame_key {
            return Err(Dropped::OtherKey);
        }
        if self.cmd_epoch != frame_epoch {
            return Err(Dropped::OtherEpoch);
        }
        if self.is_ended() || matches!(self.phase, PhaseCore::Unlaunched) {
            return Err(Dropped::AfterEnd);
        }
        Ok(())
    }

    /// Transition an `Unlaunched` entry to `Queued`, `Launching`, or `Ended(Lost(Superseded))`.
    pub fn launch(
        &mut self,
        foreign: bool,
        sendable: bool,
        now_ms: u64,
    ) -> Result<LaunchOutcome, Refused> {
        if !matches!(self.phase, PhaseCore::Unlaunched) {
            return Err(Refused::NotOpen);
        }
        if foreign {
            return Ok(LaunchOutcome::Superseded);
        }
        if self.kind == EntryKind::Task {
            self.phase = PhaseCore::Queued;
            self.queued_since_ms.get_or_insert(now_ms);
            Ok(LaunchOutcome::QueuedTask)
        } else if sendable {
            self.phase = PhaseCore::Launching;
            Ok(LaunchOutcome::Launching)
        } else {
            self.phase = PhaseCore::Queued;
            self.queued_since_ms.get_or_insert(now_ms);
            Ok(LaunchOutcome::Queued)
        }
    }

    /// Promote a `Queued` entry to `Launching` when its launch frame is dispatched.
    pub fn mark_queued_launching(&mut self) -> bool {
        if matches!(self.phase, PhaseCore::Queued) {
            self.phase = PhaseCore::Launching;
            true
        } else {
            false
        }
    }

    /// Return an unstarted `Launching` entry to `Queued` if its launch frame was not sent.
    pub fn not_sent(&mut self, now_ms: u64) -> bool {
        if matches!(self.phase, PhaseCore::Launching) && !self.started {
            self.phase = PhaseCore::Queued;
            self.queued_since_ms.get_or_insert(now_ms);
            true
        } else {
            false
        }
    }

    /// Record the runner's `Started` frame. Returns `false` if already started or inactive.
    pub fn started(&mut self) -> bool {
        if self.is_ended() || matches!(self.phase, PhaseCore::Unlaunched) || self.started {
            return false;
        }
        self.started = true;
        self.queued_since_ms = None;
        if matches!(self.phase, PhaseCore::Launching) {
            self.phase = PhaseCore::Live;
        }
        true
    }

    /// Request stopping the entry, tightening any existing stop deadlines without overflow.
    pub fn stop(&mut self, ask: StopAsk, now_ms: u64, lost_after_ms: u64) -> StopOutcome {
        let stricter = match (&self.phase, self.stop) {
            (PhaseCore::Launching | PhaseCore::Live, _) => true,
            (PhaseCore::Stopping, Some(asked)) => {
                ask.grace_ms < asked.grace_ms || ask.kill_ms < asked.kill_ms
            }
            (PhaseCore::Unlaunched | PhaseCore::Queued, _) => {
                return StopOutcome::EndedNeverLaunched;
            }
            _ => false,
        };
        if !stricter {
            return StopOutcome::NoChange;
        }
        let ask = match self.stop {
            Some(asked) => StopAsk {
                grace_ms: ask.grace_ms.min(asked.grace_ms),
                kill_ms: ask.kill_ms.min(asked.kill_ms),
            },
            None => ask,
        };
        let by = now_ms
            .saturating_add(ask.grace_ms)
            .saturating_add(ask.kill_ms)
            .saturating_add(lost_after_ms);
        self.phase = PhaseCore::Stopping;
        self.stop = Some(ask);
        self.stop_by_ms = Some(self.stop_by_ms.map_or(by, |earlier| earlier.min(by)));
        StopOutcome::Stopping(ask)
    }

    /// Mark the entry as let go and request an immediate zero-grace stop if still open.
    pub fn let_go(&mut self, now_ms: u64, lost_after_ms: u64) -> LetGoOutcome {
        if self.is_ended() {
            return LetGoOutcome::ForgetImmediately;
        }
        self.let_go = true;
        LetGoOutcome::Stop(self.stop(
            StopAsk {
                grace_ms: 0,
                kill_ms: 0,
            },
            now_ms,
            lost_after_ms,
        ))
    }

    /// Reserve unacked input bytes for an active entry, enforcing `MAX_UNACKED_INPUT_BYTES`.
    pub fn reserve_input_bytes(&mut self, len: u64) -> Result<(), Refused> {
        if self.is_ended() || matches!(self.phase, PhaseCore::Unlaunched) {
            return Err(Refused::Closed);
        }
        if !can_buffer_input(self.unacked_input_bytes, len) {
            return Err(Refused::Full);
        }
        self.unacked_input_bytes = self.unacked_input_bytes.saturating_add(len);
        Ok(())
    }

    /// Release acknowledged input bytes without underflow.
    pub fn ack_input_bytes(&mut self, len: u64) {
        self.unacked_input_bytes = self.unacked_input_bytes.saturating_sub(len);
    }

    /// Check whether this entry's per-entry stop or queue deadline has expired at `now_ms`.
    #[must_use]
    pub fn tick_deadline(&self, now_ms: u64, lost_after_ms: u64) -> Option<LostCore<C>> {
        if matches!(self.phase, PhaseCore::Stopping)
            && self.stop_by_ms.is_some_and(|by| now_ms >= by)
        {
            Some(LostCore::Unanswered)
        } else if matches!(self.phase, PhaseCore::Queued)
            && self
                .queued_since_ms
                .is_some_and(|since| now_ms.saturating_sub(since) >= lost_after_ms)
        {
            Some(LostCore::NotSent)
        } else {
            None
        }
    }

    /// Transition an open entry to terminal `PhaseCore::Ended`. Returns `None` if already ended.
    pub fn end(&mut self, ended: EndedCore<C, R, T>) -> Option<EndTransition> {
        if self.is_ended() {
            return None;
        }
        let abandoned = self.launched() && ended.is_abandonable_loss();
        self.phase = PhaseCore::Ended(ended);
        self.unacked_input_bytes = 0;
        Some(EndTransition {
            abandoned,
            forget: self.let_go,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestEntry = RunEntryCore<u8, bool, u8, u8>;

    #[test]
    fn ended_is_terminal_and_preserves_epoch() {
        let mut entry = TestEntry::new(EntryKind::Turn, 1, 42);
        assert_eq!(
            entry.launch(false, true, 100),
            Ok(LaunchOutcome::Launching)
        );
        assert!(entry.started());
        let ended = EndedCore::Exited {
            cleanup: true,
            workspace_changed: false,
        };
        assert_eq!(
            entry.end(ended),
            Some(EndTransition {
                abandoned: false,
                forget: false,
            })
        );
        assert_eq!(entry.end(EndedCore::NeverLaunched), None);
        assert_eq!(entry.ended(), Some(&ended));
        assert_eq!(entry.cmd_epoch, 42);
        assert_eq!(entry.gate_frame(&1, 42), Err(Dropped::AfterEnd));
        assert_eq!(entry.reserve_input_bytes(1), Err(Refused::Closed));
        assert_eq!(entry.let_go(200, 100), LetGoOutcome::ForgetImmediately);
    }

    #[test]
    fn output_seq_deliver_at_u64_max_does_not_overflow() {
        let mut seq = OutputSeqCore {
            next: u64::MAX,
            read: u64::MAX,
            closed: false,
        };
        assert_eq!(seq.deliver(u64::MAX), OutputDeliver::Gap);
        assert_eq!(seq.next, u64::MAX);
    }
}
