//! The one ACP binding every agent runs through.
//!
//! ```text
//! vendors::bind ──▶ AcpBinding<V>::new ──open──▶ sessions::binding::open(profile, process)
//!                        │                                  ▲
//!                        └── V: VendorWire ── launch, profile, checks
//! ```
//!
//! [`AcpBinding`] holds what every agent's binding holds and implements
//! [`AgentProvider`] and [`ProviderSessionDeleter`] once. What differs between
//! agents is a `VendorWire` implementation under `vendors/`, whose items are
//! all required; the shared code branches only on the values it states.

#![allow(clippy::disallowed_types)]
#![deny(missing_docs)]

use crate::process::ProcessScope;
use crate::profile::AcpProfile;
use crate::sessions::{
    binding as acp_binding,
    deletion::{self as acp_deletion, AcpSessionDeletion, DeletionCleanups},
    identity, thought_level, AcpConfig,
};
use nessa_agent_domain::agent_execution::leases::SandboxProfiles;
use nessa_agent_domain::agent_execution::permissions::PermissionScope;
use nessa_agent_domain::agent_execution::prompts::SystemPrompt;
use nessa_agent_domain::agent_execution::sessions::ExecutionSessionId;
use nessa_agent_domain::common::value_objects::TokenLimits;
use nessa_agent_domain::effective_capabilities::value_objects::EffectiveCapabilities;
use nessa_agent_domain::model_metadata::entities::ModelMetadata;
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::executions::ExecutionAudit;
use nessa_agent_ports::agent_execution::providers::{
    AgentProvider, ApprovalMode, ApprovalModeChoice, HarnessHost, HarnessHostIdentity,
    HarnessLaunch, NativeHooksSwitch, ProcessAdmission, ProviderIdentity, ProviderOpenFuture,
    ProviderOpenRequest, ProviderSessionDeleter, ProviderSessionDeletion,
    ProviderSessionDeletionFuture,
};
use nessa_agent_ports::agent_execution::traces::LocalTraceStore;
use nessa_types::agents::launch::OpeningPurpose;
use nessa_types::agents::AgentDescriptor;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    future::Future,
    marker::PhantomData,
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
use tokio::process::Command;

/// How a profile treats the agent's own hooks for one process start.
#[derive(Clone)]
pub(crate) enum LaunchHooks {
    /// Read the binding's switch once at the start and write the choice to
    /// this cell, which the process launch reads.
    Following(Arc<AtomicBool>),
    /// Keep them suppressed whatever the switch says: deleting is Nessa's
    /// housekeeping, not a run of the agent.
    Suppressed,
}

