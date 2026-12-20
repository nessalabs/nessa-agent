#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod leave;
pub mod revision;
pub mod rotation;
pub mod view;
pub mod visitor;

#[cfg(kani)]
mod leave_proofs;
#[cfg(kani)]
mod revision_proofs;
#[cfg(kani)]
mod rotation_proofs;
#[cfg(kani)]
mod view_proofs;
#[cfg(kani)]
mod visitor_proofs;

pub use leave::{
    compute_leave_due_at_ms, decide_finish_leave, decide_start_leave, FinishLeaveDecision,
    LeaveStatus, OrgState, StartLeaveDecision,
};
pub use revision::{Milliseconds, Revision, MAX_REVISION};
pub use rotation::{
    can_rotate, is_behind_rotations, AuthorityRotationCore, CheckedChainCore, MAX_KEPT_ROTATIONS,
    SIGNATURE_BYTES,
};
pub use view::{
    check_view_acceptance, is_fresh, is_not_modified, Dropped, HeldRevision, ViewStamp,
    DEFAULT_MAX_AGE_MS,
};
pub use visitor::{
    is_visitor_past_age, visitor_session_deadline_ms, GateFastPath, OfferState, StatementStamp,
    VisitorEndSlot, VisitorGateState,
};
