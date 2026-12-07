//! Antigravity (`agy acp`), on the standard ACP wire with config options.
//!
//! ```text
//! AcpBinding<Antigravity> -> AntigravityProfile -> shared ACP sessions
//! ```
//!
//! The profile selects the model, its thinking level and the session mode
//! through `session/set_config_option`, and checks each one reads back.
//! The wire shapes are the ones recorded from agy 1.5.25
//! (design/features/agents/antigravity.md, AGENT-020). The person's Google
//! login stays where `agy` keeps it: the process runs with the person's own
//! home, and nothing here reads it.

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
use crate::domain::model_metadata::value_objects::{
    EffortLevel, Modalities, ModelFeatures, ModelProvider,
};
use crate::infrastructure::acp::binding::{AcpBinding, LaunchHooks, VendorWire};
use crate::infrastructure::acp::executions::usage_limit::UsageLimitFrame;
use crate::infrastructure::acp::fields::{identifier, string};
use crate::infrastructure::acp::profile::AcpProfile;
use crate::infrastructure::acp::sessions::{configuration, identity, thought_level, AcpConfig};
use crate::infrastructure::acp::tools::wire::tool_call;
use crate::infrastructure::acp::wire::{ErrorReading, StandardAcp};
use crate::infrastructure::json_rpc::protocol;
use nessa_types::agents::AgentDescriptor;
use serde_json::{json, Value};
use std::{collections::BTreeMap, ffi::OsString, path::Path, sync::Arc};
use tokio::process::Command;

/// The harness name and version this profile was written against, checked
/// at `initialize`; the pinned release is the same version.
pub const HARNESS: (&str, &str) = ("Antigravity ACP Server", "1.5.25");

/// The id of Antigravity's `thought_level` option.
const EFFORT: &str = "thought_level";

/// The error `session/new` answers when no Google login is found.
const SIGNED_OUT: i64 = -32000;

const ASK: ApprovalModeChoice = ApprovalModeChoice {
    id: ApprovalMode::Ask,
    name: "Ask",
    description: "Antigravity asks before it changes a file or runs a command.",
};

const AUTO: ApprovalModeChoice = ApprovalModeChoice {
    id: ApprovalMode::Auto,
    name: "Auto",
    description:
        "Antigravity changes files and runs safe commands, and asks before anything it cannot undo.",
};

/// Antigravity's wire: standard ACP, with its signed-out error.
#[derive(Clone, Copy, Debug)]
pub struct Antigravity;

impl ErrorReading for Antigravity {
    fn sign_in_error(&self, code: i64, _data: Option<&Value>) -> bool {
        code == SIGNED_OUT
    }
    fn usage_limit(&self, frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
        StandardAcp.usage_limit(frame)
    }
    fn rate_limit_report<'a>(&self, update: &'a Value) -> Option<&'a Value> {
        StandardAcp.rate_limit_report(update)
    }
    fn declared_tool_name<'a>(&self, params: &'a Value) -> Option<&'a str> {
        StandardAcp.declared_tool_name(params)
    }
}

/// The session mode for a preset.
fn native_mode(mode: ApprovalMode) -> &'static str {
    match mode {
        ApprovalMode::Auto => "auto",
        ApprovalMode::Ask | ApprovalMode::Full => "default",
    }
}

impl VendorWire for Antigravity {
    type Profile = AntigravityProfile;
    const DESCRIPTOR: &'static AgentDescriptor =
        &nessa_types::agents::vendors::antigravity::DESCRIPTOR;
    const LAUNCH_VARIABLES: &'static [&'static str] = &[];
    const SANDBOX_PROFILES: SandboxProfiles = SandboxProfiles::HARNESS_DEFAULT;
    const TAKES_SETTINGS: bool = false;
    const PRIVATE_HOME: bool = false;
    const DELETES_IN_CONTEXT: bool = false;
    const DELETED: ProviderSessionDeletion = ProviderSessionDeletion::Acknowledged;

    fn approval_modes(_model_id: &str) -> &'static [ApprovalModeChoice] {
        &[ASK, AUTO]
    }

    fn prepare(config: AcpConfig) -> AcpConfig {
        config
    }

    fn capabilities(
        model: &ModelMetadata,
        limits: TokenLimits,
        tools_enabled: bool,
        image_input: bool,
    ) -> Result<EffectiveCapabilities, AgentError> {
        if !tools_enabled {
            return Err(AgentError::Unsupported(
                "Antigravity always runs its own tools; a text-only binding cannot be configured"
                    .into(),
            ));
        }
        if model.key().provider() != ModelProvider::of(Self::DESCRIPTOR) {
            return Err(AgentError::Configuration(
                "Antigravity runs only the Gemini models in the catalog".into(),
            ));
        }
        let text = Modalities::new(true, false, false).expect("text modality is nonempty");
        let input = Modalities::new(true, image_input, false).expect("text modality is nonempty");
        let restrictions = BindingRestrictions::new(
            ModelFeatures::new(input, text, true, true, false),
            TokenLimits::new(1_048_576, 65_536).expect("valid Antigravity ceilings"),
        );
        EffectiveCapabilities::new(model, restrictions, limits)
            .map_err(|error| AgentError::Configuration(error.to_string()))
    }

    fn profile(binding: &AcpBinding<Self>, _hooks: LaunchHooks) -> AntigravityProfile {
        AntigravityProfile {
            model: binding.effective().model().model_id().to_owned(),
            approval_mode: binding.preset(),
            effort_level: binding.effort(),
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
    ) {
    }

    fn restores_saved_context(_has_invocations: bool) -> bool {
        true
    }

    fn model_change_context(binding: &AcpBinding<Self>) -> Option<String> {
        Some(identity::model_change_context(binding.config(), None))
    }
}