/// Everything one agent's binding does differently on the wire. Every item is
/// required, so a new agent states each answer.
pub(crate) trait VendorWire: Clone + Send + Sync + 'static {
    /// The session strategy this agent speaks.
    type Profile: AcpProfile + Clone + Sync;
    /// What one binding of this agent is built from beyond its config: nothing
    /// for a compiled agent, the catalog entry for a `standard-acp` one.
    type Facts: Clone + Send + Sync + 'static;
    /// The agent's facts.
    fn descriptor(facts: &Self::Facts) -> &'static AgentDescriptor;
    /// The variables a launch of its harness sets, and the only ones a host
    /// that starts the harness for it accepts from it (`HarnessLaunch`).
    const LAUNCH_VARIABLES: &'static [&'static str];
    /// The sandbox profiles this binding can set up; a lease that asks for
    /// any other is refused, never run under a weaker one.
    const SANDBOX_PROFILES: SandboxProfiles;
    /// Whether a system prompt and the agent's own hooks can be given to it.
    /// Without them it runs under its own instructions. Which presets it
    /// takes is [`Self::approval_modes`]'s answer, and which effort levels is
    /// its [`Self::capabilities`]'; neither is decided here.
    const TAKES_INSTRUCTIONS: bool;
    /// Whether every process starts in a private home of its own.
    const PRIVATE_HOME: bool;
    /// Whether a session kept in another home can be deleted by naming that
    /// home's environment.
    const DELETES_IN_CONTEXT: bool;
    /// What an acknowledged `session/delete` means for this agent.
    const DELETED: ProviderSessionDeletion;
    /// The approval presets verified for the catalog model `model_id`, in
    /// the order a person is offered them.
    fn approval_modes(model_id: &str) -> &'static [ApprovalModeChoice];
    /// `config` with what this agent must not inherit removed.
    fn prepare(config: AcpConfig) -> AcpConfig;
    /// The capabilities a binding of `model` within `limits` has, or why the
    /// agent cannot run it.
    ///
    /// # Errors
    /// The agent's model, limit and tool-policy refusals.
    fn capabilities(
        facts: &Self::Facts,
        model: &ModelMetadata,
        limits: TokenLimits,
        tools_enabled: bool,
        image_input: bool,
    ) -> Result<EffectiveCapabilities, AgentError>;
    /// The profile one process start speaks.
    fn profile(binding: &AcpBinding<Self>, hooks: LaunchHooks) -> Self::Profile;
    /// What a launch sets in the harness environment, wherever it runs, with
    /// the agent's own hooks `allowed` or not. Never a credential or a path.
    fn launch_environment(
        binding: &AcpBinding<Self>,
        allowed: bool,
    ) -> BTreeMap<OsString, OsString>;
    /// How `host` is asked to start the harness.
    fn host_launch(
        binding: &AcpBinding<Self>,
        host: &Arc<dyn HarnessHost>,
        allowed: bool,
    ) -> HarnessLaunch;
    /// Finish a local launch command, given its private home when it has one.
    ///
    /// # Errors
    /// Why this start cannot run; nothing is spawned then, and the private
    /// home goes to the start failure's recovery.
    fn finish_command(
        binding: &AcpBinding<Self>,
        command: &mut Command,
        allowed: bool,
        private_home: Option<&Path>,
    ) -> Result<(), AgentError>;
    /// Whether a saved context is restored on attach (see
    /// [`AgentProvider::restores_saved_context`]).
    fn restores_saved_context(has_invocations: bool) -> bool;
    /// Model-independent configuration a live model change keeps, or `None`
    /// when this agent's model cannot change live.
    fn model_change_context(binding: &AcpBinding<Self>) -> Option<String>;
}

/// Immutable composition factory; opening twice creates independent process
/// scopes.
#[allow(private_bounds)]
pub struct AcpBinding<V: VendorWire> {
    facts: V::Facts,
    config: AcpConfig,
    capabilities: EffectiveCapabilities,
    system_prompt: Option<SystemPrompt>,
    approval_mode: ApprovalMode,
    effort_level: Option<EffortLevel>,
    /// Read at each launch. Off sends today's suppression request.
    native_hooks: NativeHooksSwitch,
    audit: Arc<dyn ExecutionAudit>,
    /// Deletions this binding started that are still stopping their process.
    deletions: DeletionCleanups,
    /// Where its harness is started when that is not this machine.
    host: Option<Arc<dyn HarnessHost>>,
    /// Spans for every session this factory opens.
    traces: Arc<LocalTraceStore>,
    /// A directory of this agent's own on this gateway.
    state_directory: Option<PathBuf>,
    /// The person's own login folder for this agent, when it runs on it.
    sign_in_folder: Option<PathBuf>,
    /// Who admits each local process this binding starts.
    admission: Option<Arc<dyn ProcessAdmission>>,
    #[cfg(test)]
    process: Option<acp_binding::ProcessFactory>,
    vendor: PhantomData<V>,
}

#[allow(private_bounds)]
impl<V: VendorWire> Clone for AcpBinding<V> {
    fn clone(&self) -> Self {
        Self {
            facts: self.facts.clone(),
            config: self.config.clone(),
            capabilities: self.capabilities.clone(),
            system_prompt: self.system_prompt.clone(),
            approval_mode: self.approval_mode,
            effort_level: self.effort_level.clone(),
            native_hooks: self.native_hooks.clone(),
            audit: self.audit.clone(),
            deletions: self.deletions.clone(),
            host: self.host.clone(),
            traces: self.traces.clone(),
            state_directory: self.state_directory.clone(),
            sign_in_folder: self.sign_in_folder.clone(),
            admission: self.admission.clone(),
            #[cfg(test)]
            process: self.process.clone(),
            vendor: PhantomData,
        }
    }
}

