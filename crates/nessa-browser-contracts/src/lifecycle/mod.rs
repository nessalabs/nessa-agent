//! View residency, the document token, and the policy revision the host has applied.
//!
//! ```text
//! close_all_views ──▶ live and parked tabs become closed, and are marked to reopen
//! apply_policy_revision ──▶ the applied revision changes, and nothing about views does
//! reopen_all_views ──▶ those marked tabs become live, each with a new document token
//! pushState ──▶ the document token stays
//! commit ──▶ the document token changes
//! ```
//!
//! Whether a policy diff requires the close is decided by the policy document,
//! not here. This trait performs the three calls.

#[cfg(any(test, feature = "test-doubles"))]
mod fake;
mod host;

#[cfg(any(test, feature = "test-doubles"))]
pub use fake::FakeViewHost;
pub use host::{BrowserHostLifecycle, TabResidency};

#[cfg(test)]
mod tests;
