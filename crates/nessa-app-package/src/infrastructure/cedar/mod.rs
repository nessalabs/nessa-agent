//! Cedar behind [`AppDesktopPolicyEvaluator`]: what an installed app may do
//! on this computer.
//!
//! ```text
//! composition ──▶ CedarAppDesktopPolicy::new() ── strictly validates ──▶ schema.json + policies.cedar
//! caller ── DesktopFacts, DesktopAction ──▶ decide ── App entity + context ──▶ Authorizer ──▶ Allow | Deny
//! ```
//!
//! The app is one `NessaApp::App` entity whose attributes are the facts: what
//! its manifest asks (`asks`), what the grants file holds (`granted`) and the
//! digest it was written for (`grantedFor`, empty with no file). The digest
//! of the bytes that run is the context. The policies draw the conclusion;
//! every one carries an `@id`, and a bundle with one that does not is
//! refused. Any error, here or in Cedar, denies.
//!
//! [`AppDesktopPolicyEvaluator`]: crate::AppDesktopPolicyEvaluator

mod evaluator;
mod version_evaluator;

pub use evaluator::CedarAppDesktopPolicy;
pub use version_evaluator::CedarAppVersionPolicy;
