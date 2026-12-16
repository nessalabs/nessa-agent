use super::super::tools::wire::{self, ObservedTool};
use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::executions::ExecutionRequest;
use crate::application::agent_execution::providers::{ApprovalMode, ModelChangeTiming};
use crate::application::agent_execution::tools::ToolReviewInput;
use crate::domain::agent_execution::tools::ToolCallUpdate;
use crate::domain::effective_capabilities::value_objects::EffectiveCapabilities;
use crate::domain::model_metadata::value_objects::EffortLevel;
use crate::infrastructure::acp::fields::string;
use crate::infrastructure::acp::profile::AcpProfile;
use crate::infrastructure::acp::sessions::AcpConfig;
use crate::infrastructure::acp::wire::ErrorReading;
use crate::infrastructure::json_rpc::protocol;
use serde_json::{json, Value};
use std::collections::HashMap;

pub(super) const HARNESS: &str = "Kiro CLI Agent";

const SET_MODE: &str = "session/set_mode";

#[derive(Clone)]
pub(crate) struct KiroProfile {
    agent: String,
    heard: Option<String>,
    tools: HashMap<String, ObservedTool>,
}

impl KiroProfile {
    pub(super) fn new(agent: &str) -> Self {
        Self {
            agent: agent.to_owned(),
            heard: None,
            tools: HashMap::new(),
        }
    }

    fn selection(&self, session_id: &str) -> Value {
        json!({"sessionId": session_id, "modeId": self.agent})
    }
}

fn offered_agents(result: &Value) -> Result<Option<Vec<&str>>, AgentError> {
    let Some(modes) = result.get("modes") else {
        return Ok(None);
    };
    let available = modes
        .get("availableModes")
        .and_then(Value::as_array)
        .ok_or_else(|| protocol("Kiro answered modes without availableModes"))?;
    available
        .iter()
        .map(|mode| {
            mode.get("id")
                .and_then(Value::as_str)
                .ok_or_else(|| protocol("Kiro offered an agent without an id"))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

fn current_agent(result: &Value) -> Option<&str> {
    result
        .pointer("/modes/currentModeId")
        .and_then(Value::as_str)
}

impl AcpProfile for KiroProfile {
    /// No steering is advertised, so nothing is steered to outlive a cancel.
    fn steer_outlives_cancel(&self) -> bool {
        false
    }
    fn errors(&self) -> &'static dyn ErrorReading {
        &super::super::Kiro
    }

    fn validate_initialize(&self, result: &Value) -> Result<(), AgentError> {
        if result.pointer("/agentInfo/name").and_then(Value::as_str) != Some(HARNESS) {
            return Err(protocol("requires Kiro CLI on its v2 agent engine"));
        }
        Ok(())
    }

    fn started_program(&self) -> Option<&'static str> {
        crate::infrastructure::acp::profile::started_program(
            &nessa_types::agents::vendors::kiro::DESCRIPTOR,
        )
    }

    fn new_session_params(&self, config: &AcpConfig, _: &EffectiveCapabilities) -> Value {
        json!({"cwd": config.workspace, "mcpServers": config.mcp_server_entries()})
    }

    fn session_configuration(&self, session_id: &str) -> Vec<Value> {
        vec![self.selection(session_id)]
    }

    fn configuration_method(&self) -> &'static str {
        SET_MODE
    }

    fn change_model(
        &mut self,
        session_id: &str,
        capabilities: &EffectiveCapabilities,
        _served_model_id: Option<&str>,
    ) -> Result<Value, AgentError> {
        self.agent = capabilities.model().model_id().to_owned();
        self.heard = None;
        Ok(self.selection(session_id))
    }

    fn verified_approval_mode(&self, _: &EffectiveCapabilities, mode: ApprovalMode) -> bool {
        mode == ApprovalMode::Ask
    }

    fn retain_model_configuration(
        &mut self,
        capabilities: &EffectiveCapabilities,
        _served_model_id: Option<&str>,
        mode: ApprovalMode,
        _: Option<EffortLevel>,
    ) -> Result<(), AgentError> {
        if mode != ApprovalMode::Ask {
            return Err(AgentError::Unsupported(
                "Kiro runs with its approval policy fixed to ask".into(),
            ));
        }
        self.agent = capabilities.model().model_id().to_owned();
        Ok(())
    }

    fn confirm_model(
        &mut self,
        result: &Value,
        capabilities: &EffectiveCapabilities,
    ) -> Result<(ApprovalMode, Option<EffortLevel>, ModelChangeTiming), AgentError> {
        self.retain_model_configuration(capabilities, None, ApprovalMode::Ask, None)?;
        self.verify_session(result, capabilities, true)?;
        Ok((ApprovalMode::Ask, None, ModelChangeTiming::NextTurn))
    }

    fn verify_session(
        &self,
        result: &Value,
        _: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError> {
        if let Some(offered) = offered_agents(result)? {
            if !offered.contains(&self.agent.as_str()) {
                return Err(AgentError::Configuration(format!(
                    "Kiro does not offer the agent `{}` here",
                    self.agent
                )));
            }
        }
        let reported = current_agent(result).or(self.heard.as_deref());
        match reported {
            Some(current) if configured && current != self.agent => Err(protocol(
                "Kiro is running another agent than the one selected",
            )),
            _ => Ok(()),
        }
    }

    fn observe_update(
        &mut self,
        kind: &str,
        update: &Value,
        capabilities: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError> {
        self.verify_update(kind, update, capabilities, configured)?;
        if kind == "current_mode_update" {
            self.heard = Some(string(update, "currentModeId")?.to_owned());
        }
        Ok(())
    }

    fn selection_sent(&mut self) {
        self.heard = None;
    }

    fn verify_update(
        &self,
        kind: &str,
        update: &Value,
        _: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError> {
        match kind {
            "current_mode_update" => {
                let reported = string(update, "currentModeId")?;
                if configured && reported != self.agent {
                    Err(protocol("Kiro moved the session to another agent"))
                } else {
                    Ok(())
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
}

#[cfg(test)]
#[path = "../../../../../../tests/infrastructure/acp/vendors/kiro/sessions/profile.rs"]
mod tests;