#[allow(private_bounds)]
impl<V: VendorWire> AcpBinding<V> {
    /// The approval presets this binding has verified for an exact catalog
    /// model ID.
    pub fn approval_modes(model_id: &str) -> &'static [ApprovalModeChoice] {
        V::approval_modes(model_id)
    }

    /// Check the model, token ceilings and tool policy without constructing a
    /// process factory or performing effects.
    ///
    /// # Errors
    /// Returns the same model, limit, and tool-policy errors as [`Self::new`].
    pub fn validate_policy(
        model: &ModelMetadata,
        limits: TokenLimits,
        tools_enabled: bool,
        image_input: bool,
    ) -> Result<(), AgentError>
    where
        V::Facts: Default,
    {
        V::capabilities(
            &V::Facts::default(),
            model,
            limits,
            tools_enabled,
            image_input,
        )
        .map(|_| ())
    }

    /// Configure an execution factory without starting a process.
    ///
    /// `config` supplies the executable, environment, workspace, permission
    /// offers, and runtime bounds; `model` must be served by the agent's
    /// catalog provider; `limits` selects context/output token ceilings
    /// within model and binding support. `audit` receives mandatory
    /// permission evidence independently of event consumers.
    ///
    /// # Errors
    /// Returns [`AgentError::Configuration`] for invalid process settings, a
    /// model the agent does not run, or incompatible token limits, and
    /// [`AgentError::Unsupported`] for reusable permission scopes or a tool
    /// policy the agent cannot keep. No process or network operation occurs.
    pub fn new(
        config: AcpConfig,
        model: &ModelMetadata,
        limits: TokenLimits,
        audit: Arc<dyn ExecutionAudit>,
    ) -> Result<Self, AgentError>
    where
        V::Facts: Default,
    {
        Self::of(V::Facts::default(), config, model, limits, audit)
    }

    /// [`Self::new`] for an agent whose binding is built from `facts`.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub(crate) fn of(
        facts: V::Facts,
        config: AcpConfig,
        model: &ModelMetadata,
        limits: TokenLimits,
        audit: Arc<dyn ExecutionAudit>,
    ) -> Result<Self, AgentError> {
        config.validate()?;
        let descriptor = V::descriptor(&facts);
        let config = V::prepare(config);
        if config
            .permissions
            .decisions()
            .iter()
            .any(|decision| decision.scope() != &PermissionScope::request())
        {
            return Err(AgentError::Unsupported(format!(
                "{} permissions currently support exact-request scope only; session/application rule enforcement is not implemented",
                descriptor.display_name
            )));
        }
        let capabilities = V::capabilities(
            &facts,
            model,
            limits,
            config.tools_enabled,
            config.images.is_some(),
        )?;
        ProviderIdentity::new(
            descriptor.provider_name,
            capabilities.model().model_id(),
            "",
        )?;
        Ok(Self {
            facts,
            config,
            capabilities,
            system_prompt: None,
            approval_mode: ApprovalMode::Ask,
            effort_level: None,
            native_hooks: NativeHooksSwitch::off(),
            audit,
            deletions: DeletionCleanups::default(),
            host: None,
            traces: LocalTraceStore::new(),
            state_directory: None,
            sign_in_folder: None,
            admission: None,
            #[cfg(test)]
            process: None,
            vendor: PhantomData,
        })
    }

    /// Ask `admission` before each local process this binding starts.
    pub fn with_admission(mut self, admission: Option<Arc<dyn ProcessAdmission>>) -> Self {
        self.admission = admission;
        self
    }

    /// Record this factory's turns into `traces`.
    ///
    /// The default store is private to the factory. A host that rebuilds the
    /// factory for the same conversation passes the store it already reads.
    pub fn with_traces(mut self, traces: Arc<LocalTraceStore>) -> Self {
        self.traces = traces;
        self
    }

    #[cfg(all(test, unix))]
    pub(crate) fn with_process_factory(mut self, process: acp_binding::ProcessFactory) -> Self {
        self.process = Some(process);
        self
    }

    /// Replace the harness's default instructions with these attributed ones.
    /// The metadata stays local; only composed text reaches the harness.
    ///
    /// # Errors
    /// Returns [`AgentError::Unsupported`] for an agent that does not
    /// take instructions (`VendorWire::TAKES_INSTRUCTIONS`): it would drop the text in
    /// silence.
    pub fn with_system_prompt(mut self, prompt: SystemPrompt) -> Result<Self, AgentError> {
        if !V::TAKES_INSTRUCTIONS {
            return Err(AgentError::Unsupported(format!(
                "{} cannot be given a system prompt",
                V::descriptor(&self.facts).display_name
            )));
        }
        self.system_prompt = Some(prompt);
        Ok(self)
    }

    /// Select one binding-verified preset for every session this factory opens.
    ///
    /// # Errors
    /// Returns [`AgentError::Unsupported`] when the exact model has not been
    /// verified for this preset. The factory is unchanged on failure.
    pub fn with_approval_mode(mut self, mode: ApprovalMode) -> Result<Self, AgentError> {
        if !V::approval_modes(self.capabilities.model().model_id())
            .iter()
            .any(|choice| choice.id == mode)
        {
            return Err(AgentError::Unsupported(format!(
                "{} approval preset is unavailable for this model",
                V::descriptor(&self.facts).display_name
            )));
        }
        self.approval_mode = mode;
        Ok(self)
    }

    /// Select one reasoning effort level for every session this factory opens.
    /// Without one, no level is sent and the agent keeps its own default.
    ///
    /// # Errors
    /// Returns [`AgentError::Unsupported`] when `level` is not one of the
    /// model's catalogue levels this binding offers. The factory is unchanged
    /// on failure.
    pub fn with_effort_level(mut self, level: EffortLevel) -> Result<Self, AgentError> {
        thought_level::selectable(&self.capabilities, &level)?;
        self.effort_level = Some(level);
        Ok(self)
    }

    /// Let the agent run its own hooks when a process this factory starts
    /// reads the switch on. Each process start reads the switch once,
    /// including the next start of a conversation already open.
    pub fn with_native_hooks(mut self, native_hooks: NativeHooksSwitch) -> Self {
        self.native_hooks = native_hooks;
        self
    }

    /// Keep the agent's own state under `path` for every process this factory
    /// launches, so a session outlives the process that opened it. The path is
    /// not part of the provider fingerprint.
    pub fn with_state_directory(mut self, path: PathBuf) -> Self {
        self.state_directory = Some(path);
        self
    }

    /// Run every process this factory launches on the agent's own login,
    /// kept in `folder`, rather than on a key the host hands it. The folder is
    /// not part of the provider fingerprint.
    pub fn with_sign_in_folder(mut self, folder: Option<PathBuf>) -> Self {
        self.sign_in_folder = folder;
        self
    }

    /// The configured instructions, or None when opening keeps the harness's
    /// own.
    pub fn system_prompt(&self) -> Option<&SystemPrompt> {
        self.system_prompt.as_ref()
    }

    /// The launch configuration every connection this provider opens uses.
    pub(crate) fn facts(&self) -> &V::Facts {
        &self.facts
    }

    pub(crate) fn config(&self) -> &AcpConfig {
        &self.config
    }

    /// The capabilities every session this provider opens has.
    pub(crate) fn effective(&self) -> &EffectiveCapabilities {
        &self.capabilities
    }

    /// The preset every session this provider opens starts in.
    pub(crate) fn preset(&self) -> ApprovalMode {
        self.approval_mode
    }

    /// The effort level every session this provider opens selects.
    pub(crate) fn effort(&self) -> Option<EffortLevel> {
        self.effort_level.clone()
    }

    /// The live switch for the agent's own hooks.
    pub(crate) fn native_hooks(&self) -> &NativeHooksSwitch {
        &self.native_hooks
    }

    /// The host that starts the harness, when it is not this machine.
    pub(crate) fn host(&self) -> Option<&Arc<dyn HarnessHost>> {
        self.host.as_ref()
    }

    /// The agent's own directory on this gateway, when composition gave one.
    pub(crate) fn state_directory(&self) -> Option<&Path> {
        self.state_directory.as_deref()
    }

    /// The agent's own login folder, when composition gave one.
    pub(crate) fn sign_in_folder(&self) -> Option<&Path> {
        self.sign_in_folder.as_deref()
    }

    /// The profile a process start speaks with the agent's own hooks kept off.
    pub(crate) fn suppressed_profile(&self) -> V::Profile {
        V::profile(self, LaunchHooks::Suppressed)
    }

    /// This provider with `environment` choosing the agent's native context,
    /// for deleting a session a host here kept in a home of its own.
    fn in_context(&self, environment: Vec<(OsString, OsString)>) -> Self {
        Self {
            config: self.config.in_context(environment),
            ..self.clone()
        }
    }

    /// The command a local launch starts, finished by the vendor, or the
    /// vendor's refusal to start it.
    fn launch_command(
        &self,
        allowed: bool,
        private_home: Option<&Path>,
        opened_with: &[(String, String)],
    ) -> Result<Command, AgentError> {
        let mut command = Command::new(self.config.executable.executable());
        command
            .args(self.config.command_arguments())
            .current_dir(&self.config.workspace)
            .env_clear()
            .envs(&self.config.environment)
            .envs(&self.config.runtime_environment)
            .envs(&self.config.credential_environment);
        V::finish_command(self, &mut command, allowed, private_home)?;
        command.envs(opened_with.iter().map(|(name, value)| (name, value)));
        Ok(command)
    }

    /// How every connection this provider opens is launched. The closure
    /// reads `allowed`, which the profile writes from the one switch read at
    /// the start of that process.
    ///
    /// A local process is admitted for `purpose` before it is spawned, and
    /// held until its lease has recorded it.
    pub(crate) fn process_factory(
        &self,
        allowed: Arc<AtomicBool>,
        purpose: OpeningPurpose,
    ) -> acp_binding::ProcessFactory {
        #[cfg(test)]
        if let Some(process) = self.process.clone() {
            return process;
        }
        let factory = self.clone();
        let admit = move |admission: &Option<Arc<dyn ProcessAdmission>>| {
            admission
                .as_ref()
                .map(|admission| {
                    admission.admit(purpose).map_err(|refusal| {
                        AgentError::Configuration(format!("opening refused: {}", refusal.code))
                    })
                })
                .transpose()
        };
        match &self.host {
            Some(host) => {
                let host = host.clone();
                Arc::new(move |opened_with| {
                    let mut launch =
                        V::host_launch(&factory, &host, allowed.load(Ordering::Relaxed));
                    if let Some(here) = &mut launch.here {
                        let given = opened_with.iter();
                        here.environment
                            .extend(given.map(|(name, value)| (name.into(), value.into())));
                    }
                    Ok(ProcessScope::remote(host.start(launch)?))
                })
            }
            None if V::PRIVATE_HOME => Arc::new(move |opened_with| {
                let build = |private_home: &Path| {
                    factory.launch_command(
                        allowed.load(Ordering::Relaxed),
                        Some(private_home),
                        opened_with,
                    )
                };
                match admit(&factory.admission)? {
                    Some(lease) => {
                        ProcessScope::spawn_admitted_with_private_directory(build, lease)
                    }
                    None => ProcessScope::spawn_with_private_directory(build),
                }
                .map(|(scope, _)| scope)
            }),
            None => Arc::new(move |opened_with| {
                let command =
                    factory.launch_command(allowed.load(Ordering::Relaxed), None, opened_with)?;
                match admit(&factory.admission)? {
                    Some(lease) => ProcessScope::spawn_admitted(command, lease),
                    None => ProcessScope::spawn(command),
                }
                .map_err(Into::into)
            }),
        }
    }
}

