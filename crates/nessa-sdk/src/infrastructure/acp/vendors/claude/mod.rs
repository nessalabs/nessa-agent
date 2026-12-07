//! Claude provider configuration and tool schemas for the shared ACP runtime.
//!
//! ```text
//! sessions::ClaudeAcpProvider -> Claude profile -> shared ACP sessions
//!                                    |
//!                                    v
//!                              tools wire mapping
//! ```
//! Arrows show construction and calls. Shared ACP owns execution and permission
//! transport; this provider module supplies configuration and tool input schemas.
mod errors;
pub mod sessions;
pub(crate) mod tools;

use super::{bound, BindingRequest, Bound};
use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::agents::UsageLimit;
use crate::application::agent_execution::providers::ApprovalModeChoice;
use crate::infrastructure::acp::executions::usage_limit::UsageLimitFrame;
use crate::infrastructure::acp::wire::VendorWire;
use serde_json::Value;

/// Claude's wire: its own sign-in and usage-limit reports.
pub(crate) struct Claude;

impl VendorWire for Claude {
    fn approval_modes(&self, model_id: &str) -> &'static [ApprovalModeChoice] {
        sessions::ClaudeAcpProvider::approval_modes(model_id)
    }
    fn sign_in_error(&self, code: i64, data: Option<&Value>) -> bool {
        errors::sign_in(code, data)
    }
    fn usage_limit(&self, frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
        errors::usage_limit(frame)
    }
    fn rate_limit_report<'a>(&self, update: &'a Value) -> Option<&'a Value> {
        update
            .get("_meta")
            .and_then(|meta| meta.get(errors::RATE_LIMIT_META))
            .filter(|value| value.is_object())
    }
}

/// Build this agent's binding from `request`.
pub(super) fn bind(request: BindingRequest) -> Result<Bound, AgentError> {
    let BindingRequest {
        config,
        model,
        limits,
        audit,
        native_hooks,
        prompt,
        approval_mode,
        ..
    } = request;
    let mut binding = sessions::ClaudeAcpProvider::new(config, &model, limits, audit)?
        .with_approval_mode(approval_mode)?
        .with_native_hooks(native_hooks);
    if let Some(prompt) = prompt {
        binding = binding.with_system_prompt(prompt);
    }
    Ok(bound(
        sessions::ClaudeAcpProvider::SANDBOX_PROFILES,
        binding,
    ))
}
