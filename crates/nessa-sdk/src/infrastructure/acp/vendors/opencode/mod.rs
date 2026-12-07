//! Opencode provider configuration and tool translation for the shared ACP runtime.
//!
//! ```text
//! sessions::OpencodeAcpProvider -> Opencode profile -> shared ACP sessions
//!                                       |
//!                                 tools wire mapping
//! ```
//! Arrows show construction and calls. Shared ACP owns execution and permission
//! transport; this provider module supplies the configuration Opencode opens a
//! session from, the checks that confirm it took it, and the translation of the
//! tool frames it reports.
//!
//! This SDK module implements the provider mechanism; it does not choose Nessa's
//! supported model or credential policy. Its caller supplies model metadata to
//! the provider and the credential environment in
//! [`crate::infrastructure::acp::sessions::AcpConfig`]. The session verifies
//! that Opencode actually offers the requested model. Private HOME and XDG
//! roots prevent the binding from discovering a separate account through caller
//! configuration or `auth.json`.
//!
//! Nessa's packaged composition supplies a saved stage-scoped API key and starts
//! on the metered MiniMax M3 Zen model. Its standalone composition instead uses
//! the explicit runtime policy and `OPENCODE_API_KEY` captured when composition
//! starts. Upstream may offer other models, including free catalogue entries;
//! this module neither promises their eligibility nor forbids a caller from
//! selecting one it has independently admitted.
//!
//! Like Codex, Opencode brings its own tools rather than taking a tool set from
//! the host. It offers its session mode as an ACP config option and its
//! permission policy as configuration; this binding pins both — the mode to
//! `plan` (see `sessions::profile`) and the policy to a read-only one supplied
//! at launch (see `SESSION_POLICY` in `sessions::binding`). The second is the
//! one that bounds the session. `plan` only denies edits.
//!
//! What has been observed of Opencode, and what has not, because the two are
//! not the same and the difference decides how much to trust this module:
//! `initialize` and `session/new` were recorded off 1.18.31 by running it with
//! an empty home. That observation establishes protocol shape, not account or
//! model-call eligibility. The tool call and permission request for an MCP
//! resource read were recorded off the same binary driven by a scripted local
//! model (`opencode_live_boundary.py`, `resource-review`). Other turn shapes —
//! a mid-turn mode change, other tools — were not, because reaching a real
//! turn needs OpenCode Zen's host. Those come from the ACP specification. Each
//! module that reads one says so, and every session is
//! launched under a policy that denies everything but reading and searching.
//! That makes shipping on an assumption tolerable rather than reckless: an
//! assumption about how a tool call is framed costs less when no tool call can
//! act.
pub mod sessions;
pub(crate) mod tools;

use super::{bound, fixed_ask, BindingRequest, Bound};
use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::agents::UsageLimit;
use crate::application::agent_execution::providers::ApprovalModeChoice;
use crate::infrastructure::acp::executions::usage_limit::UsageLimitFrame;
use crate::infrastructure::acp::wire::{StandardAcp, VendorWire};
use serde_json::Value;

/// OpenCode's wire: plain ACP errors, and its one fixed preset.
pub(crate) struct Opencode;

impl VendorWire for Opencode {
    fn approval_modes(&self, _model_id: &str) -> &'static [ApprovalModeChoice] {
        sessions::OpencodeAcpProvider::approval_modes()
    }
    fn sign_in_error(&self, code: i64, data: Option<&Value>) -> bool {
        StandardAcp.sign_in_error(code, data)
    }
    fn usage_limit(&self, frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
        StandardAcp.usage_limit(frame)
    }
    fn rate_limit_report<'a>(&self, update: &'a Value) -> Option<&'a Value> {
        StandardAcp.rate_limit_report(update)
    }
}

/// Build this agent's binding from `request`.
pub(super) fn bind(request: BindingRequest) -> Result<Bound, AgentError> {
    let BindingRequest {
        config,
        model,
        limits,
        audit,
        approval_mode,
        state_directory,
        ..
    } = request;
    fixed_ask(approval_mode)?;
    let binding = sessions::OpencodeAcpProvider::new(config, &model, limits, audit)?
        .with_session_database(state_directory.join("sessions.sqlite3"));
    Ok(bound(
        sessions::OpencodeAcpProvider::SANDBOX_PROFILES,
        binding,
    ))
}

pub(super) fn validate_policy(
    model: &crate::domain::model_metadata::entities::ModelMetadata,
    limits: crate::domain::common::value_objects::TokenLimits,
    tools_enabled: bool,
) -> Result<(), AgentError> {
    sessions::OpencodeAcpProvider::validate_policy(model, limits, tools_enabled, true)
}
