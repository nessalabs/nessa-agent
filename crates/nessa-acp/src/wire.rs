//! How each agent reports a sign-in failure and a usage limit on the wire.
//!
//! ```text
//! vendors/<agent> ──impl ErrorReading──▶ profile.errors() ──▶ worker: sign-in, usage limits, turn failures
//! ```
//!
//! Every method is required, so a new agent states each answer. An agent
//! whose errors are plain ACP uses [`StandardAcp`] by name. This is the part
//! of an agent's [`VendorWire`](super::binding::VendorWire) the worker reads
//! through `dyn`.

use crate::executions::usage_limit::UsageLimitFrame;
use nessa_agent_ports::agent_execution::agents::{AgentError, UsageLimit};
use serde_json::Value;

/// One agent's reading of ACP errors where it goes beyond the protocol.
pub(crate) trait ErrorReading: Send + Sync + 'static {
    /// Whether a prompt error other than ACP's own `-32000` is this agent
    /// asking for a new sign-in, read from structured fields only.
    fn sign_in_error(&self, code: i64, data: Option<&Value>) -> bool;
    /// The usage limit a prompt error reports, read with what the agent
    /// reported earlier on the same turn; `None` is a plain failure. ACP's
    /// `-32000` is not asked here.
    fn usage_limit(&self, frame: &UsageLimitFrame<'_>) -> Option<UsageLimit>;
    /// Whether the limit [`Self::usage_limit`] read from `frame` needs the
    /// agent's own usage read before it is final, because the error carries no
    /// window or reset. The worker then reads once and asks
    /// [`Self::usage_limit`] again with the answer.
    fn reads_usage(&self, frame: &UsageLimitFrame<'_>) -> bool;
    /// The rate-limit report a `usage_update` carries, kept for
    /// [`Self::usage_limit`] until the turn settles.
    fn rate_limit_report<'a>(&self, update: &'a Value) -> Option<&'a Value>;
    /// The agent's own name for the tool a permission request or tool-call
    /// update is about, from wherever its frames put it.
    fn declared_tool_name<'a>(&self, params: &'a Value) -> Option<&'a str>;
    /// The key of a request's `_meta` under which the agent describes the call
    /// itself, and so names no file beside the call's own.
    fn own_metadata(&self) -> Option<&'static str> {
        None
    }
    /// What this client adds to its `initialize` capabilities, under `_meta`,
    /// so the agent ends a failed turn with a typed failure that
    /// [`Self::turn_failure`] reads instead of writing the error into the
    /// transcript. `None` asks for nothing.
    fn failure_capability(&self) -> Option<Value>;
    /// The failure a prompt result reports though it ends the turn with an
    /// ordinary stop reason, read from structured fields only. `None` is no
    /// failure.
    fn turn_failure(&self, result: &Value) -> Option<AgentError>;
}

/// The error reading of an agent that speaks plain ACP: only `-32000` asks for
/// a sign-in, and it reports no usage limits.
pub(crate) struct StandardAcp;

impl ErrorReading for StandardAcp {
    fn sign_in_error(&self, _code: i64, _data: Option<&Value>) -> bool {
        false
    }
    fn usage_limit(&self, _frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
        None
    }
    fn reads_usage(&self, _frame: &UsageLimitFrame<'_>) -> bool {
        false
    }
    fn rate_limit_report<'a>(&self, _update: &'a Value) -> Option<&'a Value> {
        None
    }
    fn declared_tool_name<'a>(&self, params: &'a Value) -> Option<&'a str> {
        params.pointer("/toolCall/name").and_then(Value::as_str)
    }
    fn failure_capability(&self) -> Option<Value> {
        None
    }
    fn turn_failure(&self, _result: &Value) -> Option<AgentError> {
        None
    }
}
