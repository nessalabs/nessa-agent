//! Session identities and immutable evidence of execution release and attachment closure.
//!
//! ```text
//! validated text --> ExecutionSessionId --> ExecutionSession --> SessionClosure
//!                                                       \--> ExecutionFinish
//! ```
//!
//! Arrows mean identity construction, aggregate ownership, and once-only evidence emission.
mod attachment;
pub use attachment::{
    AttachmentCause, ProviderContext, ProviderContextAdmissionError, ProviderContextEvidenceError,
    ProviderContextRecord,
};

mod identity;
pub use identity::{ExecutionSessionId, SessionId};

mod closure;
pub use closure::SessionClosure;

mod finish;
pub use finish::ExecutionFinish;

mod agent_view;
pub use agent_view::{
    check_view, check_views, hold_view, next_view, unhold_view, ViewBody, ViewFold, ViewIntent,
    ViewRecord, ViewRefused, ViewStanding, ViewStep, ViewValueError,
};
