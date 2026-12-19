use crate::revision::Milliseconds;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum OrgState {
    Joined,
    Leaving,
    Left,
}

impl OrgState {
    pub const ALL: [Self; 3] = [Self::Joined, Self::Leaving, Self::Left];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Joined => "joined",
            Self::Leaving => "leaving",
            Self::Left => "left",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct LeaveStatus {
    pub state: OrgState,
    pub leave_due_at_ms: Option<Milliseconds>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StartLeaveDecision {
    Started { due_at_ms: Milliseconds },
    AlreadyLeaving,
    NotJoined,
    DueTimeOverflow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FinishLeaveDecision {
    Finished,
    NotLeaving,
    NotDue,
}

pub const fn compute_leave_due_at_ms(
    now_ms: u64,
    max_age_ms: u64,
    margin_ms: u64,
) -> Option<Milliseconds> {
    let Some(sum) = now_ms.checked_add(max_age_ms) else {
        return None;
    };
    let Some(due) = sum.checked_add(margin_ms) else {
        return None;
    };
    Milliseconds::new(due)
}

pub const fn decide_start_leave(
    current: Option<LeaveStatus>,
    now_ms: u64,
    max_age_ms: u64,
    margin_ms: u64,
) -> StartLeaveDecision {
    match current {
        Some(LeaveStatus {
            state: OrgState::Leaving,
            ..
        }) => StartLeaveDecision::AlreadyLeaving,
        Some(LeaveStatus {
            state: OrgState::Joined,
            ..
        }) => match compute_leave_due_at_ms(now_ms, max_age_ms, margin_ms) {
            Some(due_at_ms) => StartLeaveDecision::Started { due_at_ms },
            None => StartLeaveDecision::DueTimeOverflow,
        },
        _ => StartLeaveDecision::NotJoined,
    }
}

pub fn decide_finish_leave(current: Option<LeaveStatus>, now_ms: u64) -> FinishLeaveDecision {
    match current {
        Some(LeaveStatus {
            state: OrgState::Leaving,
            leave_due_at_ms,
        }) => {
            if leave_due_at_ms.is_none_or(|due| now_ms <= due.get()) {
                FinishLeaveDecision::NotDue
            } else {
                FinishLeaveDecision::Finished
            }
        }
        _ => FinishLeaveDecision::NotLeaving,
    }
}

impl LeaveStatus {
    pub fn apply_start(
        self,
        now_ms: u64,
        max_age_ms: u64,
        margin_ms: u64,
    ) -> (Self, StartLeaveDecision) {
        let decision = decide_start_leave(Some(self), now_ms, max_age_ms, margin_ms);
        let next = match decision {
            StartLeaveDecision::Started { due_at_ms } => Self {
                state: OrgState::Leaving,
                leave_due_at_ms: Some(due_at_ms),
            },
            StartLeaveDecision::AlreadyLeaving
            | StartLeaveDecision::NotJoined
            | StartLeaveDecision::DueTimeOverflow => self,
        };
        (next, decision)
    }

    pub fn apply_finish(self, now_ms: u64) -> (Self, FinishLeaveDecision) {
        let decision = decide_finish_leave(Some(self), now_ms);
        let next = match decision {
            FinishLeaveDecision::Finished => Self {
                state: OrgState::Left,
                leave_due_at_ms: None,
            },
            FinishLeaveDecision::NotLeaving | FinishLeaveDecision::NotDue => self,
        };
        (next, decision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::revision::MAX_REVISION;

    #[test]
    fn start_repeat_and_finish_leave_gate() {
        let joined = LeaveStatus {
            state: OrgState::Joined,
            leave_due_at_ms: None,
        };
        let (leaving, decision) = joined.apply_start(10, 600_000, 60_000);
        let due = Milliseconds::new(660_010).unwrap();
        assert_eq!(decision, StartLeaveDecision::Started { due_at_ms: due });
        assert_eq!(leaving.state, OrgState::Leaving);
        assert_eq!(leaving.leave_due_at_ms, Some(due));

        let (still_leaving, repeat) = leaving.apply_start(999, 1_000, 1_000);
        assert_eq!(repeat, StartLeaveDecision::AlreadyLeaving);
        assert_eq!(still_leaving, leaving);

        assert_eq!(
            leaving.apply_finish(due.get()),
            (leaving, FinishLeaveDecision::NotDue)
        );
        let (left, finished) = leaving.apply_finish(due.get() + 1);
        assert_eq!(finished, FinishLeaveDecision::Finished);
        assert_eq!(left.state, OrgState::Left);
        assert_eq!(left.leave_due_at_ms, None);
    }

    #[test]
    fn due_time_overflow_is_rejected() {
        assert_eq!(compute_leave_due_at_ms(MAX_REVISION, 1, 0), None);
        assert_eq!(compute_leave_due_at_ms(u64::MAX, 1, 1), None);
    }
}
