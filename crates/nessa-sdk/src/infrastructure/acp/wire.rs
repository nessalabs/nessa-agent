//! What differs between agents on the ACP wire, behind one trait.
//!
//! ```text
//! vendors/<agent> ──impl VendorWire──▶ vendors::VENDORS ──▶ bind, approval_modes
//!                                             │
//!                     profile.wire() ◀────────┘──▶ worker: sign-in, usage limits
//! ```
//!
//! Every method is required, so a new agent states each answer. An agent
//! whose wire is plain ACP uses [`StandardAcp`] by name.

use crate::application::agent_execution::agents::UsageLimit;
use crate::application::agent_execution::providers::{ApprovalMode, ApprovalModeChoice};
use crate::infrastructure::acp::executions::usage_limit::UsageLimitFrame;
use serde_json::Value;

/// One agent's reading of the ACP wire where it goes beyond the protocol.
pub(crate) trait VendorWire: Send + Sync + 'static {
    /// The approval presets this agent has been verified with for the catalog
    /// model `model_id`, in the order a person is offered them.
    fn approval_modes(&self, model_id: &str) -> &'static [ApprovalModeChoice];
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

/// The wire of an agent that speaks plain ACP: Ask is its one preset, only
/// `-32000` asks for a sign-in, and it reports no usage limits.
pub(crate) struct StandardAcp;

impl StandardAcp {
    const ASK: ApprovalModeChoice = ApprovalModeChoice {
        id: ApprovalMode::Ask,
        name: "Ask",
        description: "The agent asks before it runs a command or changes a file.",
    };
}

impl VendorWire for StandardAcp {
    fn approval_modes(&self, _model_id: &str) -> &'static [ApprovalModeChoice] {
        &[Self::ASK]
    }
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
