//! How each agent reports a sign-in failure and a usage limit on the wire.
//!
//! ```text
//! vendors/<agent> ──impl ErrorReading──▶ profile.errors() ──▶ worker: sign-in, usage limits
//! ```
//!
//! Every method is required, so a new agent states each answer. An agent
//! whose errors are plain ACP uses [`StandardAcp`] by name. This is the part
//! of an agent's [`VendorWire`](super::binding::VendorWire) the worker reads
//! through `dyn`.

use crate::application::agent_execution::agents::UsageLimit;
use crate::infrastructure::acp::executions::usage_limit::UsageLimitFrame;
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
    /// The rate-limit report a `usage_update` carries, kept for
    /// [`Self::usage_limit`] until the turn settles.
    fn rate_limit_report<'a>(&self, update: &'a Value) -> Option<&'a Value>;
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
    fn rate_limit_report<'a>(&self, _update: &'a Value) -> Option<&'a Value> {
        None
    }
}
