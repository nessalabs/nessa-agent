//! Every agent's binding, and the one way composition builds one.
//!
//! ```text
//! composition ──BindingRequest──▶ bind(agent) ──▶ Bound { provider, deleter, sandbox }
//! ```
//!
//! Composition never names an agent's binding type: it fills one
//! [`BindingRequest`] and calls [`bind`]. Only this module dispatches on the
//! agent (design/features/agents/agent-descriptors.md, AGENT-006).

pub mod claude;
pub mod codex;
pub mod kiro;
pub mod opencode;

use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::executions::ExecutionAudit;
use crate::application::agent_execution::providers::{
    AgentProvider, ApprovalMode, ApprovalModeChoice, NativeHooksSwitch, ProviderSessionDeleter,
};
use crate::domain::agent_execution::leases::SandboxProfiles;
use crate::domain::agent_execution::prompts::SystemPrompt;
use crate::domain::common::value_objects::TokenLimits;
use crate::domain::model_metadata::entities::ModelMetadata;
use crate::infrastructure::acp::sessions::AcpConfig;
use nessa_types::agents::AgentId;
use std::{path::PathBuf, sync::Arc};

/// Everything a binding is built from. A request can be kept and bound again,
/// so a wrapper that adds a credential to each launch builds a fresh binding
/// from the same request every time.
#[derive(Clone)]
pub struct BindingRequest {
    /// The process to start and its environment.
    pub config: AcpConfig,
    /// The model the sessions run.
    pub model: ModelMetadata,
    /// The token limits of a turn.
    pub limits: TokenLimits,
    /// Where every execution is recorded.
    pub audit: Arc<dyn ExecutionAudit>,
    /// The system prompt, for an agent that can be given one; an agent that
    /// cannot runs under its own instructions and the prompt is not sent.
    pub prompt: Option<SystemPrompt>,
    /// The approval preset; one the binding has not verified for the model
    /// is refused.
    pub approval_mode: ApprovalMode,
    /// Whether a process start may let the agent run its own hooks.
    pub native_hooks: NativeHooksSwitch,
    /// A directory of this agent's own on this gateway, which composition
    /// creates: `<gateway directory>/<agent name>`. An agent that keeps
    /// sessions or state outside its process home keeps them here.
    pub state_directory: PathBuf,
}

/// A built binding: the provider that runs the agent, the way the agent
/// deletes its own record of a session, and the sandbox profiles it declares.
pub struct Bound {
    /// Runs the agent.
    pub provider: Arc<dyn AgentProvider>,
    /// Deletes the agent's own record of a session.
    pub deleter: Arc<dyn ProviderSessionDeleter>,
    /// The sandbox profiles the binding declares.
    pub sandbox: SandboxProfiles,
}

/// Build `agent`'s binding from `request`.
pub fn bind(agent: AgentId, request: BindingRequest) -> Result<Bound, AgentError> {
    let BindingRequest {
        config,
        model,
        limits,
        audit,
        prompt,
        approval_mode,
        native_hooks,
        state_directory,
    } = request;
    match agent {
        AgentId::Claude => {
            let mut binding =
                claude::sessions::ClaudeAcpProvider::new(config, &model, limits, audit)?
                    .with_approval_mode(approval_mode)?
                    .with_native_hooks(native_hooks);
            if let Some(prompt) = prompt {
                binding = binding.with_system_prompt(prompt);
            }
            Ok(bound(
                claude::sessions::ClaudeAcpProvider::SANDBOX_PROFILES,
                binding,
            ))
        }
        AgentId::Codex => {
            let mut binding =
                codex::sessions::CodexAcpProvider::new(config, &model, limits, audit)?
                    .with_approval_mode(approval_mode)?
                    .with_native_hooks(native_hooks);
            if let Some(prompt) = prompt {
                binding = binding.with_system_prompt(prompt);
            }
            Ok(bound(
                codex::sessions::CodexAcpProvider::SANDBOX_PROFILES,
                binding,
            ))
        }
        AgentId::Opencode => {
            fixed_ask(approval_mode)?;
            let binding =
                opencode::sessions::OpencodeAcpProvider::new(config, &model, limits, audit)?
                    .with_session_database(state_directory.join("sessions.sqlite3"));
            Ok(bound(
                opencode::sessions::OpencodeAcpProvider::SANDBOX_PROFILES,
                binding,
            ))
        }
        AgentId::Kiro => {
            fixed_ask(approval_mode)?;
            let binding = kiro::sessions::KiroAcpProvider::new(config, &model, limits, audit)?
                .with_state_directory(state_directory);
            Ok(bound(
                kiro::sessions::KiroAcpProvider::SANDBOX_PROFILES,
                binding,
            ))
        }
    }
}

/// The approval presets `agent`'s binding has verified for the catalog model
/// `model_id`, in the order a person is offered them.
pub fn approval_modes(agent: AgentId, model_id: &str) -> &'static [ApprovalModeChoice] {
    match agent {
        AgentId::Claude => claude::sessions::ClaudeAcpProvider::approval_modes(model_id),
        AgentId::Codex => codex::sessions::CodexAcpProvider::approval_modes(model_id),
        AgentId::Opencode => opencode::sessions::OpencodeAcpProvider::approval_modes(),
        AgentId::Kiro => kiro::sessions::KiroAcpProvider::approval_modes(),
    }
}

/// Check, without effects, that `agent`'s binding can run `model` within
/// `limits` with tools on or off, for an agent that signs in with a kept API
/// key; any other agent is refused.
pub fn validate_policy(
    agent: AgentId,
    model: &ModelMetadata,
    limits: TokenLimits,
    tools_enabled: bool,
) -> Result<(), AgentError> {
    match agent {
        AgentId::Opencode => opencode::sessions::OpencodeAcpProvider::validate_policy(
            model,
            limits,
            tools_enabled,
            true,
        ),
        AgentId::Kiro => {
            kiro::sessions::KiroAcpProvider::validate_policy(model, limits, tools_enabled, true)
        }
        AgentId::Claude | AgentId::Codex => Err(AgentError::Configuration(format!(
            "{} is not an API-key agent",
            agent.name()
        ))),
    }
}

fn fixed_ask(approval_mode: ApprovalMode) -> Result<(), AgentError> {
    if approval_mode == ApprovalMode::Ask {
        Ok(())
    } else {
        Err(AgentError::Configuration(
            "this agent's approval policy is fixed to ask".into(),
        ))
    }
}

fn bound<B: AgentProvider + ProviderSessionDeleter + 'static>(
    sandbox: SandboxProfiles,
    binding: B,
) -> Bound {
    let binding = Arc::new(binding);
    Bound {
        provider: binding.clone(),
        deleter: binding,
        sandbox,
    }
}
