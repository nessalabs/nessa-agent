//! The policy the webview is enforcing.
//!
//! ```text
//! BrowserPolicy ──install──▶ EnforcementGate
//! url ──decide──▶ allow, or a fixed blocked sentence
//!                  │
//!                  └── history appends the record
//! ```
//!
//! An arrow is a call on the gate. `decide` appends before it returns.
//! A stale revision does not replace the published policy.

mod cookie_helper;
mod enforcement;

pub use cookie_helper::{
    ApplyFault, Finished, HelperDesk, HelperRun, HelperStatus, InjectedCookie, Injection,
    Navigated, RunFault, RunId, APPLY_LIMIT_MS, HELPER_RETRY_MS,
};
pub use enforcement::{
    blocked_document, blocked_page_url, Cause, Decision, EnforcementGate, EnforcementRecord,
    InstallFault, Surface, AUDIT_CAP, BLOCKED_DOWNLOAD, BLOCKED_LINK, BLOCKED_SITE, BLOCKED_WINDOW,
};
