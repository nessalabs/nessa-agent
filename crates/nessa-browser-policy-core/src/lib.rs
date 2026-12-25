//! Pure browser access modes, policy revision fencing, shrink/enforcement decisions,
//! and cookie-helper state machine: no I/O, no runtime, zero external dependencies.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

/// Agent and browser access modes and their restrictiveness precedence.
pub mod access;
/// Cookie-helper validation and pure run/reload state machine.
pub mod cookie_helper;
/// Policy diffing and pure surface enforcement decisions.
pub mod policy;
/// Policy revision values and same-source revision fencing.
pub mod revision;

#[cfg(kani)]
mod access_proofs;
#[cfg(kani)]
mod cookie_helper_proofs;
#[cfg(kani)]
mod policy_proofs;
#[cfg(kani)]
mod revision_proofs;

pub use access::{AgentAccess, BrowserAccess};
pub use cookie_helper::{
    absolute_command, cookie_octet, cookie_value, cookie_values, desk_applied, desk_finished,
    desk_not_applied, desk_reset, is_valid_cookie_name, slot_navigate, token_byte,
    validate_cookie_value, ApplyFault, FixedWaiting, HelperCookie, HelperSlot, RunFault, RunId,
    SameSite, SlotFinished, SlotNavigated, SlotPhase, WaitingList, APPLY_LIMIT_MS, HELPER_RETRY_MS,
    MAX_CACHE_SECONDS, MAX_COOKIE_HELPERS, MAX_COOKIE_NAME_BYTES, MAX_COOKIE_VALUE_BYTES,
    MAX_HELPER_ARGS, MAX_HELPER_ARG_BYTES, MAX_HELPER_COMMAND_BYTES, MAX_HELPER_COOKIES,
    MAX_HELPER_HOSTS, MAX_HELPER_OUTPUT_BYTES, MIN_CACHE_SECONDS,
};
pub use policy::{
    blocked_document, finalize_decision, judge_surface, surface_message, Cause, Decision,
    EnforcementRecord, GatePosture, InstallFault, PolicyDiff, Surface, SurfaceVerdict, AUDIT_CAP,
    BLOCKED_DOWNLOAD, BLOCKED_LINK, BLOCKED_SITE, BLOCKED_WINDOW,
};
pub use revision::{can_install_revision, revision_follows, PolicyRevision};
