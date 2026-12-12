//! Checked-in `browser.use` and `browser.skipReview` policies.
//!
//! The allowlist, the organization's agent access, and whether this gateway
//! is local are context facts. The site is the resource. A grant is refused
//! by `browser.use.shared_chat`. A read skips its card only when
//! `browser.skipReview` permits it.

mod evaluator;

pub use evaluator::CedarBrowserPolicyEvaluator;
