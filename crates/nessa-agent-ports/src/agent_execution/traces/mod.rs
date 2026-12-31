//! GenAI spans derived from observations the runtime already has.
//!
//! ```text
//! Claude or Codex session update --> worker
//!                                      |
//!                                      v
//!                               TraceRecorder --> SpanExporter
//!                                      |              |
//!                                      |              +--> LocalTraceStore (read API)
//!                                      |              +--> the application's exporter, if set
//!                                      v
//!                               finished GenAiSpan
//! ```
//!
//! Arrows are calls. The recorder does not watch the harness. It folds the
//! turn, model, tool, permission, and usage facts the ACP worker already
//! decoded. [`LocalTraceStore`] keeps the finished spans and is what a view
//! reads. [`SpanExporter`] is the only plug for the application's sender; this
//! module does not open a network connection.
//!
//! Message text, tool arguments, and tool results stay off a span unless
//! [`ContentCapture::on`] is selected. The default is off.
#![deny(missing_docs)]

mod finish_reason;
mod recorder;
mod span;
mod store;

pub use finish_reason::FinishReason;
pub use recorder::{
    ModelChannel, PermissionFact, ToolFact, ToolProgress, TraceRecorder, TurnIdentity,
};
pub use span::{AttributeValue, GenAiSpan, ReportedUsage, SpanStatus};
pub use store::{ContentCapture, LocalTraceStore, SpanExporter};

#[cfg(test)]
#[path = "../../../tests/application/agent_execution/traces.rs"]
mod tests;
