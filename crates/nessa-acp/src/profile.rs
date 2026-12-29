use super::executions::usage_limit::UsageRead;
use super::sessions::AcpConfig;
use super::wire::ErrorReading;
use nessa_agent_domain::agent_execution::permissions::DeadlineDenyPreference;
use nessa_agent_domain::agent_execution::tools::{ToolCallId, ToolCallUpdate};
use nessa_agent_domain::effective_capabilities::value_objects::EffectiveCapabilities;
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_agent_ports::agent_execution::agents::{AccountPlan, AgentError};
use nessa_agent_ports::agent_execution::executions::ExecutionRequest;
use nessa_agent_ports::agent_execution::providers::{
    ApprovalMode, ModelChangeTiming, NativeHookSuppressionCapability, PermissionDenialCapability,
    ProviderOperationCapabilities, ProviderPermissionDeferralCapability,
};
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use serde_json::Value;

/// Infrastructure strategy for differences between ACP implementations.
/// Standard ACP transport and domain execution rules stay in the shared runtime.
pub(crate) trait AcpProfile: Send + Sync + 'static {
    /// Provider facts that follow from this ACP profile's verified transport behavior.
    fn operation_capabilities(&self, _initialize: &Value) -> ProviderOperationCapabilities {
        ProviderOperationCapabilities {
            permission_denial: PermissionDenialCapability::SupportedForOfferedPermissionReviews,
            permission_deferral: ProviderPermissionDeferralCapability::Unsupported,
            native_hook_suppression: self.native_hook_suppression(),
            native_hooks_allowed: self.native_hooks_allowed(),
            ..ProviderOperationCapabilities::default()
        }
    }
    /// Whether this launch omits the suppression request.
    ///
    /// False, the default, keeps today's request. True omits it. This is the
    /// binding's launch choice. It does not change
    /// [`native_hook_suppression`](Self::native_hook_suppression), which stays
    /// a statement about proof.
    fn native_hooks_allowed(&self) -> bool {
        false
    }
    /// Read the live switch once and store it as this process start's choice.
    ///
    /// Called at the beginning of every process start, before capabilities are
    /// published and before the process is spawned. The default keeps the
    /// profile's current choice. Claude and Codex read their switch here so
    /// the session parameters and, for Codex, the process environment share
    /// one bool. A later start reads again.
    fn capture_native_hooks(&mut self) {}
    /// The harness name and the launch choice, when this profile is Claude or
    /// Codex. Other profiles have no such launch and record nothing.
    fn native_hooks_launch(&self) -> Option<(&'static str, bool)> {
        None
    }
    /// The agent's wire: how it reports sign-in failures and usage limits.
    fn errors(&self) -> &'static dyn ErrorReading;
    /// Whether user-configured executable hooks are proven disabled.
    ///
    /// Unknown until this profile has a checked answer. Unsupported once it
    /// has checked and cannot establish the effective setting. A requested
    /// override, and an absence of hook events, are not that proof. Provider
    /// builtin resource cleanup is outside this fact.
    fn native_hook_suppression(&self) -> NativeHookSuppressionCapability {
        NativeHookSuppressionCapability::Unknown
    }
    /// Whether the agent takes a message into a running turn: the standard
    /// steering extension it advertises in `initialize`
    /// (`_meta.steering.supported`). Every agent that offers it is steered the
    /// same way; what each answers is read in `executions/steering.rs`
    /// (design/features/agents/mid-turn-input.md, MIDTURN-002).
    fn supports_steering(&self, initialize: &Value) -> bool {
        initialize
            .pointer("/_meta/steering/supported")
            .and_then(Value::as_bool)
            == Some(true)
    }
    /// Whether a message steered into a turn can still run after that turn's
    /// `session/cancel` is answered. When it can, Stop closes the agent
    /// instead of cancelling, and the next prompt goes to a fresh process
    /// (MIDTURN-005).
    ///
    /// Each agent states this; there is no default. Claude's adapter queues a
    /// steered message and runs it once the cancelled turn ends; Codex folds
    /// it into the running turn, which the cancel ends.
    fn steer_outlives_cancel(&self) -> bool;
    /// Whether this agent may put its own questions to a person.
    ///
    /// Declared rather than assumed: an agent is only offered the tool that
    /// asks once this binding says it can answer, so a profile that has not
    /// been verified against a real form elicitation leaves it off and its
    /// agent simply never asks. What a host does with the answer is the same
    /// everywhere; what differs is whether the question can arrive at all.
    fn supports_questions(&self) -> bool {
        false
    }
    /// This profile for one provider open, whose configuration — its MCP
    /// servers read for that open — is `config`. A profile that keeps nothing
    /// of the open's configuration returns itself.
    fn for_open(self, _config: &AcpConfig) -> Self
    where
        Self: Sized,
    {
        self
    }
    fn validate_initialize(&self, result: &Value) -> Result<(), AgentError>;
    /// The agent whose own program answers `initialize`, read from its
    /// descriptor with [`started_program`]: that program's admission checks
    /// `agentInfo.version`. `None` for a bundled adapter, whose profile checks
    /// its own version in [`Self::validate_initialize`].
    fn started_program(&self) -> Option<&'static str>;
    fn new_session_params(&self, config: &AcpConfig, capabilities: &EffectiveCapabilities)
        -> Value;
    /// Ordered `session/set_config_option` requests this profile applies once the
    /// session exists, in the order the provider must receive them. A profile
    /// that pins everything in its session parameters returns none.
    fn session_configuration(&self, session_id: &str) -> Vec<Value>;
    /// The method every request from [`Self::session_configuration`] and
    /// [`Self::change_model`] is sent as. ACP's config options by default; a
    /// profile whose selection is an ACP session mode sends `session/set_mode`.
    fn configuration_method(&self) -> &'static str {
        "session/set_config_option"
    }
    /// Select one exact model while retaining the native session and active turn.
    fn change_model(
        &mut self,
        _session_id: &str,
        _capabilities: &EffectiveCapabilities,
        _served_model_id: Option<&str>,
    ) -> Result<Value, AgentError> {
        Err(AgentError::Unsupported("live model change".into()))
    }
    /// Whether this binding has verified `mode` for the model in
    /// `capabilities`. A native agent can keep its preset across a live model
    /// change; one the new model is not verified for is stepped down to Ask
    /// in the same change ([`ApprovalMode::Ask`] is verified for every model).
    fn verified_approval_mode(
        &self,
        _capabilities: &EffectiveCapabilities,
        _mode: ApprovalMode,
    ) -> bool {
        true
    }
    /// Retain every setting returned by the native model control.
    fn retain_model_configuration(
        &mut self,
        _capabilities: &EffectiveCapabilities,
        _served_model_id: Option<&str>,
        _mode: ApprovalMode,
        _effort: Option<EffortLevel>,
    ) -> Result<(), AgentError> {
        Err(AgentError::Unsupported("live model change".into()))
    }
    /// Interpret a complete acknowledgement after a native model change.
    fn confirm_model(
        &mut self,
        _result: &Value,
        _capabilities: &EffectiveCapabilities,
    ) -> Result<(ApprovalMode, Option<EffortLevel>, ModelChangeTiming), AgentError> {
        Err(AgentError::Unsupported("live model change".into()))
    }
    /// Admit a live preset change into this profile before its RPC is sent, so
    /// notifications preceding the reply are checked against the requested
    /// state. The caller must retire this generation if application is not
    /// verified; it cannot roll this profile back on an ambiguous error.
    /// `None` when the agent has no control for it: the change is the host's
    /// alone and nothing is sent.
    fn change_approval_mode(
        &mut self,
        _session_id: &str,
        _mode: ApprovalMode,
    ) -> Result<Option<Value>, AgentError> {
        Err(AgentError::Unsupported("live approval mode change".into()))
    }
    /// The preset the session runs in, for an agent that has no full-access
    /// setting of its own and asks under every preset. The host then decides
    /// whether that preset answers a review ([`PermissionRules::preset_allows`]).
    /// `None` for an agent that carries out its presets itself.
    ///
    /// [`PermissionRules::preset_allows`]: nessa_agent_ports::agent_execution::permissions::PermissionRules::preset_allows
    fn host_preset(&self) -> Option<ApprovalMode> {
        None
    }
    /// The id of the agent's `thought_level` option this profile sends an
    /// effort level to, or `None` for a profile that sends none. Only an
    /// option under this id counts as offering levels: one under any other
    /// id is an option this profile would never set.
    fn effort_option(&self) -> Option<&'static str> {
        None
    }
    /// Admit a live reasoning effort change into this profile before its RPC
    /// is sent, as [`Self::change_approval_mode`] does for a preset: the
    /// response, and any notification before it, are then checked against the
    /// requested level. The caller has already refused a level the agent does
    /// not offer.
    fn change_effort_level(
        &mut self,
        _session_id: &str,
        _level: EffortLevel,
    ) -> Result<Value, AgentError> {
        Err(AgentError::Unsupported("live effort level change".into()))
    }
    /// Check a session or configuration response against the configured context.
    ///
    /// `configured` is true only once every request from
    /// [`Self::session_configuration`] has been applied: on the last
    /// configuration response, or — for a profile that has no configuration
    /// requests at all — on the `session/new` or `session/resume` result
    /// itself, which for such a profile is already the final state. Before that
    /// the session is still being configured, so a profile checks only what it
    /// can already require — which is what its own requests have not yet
    /// changed, not everything they will eventually settle.
    ///
    /// So a profile that pins everything in its session parameters sees exactly
    /// one call, with `configured` true. Nothing is published as ready before a
    /// response has been held to the final state, whether that takes zero
    /// configuration steps or several.
    fn verify_session(
        &self,
        result: &Value,
        capabilities: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError>;
    /// Check a configuration notification against the configured context.
    ///
    /// `configured` means the same thing it does above, and is here for the same
    /// reason: a provider may report its configuration while this runtime is
    /// still applying it, and a profile that applies its requests in order has
    /// not settled the later ones yet. Holding such a notification to the final
    /// state would fail the session over a notification that was telling the
    /// truth.
    fn verify_update(
        &self,
        kind: &str,
        update: &Value,
        capabilities: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError>;
    /// Take in a configuration notification: [`Self::verify_update`] by
    /// default. A profile that must remember what the agent reported until its
    /// selection is acknowledged keeps it here.
    fn observe_update(
        &mut self,
        kind: &str,
        update: &Value,
        capabilities: &EffectiveCapabilities,
        configured: bool,
    ) -> Result<(), AgentError> {
        self.verify_update(kind, update, capabilities, configured)
    }
    /// A selection request is about to be sent: what the agent reported
    /// before it no longer describes the session the answer will.
    fn selection_sent(&mut self) {}
    /// Take in the agent's answer to `session/new` or `session/load` before it
    /// is checked: a profile keeps what the session reports about its
    /// account here.
    fn session_opened(&mut self, _result: &Value) {}
    /// The plan of the account this session runs on, which a usage limit
    /// from it names.
    fn account_plan(&self) -> Option<AccountPlan> {
        None
    }
    /// The agent's own usage read, for an agent whose limit errors carry no
    /// window ([`ErrorReading::reads_usage`]). `None` makes such a limit
    /// Unknown.
    fn usage_port(&self) -> Option<std::sync::Arc<dyn UsageRead>> {
        None
    }
    fn validate_execution(
        &self,
        input: &ExecutionRequest,
        capabilities: &EffectiveCapabilities,
    ) -> Result<(), AgentError>;
    fn begin_execution(&mut self);
    fn tool_call(&mut self, value: &Value) -> Result<ToolCallUpdate, AgentError>;
    /// Top-level parent tool identity that owns `id` when this profile attributed
    /// `id` to a subagent step rather than the main turn.
    fn parent_tool_id(&self, _id: &str) -> Option<ToolCallId> {
        None
    }
    /// Provider tool name retained for `id`, when this profile kept one.
    ///
    /// The shared runtime uses it as `gen_ai.tool.name`. The default is that
    /// the profile kept no name. A display title is used only while content
    /// capture is on; otherwise the runtime uses the ACP kind, or the call id.
    fn traced_tool_name(&self, _id: &str) -> Option<String> {
        None
    }
    /// Arguments retained for `id`, as JSON text.
    ///
    /// The caller drops them unless content capture is on.
    fn traced_tool_arguments(&self, _id: &str) -> Option<String> {
        None
    }
    /// Describe a permission request for the host that must answer it.
    ///
    /// The complete request is passed, not only its `toolCall`: providers differ
    /// in where they put the facts a reviewer needs, and a profile that could
    /// see only part of the request would have to review an action it cannot
    /// fully describe. The shared runtime does not interpret the request.
    fn permission_input(&self, request: &Value) -> Result<ToolReviewInput, AgentError>;
    /// Whether this review names one tool, rather than only an ACP kind.
    ///
    /// A project rule is one tool. Codex identifies some calls only by kind
    /// (`execute`, `edit`); a rule on that kind would cover every such call.
    /// The default is that the profile's tool name is that identity, which is
    /// what Claude's observed name is.
    fn permission_names_a_tool(&self, _request: &Value) -> bool {
        true
    }
    /// Whether an MCP server a review names is always the one this session was
    /// opened with, even when the agent's own files configure one of that name.
    ///
    /// Nessa's own rule for its own tools holds only then. The default is no.
    fn session_servers_win(&self) -> bool {
        false
    }
    /// Which denial a deadline selects, and which of those stop the turn.
    ///
    /// The default is that a one-request refusal continues the turn, which is
    /// what Claude and OpenCode do with `reject_once`. A profile whose harness
    /// offers a refusal that stops the turn says so here.
    fn deadline_deny_preference(&self) -> DeadlineDenyPreference {
        DeadlineDenyPreference::continuing()
    }
    /// Apply this frame's input rule when the review will be declined.
    ///
    /// The shared runtime declines without treating the frame as a tool
    /// update. A profile that retains input for a later sparse review applies
    /// that rule here, and only for a call it has already observed.
    fn note_declined_permission(&mut self, _request: &Value) {}
}

/// `descriptor`'s name when Nessa starts the agent's own program rather than a
/// bundled adapter that drives it.
pub(crate) fn started_program(
    descriptor: &'static nessa_types::agents::AgentDescriptor,
) -> Option<&'static str> {
    descriptor
        .launch
        .bundled
        .is_none()
        .then_some(descriptor.name)
}
