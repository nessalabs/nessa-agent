//! Codex provider configuration and tool translation for the shared ACP runtime.
//!
//! ```text
//! sessions::CodexAcpProvider -> Codex profile -> shared ACP sessions
//!                                   |
//!                             tools wire mapping
//! ```
//! Arrows show construction and calls. Shared ACP owns execution and permission
//! transport; this provider module supplies the configuration Codex opens a
//! session from, the checks that confirm it took it, and the translation of
//! Codex's own tool frames.
//!
//! Codex differs from a harness whose tool set the host configures: it brings
//! its own shell and patch tools, runs them in a sandbox it owns, and asks only
//! when an action leaves that sandbox. This module does not pretend otherwise.
//! It pins the least permissive preset Codex offers, so that everything leaving
//! the sandbox is answered by Nessa's permission owner, and carries everything
//! Codex reports about the rest through as observations. Launch configuration
//! requests user hooks and the legacy notify command off. The pinned loader
//! still applies legacy managed configuration after that request, and ACP
//! exposes no effective setting, so the profile reports native hook suppression
//! as unsupported. The session still starts.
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

/// Codex's wire: its own sign-in and usage-limit reports.
pub(crate) struct Codex;

impl VendorWire for Codex {
    fn approval_modes(&self, model_id: &str) -> &'static [ApprovalModeChoice] {
        sessions::CodexAcpProvider::approval_modes(model_id)
    }
    fn sign_in_error(&self, code: i64, data: Option<&Value>) -> bool {
        errors::sign_in(code, data)
    }
    fn usage_limit(&self, frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
        errors::usage_limit(frame)
    }
    fn rate_limit_report<'a>(&self, _update: &'a Value) -> Option<&'a Value> {
        None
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
    let mut binding = sessions::CodexAcpProvider::new(config, &model, limits, audit)?
        .with_approval_mode(approval_mode)?
        .with_native_hooks(native_hooks);
    if let Some(prompt) = prompt {
        binding = binding.with_system_prompt(prompt);
    }
    Ok(bound(sessions::CodexAcpProvider::SANDBOX_PROFILES, binding))
}
