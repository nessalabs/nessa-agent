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
mod act_world;
mod call;
mod elements_world;
mod guard;
mod host;
mod image;
mod ledger;
mod outcome;
mod publication;
mod read;
mod read_world;
mod session;
mod template;
mod wire;

#[cfg(any(test, feature = "test-doubles"))]
mod fake;

pub use act::{ActBatch, ActError, ActStep};
pub use act_world::{act_world_script, act_world_source, plant_world_script};
pub use call::{EffectCall, TimedCall};
pub use elements_world::{
    accept_described, describe_world_script, Described, DescribedElement, ElementPrints,
};
#[cfg(any(test, feature = "test-doubles"))]
pub use fake::FakeBridgeHost;
pub use guard::{admission, admission_tab, admission_timed, Admission, TabView};
pub use host::{Acted, BrowserBridgeHost, Navigated, OpenedTab};
pub use image::{accept_screenshot, fit_screenshot, FittedScreenshot};
pub use ledger::{settle, EffectAttempt, EffectRecord};
pub use outcome::{EffectOutcome, Refusal};
pub use publication::{PublicationError, TabSummary, WindowPublicationBrowserTabs};
pub use read::{
    clip_field, clipped_element, present_against, present_read, AccessibilityElement, PageCapture,
    ReadError, ReadResult, ReadShape, ScreenshotResult, ScreenshotScale,
};
pub use read_world::{read_world_script, read_world_source, READ_WORLD};
pub use session::{
    ActiveTabs, Begin, EffectKind, EffectPage, EffectRequest, EffectSession, PageFault, QuietTabs,
    RecordingPage, TabActivity, TabActivitySink, TabHold,
};
pub use session::{ReadFinish, ReadMemory, ShotFinish, ShotMemory};
pub use wire::{
    accept_act, accept_call, accept_describe, accept_hello, accept_hello_ok, accept_navigate,
    accept_policy, accept_read, accept_shot, accept_view, act_line, act_request, describe_line,
    describe_request, hello_line, hello_ok, navigate_line, navigate_request, policy_line,
    policy_request, read_line, read_request, refusal_name, screenshot_line, screenshot_request,
    view_line, view_request, AcceptedDescribe, AcceptedTab, ActAsk, ActReport, BridgeCall,
    DescribeTab, HostAsk, NavigateAsk, NavigateReport, PolicyAsk, PolicyReport, ShotWire,
    ViewReport, WireError, WireRead,
};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod wire_tests;
