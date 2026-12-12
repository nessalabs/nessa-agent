//! Cedar adapter for the browser bridge.
//!
//! ```text
//! BrowserUse ──▶ browser.use ──▶ BrowserDecision
//! BrowserReview ──▶ browser.skipReview ──▶ BrowserDecision
//! ```

mod cedar;

pub use cedar::CedarBrowserPolicyEvaluator;
