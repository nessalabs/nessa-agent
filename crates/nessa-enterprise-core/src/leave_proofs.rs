use crate::leave::{FinishLeaveDecision, LeaveStatus, OrgState, StartLeaveDecision};
use crate::revision::MAX_REVISION;
use crate::view::is_fresh;

#[kani::proof]
fn proof_leave_start_overflow_safe_and_repeat_idempotent() {
    let status: LeaveStatus = kani::any();
    let t1: u64 = kani::any();
    let max_age1: u64 = kani::any();
    let margin1: u64 = kani::any();
    let t2: u64 = kani::any();
    let max_age2: u64 = kani::any();
    let margin2: u64 = kani::any();

    let (after1, dec1) = status.apply_start(t1, max_age1, margin1);

    match dec1 {
        StartLeaveDecision::Started { due_at_ms } => {
            assert_eq!(status.state, OrgState::Joined);
            assert_eq!(after1.state, OrgState::Leaving);
            assert_eq!(after1.leave_due_at_ms, Some(due_at_ms));
            assert!(due_at_ms.get() <= MAX_REVISION);
            assert_eq!(
                t1.checked_add(max_age1)
                    .and_then(|sum| sum.checked_add(margin1)),
                Some(due_at_ms.get())
            );
            // Repeat leave is idempotent and preserves the stamped due time.
            let (after2, dec2) = after1.apply_start(t2, max_age2, margin2);
            assert_eq!(dec2, StartLeaveDecision::AlreadyLeaving);
            assert_eq!(after2, after1);
        }
        StartLeaveDecision::AlreadyLeaving => {
            assert_eq!(status.state, OrgState::Leaving);
            assert_eq!(after1, status);
        }
        StartLeaveDecision::NotJoined => {
            assert_eq!(status.state, OrgState::Left);
            assert_eq!(after1, status);
        }
        StartLeaveDecision::DueTimeOverflow => {
            assert_eq!(status.state, OrgState::Joined);
            assert_eq!(after1, status);
        }
    }

    kani::cover!(matches!(dec1, StartLeaveDecision::Started { .. }));
    kani::cover!(dec1 == StartLeaveDecision::AlreadyLeaving);
    kani::cover!(dec1 == StartLeaveDecision::NotJoined);
    kani::cover!(dec1 == StartLeaveDecision::DueTimeOverflow);
}

#[kani::proof]
fn proof_leave_finish_gate_never_completes_early() {
    let status: LeaveStatus = kani::any();
    let now_ms: u64 = kani::any();

    let (after, dec) = status.apply_finish(now_ms);

    let can_finish = status.state == OrgState::Leaving
        && status.leave_due_at_ms.is_some_and(|due| now_ms > due.get());
    assert_eq!(dec == FinishLeaveDecision::Finished, can_finish);

    match dec {
        FinishLeaveDecision::Finished => {
            assert_eq!(after.state, OrgState::Left);
            assert_eq!(after.leave_due_at_ms, None);
        }
        FinishLeaveDecision::NotDue => {
            assert_eq!(status.state, OrgState::Leaving);
            assert!(status
                .leave_due_at_ms
                .is_none_or(|due| now_ms <= due.get()));
            assert_eq!(after, status);
        }
        FinishLeaveDecision::NotLeaving => {
            assert_ne!(status.state, OrgState::Leaving);
            assert_eq!(after, status);
        }
    }

    kani::cover!(dec == FinishLeaveDecision::Finished);
    kani::cover!(
        dec == FinishLeaveDecision::NotDue
            && status.leave_due_at_ms.is_some_and(|due| now_ms < due.get())
    );
    kani::cover!(
        dec == FinishLeaveDecision::NotDue
            && status
                .leave_due_at_ms
                .is_some_and(|due| now_ms == due.get())
    );
    kani::cover!(dec == FinishLeaveDecision::NotDue && status.leave_due_at_ms.is_none());
    kani::cover!(dec == FinishLeaveDecision::NotLeaving);
}

#[kani::proof]
fn proof_leave_finish_implies_start_view_stale() {
    let t_leave: u64 = kani::any();
    let max_age_ms: u64 = kani::any();
    let margin_ms: u64 = kani::any();
    let t_finish: u64 = kani::any();

    let joined = LeaveStatus {
        state: OrgState::Joined,
        leave_due_at_ms: None,
    };
    let (leaving, start_dec) = joined.apply_start(t_leave, max_age_ms, margin_ms);
    let StartLeaveDecision::Started { .. } = start_dec else {
        return;
    };
    let (_, finish_dec) = leaving.apply_finish(t_finish);
    if finish_dec == FinishLeaveDecision::Finished {
        assert!(!is_fresh(t_leave, max_age_ms, t_finish));
    }

    kani::cover!(finish_dec == FinishLeaveDecision::Finished);
    kani::cover!(finish_dec == FinishLeaveDecision::NotDue);
}
