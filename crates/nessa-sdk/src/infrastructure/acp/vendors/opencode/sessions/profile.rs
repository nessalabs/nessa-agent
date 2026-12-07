use super::super::tools::wire::{self, ObservedTool};
use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::executions::ExecutionRequest;
use crate::application::agent_execution::tools::ToolReviewInput;
use crate::domain::agent_execution::tools::ToolCallUpdate;
use crate::domain::effective_capabilities::value_objects::EffectiveCapabilities;
use crate::infrastructure::acp::fields::string;
use crate::infrastructure::acp::profile::AcpProfile;
use crate::infrastructure::acp::sessions::{configuration, AcpConfig};
use crate::infrastructure::acp::wire::ErrorReading;
use crate::infrastructure::json_rpc::protocol;
use serde_json::{json, Value};
use std::collections::HashMap;

/// The agent this profile is written against, as it names itself.
///
/// Opencode's ACP server is part of Opencode itself rather than a separate
/// adapter package, so the name checked here is the agent's own. A machine
/// running an Opencode this profile has not read the wire behaviour of is one
/// it refuses rather than guesses at.
pub(super) const HARNESS: &str = "OpenCode";

/// The version this profile was written against, checked at `initialize`.
///
/// **The pin file is the source of truth and this string follows it**, not the
/// other way round. `crates/nessa-agent-install/data/agent-releases.json` is what
/// decides which Opencode lands on a machine; this only decides which one the
/// adapter will drive. A bump starts there, by re-running the pin script
/// against a new release, and ends here.
///
/// Nothing enforces the agreement at this commit, and it is worth being plain
/// about that rather than implying otherwise: the pin file lives on the branch
/// that adds `nessa install-agent`, which is not an ancestor of this one, so
/// there is no second place for this string to disagree with yet. When the two
/// branches meet, the test is one assertion — every `opencode` entry in that
/// file carries a `version` equal to this constant — and it is what makes "one
/// version installed, one version driven" true rather than hoped for. Until
/// then a bump has to touch both by hand, which is exactly the state that test
/// is for ending.
pub(super) const VERSION: &str = "1.18.31";

/// The session mode this binding runs Opencode in.
///
/// Opencode offers two, `build` and `plan`, and this is the less permissive of
/// them. What `plan` restricts is edits: it denies the `edit` tool outside its
/// own plans directory, and leaves `bash`, `webfetch`, `websearch`, `task` and
/// MCP tools at the global default of `allow`. So the mode is a preference, not
/// the bound — the bound is the permission policy the process is launched with,
/// which is `SESSION_POLICY` in `sessions::launch`. Pinned rather than offered
/// for the reason the Codex binding pins its own least permissive preset — an
/// agent that brings its own tools is bounded by the policy it was opened
/// under, not by a tool set the host withheld.
///
/// `build` is the mode that makes Opencode a coding agent rather than a reading
/// one, and moving to it is a deliberate next step rather than a default: it
/// needs an observed `session/request_permission` round trip proving Opencode
/// asks Nessa's permission owner before it writes or executes. That could not be
/// observed here, because reaching it needs a model call and this environment's
/// network policy does not allow OpenCode Zen's host. Until somebody has seen
/// it, this binding does not claim it.
///
/// Opencode opens every session in `build` and offers no way to start in the
/// other, so unlike the Codex binding nothing is set at launch to forestall it.
/// It does not need to be: the shared worker applies this configuration while
/// the session is being established and refuses the session if it does not
/// take, so the window before `plan` is selected is one in which the session
/// has not been prompted. What bounds that window is not the mode, which is
/// `build` for the length of it, but the launch policy, which is in force from
/// the process's first instruction.
pub(super) const MODE: &str = "plan";

/// The mode Opencode opens a session in, before this binding selects [`MODE`].
///
/// Named because it is the truthful value of `currentModeId` for the whole
/// establishment window, and a session that announces it must not be refused
/// for saying so. That is the same tolerance `verify_session` and the
/// `config_option_update` arm already grant the config options, for the same
/// reason: nothing has been selected yet.
pub(super) const START_MODE: &str = "build";

/// Opencode's session contract: what this binding selects, checks, and retains.
#[derive(Clone)]
pub(crate) struct OpencodeProfile {
    model: String,
    tools: HashMap<String, ObservedTool>,
}

impl OpencodeProfile {
    pub(super) fn new(model: &str) -> Self {
        Self {
            model: model.to_owned(),
            tools: HashMap::new(),
        }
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

    // `supports_steering` is left at its default, which reads `initialize`.
    // Opencode's advertises no steering extension, so it is not steered.

    fn validate_initialize(&self, result: &Value) -> Result<(), AgentError> {
        if result.pointer("/agentInfo/name").and_then(Value::as_str) != Some(HARNESS)
            || result.pointer("/agentInfo/version").and_then(Value::as_str) != Some(VERSION)
        {
            return Err(protocol("requires Opencode 1.18.31"));
        }
        Ok(())
    }

    fn new_session_params(&self, config: &AcpConfig, _: &EffectiveCapabilities) -> Value {
        // Opencode takes no model, instructions or tool policy here: it opens
        // the session from its own configuration and offers the rest as config
        // options, which is what `session_configuration` below then selects.
        // Only the workspace and the trusted MCP servers belong in the request.
        let servers = config.mcp_server_entries();
        json!({"cwd":config.workspace,"mcpServers":servers})
    }

    fn session_configuration(&self, session_id: &str) -> Vec<Value> {
        // Model first, for the reason the Codex binding gives: the model is a
        // selection the provider can refuse, and refusing it after the mode was
        // set would leave a session configured half the way this binding asked.
        vec![
            json!({"sessionId":session_id,"configId":"model","value":self.model}),
            json!({"sessionId":session_id,"configId":"mode","value":MODE}),
        ]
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
            // A mode this binding has already put the session into, changing
            // afterwards, is the session leaving the policy it was opened under
            // — whoever changed it.
            //
            // Gated on `configured` for the same reason the arm above is, and
            // it is easy to get wrong here because the Codex profile this was
            // written against does not need the gate: Codex is launched in its
            // least permissive mode and is never in another one. Opencode is
            // the opposite — it opens in `START_MODE` and offers no way to
            // start in `MODE` — so before this binding has selected anything,
            // `build` is the honest answer to what mode the session is in, and
            // refusing it would be refusing Opencode for telling the truth.
            // Before configuration either of the two modes it offers is
            // accepted; after it, only the one this binding chose.
            "current_mode_update" => {
                let reported = string(update, "currentModeId")?;
                let permitted = if configured {
                    reported == MODE
                } else {
                    reported == MODE || reported == START_MODE
                };
                if permitted {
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
        // Nessa's own budget for this binding, not a ceiling handed to Opencode:
        // ACP carries no per-turn output limit, and OpenCode Zen reports nothing
        // about the windows of the models it serves. So this bounds what Nessa
        // admits, and nothing here claims to bound what Opencode generates.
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
