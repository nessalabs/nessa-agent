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

use crate::binding::{AcpBinding, LaunchHooks, VendorWire};
use crate::executions::usage_limit::{UsageLimitFrame, UsageRead};
use crate::fields::string;
use crate::json_rpc::protocol;
use crate::profile::AcpProfile;
use crate::sessions::{configuration, identity, thought_level, AcpConfig};
use crate::tools::wire::kind_spelling;
use crate::vendors::{policy_with, Vendor};
use crate::wire::{ErrorReading, StandardAcp};
use nessa_agent_domain::agent_execution::leases::SandboxProfiles;
use nessa_agent_domain::agent_execution::tools::ToolCallUpdate;
use nessa_agent_domain::common::value_objects::TokenLimits;
use nessa_agent_domain::effective_capabilities::value_objects::{
    BindingRestrictions, EffectiveCapabilities,
};
use nessa_agent_domain::model_metadata::entities::ModelMetadata;
use nessa_agent_domain::model_metadata::value_objects::{
    EffortLevel, Modalities, ModelFeatures, ModelProvider,
};
use nessa_agent_ports::agent_execution::agents::{AccountPlan, AgentError, UsageLimit};
use nessa_agent_ports::agent_execution::executions::{ExecutionRequest, MAX_TOOLS};
use nessa_agent_ports::agent_execution::providers::{
    ApprovalMode, ApprovalModeChoice, HarnessHost, HarnessLaunch, ModelChangeTiming,
    ProviderSessionDeletion,
};
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use nessa_types::agents::AgentDescriptor;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    ffi::OsString,
    path::Path,
    sync::Arc,
};

mod launch;
mod limits;
mod tools;
mod usage;

/// Antigravity's entry in the list of agents this SDK binds.
pub(super) const VENDOR: Vendor = Vendor {
    validate_policy: Some(policy_with::<Antigravity>),
    ..Vendor::of::<Antigravity>(
        &nessa_types::agents::vendors::antigravity::DESCRIPTOR,
        &Antigravity,
    )
};

/// The harness name this profile was written against, checked at
/// `initialize`; the version is held to the `antigravity` band of
/// `catalog/runtimes.json` by the program's admission.
pub const HARNESS: &str = "Antigravity ACP Server";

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

/// Antigravity has no mode over ACP that never asks (agy 1.5.25 offers
/// `default`, `accept-edits`, `auto` and `plan`), so Full runs in `default`
/// and Nessa allows each thing it asks.
const FULL: ApprovalModeChoice = ApprovalModeChoice {
    id: ApprovalMode::Full,
    name: "Full access",
    description: "Antigravity acts without asking you. Nessa allows everything it asks for.",
};

/// Antigravity's wire: standard ACP, with its signed-out error and its usage
/// limits (the `limits` module).
#[derive(Clone, Copy, Debug)]
pub struct Antigravity;

impl ErrorReading for Antigravity {
    fn sign_in_error(&self, code: i64, _data: Option<&Value>) -> bool {
        code == SIGNED_OUT
    }
    fn usage_limit(&self, frame: &UsageLimitFrame<'_>) -> Option<UsageLimit> {
        limits::usage_limit(frame)
    }
    fn reads_usage(&self, frame: &UsageLimitFrame<'_>) -> bool {
        limits::reads_usage(frame)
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

/// The session mode for a preset.
fn native_mode(mode: ApprovalMode) -> &'static str {
    match mode {
        ApprovalMode::Auto => "auto",
        ApprovalMode::Ask | ApprovalMode::Full => "default",
    }
}

/// Antigravity's session contract: the model, thinking level and mode this
/// binding selects and holds the session to.
#[derive(Clone)]
pub(crate) struct AntigravityProfile {
    model: String,
    approval_mode: ApprovalMode,
    effort_level: Option<EffortLevel>,
    /// The MCP servers this session was opened with, which decide how a flat
    /// tool name splits into server and tool ([`tools`]).
    servers: Arc<[String]>,
    /// The account's plan, from `_meta.antigravity.tier` when the session opened.
    plan: Option<AccountPlan>,
    /// The account's usage read; absent for an agent started on another host.
    usage: Option<Arc<usage::AgyUsage>>,
    tools: HashMap<String, String>,
}

/// The plan `session/new` or `session/load` reports.
fn reported_plan(result: &Value) -> Option<AccountPlan> {
    let tier = result.pointer("/_meta/antigravity/tier")?;
    AccountPlan::new(
        tier.get("name")?.as_str()?,
        tier.get("upgradeUri").and_then(Value::as_str),
    )
}

impl AcpProfile for AntigravityProfile {
    fn steer_outlives_cancel(&self) -> bool {
        false
    }