#[allow(private_bounds)]
impl<V: VendorWire> AgentProvider for AcpBinding<V> {
    fn offered(&self) -> bool {
        self.config.executable.offered()
    }
    fn restores_saved_context(&self, _: &ExecutionSessionId, has_invocations: bool) -> bool {
        V::restores_saved_context(has_invocations)
    }
    fn approval_mode(&self) -> Option<ApprovalMode> {
        Some(self.approval_mode)
    }
    fn native_hooks_allowed(&self) -> bool {
        self.native_hooks.allowed()
    }
    fn instructed(&self) -> bool {
        self.system_prompt.is_some()
    }
    fn effort_level(&self) -> Option<EffortLevel> {
        self.effort_level.clone()
    }
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        self.host
            .as_ref()
            .map_or_else(HarnessHostIdentity::local, HarnessHostIdentity::hosted)
    }
    fn model_change_context(&self) -> Option<String> {
        V::model_change_context(self)
    }
    fn served_model_id(&self) -> Option<&str> {
        let model_id = self.capabilities.model().model_id();
        let served = self.config.provider_settings.model_id(model_id);
        (served != model_id).then_some(served)
    }
    fn with_model_configuration(
        &self,
        mode: Option<ApprovalMode>,
        effort: Option<EffortLevel>,
        traces: Option<Arc<LocalTraceStore>>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        if V::model_change_context(self).is_none() {
            return Err(AgentError::Unsupported("model change configuration".into()));
        }
        let approval_mode = mode.ok_or_else(|| {
            AgentError::Configuration("model change omitted approval mode".into())
        })?;
        let mut normalized = self.clone().with_approval_mode(approval_mode)?;
        normalized.effort_level = None;
        if let Some(level) = effort {
            normalized = normalized.with_effort_level(level)?;
        }
        normalized.traces = traces.unwrap_or_else(|| self.traces.clone());
        Ok(Arc::new(normalized))
    }
    fn launch_fingerprint(&self) -> String {
        identity::launch_fingerprint(&self.config)
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new(
            V::descriptor(&self.facts).provider_name,
            self.capabilities.model().model_id(),
            identity::fingerprint(
                &self.config,
                self.capabilities.limits(),
                self.system_prompt.as_ref(),
            ),
        )
        .expect("validated model and fixed-size context fingerprint")
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        &self.capabilities
    }
    fn on_host(&self, host: Arc<dyn HarnessHost>) -> Result<Arc<dyn AgentProvider>, AgentError> {
        let config = self.config.for_host(&host);
        config.validate()?;
        Ok(Arc::new(Self {
            config,
            host: Some(host),
            ..self.clone()
        }))
    }
    fn traces(&self) -> Option<Arc<LocalTraceStore>> {
        Some(self.traces.clone())
    }
    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        let allowed = Arc::new(AtomicBool::new(false));
        let profile = V::profile(self, LaunchHooks::Following(allowed.clone()));
        let traces = self.traces.clone();
        let opened = Self {
            config: self.config.with_open_credentials(),
            ..self.clone()
        };
        let purpose = if request.restores() {
            OpeningPurpose::Resume
        } else {
            OpeningPurpose::Turn
        };
        let process = opened.process_factory(allowed, purpose);
        Box::pin(async move {
            acp_binding::open(
                process,
                opened.config.clone(),
                self.capabilities.clone(),
                profile,
                self.audit.clone(),
                request,
                traces,
            )
            .await
        })
    }
}

