#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

#[cfg(kani)]
mod guard_proofs;
pub mod permission_evolution;
pub mod spin_detector;

pub use permission_evolution::{
    HumanDecision, PermissionEvolutionCore, PermissionEvolutionProposal, PermissionObservation,
    ScopePermissionState, AUTO_RULE_PAUSE_MIN_REVERSALS, DEFAULT_SCOPE_CAPACITY,
    SCOPED_ALLOW_MIN_CONSECUTIVE_ALLOWS, SCOPED_ALLOW_MIN_CUMULATIVE_WAIT_MS,
    SCOPED_FORBID_MIN_CONSECUTIVE_DENIES,
};
pub use spin_detector::{
    ContextUsage, FailureStreak, SpinDetectorCore, SpinStep, SpinVerdict, ToolCallKind,
    ToolCallOutcome, DEFAULT_PATH_RING_CAPACITY, EDIT_OSCILLATION_MIN_STATES,
    IDENTICAL_FAILURE_STREAK_THRESHOLD, UNPRODUCTIVE_BURN_MIN_TOOL_CALLS,
};
