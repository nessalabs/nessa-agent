//! Every agent's binding, and the one way composition builds one.
//!
//! ```text
//! composition ──BindingRequest──▶ bind(agent) ──▶ BoundProgram { provider, deleter, sandbox }
//! ```
//!
//! Composition never names an agent's binding type: it fills one
//! [`BindingRequest`] and calls [`bind`]. Only this module dispatches on the
//! agent (design/features/agents/agent-descriptors.md, AGENT-006).

pub mod antigravity;
pub mod claude;
pub mod codex;
pub mod discovery;
pub mod kiro;
pub mod opencode;
pub mod standard;

use crate::binding::{AcpBinding, VendorWire};
use crate::sessions::AcpConfig;
use crate::wire::ErrorReading;
use nessa_agent_domain::agent_execution::prompts::SystemPrompt;
use nessa_agent_domain::common::value_objects::{ImageMediaType, TokenLimits};
use nessa_agent_domain::model_metadata::{
    entities::ModelMetadata, value_objects::ImageInputLimits, MetadataError,
};
use nessa_agent_engine::agent_execution::agents::AgentError;
use nessa_agent_engine::agent_execution::executions::ExecutionAudit;
use nessa_agent_engine::agent_execution::providers::{
    AgentProgram, ApprovalMode, ApprovalModeChoice, BoundProgram, CredentialEnvironment,
    NativeHooksSwitch, ProcessAdmission,
};
use nessa_types::agents::{AgentDescriptor, AgentId, StandardAcpFacts};
use std::{collections::BTreeMap, ffi::OsString, path::PathBuf, sync::Arc};

/// Maximum context configured by the bundled desktop profiles.
pub const BUNDLED_CONTEXT_TOKENS: u32 = 200_000;
/// Maximum output configured by the bundled desktop profiles.
pub const BUNDLED_OUTPUT_TOKENS: u32 = 64_000;

fn binding_limits() -> TokenLimits {
    TokenLimits::new(BUNDLED_CONTEXT_TOKENS, BUNDLED_OUTPUT_TOKENS)
        .expect("valid native profile ceilings")
}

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
    /// The person's own login folder for the agent, when it runs on the login
    /// its terminal sign-in made rather than a key: `None` for every other
    /// launch.
    pub sign_in_folder: Option<PathBuf>,
    /// Who admits each local process the binding starts; `None` starts them
    /// unadmitted, for launches that touch no account.
    pub admission: Option<Arc<dyn ProcessAdmission>>,
    /// The catalog entry of a `standard-acp` agent, which its binding is built
    /// from; `None` for a compiled agent.
    pub standard: Option<Arc<StandardAcpFacts>>,
}

/// `agent`'s launch as `request` composes it, bound afresh for each start.
pub struct AcpProgram {
    agent: AgentId,
    request: BindingRequest,
}

impl AcpProgram {
    /// `agent` launched as `request` says. Nothing is checked until it is bound.
    pub fn new(agent: AgentId, request: BindingRequest) -> Self {
        Self { agent, request }
    }
}

impl AgentProgram for AcpProgram {
    fn agent(&self) -> AgentId {
        self.agent
    }

    fn credentials(&self) -> &CredentialEnvironment {
        &self.request.config.credential_environment
    }

    fn bind(
        &self,
        credentials: CredentialEnvironment,
        admission: Arc<dyn ProcessAdmission>,
    ) -> Result<BoundProgram, AgentError> {
        let mut request = self.request.clone();
        request.config.credential_environment = credentials;
        request.admission = Some(admission);
        bind(self.agent, request)
    }
}

/// How an agent that can run on the login its own terminal sign-in makes keeps
/// that login.
#[derive(Clone, Copy)]
pub struct OwnLogin {
    /// The folder the login lives in under a launch's environment, or `None`
    /// when that environment names no place for it.
    pub folder: fn(&BTreeMap<OsString, OsString>) -> Option<PathBuf>,
    /// A launch's environment as the agent is asked about its login.
    pub environment: fn(&BTreeMap<OsString, OsString>) -> BTreeMap<OsString, OsString>,
}