#[allow(private_bounds)]
impl<V: VendorWire> ProviderSessionDeleter for AcpBinding<V> {
    fn delete_session(&self, session: ExecutionSessionId) -> ProviderSessionDeletionFuture<'_> {
        Box::pin(async move {
            let answer = acp_deletion::delete_session(
                self.process_factory(Arc::new(AtomicBool::new(false)), OpeningPurpose::Delete),
                self.config.clone(),
                &self.suppressed_profile(),
                &session,
                &self.deletions,
            )
            .await?;
            Ok(match answer {
                AcpSessionDeletion::Acknowledged => V::DELETED,
                AcpSessionDeletion::NotListed => ProviderSessionDeletion::NotListed,
                AcpSessionDeletion::NotAdvertised => ProviderSessionDeletion::NotSupported,
            })
        })
    }
    fn delete_session_in(
        &self,
        session: ExecutionSessionId,
        environment: Vec<(OsString, OsString)>,
    ) -> ProviderSessionDeletionFuture<'_> {
        if !V::DELETES_IN_CONTEXT {
            return Box::pin(async { Ok(ProviderSessionDeletion::NotSupported) });
        }
        let there = self.in_context(environment);
        Box::pin(async move { there.delete_session(session).await })
    }
    fn settled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.deletions.settled(&self.config))
    }
    fn cleanup_outstanding(&self) -> bool {
        self.deletions.outstanding()
    }
}
