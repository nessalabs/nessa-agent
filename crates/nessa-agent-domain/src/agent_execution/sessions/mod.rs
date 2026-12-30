//! Owns the consistency boundary of one live agent session: sequential executions,
//! observed tools, pending reviews, and permanent closure of that live attachment.
//!
//! ```text
//! ExecutionSession --> ExecutionId + ToolCall + PermissionRequest
//! ```
//!
//! The arrow means the aggregate owns and coordinates that execution state.
pub mod aggregates;
pub mod value_objects;
#[doc(hidden)]
pub use aggregates::HistoricalToolUndo;
pub use aggregates::{ExecutionSession, SessionClosureResult};
pub use value_objects::{
    check_view, check_views, hold_view, next_view, unhold_view, AttachmentCause, ExecutionFinish,
    ExecutionSessionId, ProviderContext, ProviderContextAdmissionError,
    ProviderContextEvidenceError, ProviderContextRecord, SessionClosure, SessionId, ViewBody,
    ViewFold, ViewIntent, ViewRecord, ViewRefused, ViewStanding, ViewStep, ViewValueError,
};
