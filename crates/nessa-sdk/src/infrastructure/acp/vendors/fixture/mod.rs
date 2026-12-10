//! The test-only fixture agent, on the standard ACP wire.
//!
//! ```text
//! AcpBinding<Fixture> -> FixtureProfile -> shared ACP sessions
//! ```
//!
//! It states every [`VendorWire`] answer plainly and reads every error,
//! tool frame and permission request the standard way, so a run of it shows
//! what shared code does for an agent no code names
//! (design/features/agents/agent-descriptors.md, AGENT-002). Its program is
//! the scripted ACP agent (`scripts/mcp-test-server/scripted-agent.mjs quokka`).

#![allow(clippy::disallowed_types)]

use crate::application::agent_execution::agents::{AgentError, UsageLimit};
use crate::application::agent_execution::executions::ExecutionRequest;
use crate::application::agent_execution::providers::{
    ApprovalMode, ApprovalModeChoice, HarnessHost, HarnessLaunch, ProviderSessionDeletion,
};
use crate::application::agent_execution::tools::ToolReviewInput;
use crate::domain::agent_execution::leases::SandboxProfiles;
use crate::domain::agent_execution::tools::ToolCallUpdate;
use crate::domain::common::value_objects::TokenLimits;
use crate::domain::effective_capabilities::value_objects::{
    BindingRestrictions, EffectiveCapabilities,
};
use crate::domain::model_metadata::entities::ModelMetadata;
use crate::domain::model_metadata::value_objects::{Modalities, ModelFeatures, ModelProvider};
use crate::infrastructure::acp::binding::{AcpBinding, LaunchHooks, VendorWire};
use crate::infrastructure::acp::executions::usage_limit::UsageLimitFrame;
use crate::infrastructure::acp::fields::identifier;
use crate::infrastructure::acp::profile::AcpProfile;
use crate::infrastructure::acp::sessions::{identity, AcpConfig};
use crate::infrastructure::acp::tools::wire::tool_call;
use crate::infrastructure::acp::wire::{ErrorReading, StandardAcp};
use crate::infrastructure::json_rpc::protocol;
use nessa_types::agents::AgentDescriptor;
use serde_json::{json, Value};
use std::{collections::BTreeMap, ffi::OsString, path::Path, sync::Arc};
use tokio::process::Command;

/// The harness name the scripted agent reports for the fixture; its version
/// is held to the fixture's band by the program's admission.
pub const HARNESS: &str = "Quokka ACP";

/// The fixture agent's wire: standard ACP throughout.
#[derive(Clone, Copy, Debug)]
pub struct Fixture;

impl ErrorReading for Fixture {
    fn sign_in_error(&self, code: i64, data: Option<&Value>) -> bool {
        StandardAcp.sign_in_error(code, data)
    }
    fn usage_limit(&self, frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
        StandardAcp.usage_limit(frame)
    }
    fn reads_usage(&self, _frame: &UsageLimitFrame<'_>) -> bool {
        false
    }
    fn rate_limit_report<'a>(&self, update: &'a Value) -> Option<&'a Value> {
        StandardAcp.rate_limit_report(update)
    }
    fn declared_tool_name<'a>(&self, params: &'a Value) -> Option<&'a str> {
        StandardAcp.declared_tool_name(params)
    }
}