/// The own login of `agent`, for exactly the agents whose descriptor's
/// `ApiKeyLaunch::own_sign_in` is set
/// (`spec_program_005_own_logins_match_descriptors`).
pub fn own_login(agent: AgentId) -> Option<OwnLogin> {
    vendor(agent).and_then(|vendor| vendor.own_login)
}

/// Build `agent`'s binding from `request`.
pub fn bind(agent: AgentId, request: BindingRequest) -> Result<BoundProgram, AgentError> {
    match request.standard.clone() {
        Some(facts) if facts.entry().name == agent => bind_standard(facts, request),
        Some(_) => Err(AgentError::Configuration(format!(
            "a catalog entry for another agent was given to {}",
            agent.name()
        ))),
        None => (vendor(agent).ok_or_else(|| no_driver(agent))?.bind)(request),
    }
}

/// The approval presets a `standard-acp` agent offers for any of its models.
pub fn standard_approval_modes(model_id: &str) -> &'static [ApprovalModeChoice] {
    standard::Standard::approval_modes(model_id)
}

fn bind_standard(
    facts: Arc<StandardAcpFacts>,
    request: BindingRequest,
) -> Result<BoundProgram, AgentError> {
    let BindingRequest {
        config,
        model,
        limits,
        audit,
        prompt: _,
        approval_mode,
        native_hooks: _,
        state_directory,
        sign_in_folder,
        admission,
        standard: _,
    } = request;
    let binding = AcpBinding::<standard::Standard>::of(facts, config, &model, limits, audit)?
        .with_state_directory(state_directory)
        .with_sign_in_folder(sign_in_folder)
        .with_admission(admission)
        .with_approval_mode(approval_mode)?;
    let binding = Arc::new(binding);
    Ok(BoundProgram {
        provider: binding.clone(),
        deleter: binding,
        sandbox: standard::Standard::SANDBOX_PROFILES,
    })
}

/// The approval presets `agent`'s binding has verified for the catalog model
/// `model_id`, in the order a person is offered them.
pub fn approval_modes(agent: AgentId, model_id: &str) -> &'static [ApprovalModeChoice] {
    vendor(agent).map_or(&[], |vendor| (vendor.approval_modes)(model_id))
}

/// One agent's descriptor, its error reading and how its binding is built.
pub(crate) struct Vendor {
    /// The agent's facts.
    pub(crate) descriptor: &'static AgentDescriptor,
    /// How the agent reports sign-in failures and usage limits; its profile
    /// hands the same reading to the worker.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) errors: &'static dyn ErrorReading,
    bind: fn(BindingRequest) -> Result<BoundProgram, AgentError>,
    approval_modes: fn(&str) -> &'static [ApprovalModeChoice],
    /// The policy check of an agent that signs in with a kept API key.
    validate_policy: Option<PolicyCheck>,
    discovery: Option<discovery::Profile>,
    image_defaults: Option<fn() -> Result<ImageInputLimits, MetadataError>>,
    /// Where the agent keeps the login its terminal sign-in makes, when a
    /// launch can run on it.
    own_login: Option<OwnLogin>,
}

/// A side-effect-free check that a binding can run a model within limits,
/// with tools on or off.
type PolicyCheck = fn(&ModelMetadata, TokenLimits, bool) -> Result<(), AgentError>;

