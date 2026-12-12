//! A read of the browser policy the host is using.
//!
//! ```text
//! publisher ──publish──▶ snapshot + the concrete hosts allows() answers
//! reader ──snapshot / generation / allows──▶ that publication
//! ```
//!
//! `generation` moves on each publish. That is the subscription. `allows`
//! answers one concrete host. This module does not match a wildcard and does
//! not parse a policy document.

#[cfg(any(test, feature = "test-doubles"))]
mod fake;
mod provider;

#[cfg(any(test, feature = "test-doubles"))]
pub use fake::FakePolicyProvider;
pub use provider::{
    AgentAccessMode, BrowserPolicyProvider, LabelError, ManagedBy, OrgLabel, PolicySnapshot,
};

#[cfg(test)]
mod tests;
