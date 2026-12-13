//! The wry hooks stock 0.55 does not deliver.
//!
//! ```text
//! pop-up close ──on_window_close──────▶ Unsupported | Close
//! cert / trust ──on_auth_challenge────▶ Unsupported | Cancel | certificate | TrustServer
//! iframe       ──on_frame_navigation──▶ Unsupported | Allow | Cancel
//! isolated js  ──eval_in_isolated_world──▶ Unsupported | Json | Text
//! ```
//!
//! `Unsupported` means the hook is not installed. The adapter leaves the
//! platform default in place. It is not a close, not a cancel, and not a
//! script result.

mod adapter;
mod decision;
#[cfg(any(test, feature = "test-doubles"))]
mod fake;

pub use adapter::{StockWryHooks, WryHooks};
pub use decision::{
    AuthChallenge, AuthChallengeKind, AuthDecision, CertificateName, EvalBody, EvalError,
    FrameDecision, FrameNavigation, IsolatedEval, IsolatedWorld, WindowCloseDecision,
};
#[cfg(any(test, feature = "test-doubles"))]
pub use fake::ScriptedWryHooks;

#[cfg(test)]
mod tests;