/// Every agent this SDK can bind, one entry for each descriptor.
pub(crate) const VENDORS: &[Vendor] = &[
    Vendor {
        descriptor: &nessa_types::agents::vendors::claude::DESCRIPTOR,
        discovery: Some(claude::DISCOVERY),
        errors: &claude::Claude,
        bind: bind_with::<claude::Claude>,
        approval_modes: claude::Claude::approval_modes,
        image_defaults: None,
        validate_policy: None,
        own_login: None,
    },
    Vendor {
        descriptor: &nessa_types::agents::vendors::codex::DESCRIPTOR,
        discovery: Some(codex::DISCOVERY),
        errors: &codex::Codex,
        bind: bind_with::<codex::Codex>,
        approval_modes: codex::Codex::approval_modes,
        image_defaults: Some(codex_image_limits),
        validate_policy: None,
        own_login: None,
    },
    Vendor {
        descriptor: &nessa_types::agents::vendors::opencode::DESCRIPTOR,
        discovery: None,
        errors: &opencode::Opencode,
        bind: bind_with::<opencode::Opencode>,
        approval_modes: opencode::Opencode::approval_modes,
        image_defaults: None,
        validate_policy: Some(policy_with::<opencode::Opencode>),
        own_login: None,
    },
    Vendor {
        descriptor: &nessa_types::agents::vendors::kiro::DESCRIPTOR,
        discovery: None,
        errors: &kiro::Kiro,
        bind: bind_with::<kiro::Kiro>,
        approval_modes: kiro::Kiro::approval_modes,
        image_defaults: None,
        validate_policy: Some(policy_with::<kiro::Kiro>),
        own_login: Some(kiro::OWN_LOGIN),
    },
    Vendor {
        descriptor: &nessa_types::agents::vendors::antigravity::DESCRIPTOR,
        discovery: None,
        errors: &antigravity::Antigravity,
        bind: bind_with::<antigravity::Antigravity>,
        approval_modes: antigravity::Antigravity::approval_modes,
        image_defaults: None,
        validate_policy: Some(policy_with::<antigravity::Antigravity>),
        own_login: None,
    },
];

fn vendor(agent: AgentId) -> Option<&'static Vendor> {
    VENDORS
        .iter()
        .find(|vendor| vendor.descriptor.name == agent.name())
}

fn codex_image_limits() -> Result<ImageInputLimits, MetadataError> {
    ImageInputLimits::new(
        vec![ImageMediaType::Png, ImageMediaType::Jpeg],
        5_000_000,
        2048,
        2048,
        2048,
    )
}

/// Fill missing limits for a model that already advertises image input.
/// Explicit model limits take precedence. A vendor without defaults leaves
/// the model unchanged. This pure lookup never opens a session.
///
/// # Errors
/// Returns the validation error if the vendor profile is invalid.
pub fn with_image_defaults(
    agent: AgentId,
    model: ModelMetadata,
) -> Result<ModelMetadata, MetadataError> {
    if !model.features().input().image() || model.image_input().is_some() {
        return Ok(model);
    }
    match vendor(agent).and_then(|vendor| vendor.image_defaults) {
        Some(limits) => model.with_image_input(limits()?),
        None => Ok(model),
    }
}

fn no_driver(agent: AgentId) -> AgentError {
    AgentError::Configuration(format!("no driver runs agent {}", agent.name()))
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
    match vendor(agent).and_then(|vendor| vendor.validate_policy) {
        Some(check) => check(model, limits, tools_enabled),
        None => Err(AgentError::Configuration(format!(
            "{} is not an API-key agent",
            agent.name()
        ))),
    }
}

fn bind_with<V: VendorWire<Facts = ()>>(
    request: BindingRequest,
) -> Result<BoundProgram, AgentError> {
    let BindingRequest {
        config,
        model,
        limits,
        audit,
        prompt,
        approval_mode,
        native_hooks,
        state_directory,
        sign_in_folder,
        admission,
        standard: _,
    } = request;
    let mut binding = AcpBinding::<V>::new(config, &model, limits, audit)?
        .with_state_directory(state_directory)
        .with_sign_in_folder(sign_in_folder)
        .with_admission(admission)
        .with_approval_mode(approval_mode)?;
    if V::TAKES_INSTRUCTIONS {
        binding = binding.with_native_hooks(native_hooks);
        if let Some(prompt) = prompt {
            binding = binding.with_system_prompt(prompt)?;
        }
    }
    let binding = Arc::new(binding);
    Ok(BoundProgram {
        provider: binding.clone(),
        deleter: binding,
        sandbox: V::SANDBOX_PROFILES,
    })
}

fn policy_with<V: VendorWire<Facts = ()>>(
    model: &ModelMetadata,
    limits: TokenLimits,
    tools_enabled: bool,
) -> Result<(), AgentError> {
    AcpBinding::<V>::validate_policy(model, limits, tools_enabled, true)
}

#[cfg(test)]
#[path = "../../tests/acp/vendors.rs"]
mod tests;
