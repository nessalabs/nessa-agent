//! Kiro provider configuration and tool translation for the shared ACP runtime.
//!
//! ```text
//! sessions::KiroAcpProvider -> Kiro profile -> shared ACP sessions
//!                                   |
//!                             tools wire mapping
//! ```
//! Arrows show construction and calls. Shared ACP owns execution and permission
//! transport; this module supplies how Kiro is launched, which of Kiro's own
//! agents a session runs as, the checks that confirm Kiro took it, and the
//! translation of the tool frames Kiro reports.
//!
//! Kiro is driven on its `v2` agent engine (`kiro-cli acp --agent-engine v2`).
//! That engine names itself and its version in `initialize`, which is what the
//! version pin is checked against, and it offers Kiro's agents (`kiro_default`,
//! `kiro_planner`, `kiro_guide`, and any the workspace defines) as ACP session
//! modes. A conversation's model, for this binding, is the Kiro agent it runs
//! as: each Kiro agent decides its own model, and Kiro's service routes it.
//!
//! The wire shapes read here are the ones recorded off the `v2` engine in
//! KiroCrew's frame fixtures (`test/fixtures/acp_frames/kiro/`, kiro-cli 2.21
//! through 3.1.0). The pinned 3.8.0 was not run where this was written.
pub mod sessions;
pub(crate) mod tools;

use super::{bound, fixed_ask, BindingRequest, Bound};
use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::agents::UsageLimit;
use crate::application::agent_execution::providers::ApprovalModeChoice;
use crate::infrastructure::acp::executions::usage_limit::UsageLimitFrame;
use crate::infrastructure::acp::wire::{StandardAcp, VendorWire};
use serde_json::Value;

/// Kiro's wire: plain ACP errors, and its one fixed preset.
pub(crate) struct Kiro;

impl VendorWire for Kiro {
    fn approval_modes(&self, _model_id: &str) -> &'static [ApprovalModeChoice] {
        sessions::KiroAcpProvider::approval_modes()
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
    let binding = sessions::KiroAcpProvider::new(config, &model, limits, audit)?
        .with_state_directory(state_directory);
    Ok(bound(sessions::KiroAcpProvider::SANDBOX_PROFILES, binding))
}

pub(super) fn validate_policy(
    model: &crate::domain::model_metadata::entities::ModelMetadata,
    limits: crate::domain::common::value_objects::TokenLimits,
    tools_enabled: bool,
) -> Result<(), AgentError> {
    sessions::KiroAcpProvider::validate_policy(model, limits, tools_enabled, true)
}
