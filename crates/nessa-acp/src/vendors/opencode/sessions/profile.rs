use super::super::tools::wire::{self, ObservedTool};
use crate::fields::string;
use crate::json_rpc::protocol;
use crate::profile::AcpProfile;
use crate::sessions::{configuration, AcpConfig};
use crate::wire::ErrorReading;
use nessa_agent_domain::agent_execution::tools::ToolCallUpdate;
use nessa_agent_domain::effective_capabilities::value_objects::EffectiveCapabilities;
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::executions::ExecutionRequest;
use nessa_agent_ports::agent_execution::providers::{ApprovalMode, ModelChangeTiming};
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use serde_json::{json, Value};
use std::collections::HashMap;

/// The agent this profile is written against, as it names itself.
///
/// Opencode's ACP server is part of Opencode itself rather than a separate
/// adapter package, so the name checked here is the agent's own. A machine
/// running an Opencode this profile has not read the wire behaviour of is one
/// it refuses rather than guesses at.
pub(super) const HARNESS: &str = "OpenCode";

/// The session mode this binding runs Opencode in, and the one Opencode opens
/// every session in.
///
/// Opencode offers `build` and `plan`. `plan` denies the `edit` tool outside
/// its own plans directory, so only `build` can do the work a person asks for.
/// The mode is not the bound: what a session may do without an answer from
/// Nessa is the permission policy its process is launched with, which is
/// `SESSION_POLICY` in `sessions::launch` and is in force from the process's
/// first instruction.
pub(super) const MODE: &str = "build";

/// Opencode's session contract: what this binding selects, checks, and retains.
#[derive(Clone)]
pub(crate) struct OpencodeProfile {
    model: String,
    approval_mode: ApprovalMode,
    tools: HashMap<String, ObservedTool>,
}

impl OpencodeProfile {
    pub(super) fn new(model: &str, approval_mode: ApprovalMode) -> Self {
        Self {
            model: model.to_owned(),
            approval_mode,
            tools: HashMap::new(),
        }
    }
}

fn accepted(mode: ApprovalMode) -> Result<ApprovalMode, AgentError> {
    match mode {
        ApprovalMode::Ask | ApprovalMode::Full => Ok(mode),
        ApprovalMode::Auto => Err(AgentError::Unsupported(
            "Opencode has no mode that decides for itself what to ask".into(),
        )),
    }
}

impl AcpProfile for OpencodeProfile {
    /// No steering is advertised, so nothing is steered to outlive a cancel.
    fn steer_outlives_cancel(&self) -> bool {
        false
    }
    fn errors(&self) -> &'static dyn ErrorReading {
        &super::super::Opencode
    }

    fn validate_initialize(&self, result: &Value) -> Result<(), AgentError> {
        if result.pointer("/agentInfo/name").and_then(Value::as_str) != Some(HARNESS) {
            return Err(protocol("requires Opencode"));
        }
        Ok(())
    }

    fn started_program(&self) -> Option<&'static str> {
        crate::profile::started_program(&nessa_types::agents::vendors::opencode::DESCRIPTOR)
    }

    fn new_session_params(&self, config: &AcpConfig, _: &EffectiveCapabilities) -> Value {
        let servers = config.mcp_server_entries();
        json!({"cwd":config.workspace,"mcpServers":servers})
    }

    fn session_configuration(&self, session_id: &str) -> Vec<Value> {
        vec![
            json!({"sessionId":session_id,"configId":"model","value":self.model}),
            json!({"sessionId":session_id,"configId":"mode","value":MODE}),
        ]
    }

    fn change_model(
        &mut self,
        session_id: &str,
        capabilities: &EffectiveCapabilities,
        _served_model_id: Option<&str>,
    ) -> Result<Value, AgentError> {
        self.model = capabilities.model().model_id().to_owned();
        Ok(json!({"sessionId":session_id,"configId":"model","value":self.model}))
    }

    fn retain_model_configuration(
        &mut self,
        capabilities: &EffectiveCapabilities,
        _served_model_id: Option<&str>,
        mode: ApprovalMode,
        _: Option<EffortLevel>,
    ) -> Result<(), AgentError> {
        self.approval_mode = accepted(mode)?;
        self.model = capabilities.model().model_id().to_owned();
        Ok(())
    }

    fn confirm_model(
        &mut self,
        result: &Value,
        capabilities: &EffectiveCapabilities,
    ) -> Result<(ApprovalMode, Option<EffortLevel>, ModelChangeTiming), AgentError> {
        self.retain_model_configuration(capabilities, None, self.approval_mode, None)?;
        self.verify_session(result, capabilities, true)?;
        Ok((self.approval_mode, None, ModelChangeTiming::NextTurn))
    }

    fn verified_approval_mode(&self, _: &EffectiveCapabilities, mode: ApprovalMode) -> bool {
        accepted(mode).is_ok()
    }

    /// Opencode's permission policy is fixed at launch: it asks either way, and
    /// in Full Nessa allows each ask.
    fn change_approval_mode(
        &mut self,
        _session_id: &str,
        mode: ApprovalMode,
    ) -> Result<Option<Value>, AgentError> {
        self.approval_mode = accepted(mode)?;
        Ok(None)
    }

    fn host_preset(&self) -> Option<ApprovalMode> {
        Some(self.approval_mode)
    }

    fn verify_session(
        &self,
        result: &Value,
        _: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError> {
        configuration::verify_config(result, &self.model, configured.then_some(MODE))
    }

    fn verify_update(
        &self,
        kind: &str,
        update: &Value,
        _: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError> {
        match kind {
            "config_option_update" => {
                configuration::verify_config(update, &self.model, configured.then_some(MODE))
            }
            "current_mode_update" => {
                if string(update, "currentModeId")? == MODE {
                    Ok(())
                } else {
                    Err(protocol("session mode changed"))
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

    fn begin_execution(&mut self) {
        self.tools.clear();
    }

    fn tool_call(&mut self, value: &Value) -> Result<ToolCallUpdate, AgentError> {
        wire::tool_call(value, &mut self.tools)
    }

    fn permission_input(&self, request: &Value) -> Result<ToolReviewInput, AgentError> {
        wire::permission_input(request, &self.tools)
    }

    fn traced_tool_name(&self, id: &str) -> Option<String> {
        self.tools.get(id).and_then(wire::ObservedTool::traced_name)
    }
}