/// Ask alone, with the agent's own instructions and no live settings.
impl VendorWire for Fixture {
    type Profile = FixtureProfile;
    const DESCRIPTOR: &'static AgentDescriptor = &nessa_types::agents::vendors::fixture::DESCRIPTOR;
    const LAUNCH_VARIABLES: &'static [&'static str] = &[];
    const SANDBOX_PROFILES: SandboxProfiles = SandboxProfiles::HARNESS_DEFAULT;
    const TAKES_INSTRUCTIONS: bool = false;
    const PRIVATE_HOME: bool = false;
    const DELETES_IN_CONTEXT: bool = false;
    const DELETED: ProviderSessionDeletion = ProviderSessionDeletion::Acknowledged;

    fn approval_modes(_model_id: &str) -> &'static [ApprovalModeChoice] {
        const ASK: ApprovalModeChoice = ApprovalModeChoice {
            id: ApprovalMode::Ask,
            name: "Ask",
            description: "Quokka asks before every tool call.",
        };
        &[ASK]
    }

    fn prepare(config: AcpConfig) -> AcpConfig {
        config
    }

    fn capabilities(
        model: &ModelMetadata,
        limits: TokenLimits,
        _tools_enabled: bool,
        image_input: bool,
    ) -> Result<EffectiveCapabilities, AgentError> {
        if model.key().provider() != ModelProvider::of(Self::DESCRIPTOR) {
            return Err(AgentError::Configuration(
                "Quokka runs only its own catalog models".into(),
            ));
        }
        let text = Modalities::new(true, false, false).expect("text modality is nonempty");
        let input = Modalities::new(true, image_input, false).expect("text modality is nonempty");
        let restrictions = BindingRestrictions::new(
            ModelFeatures::new(input, text, true, false, false),
            TokenLimits::new(200_000, 64_000).expect("valid fixture ceilings"),
        );
        EffectiveCapabilities::new(model, restrictions, limits)
            .map_err(|error| AgentError::Configuration(error.to_string()))
    }

    fn profile(_binding: &AcpBinding<Self>, _hooks: LaunchHooks) -> FixtureProfile {
        FixtureProfile
    }

    fn launch_environment(
        _binding: &AcpBinding<Self>,
        _allowed: bool,
    ) -> BTreeMap<OsString, OsString> {
        BTreeMap::new()
    }

    fn host_launch(
        _binding: &AcpBinding<Self>,
        _host: &Arc<dyn HarnessHost>,
        _allowed: bool,
    ) -> HarnessLaunch {
        HarnessLaunch::default()
    }

    fn finish_command(
        _binding: &AcpBinding<Self>,
        _command: &mut Command,
        _allowed: bool,
        _private_home: Option<&Path>,
    ) {
    }

    fn restores_saved_context(_has_invocations: bool) -> bool {
        true
    }

    fn model_change_context(binding: &AcpBinding<Self>) -> Option<String> {
        Some(identity::model_change_context(binding.config(), None))
    }
}

/// The fixture's session strategy: a session with nothing to configure.
#[derive(Clone)]
pub(crate) struct FixtureProfile;

impl AcpProfile for FixtureProfile {
    fn errors(&self) -> &'static dyn ErrorReading {
        &Fixture
    }

    fn steer_outlives_cancel(&self) -> bool {
        false
    }

    fn validate_initialize(&self, result: &Value) -> Result<(), AgentError> {
        if result.pointer("/agentInfo/name").and_then(Value::as_str) != Some(HARNESS) {
            return Err(protocol("requires the Quokka ACP fixture"));
        }
        Ok(())
    }

    fn started_program(&self) -> Option<&'static str> {
        crate::infrastructure::acp::profile::started_program(
            &nessa_types::agents::vendors::fixture::DESCRIPTOR,
        )
    }

    fn new_session_params(&self, config: &AcpConfig, _: &EffectiveCapabilities) -> Value {
        json!({"cwd": config.workspace, "mcpServers": config.mcp_server_entries()})
    }

    fn session_configuration(&self, _session_id: &str) -> Vec<Value> {
        Vec::new()
    }

    fn verified_approval_mode(&self, _: &EffectiveCapabilities, mode: ApprovalMode) -> bool {
        mode == ApprovalMode::Ask
    }

    fn verify_session(
        &self,
        _result: &Value,
        _: &EffectiveCapabilities,
        _configured: bool,
    ) -> Result<(), AgentError> {
        Ok(())
    }

    fn verify_update(
        &self,
        _kind: &str,
        _update: &Value,
        _: &EffectiveCapabilities,
        _configured: bool,
    ) -> Result<(), AgentError> {
        Ok(())
    }

    fn validate_execution(
        &self,
        input: &ExecutionRequest,
        capabilities: &EffectiveCapabilities,
    ) -> Result<(), AgentError> {
        if input.reserved_output_tokens != capabilities.limits().max_output() {
            return Err(AgentError::InvalidInput(
                "output reservation must equal this binding's configured output ceiling".into(),
            ));
        }
        Ok(())
    }

    fn begin_execution(&mut self) {}

    fn tool_call(&mut self, value: &Value) -> Result<ToolCallUpdate, AgentError> {
        tool_call(value)
    }

    fn permission_input(&self, request: &Value) -> Result<ToolReviewInput, AgentError> {
        let tool = request
            .get("toolCall")
            .ok_or_else(|| protocol("missing permission tool"))?;
        identifier(tool, "toolCallId")?;
        let name = tool
            .get("title")
            .and_then(Value::as_str)
            .filter(|title| !title.is_empty())
            .ok_or_else(|| protocol("permission request names no tool"))?;
        let arguments = tool
            .get("rawInput")
            .filter(|arguments| arguments.is_object())
            .ok_or_else(|| protocol("permission request carries no reviewable input"))?;
        Ok(ToolReviewInput {
            name: name.to_owned(),
            arguments_json: arguments.to_string(),
        })
    }
}
