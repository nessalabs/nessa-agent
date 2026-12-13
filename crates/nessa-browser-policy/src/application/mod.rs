//! The policy the webview is enforcing.
//!
//! ```text
//! file text ──install_document──▶ EnforcementGate
//! url ──decide──▶ allow, or a fixed blocked sentence
//!                  │
//!                  └── history appends the record
//! ```
//!
//! An arrow is a call on the gate. `decide` appends before it returns.
//! A stale revision does not replace the published policy.

mod enforcement;

pub use enforcement::{
    blocked_document, blocked_page_url, Cause, Decision, EnforcementGate, EnforcementRecord,
    InstallFault, Surface, AUDIT_CAP, BLOCKED_DOWNLOAD, BLOCKED_SITE, BLOCKED_WINDOW,
};
