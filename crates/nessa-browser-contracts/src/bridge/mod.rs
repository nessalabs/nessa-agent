//! The agent bridge: reads, effects, and the one outcome ledger.
//!
//! ```text
//! caller ──request id + deadline + document──▶ admission
//!                                                │
//!                          expired ──────────────┼──▶ Unconfirmed, nothing runs
//!                          mismatch / not live ──┼──▶ Refused, nothing runs
//!                          proceed ──────────────┼──▶ run once
//!                                                ▼
//!                                             settle
//!                          same request again ──▶ the stored outcome, nothing runs
//! ```
//!
//! A lost answer is stored as `Unconfirmed`. `settle` does not turn a ran
//! effect into `Refused`.

mod act;
mod call;
mod guard;
mod host;
mod ledger;
mod outcome;
mod publication;
mod read;
mod session;

#[cfg(any(test, feature = "test-doubles"))]
mod fake;

pub use act::{ActBatch, ActError, ActStep};
pub use call::{EffectCall, TimedCall};
#[cfg(any(test, feature = "test-doubles"))]
pub use fake::FakeBridgeHost;
pub use guard::{admission, admission_tab, admission_timed, Admission, TabView};
pub use host::{Acted, BrowserBridgeHost, Navigated, OpenedTab};
pub use ledger::{settle, EffectAttempt, EffectRecord};
pub use outcome::{EffectOutcome, Refusal};
pub use publication::{PublicationError, TabSummary, WindowPublicationBrowserTabs};
pub use read::{
    present_read, AccessibilityElement, ReadError, ReadResult, ReadShape, ScreenshotResult,
    ScreenshotScale,
};
pub use session::{
    Begin, EffectKind, EffectPage, EffectRequest, EffectSession, PageFault, QuietTabs,
    RecordingPage, TabActivity, TabActivitySink, TabHold,
};

#[cfg(test)]
mod tests;