/// Antigravity's session contract: the model, thinking level and mode this
/// binding selects and holds the session to.
#[derive(Clone)]
pub(crate) struct AntigravityProfile {
    model: String,
    approval_mode: ApprovalMode,
    effort_level: Option<EffortLevel>,
}

impl AcpProfile for AntigravityProfile {
    fn errors(&self) -> &'static dyn ErrorReading {
        &Antigravity
    }

    fn validate_initialize(&self, result: &Value) -> Result<(), AgentError> {
        let (name, version) = HARNESS;
        if result.pointer("/agentInfo/name").and_then(Value::as_str) != Some(name)
            || result.pointer("/agentInfo/version").and_then(Value::as_str) != Some(version)
        {
            return Err(protocol("requires Antigravity ACP 1.5.25"));
        }
        Ok(())
    }

    fn new_session_params(&self, config: &AcpConfig, _: &EffectiveCapabilities) -> Value {
        json!({"cwd": config.workspace, "mcpServers": config.mcp_server_entries()})
    }

    fn session_configuration(&self, session_id: &str) -> Vec<Value> {
        [json!({"sessionId": session_id, "configId": "model", "value": self.model})]
            .into_iter()
            .chain(
                self.effort_level
                    .iter()
                    .map(|level| thought_level::selection(session_id, EFFORT, level)),
            )
            .chain([
                json!({"sessionId": session_id, "configId": "mode", "value": native_mode(self.approval_mode)}),
            ])
            .collect()
    }

    fn verified_approval_mode(&self, _: &EffectiveCapabilities, mode: ApprovalMode) -> bool {
        matches!(mode, ApprovalMode::Ask | ApprovalMode::Auto)
    }

    fn change_approval_mode(
        &mut self,
        session_id: &str,
        mode: ApprovalMode,
    ) -> Result<Value, AgentError> {
        self.approval_mode = mode;
        Ok(json!({"sessionId": session_id, "configId": "mode", "value": native_mode(mode)}))
    }

    fn effort_option(&self) -> Option<&'static str> {
        Some(EFFORT)
    }

    fn change_effort_level(
        &mut self,
        session_id: &str,
        level: EffortLevel,
    ) -> Result<Value, AgentError> {
        let request = thought_level::selection(session_id, EFFORT, &level);
        self.effort_level = Some(level);
        Ok(request)
    }

    fn verify_session(
        &self,
        result: &Value,
        _: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError> {
        configuration::verify_config(
            result,
            &self.model,
            configured.then_some(native_mode(self.approval_mode)),
        )?;
        thought_level::verify_selected(result, EFFORT, self.effort_level.as_ref(), configured)
    }

    fn verify_update(
        &self,
        kind: &str,
        update: &Value,
        capabilities: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError> {
        match kind {
            "config_option_update" => self.verify_session(update, capabilities, configured),
            "current_mode_update" => {
                let reported = string(update, "currentModeId")?;
                if reported == native_mode(self.approval_mode)
                    || (!configured && reported == native_mode(ApprovalMode::Ask))
                {
                    Ok(())
                } else {
                    Err(protocol("approval mode changed"))
                }
            }
            _ => Ok(()),
        }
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

#[cfg(test)]
#[path = "../../../../../tests/infrastructure/acp/vendors/antigravity.rs"]
mod tests;
