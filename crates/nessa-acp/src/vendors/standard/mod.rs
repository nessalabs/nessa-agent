//! A `standard-acp` agent the catalog lists, on the standard ACP wire.
//!
//! ```text
//! catalog entry -> AcpBinding<Standard> -> StandardProfile -> shared ACP sessions
//! ```
//!
//! Every answer is the kind's plain one: Ask only, no instructions, no live
//! settings, standard error and permission reading
//! (design/features/agents/pluggable-agent-registry.md, AGENT-036).

#![allow(clippy::disallowed_types)]

use crate::binding::{AcpBinding, LaunchHooks, VendorWire};
use crate::executions::usage_limit::UsageLimitFrame;
use crate::fields::identifier;
use crate::json_rpc::protocol;
use crate::profile::AcpProfile;
use crate::sessions::AcpConfig;
use crate::tools::wire::tool_call;
use crate::wire::{ErrorReading, StandardAcp};
use nessa_agent_domain::agent_execution::leases::SandboxProfiles;
use nessa_agent_domain::agent_execution::tools::ToolCallUpdate;
use nessa_agent_domain::common::value_objects::TokenLimits;
use nessa_agent_domain::effective_capabilities::value_objects::{
    BindingRestrictions, EffectiveCapabilities,
};
use nessa_agent_domain::model_metadata::entities::ModelMetadata;
use nessa_agent_domain::model_metadata::value_objects::{Modalities, ModelFeatures, ModelProvider};
use nessa_agent_ports::agent_execution::agents::{AgentError, UsageLimit};
use nessa_agent_ports::agent_execution::executions::ExecutionRequest;
use nessa_agent_ports::agent_execution::providers::{
    ApprovalMode, ApprovalModeChoice, HarnessHost, HarnessLaunch, ProviderSessionDeletion,
};
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use nessa_types::agents::{AgentDescriptor, StandardAcpFacts};
use serde_json::{json, Value};
use std::{collections::BTreeMap, ffi::OsString, path::Path, sync::Arc};
use tokio::process::Command;

/// A catalog agent's wire: standard ACP throughout.
#[derive(Clone, Copy, Debug)]
pub struct Standard;

impl ErrorReading for Standard {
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
    fn failure_capability(&self) -> Option<Value> {
        None
    }
    fn turn_failure(&self, _result: &Value) -> Option<AgentError> {
        None
    }
}

/// Ask alone, with the agent's own instructions and no live settings.
impl VendorWire for Standard {
    type Profile = StandardProfile;
    type Facts = Arc<StandardAcpFacts>;
    fn descriptor(facts: &Arc<StandardAcpFacts>) -> &'static AgentDescriptor {
        facts.descriptor()
    }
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
            description: "The agent asks before every tool call.",
        };
        &[ASK]
    }

    fn prepare(config: AcpConfig) -> AcpConfig {
        config
    }

    fn capabilities(
        facts: &Arc<StandardAcpFacts>,
        model: &ModelMetadata,
        limits: TokenLimits,
        _tools_enabled: bool,
        image_input: bool,
    ) -> Result<EffectiveCapabilities, AgentError> {
        if model.key().provider() != ModelProvider::of(facts.descriptor()) {
            return Err(AgentError::Configuration(format!(
                "{} runs only its own catalog models",
                facts.descriptor().display_name
            )));
        }
        let text = Modalities::new(true, false, false).expect("text modality is nonempty");
        let input = Modalities::new(true, image_input, false).expect("text modality is nonempty");
        let restrictions = BindingRestrictions::new(
            ModelFeatures::new(input, text, true, false, false),
            TokenLimits::new(
                nessa_types::agents::standard::ENABLED_CONTEXT_TOKENS,
                nessa_types::agents::standard::ENABLED_OUTPUT_TOKENS,
            )
            .expect("valid catalog agent ceilings"),
        );
        EffectiveCapabilities::new(model, restrictions, limits)
            .map_err(|error| AgentError::Configuration(error.to_string()))
    }

    fn profile(binding: &AcpBinding<Self>, _hooks: LaunchHooks) -> StandardProfile {
        StandardProfile {
            facts: binding.facts().clone(),
        }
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
    ) -> Result<(), AgentError> {
        Ok(())
    }

    fn restores_saved_context(_has_invocations: bool) -> bool {
        true
    }

    fn model_change_context(_binding: &AcpBinding<Self>) -> Option<String> {
        None
    }
}

/// A catalog agent's session strategy: a session with nothing to configure.
#[derive(Clone)]
pub(crate) struct StandardProfile {
    facts: Arc<StandardAcpFacts>,
}

impl AcpProfile for StandardProfile {
    fn errors(&self) -> &'static dyn ErrorReading {
        &Standard
    }

    fn steer_outlives_cancel(&self) -> bool {
        false
    }

    fn validate_initialize(&self, result: &Value) -> Result<(), AgentError> {
        if result.pointer("/agentInfo/name").and_then(Value::as_str)
            != Some(self.facts.entry().harness.as_str())
        {
            return Err(protocol(
                "the agent reported another harness than its catalog entry",
            ));
        }
        Ok(())
    }

    fn started_program(&self) -> Option<&'static str> {
        crate::profile::started_program(self.facts.descriptor())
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
        let mut update = tool_call(value)?;
        if let Some(name) = value
            .get("name")
            .and_then(Value::as_str)
            .filter(|name| nessa_agent_domain::agent_execution::tools::is_valid_tool_name(name))
        {
            update = update.with_tool_name(name);
        } else if let Some(title) = value
            .get("title")
            .and_then(Value::as_str)
            .filter(|title| nessa_agent_domain::agent_execution::tools::is_valid_tool_name(title))
        {
            update = update.with_tool_name(title);
        } else if let Some(kind) = *update.kind() {
            update = update.with_tool_name(crate::tools::wire::kind_spelling(kind));
        }
        Ok(update)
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

#[cfg(test)]
#[path = "../../../tests/acp/vendors/standard.rs"]
mod tests;