    fn errors(&self) -> &'static dyn ErrorReading {
        &Antigravity
    }

    fn for_open(mut self, config: &AcpConfig) -> Self {
        if self.usage.is_some() {
            self.usage = Some(Arc::new(usage::AgyUsage::new(config)));
        }
        self.servers = config
            .mcp_servers
            .current()
            .iter()
            .map(|server| server.name.clone())
            .collect();
        self
    }

    fn validate_initialize(&self, result: &Value) -> Result<(), AgentError> {
        if result.pointer("/agentInfo/name").and_then(Value::as_str) != Some(HARNESS) {
            return Err(protocol("requires Antigravity ACP"));
        }
        Ok(())
    }

    fn started_program(&self) -> Option<&'static str> {
        crate::profile::started_program(&nessa_types::agents::vendors::antigravity::DESCRIPTOR)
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

    fn change_model(
        &mut self,
        session_id: &str,
        capabilities: &EffectiveCapabilities,
        _served_model_id: Option<&str>,
    ) -> Result<Value, AgentError> {
        self.model = capabilities.model().model_id().to_owned();
        Ok(json!({"sessionId": session_id, "configId": "model", "value": self.model}))
    }

    fn retain_model_configuration(
        &mut self,
        capabilities: &EffectiveCapabilities,
        _served_model_id: Option<&str>,
        mode: ApprovalMode,
        effort: Option<EffortLevel>,
    ) -> Result<(), AgentError> {
        self.model = capabilities.model().model_id().to_owned();
        self.approval_mode = mode;
        self.effort_level = effort;
        Ok(())
    }

    /// The thinking level is read back rather than kept: each model offers its
    /// own levels, so the one chosen before may not exist on the new model.
    fn confirm_model(
        &mut self,
        result: &Value,
        capabilities: &EffectiveCapabilities,
    ) -> Result<(ApprovalMode, Option<EffortLevel>, ModelChangeTiming), AgentError> {
        let mode = match configuration::current_value(result, "mode")? {
            "auto" => ApprovalMode::Auto,
            "default" if self.approval_mode == ApprovalMode::Full => ApprovalMode::Full,
            "default" => ApprovalMode::Ask,
            _ => return Err(protocol("unknown mode after model change")),
        };
        let effort = thought_level::selected(result, EFFORT)?;
        self.retain_model_configuration(capabilities, None, mode, effort.clone())?;
        self.verify_session(result, capabilities, true)?;
        Ok((mode, effort, ModelChangeTiming::NextTurn))
    }

    fn verified_approval_mode(&self, _: &EffectiveCapabilities, _: ApprovalMode) -> bool {
        true
    }

    fn host_preset(&self) -> Option<ApprovalMode> {
        Some(self.approval_mode)
    }

    fn change_approval_mode(
        &mut self,
        session_id: &str,
        mode: ApprovalMode,
    ) -> Result<Option<Value>, AgentError> {
        self.approval_mode = mode;
        Ok(Some(
            json!({"sessionId": session_id, "configId": "mode", "value": native_mode(mode)}),
        ))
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

    fn begin_execution(&mut self) {
        self.tools.clear();
    }

    fn session_opened(&mut self, result: &Value) {
        self.plan = reported_plan(result);
    }

    fn account_plan(&self) -> Option<AccountPlan> {
        self.plan.clone()
    }

    fn usage_port(&self) -> Option<Arc<dyn UsageRead>> {
        self.usage.clone().map(|usage| usage as Arc<dyn UsageRead>)
    }

    fn tool_call(&mut self, value: &Value) -> Result<ToolCallUpdate, AgentError> {
        let mut update = tools::tool_call(value, &self.servers)?;
        let id = update.id().as_str();
        if let Some(name) = update.tool_name() {
            if self.tools.contains_key(id) || self.tools.len() < MAX_TOOLS {
                self.tools.insert(id.to_owned(), name.to_owned());
            }
        } else if let Some(retained) = self.tools.get(id) {
            update = update.with_tool_name(retained.clone());
        } else if let Some(kind) = *update.kind() {
            update = update.with_tool_name(kind_spelling(kind));
        }
        Ok(update)
    }

    fn permission_input(&self, request: &Value) -> Result<ToolReviewInput, AgentError> {
        tools::permission_input(request, &self.servers)
    }

    fn traced_tool_name(&self, id: &str) -> Option<String> {
        self.tools.get(id).cloned()
    }
}

#[cfg(test)]
#[path = "../../../tests/acp/vendors/antigravity.rs"]
mod tests;
