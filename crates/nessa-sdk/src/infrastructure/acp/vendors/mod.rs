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
use crate::infrastructure::acp::wire::VendorWire;
use nessa_types::agents::{AgentDescriptor, AgentId};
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
    (vendor(agent).bind)(request)
}

/// The approval presets `agent`'s binding has verified for the catalog model
/// `model_id`, in the order a person is offered them.
pub fn approval_modes(agent: AgentId, model_id: &str) -> &'static [ApprovalModeChoice] {
    vendor(agent).wire.approval_modes(model_id)
}

/// One agent's descriptor, its wire and how its binding is built.
pub(crate) struct Vendor {
    /// The agent's facts.
    pub(crate) descriptor: &'static AgentDescriptor,
    /// Where the agent's wire differs from plain ACP.
    pub(crate) wire: &'static dyn VendorWire,
    bind: fn(BindingRequest) -> Result<Bound, AgentError>,
    /// The policy check of an agent that signs in with a kept API key.
    validate_policy: Option<PolicyCheck>,
}

/// A side-effect-free check that a binding can run a model within limits,
/// with tools on or off.
type PolicyCheck = fn(&ModelMetadata, TokenLimits, bool) -> Result<(), AgentError>;

/// Every agent this SDK can bind, one entry for each descriptor.
pub(crate) const VENDORS: &[Vendor] = &[
    Vendor {
        descriptor: &nessa_types::agents::vendors::claude::DESCRIPTOR,
        wire: &claude::Claude,
        bind: claude::bind,
        validate_policy: None,
    },
    Vendor {
        descriptor: &nessa_types::agents::vendors::codex::DESCRIPTOR,
        wire: &codex::Codex,
        bind: codex::bind,
        validate_policy: None,
    },
    Vendor {
        descriptor: &nessa_types::agents::vendors::opencode::DESCRIPTOR,
        wire: &opencode::Opencode,
        bind: opencode::bind,
        validate_policy: Some(opencode::validate_policy),
    },
    Vendor {
        descriptor: &nessa_types::agents::vendors::kiro::DESCRIPTOR,
        wire: &kiro::Kiro,
        bind: kiro::bind,
        validate_policy: Some(kiro::validate_policy),
    },
];

fn vendor(agent: AgentId) -> &'static Vendor {
    let name = agent.descriptor().name;
    VENDORS
        .iter()
        .find(|vendor| vendor.descriptor.name == name)
        .expect("every descriptor has a vendor entry")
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
    match vendor(agent).validate_policy {
        Some(check) => check(model, limits, tools_enabled),
        None => Err(AgentError::Configuration(format!(
            "{} is not an API-key agent",
            agent.name()
        ))),
    }
}

pub(super) fn fixed_ask(approval_mode: ApprovalMode) -> Result<(), AgentError> {
    if approval_mode == ApprovalMode::Ask {
        Ok(())
    } else {
        Err(AgentError::Configuration(
            "this agent's approval policy is fixed to ask".into(),
        ))
    }
}

pub(super) fn bound<B: AgentProvider + ProviderSessionDeleter + 'static>(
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

#[cfg(test)]
#[path = "../../../../tests/infrastructure/acp/vendors.rs"]
mod tests;
