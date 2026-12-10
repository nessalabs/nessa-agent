//! Current agent observations for readiness and cold conversation opening.
//!
//! Composition owns the relationship between each keyed agent's static policy
//! (OpenCode, Kiro), launch
//! evidence, credentials, and provider construction. Readiness and a cold slot
//! each take a fresh observation; packaged observations read the managed store
//! and stage-scoped credential source, while standalone observations retain the
//! explicit launch and environment credential captured when composition began.
//! A live conversation keeps the provider generation it already owns.
//!
//! ```text
//! readiness ─┐
//!            ├─▶ CurrentAgentResolver ─▶ effective keyed profile, per agent
//! cold slot ─┘                         ├─▶ fresh managed evidence, when packaged
//!                                      ├─▶ owned provider generation
//!                                      └─▶ automatic warm-up lane
//! ```
//!
//! Arrows are calls. Keyed agents' blocking observations share one bounded
//! lane. Deleting a keyed agent's own record of a session observes the current generation
//! the same way, in the same lane, and asks that generation's binding
//! ([`CurrentAgentEraser`]). The
//! blocking task owns its permit through actual completion, even when its
//! awaiting caller times out or is dropped. A different warm-up fingerprint
//! waits without retaining that observation, then resolves every external fact
//! again after the active run confirms physical release.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ffi::OsString,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use nessa_auth::application::ports::Clock;
use nessa_gateway::agents::domain::SignInVersion;
use nessa_sdk::application::agent_execution::providers::{
    ApprovalMode, ExecutableUseGuard, ExecutableUseSnapshot, UserImageSource,
};
use tokio::sync::Semaphore;

use super::{
    agent::{self, AgentRuntime, AgentsConfig, ProviderDependencies, ValidatedKeyedPolicy},
    installed_launch::{installed_launch, supports_installed_launch, InstalledLaunch},
    keyed_profile::{
        captured_credential_environment, is_keyed, EffectiveKeyedProfile, KeyedCredentialMode,
        KeyedProfile,
    },
    managed_adapter::ManagedAdapter,
    warm_up::{CurrentKeyedWarmUp, CurrentWarmUpAdmission},
};
use crate::{
    agents::{
        application::{
            AgentCredentialKind, AgentCredentialSource, AgentProbe, AgentProbeEvidence,
            ProbeFailure,
        },
        infrastructure::{own_sign_in, AgentLaunchFiles, LocalAgentProbe},
    },
    conversation::{
        application::{
            AgentBrief, AgentPlace, ConversationAgent, ConversationAgentFuture,
            ConversationAgentSource, ConversationError, ConversationFuture, ProviderSessionEraser,
        },
        domain::ProviderSessionErasure,
    },
    core::RunError,
};
use nessa_agent_install::{application::RuntimeStore, domain::HostPlatform};
use nessa_protocol::{agents::AgentId, conversation::domain::ConversationApprovalMode};

const RESOLUTION_DEADLINE: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub(super) struct CurrentAgentResolver {
    fixed: HashMap<AgentId, ConversationAgent>,
    managed_adapters: HashSet<AgentId>,
    probe_cleanup: Arc<Mutex<HashMap<AgentId, ProbeCleanup>>>,
    fixed_probe: Arc<LocalAgentProbe>,
    config: AgentsConfig,
    keyed: Arc<HashMap<AgentId, EffectiveKeyedProfile>>,
    store: Arc<dyn RuntimeStore>,
    host: HostPlatform,
    credentials: Arc<dyn AgentCredentialSource>,
    provider: ProviderDependencies,
    warm_up: CurrentKeyedWarmUp,
    /// Warm-up resolutions scheduled and not yet returned, shared by clones.
    warm_up_resolving: Arc<AtomicUsize>,
    slots: Arc<Semaphore>,
    launches: Arc<dyn crate::agents::application::AccountLaunches>,
    host_environment: Arc<dyn crate::agents::application::HostEnvironment>,
}

pub(super) struct CurrentAgentResolverInput {
    pub(super) fixed: HashMap<AgentId, ConversationAgent>,
    pub(super) managed_adapters: HashSet<AgentId>,
    pub(super) fixed_probe: LocalAgentProbe,
    pub(super) config: AgentsConfig,
    pub(super) keyed: Vec<(AgentId, EffectiveKeyedProfile)>,
    pub(super) store: Arc<dyn RuntimeStore>,
    pub(super) host: HostPlatform,
    pub(super) credentials: Arc<dyn AgentCredentialSource>,
    pub(super) provider_directory: PathBuf,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) images: Arc<dyn UserImageSource>,
    pub(super) native_hooks: Arc<crate::agents::infrastructure::NativeHooksPreferences>,
    pub(super) started_sources: Arc<super::agent::StartedSources>,
    pub(super) permission_memory: Arc<crate::conversation::infrastructure::PermissionMemory>,
    pub(super) warm_up: CurrentKeyedWarmUp,
    /// Where OpenCode's execution audit is also told as turn spans.
    pub(super) telemetry: nessa_telemetry::Telemetry,
    /// The clock every agent binding measures on (`ProviderDependencies`).
    pub(super) agent_clock: Arc<dyn nessa_sdk::infrastructure::clock::Clock>,
    pub(super) team_homes: Option<std::path::PathBuf>,
    /// The account registry's gate every agent process is admitted by.
    pub(super) gate: Arc<dyn nessa_types::agents::launch::OpeningGate>,
    /// The account registry, which says how an agent runs on an account.
    pub(super) launches: Arc<dyn crate::agents::application::AccountLaunches>,
    pub(super) host_environment: Arc<dyn crate::agents::application::HostEnvironment>,
    pub(super) startup_capture: crate::agents::application::Capture,
}

struct Observation {
    evidence: Option<AgentProbeEvidence>,
    provider:
        Result<Option<ConversationAgent>, crate::conversation::application::ConversationError>,
}

impl CurrentAgentResolver {
    pub(super) fn new(input: CurrentAgentResolverInput) -> Self {
        Self {
            fixed: input.fixed,
            managed_adapters: input.managed_adapters,
            probe_cleanup: Arc::new(Mutex::new(HashMap::new())),
            fixed_probe: Arc::new(input.fixed_probe),
            config: input.config,
            keyed: Arc::new(input.keyed.into_iter().collect()),
            store: input.store,
            host: input.host,
            credentials: input.credentials.clone(),
            provider: ProviderDependencies {
                directory: input.provider_directory,
                clock: input.clock,
                images: input.images,
                credentials: input.credentials,
                native_hooks: input.native_hooks,
                permission_rules: input.permission_memory.clone(),
                review_notices: input.permission_memory,
                telemetry: input.telemetry,
                agent_clock: input.agent_clock,
                team_homes: input.team_homes,
                gate: input.gate,
                started_sources: input.started_sources,
                capture: input.startup_capture,
            },
            warm_up: input.warm_up,
            warm_up_resolving: Arc::new(AtomicUsize::new(0)),
            slots: Arc::new(Semaphore::new(1)),
            launches: input.launches,
            host_environment: input.host_environment,
        }
    }

    pub(super) fn configured(&self) -> HashSet<AgentId> {
        let mut configured: HashSet<_> = self
            .fixed
            .keys()
            .copied()
            .chain(self.managed_adapters.iter().copied())
            .collect();
        configured.extend(self.configured_keyed());
        configured.extend(self.mock_missing());
        configured
    }

    /// Agents started on a mock that was not found ([`super::agent::StartedSources::mock_missing`]).
    fn mock_missing(&self) -> impl Iterator<Item = AgentId> + '_ {
        self.provider
            .started_sources
            .mock_missing(self.config.agents().into_iter().map(|(agent, _)| agent))
    }

    /// The keyed agents configured here.
    pub(super) fn configured_keyed(&self) -> Vec<AgentId> {
        self.keyed
            .iter()
            .filter(|(_, profile)| profile.configured().is_some())
            .map(|(agent, _)| *agent)
            .collect()
    }

    /// Register how each keyed agent deletes its own record of a session, when it is
    /// configured here: by its current generation, observed on each ask
    /// (`opencode_is_registered_to_delete_sessions_only_when_configured`).
    pub(super) fn register_session_eraser(
        self: &Arc<Self>,
        erasers: &mut crate::conversation::application::ProviderSessionErasers,
    ) {
        for agent in self.configured_keyed() {
            erasers.register(
                agent,
                Arc::new(CurrentAgentEraser::new(self.clone(), agent)),
            );
        }
        for agent in &self.managed_adapters {
            erasers.register(
                *agent,
                Arc::new(CurrentAgentEraser::new(self.clone(), *agent)),
            );
        }
    }

    pub(super) fn default_agent(&self) -> Result<AgentId, RunError> {
        self.config.selected_from(&self.configured())
    }

    fn managed_native(
        &self,
        agent: AgentId,
    ) -> Result<Option<ExecutableUseSnapshot>, ConversationError> {
        match installed_launch(agent, &self.host, self.store.as_ref()) {
            Ok(InstalledLaunch::Ready(native)) => Ok(Some(native)),
            Ok(InstalledLaunch::Missing | InstalledLaunch::UnsupportedHost) => Ok(None),
            Ok(InstalledLaunch::Unknown(_)) | Err(_) => Err(ConversationError::Unavailable),
        }
    }

    fn managed_provider(
        &self,
        agent: AgentId,
        model: &str,
        mode: ApprovalMode,
    ) -> Result<Option<agent::build::ProviderComposition>, ConversationError> {
        if self.provider.started_sources.get(agent)
            != crate::agents::application::StartedSource::Default
        {
            return agent::provider_for_mocked_adapter(
                agent,
                &self.config,
                model,
                mode,
                &self.provider,
            )
            .map(Some)
            .map_err(|error| {
                tracing::warn!(%error, "mocked agent adapter could not be composed");
                ConversationError::ModelUnavailable
            });
        }
        let Some(native) = self.managed_native(agent)? else {
            return Ok(None);
        };
        agent::provider_for_managed_adapter(
            agent,
            &self.config,
            model,
            mode,
            &self.provider,
            native,
        )
        .map(Some)
        .map_err(|error| {
            tracing::warn!(%error, "managed agent adapter could not be composed");
            ConversationError::ModelUnavailable
        })
    }

    /// Readiness of an agent started on its mock, from the started source
    /// alone: the real install and account are never asked. A keyed agent's
    /// mock is its runtime, which its own probe already reads.
    fn mock_evidence(&self, agent: AgentId) -> Option<AgentProbeEvidence> {
        use crate::agents::application::StartedSource;
        let installed = match self.provider.started_sources.get(agent) {
            StartedSource::Default => return None,
            StartedSource::Mock => true,
            StartedSource::MockMissing => false,
        };
        Some(AgentProbeEvidence {
            installed: Ok(installed),
            authenticated: None,
        })
    }

    fn managed_evidence(&self, agent: AgentId) -> AgentProbeEvidence {
        self.managed_evidence_with(agent, |probe| probe.evidence(agent))
    }

    fn managed_evidence_with(
        &self,
        agent: AgentId,
        observe: impl FnOnce(LocalAgentProbe) -> Option<AgentProbeEvidence>,
    ) -> AgentProbeEvidence {
        let unavailable = || AgentProbeEvidence {
            installed: Err(ProbeFailure::Unanswered),
            authenticated: Some(Err(ProbeFailure::Unanswered)),
        };
        if let Some(mocked) = self.mock_evidence(agent) {
            return mocked;
        }
        let Ok(mut pending) = self.probe_cleanup.lock() else {
            return unavailable();
        };
        if !clear_pending(&mut pending, agent) {
            return unavailable();
        }
        let native = match self.managed_native(agent) {
            Ok(Some(native)) => native,
            Ok(None) => {
                return AgentProbeEvidence {
                    installed: Ok(false),
                    authenticated: None,
                }
            }
            Err(_) => return unavailable(),
        };
        let Some(runtime) = self.config.runtime(agent) else {
            return unavailable();
        };
        let Ok(launch) = ManagedAdapter::new(agent, runtime, native) else {
            return unavailable();
        };
        let mut environment = agent::launch_environment(agent, &self.provider.capture);
        environment.extend(launch.environment);
        let files = AgentLaunchFiles {
            command: launch.runtime.command.executable().to_owned(),
            paths: launch.runtime.paths(),
            environment,
        };
        admitted(
            &mut pending,
            agent,
            &launch.runtime.command,
            unavailable,
            |evidence| {
                matches!(
                    evidence.authenticated,
                    Some(Err(ProbeFailure::CleanupUnconfirmed))
                )
            },
            || {
                observe(
                    self.fixed_probe
                        .with_launch_files(HashMap::from([(agent, files)])),
                )
                .unwrap_or_else(unavailable)
            },
        )
    }

    async fn settled(&self) -> Self {
        let mut settled = self.clone();
        settled.provider.capture =
            crate::agents::application::settled(&*self.host_environment).await;
        settled
    }

    async fn resolve_managed(
        &self,
        agent: AgentId,
        model: String,
        mode: ApprovalMode,
    ) -> Result<Option<ConversationAgent>, ConversationError> {
        self.settled()
            .await
            .resolve_managed_settled(agent, model, mode)
            .await
    }

    async fn resolve_managed_settled(
        &self,
        agent: AgentId,
        model: String,
        mode: ApprovalMode,
    ) -> Result<Option<ConversationAgent>, ConversationError> {
        nessa_timer::clock::timeout(RESOLUTION_DEADLINE, async {
            let permit = self
                .slots
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| ConversationError::Unavailable)?;
            let source = self.clone();
            tokio::task::spawn_blocking(move || {
                let _permit = permit;
                let Some(built) = source.managed_provider(agent, &model, mode)? else {
                    return Ok(None);
                };
                Ok(Some(ConversationAgent {
                    workspace: built.workspace,
                    provider: built.provider,
                    execution_audit: built.execution_audit,
                    reserved_output_tokens: source
                        .config
                        .runtime(agent)
                        .expect("configured managed adapter")
                        .output_tokens,
                    readiness: None,
                    sandbox: built.sandbox,
                }))
            })
            .await
            .map_err(|_| ConversationError::Unavailable)?
        })
        .await
        .map_err(|_| ConversationError::Unavailable)?
    }

    fn keyed_profile(&self, agent: AgentId) -> Option<&KeyedProfile> {
        self.keyed
            .get(&agent)
            .and_then(EffectiveKeyedProfile::configured)
    }

    fn observe_keyed(&self, agent: AgentId, model: Option<&str>) -> Observation {
        let profile = self
            .keyed_profile(agent)
            .expect("unconfigured profiles return before observation");
        let launch = self.keyed_runtime(profile);
        let credential = self.keyed_sign_in(profile, &launch);
        let installed = match &launch {
            Ok(Some(_)) => Ok(true),
            Ok(None) => Ok(false),
            Err(failure) => Err(*failure),
        };
        let authenticated = match &credential {
            Ok(Some(_)) => Ok(true),
            Ok(None) => Ok(false),
            Err(_) => Err(ProbeFailure::Unanswered),
        };
        let evidence = AgentProbeEvidence {
            installed,
            authenticated: Some(authenticated),
        };
        let mut configured = true;
        let provider = match (launch, credential) {
            (Ok(Some(runtime)), Ok(Some(credential))) => {
                match self.keyed_policy(profile, runtime, model) {
                    Err(error) => Err(error),
                    Ok((runtime, policy)) => {
                        let policy = policy.as_ref().unwrap_or_else(|| profile.validated());
                        match agent::provider_for(
                            agent,
                            &self.config,
                            &runtime,
                            &self.provider,
                            credential.launch(profile),
                            policy,
                        ) {
                            Ok(provider) => Ok(Some(provider)),
                            Err(error) => {
                                tracing::error!(
                                    agent = agent.name(),
                                    %error,
                                    "current keyed agent provider could not be built"
                                );
                                configured = false;
                                Err(ConversationError::AgentNotConfigured)
                            }
                        }
                    }
                }
            }
            (Ok(None), _) | (_, Ok(None)) => Ok(None),
            (Err(_), _) | (_, Err(_)) => Err(ConversationError::Unavailable),
        };
        Observation {
            evidence: configured.then_some(evidence),
            provider,
        }
    }

    /// The runtime and policy for `model`: the profile's own when no other is
    /// asked for, a freshly validated one when the agent runs a model per
    /// conversation, and a refusal otherwise.
    fn keyed_policy(
        &self,
        profile: &KeyedProfile,
        mut runtime: AgentRuntime,
        model: Option<&str>,
    ) -> Result<(AgentRuntime, Option<ValidatedKeyedPolicy>), ConversationError> {
        let Some(model) = model.filter(|model| *model != profile.model_id()) else {
            return Ok((runtime, None));
        };
        if !profile.spec().launch.model_per_conversation {
            return Err(ConversationError::ModelUnavailable);
        }
        runtime.model = model.to_owned();
        let policy = agent::validate_keyed_policy(profile.spec().agent, &self.config, &runtime)
            .map_err(|error| {
                tracing::warn!(%error, "a conversation's keyed agent model could not be composed");
                ConversationError::ModelUnavailable
            })?;
        Ok((runtime, Some(policy)))
    }

    /// How the current generation of a keyed agent deletes its own record of
    /// a session: `None` when it is not installed or has no credential now.
    fn keyed_session_eraser(
        &self,
        agent: AgentId,
    ) -> Result<Option<Arc<dyn ProviderSessionEraser>>, ConversationError> {
        let Some(profile) = self.keyed_profile(agent) else {
            return Ok(None);
        };
        let launch = self.keyed_runtime(profile);
        let credential = self.keyed_sign_in(profile, &launch);
        match (launch, credential) {
            (Ok(Some(runtime)), Ok(Some(credential))) => agent::session_eraser_for(
                agent,
                &self.config,
                &runtime,
                &self.provider,
                credential.launch(profile),
                profile.validated(),
            )
            .map(Some)
            .map_err(|error| {
                tracing::error!(agent = agent.name(), %error, "current binding could not be built to delete a session");
                ConversationError::AgentNotConfigured
            }),
            (Ok(None), _) | (_, Ok(None)) => Ok(None),
            (Err(_), _) | (_, Err(_)) => Err(ConversationError::Unavailable),
        }
    }

    fn started(&self, profile: &KeyedProfile) -> crate::agents::application::StartedSource {
        self.provider.started_sources.get(profile.spec().agent)
    }

    fn keyed_runtime(&self, profile: &KeyedProfile) -> Result<Option<AgentRuntime>, ProbeFailure> {
        if let Some(runtime) = profile.mock_runtime(self.started(profile)) {
            return Ok(Some(runtime));
        }
        let agent = profile.spec().agent;
        if profile.managed() {
            return match installed_launch(agent, &self.host, self.store.as_ref()) {
                Ok(InstalledLaunch::Ready(command)) => Ok(profile.managed_runtime(command)),
                Ok(InstalledLaunch::Missing) => Ok(None),
                Ok(InstalledLaunch::UnsupportedHost) => {
                    tracing::error!(
                        agent = agent.name(),
                        "configured managed host became unsupported"
                    );
                    Err(ProbeFailure::Unanswered)
                }
                Ok(InstalledLaunch::Unknown(failure)) => {
                    tracing::warn!(agent = agent.name(), %failure, "managed installation state is unknown");
                    Err(ProbeFailure::Unanswered)
                }
                Err(error) => {
                    tracing::error!(agent = agent.name(), %error, "managed release could not be resolved");
                    Err(ProbeFailure::Unanswered)
                }
            };
        }
        let runtime = profile
            .explicit_runtime()
            .expect("standalone profile has an explicit launch");
        if !path_is_file(runtime.command.executable())? {
            return Ok(None);
        }
        for path in runtime.paths() {
            if !path_exists(&path)? {
                return Ok(None);
            }
        }
        Ok(Some(runtime))
    }

    /// The key a keyed launch is handed. A mock is handed an empty one, which
    /// the provider builder drops with every other credential.
    fn keyed_credential(&self, profile: &KeyedProfile) -> Result<Option<OsString>, ProbeFailure> {
        if profile.mock_runtime(self.started(profile)).is_some() {
            return Ok(Some(OsString::new()));
        }
        match profile.credential() {
            KeyedCredentialMode::ScopedStore => self
                .credentials
                .read(profile.spec().agent)
                .map_err(|_| ProbeFailure::Unanswered)
                .and_then(|credential| match credential {
                    Some(value) if value.kind() == AgentCredentialKind::ApiKey => {
                        Ok(Some(OsString::from(value.expose())))
                    }
                    Some(_) => Err(ProbeFailure::Unanswered),
                    None => Ok(None),
                }),
            KeyedCredentialMode::CapturedEnvironment(credential) => {
                captured_credential_environment(credential)
            }
        }
    }

    /// How a keyed launch signs in: the kept key first, and, with none, the
    /// agent's own login when its descriptor runs on one and the agent says
    /// it is signed in (design/features/agents/kiro-sign-in.md, KIROSI-002).
    fn keyed_sign_in(
        &self,
        profile: &KeyedProfile,
        launch: &Result<Option<AgentRuntime>, ProbeFailure>,
    ) -> Result<Option<KeyedSignIn>, ProbeFailure> {
        if let Some(key) = self.keyed_credential(profile)? {
            return Ok(Some(KeyedSignIn::Key(key)));
        }
        let agent = profile.spec().agent;
        let Some(own) = profile
            .spec()
            .launch
            .own_sign_in
            .then(|| own_sign_in(agent))
            .flatten()
        else {
            return Ok(None);
        };
        let runtime = match launch {
            Ok(Some(runtime)) => runtime,
            Ok(None) => return Ok(None),
            Err(_) => return Err(ProbeFailure::Unanswered),
        };
        let files = AgentLaunchFiles {
            command: runtime.command.executable().to_owned(),
            paths: runtime.paths(),
            environment: agent::launch_environment(agent, &self.provider.capture),
        };
        let Ok(mut pending) = self.probe_cleanup.lock() else {
            return Err(ProbeFailure::Unanswered);
        };
        if !clear_pending(&mut pending, agent) {
            return Err(ProbeFailure::Unanswered);
        }
        let signed_in = admitted(
            &mut pending,
            agent,
            &runtime.command,
            || Err(ProbeFailure::Unanswered),
            |answer| matches!(answer, Err(ProbeFailure::CleanupUnconfirmed)),
            || (own.status)(&files),
        )?;
        if !signed_in {
            return Ok(None);
        }
        (own.folder)(&files.environment)
            .map(|folder| Some(KeyedSignIn::Own(folder)))
            .ok_or(ProbeFailure::Unanswered)
    }

    /// Resolve a keyed agent from a fresh observation. Only OpenCode's
    /// default generation goes through the warm-up lane, which is OpenCode's.
    async fn resolve_keyed(
        &self,
        agent: AgentId,
        model: Option<String>,
    ) -> Result<Option<ConversationAgent>, ConversationError> {
        loop {
            let permit = self
                .slots
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| ConversationError::Unavailable)?;
            let source = self.clone();
            let requested = model.clone();
            let observation = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                source.observe_keyed(agent, requested.as_deref()).provider
            })
            .await
            .map_err(|_| ConversationError::Unavailable)??;
            let Some(mut built) = observation else {
                return Ok(None);
            };
            if !super::keyed_profile::warms_up_at_start(agent) {
                return Ok(Some(built));
            }
            match self.warm_up.admit(&built)? {
                CurrentWarmUpAdmission::Prepared(prepared) => {
                    built.readiness = Some(Arc::new(prepared));
                    return Ok(Some(built));
                }
                CurrentWarmUpAdmission::Reobserve(wait) => {
                    // `built` owns this observation's credential-bearing provider.
                    // Drop it before waiting, then rebuild every external fact.
                    drop(built);
                    wait.released().await;
                }
            }
        }
    }

    /// Whether the OpenCode warm-up may still hold a provider process: it is
    /// still being resolved, which ends in a launch, or the lane's active run
    /// may hold one. Counted from the moment it is scheduled, so there is no
    /// instant between "nothing yet" and a launch (ADR 221).
    pub(super) fn warm_up_may_hold_resources(&self) -> bool {
        self.warm_up_resolving.load(Ordering::SeqCst) > 0 || self.warm_up.may_hold_resources()
    }

    /// Start proactive preparation after the listener is accepting requests.
    /// Missing installation or credentials simply means there is nothing to
    /// prepare; a later cold conversation observes again and can start it.
    pub(super) fn start_warm_up(self: &Arc<Self>) {
        let source = self.clone();
        self.warm_up_resolving.fetch_add(1, Ordering::SeqCst);
        tokio::spawn(async move {
            // Released only once resolution has returned, by which time any
            // launch it made is the lane's to answer for.
            struct Resolving(Arc<CurrentAgentResolver>);
            impl Drop for Resolving {
                fn drop(&mut self) {
                    self.0.warm_up_resolving.fetch_sub(1, Ordering::SeqCst);
                }
            }
            let _resolving = Resolving(source.clone());
            for agent in source
                .configured_keyed()
                .into_iter()
                .filter(|agent| super::keyed_profile::warms_up_at_start(*agent))
            {
                let settled = source.settled().await;
                let result = nessa_timer::clock::timeout(
                    RESOLUTION_DEADLINE,
                    settled.resolve_keyed(agent, None),
                )
                .await;
                match result {
                    Ok(Ok(_)) => {}
                    Ok(Err(error)) => {
                        tracing::warn!(agent = agent.name(), %error, "warm-up could not be resolved")
                    }
                    Err(_) => tracing::warn!(agent = agent.name(), "warm-up resolution timed out"),
                }
            }
        });
    }
}

impl AgentProbe for CurrentAgentResolver {
    fn evidence(&self, agent: AgentId) -> Option<AgentProbeEvidence> {
        if !is_keyed(agent) && self.configured().contains(&agent) {
            if let Some(mocked) = self.mock_evidence(agent) {
                return Some(mocked);
            }
        }
        if self.managed_adapters.contains(&agent) {
            match supports_installed_launch(agent, &self.host) {
                Ok(false) => return None,
                Err(_) => return Some(unknown_probe()),
                Ok(true) => {}
            }
            let Ok(_permit) = self.slots.clone().try_acquire_owned() else {
                return Some(unknown_probe());
            };
            return Some(self.managed_evidence(agent));
        }
        if !is_keyed(agent) {
            return self.fixed_probe.evidence(agent);
        }
        self.keyed_profile(agent)?;
        let Ok(permit) = self.slots.clone().try_acquire_owned() else {
            return Some(AgentProbeEvidence {
                installed: Err(ProbeFailure::Unanswered),
                authenticated: Some(Err(ProbeFailure::Unanswered)),
            });
        };
        let observation = self.observe_keyed(agent, None).evidence;
        drop(permit);
        observation
    }

    fn sign_in_version(&self, agent: AgentId) -> Option<SignInVersion> {
        (!is_keyed(agent))
            .then(|| self.fixed_probe.sign_in_version(agent))
            .flatten()
    }
}

impl CurrentAgentResolver {
    /// This resolver, building every agent to work in `place.folder` and to
    /// be told `place.instructions`. Nothing built for the configured
    /// workspace is reused: not a fixed agent's default provider, and not
    /// OpenCode's warm-up, which was prepared there.
    fn placed(&self, place: &AgentPlace) -> Self {
        let mut placed = self.clone();
        placed.config.workspace = place.folder.clone();
        placed.config.channel_instructions = Some(place.instructions.clone());
        placed
    }

    async fn resolve_placed(
        self,
        agent: AgentId,
        model: String,
        mode: ConversationApprovalMode,
    ) -> Result<Option<ConversationAgent>, ConversationError> {
        let selected = match mode {
            ConversationApprovalMode::Ask => ApprovalMode::Ask,
            ConversationApprovalMode::Auto => ApprovalMode::Auto,
            ConversationApprovalMode::Full => ApprovalMode::Full,
        };
        if is_keyed(agent) {
            if self.keyed_profile(agent).is_none() {
                return Ok(None);
            }
            if mode != ConversationApprovalMode::Ask {
                return Err(ConversationError::ApprovalModeUnavailable);
            }
            let source = self.settled().await;
            let permit = self
                .slots
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| ConversationError::Unavailable)?;
            let requested = model.clone();
            let observed = nessa_timer::clock::timeout(
                RESOLUTION_DEADLINE,
                tokio::task::spawn_blocking(move || {
                    let _permit = permit;
                    source.observe_keyed(agent, Some(&requested)).provider
                }),
            )
            .await
            .map_err(|_| ConversationError::Unavailable)?
            .map_err(|_| ConversationError::Unavailable)??;
            return match observed {
                Some(value) if value.provider.identity().model_id() != model => {
                    Err(ConversationError::ModelUnavailable)
                }
                other => Ok(other),
            };
        }
        let managed = self.managed_adapters.contains(&agent);
        if !managed && !self.fixed.contains_key(&agent) {
            return Ok(None);
        }
        let offered = nessa_sdk::infrastructure::acp::vendors::approval_modes(agent, &model);
        if !offered.iter().any(|choice| choice.id == selected) {
            return Err(ConversationError::ApprovalModeUnavailable);
        }
        if managed {
            return self.resolve_managed(agent, model, selected).await;
        }
        let readiness = self
            .fixed
            .get(&agent)
            .expect("configured fixed agent")
            .readiness
            .clone();
        let mut configured = tokio::task::spawn_blocking(move || {
            agent::provider_for_fixed(agent, &self.config, &model, selected, &self.provider)
        })
        .await
        .map_err(|_| ConversationError::Unavailable)?
        .map_err(|error| {
            tracing::warn!(%error, "a channel's conversation model could not be composed");
            ConversationError::ModelUnavailable
        })?;
        configured.readiness = readiness;
        Ok(Some(configured))
    }
}

impl ConversationAgentSource for CurrentAgentResolver {
    fn resolve(&self, agent: AgentId) -> ConversationAgentFuture<'_> {
        if self.managed_adapters.contains(&agent) {
            let model = self
                .config
                .runtime(agent)
                .expect("configured managed adapter")
                .model
                .clone();
            return Box::pin(self.resolve_managed(agent, model, ApprovalMode::Ask));
        }
        if !is_keyed(agent) {
            let configured = self.fixed.get(&agent).cloned();
            return Box::pin(async move { Ok(configured) });
        }
        if self.keyed_profile(agent).is_none() {
            return Box::pin(async { Ok(None) });
        }
        let source = self.clone();
        Box::pin(async move {
            let source = source.settled().await;
            nessa_timer::clock::timeout(RESOLUTION_DEADLINE, source.resolve_keyed(agent, None))
                .await
                .map_err(|_| crate::conversation::application::ConversationError::Unavailable)?
        })
    }

    fn resolve_for<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
    ) -> ConversationAgentFuture<'a> {
        let selected = match mode {
            ConversationApprovalMode::Ask => ApprovalMode::Ask,
            ConversationApprovalMode::Auto => ApprovalMode::Auto,
            ConversationApprovalMode::Full => ApprovalMode::Full,
        };
        if is_keyed(agent) {
            if mode != ConversationApprovalMode::Ask {
                return Box::pin(async { Err(ConversationError::ApprovalModeUnavailable) });
            }
            if self.keyed_profile(agent).is_none() {
                return Box::pin(async { Ok(None) });
            }
            return Box::pin(async move {
                let source = self.settled().await;
                let configured = nessa_timer::clock::timeout(
                    RESOLUTION_DEADLINE,
                    source.resolve_keyed(agent, Some(model.to_owned())),
                )
                .await
                .map_err(|_| ConversationError::Unavailable)??;
                match configured {
                    Some(value) if value.provider.identity().model_id() != model => {
                        Err(ConversationError::ModelUnavailable)
                    }
                    other => Ok(other),
                }
            });
        }
        let managed = self.managed_adapters.contains(&agent);
        if !managed && !self.fixed.contains_key(&agent) {
            return Box::pin(async { Ok(None) });
        }
        let offered = nessa_sdk::infrastructure::acp::vendors::approval_modes(agent, model);
        if !offered.iter().any(|choice| choice.id == selected) {
            return Box::pin(async { Err(ConversationError::ApprovalModeUnavailable) });
        }
        if managed {
            return Box::pin(self.resolve_managed(agent, model.to_owned(), selected));
        }
        let default = self.fixed.get(&agent).expect("configured fixed agent");
        if mode == ConversationApprovalMode::Ask && default.provider.identity().model_id() == model
        {
            let configured = default.clone();
            return Box::pin(async move { Ok(Some(configured)) });
        }
        let source = self.clone();
        let model = model.to_owned();
        let readiness = default.readiness.clone();
        Box::pin(async move {
            let mut configured = tokio::task::spawn_blocking(move || {
                agent::provider_for_fixed(agent, &source.config, &model, selected, &source.provider)
            })
            .await
            .map_err(|_| ConversationError::Unavailable)?
            .map_err(|error| {
                tracing::warn!(%error, "conversation model could not be composed");
                ConversationError::ModelUnavailable
            })?;
            configured.readiness = readiness;
            Ok(Some(configured))
        })
    }

    fn resolve_in<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
        place: &'a AgentPlace,
    ) -> ConversationAgentFuture<'a> {
        Box::pin(
            self.placed(place)
                .resolve_placed(agent, model.to_owned(), mode),
        )
    }

    /// With a job or a style, the agent is built for this conversation
    /// alone, as a placed one is: nothing composed without them is reused.
    fn resolve_briefed<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
        brief: &'a AgentBrief,
    ) -> ConversationAgentFuture<'a> {
        if let Some(id) = brief.account.as_ref().filter(|id| !id.is_default()) {
            let launch = match self.launches.launch(agent, id) {
                Ok(launch) => launch,
                Err(error) => {
                    tracing::warn!(
                        agent = agent.name(),
                        ?error,
                        "an account could not be launched on"
                    );
                    return Box::pin(async { Err(ConversationError::Unavailable) });
                }
            };
            let mut accounted = match &brief.place {
                None => self.clone(),
                Some(place) => self.placed(place),
            };
            accounted.config.role_job.clone_from(&brief.job);
            accounted.config.reply_style.clone_from(&brief.style);
            accounted.config.account = Some(launch);
            return Box::pin(accounted.resolve_placed(agent, model.to_owned(), mode));
        }
        if brief.style.is_none() && brief.job.is_none() {
            return match &brief.place {
                None => self.resolve_for(agent, model, mode),
                Some(place) => self.resolve_in(agent, model, mode, place),
            };
        }
        let mut briefed = match &brief.place {
            None => self.clone(),
            Some(place) => self.placed(place),
        };
        briefed.config.role_job.clone_from(&brief.job);
        briefed.config.reply_style.clone_from(&brief.style);
        Box::pin(briefed.resolve_placed(agent, model.to_owned(), mode))
    }
}

/// A keyed agent's current generation, asked to delete its own record of a session.
///
/// Built from a fresh observation on every ask, in the resolver's one blocking
/// lane, as a cold conversation's provider is: not installed, or with no
/// credential now, is [`ConversationError::AgentNotConfigured`] — a known agent
/// not built this run, whose deletion stays unfinished until it is. Every
/// binding it launched is kept until it has settled.
pub(super) struct CurrentAgentEraser {
    agent: AgentId,
    resolver: Arc<CurrentAgentResolver>,
    launched: crate::conversation::infrastructure::LaunchedDeletions<dyn ProviderSessionEraser>,
}

impl CurrentAgentEraser {
    pub(super) fn new(resolver: Arc<CurrentAgentResolver>, agent: AgentId) -> Self {
        Self {
            agent,
            resolver,
            launched: crate::conversation::infrastructure::LaunchedDeletions::default(),
        }
    }

    /// Build the current binding of this agent, as `resolver` builds it, and
    /// ask it to delete `session`.
    async fn erase_with(
        &self,
        resolver: Arc<CurrentAgentResolver>,
        session: nessa_sdk::domain::agent_execution::sessions::ExecutionSessionId,
    ) -> Result<ProviderSessionErasure, ConversationError> {
        let agent = self.agent;
        let permit = resolver
            .slots
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| ConversationError::Unavailable)?;
        let eraser = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            if is_keyed(agent) {
                resolver.keyed_session_eraser(agent)
            } else {
                let runtime = resolver
                    .config
                    .runtime(agent)
                    .ok_or(ConversationError::AgentNotConfigured)?;
                resolver
                    .managed_provider(agent, &runtime.model, ApprovalMode::Ask)
                    .map(|built| built.map(|value| value.session_eraser))
            }
        })
        .await
        .map_err(|_| ConversationError::Unavailable)??
        .ok_or(ConversationError::AgentNotConfigured)?;
        self.launched.push(eraser.clone());
        eraser.erase(session).await
    }
}

impl ProviderSessionEraser for CurrentAgentEraser {
    fn erase(
        &self,
        session: nessa_sdk::domain::agent_execution::sessions::ExecutionSessionId,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        Box::pin(self.erase_with(self.resolver.clone(), session))
    }
    fn erase_in(
        &self,
        session: nessa_sdk::domain::agent_execution::sessions::ExecutionSessionId,
        place: AgentPlace,
    ) -> ConversationFuture<'_, ProviderSessionErasure> {
        let placed = Arc::new(self.resolver.placed(&place));
        Box::pin(self.erase_with(placed, session))
    }
    fn settled(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        Box::pin(self.launched.settled())
    }
    fn cleanup_outstanding(&self) -> bool {
        self.launched.cleanup_outstanding()
    }
}

/// The environment the current generation of a keyed agent is launched with.
/// What a keyed launch signs in with.
enum KeyedSignIn {
    /// The key Nessa keeps, handed in the descriptor's variable.
    Key(OsString),
    /// The agent's own login, kept in this folder.
    Own(PathBuf),
}

impl KeyedSignIn {
    fn launch(self, profile: &KeyedProfile) -> agent::KeyedLaunchSignIn {
        match self {
            Self::Key(key) => agent::KeyedLaunchSignIn {
                environment: BTreeMap::from([(
                    OsString::from(profile.spec().launch.variable),
                    key,
                )]),
                sign_in_folder: None,
            },
            Self::Own(folder) => agent::KeyedLaunchSignIn {
                environment: BTreeMap::new(),
                sign_in_folder: Some(folder),
            },
        }
    }
}

/// Settle an earlier probe's cleanup for `agent`: false while a process it
/// started may still be running, which admits no further probe.
fn clear_pending(pending: &mut HashMap<AgentId, ProbeCleanup>, agent: AgentId) -> bool {
    if let Some(cleanup) = pending.get_mut(&agent) {
        match cleanup {
            ProbeCleanup::Release(guard) => {
                if guard.release().is_err() {
                    return false;
                }
            }
            ProbeCleanup::UnknownProcess { .. } => return false,
        }
        pending.remove(&agent);
    }
    true
}

/// Run a status command of `command` under the same process-use admission
/// as a conversation. An answer `unconfirmed` says may have left a process
/// running keeps its guard, so durable use evidence keeps blocking
/// reclamation and no further probe is admitted for `agent`.
fn admitted<T>(
    pending: &mut HashMap<AgentId, ProbeCleanup>,
    agent: AgentId,
    command: &ExecutableUseSnapshot,
    unavailable: impl Fn() -> T,
    unconfirmed: impl Fn(&T) -> bool,
    run: impl FnOnce() -> T,
) -> T {
    let mut guard = match command.admit() {
        Ok(guard) => guard,
        Err(failure) => {
            if let Some(owner) = failure.into_parts().1 {
                let mut guard = owner.into_guard();
                if guard.release().is_err() {
                    pending.insert(agent, ProbeCleanup::Release(guard));
                }
            }
            return unavailable();
        }
    };
    let answer = run();
    if unconfirmed(&answer) {
        pending.insert(agent, ProbeCleanup::UnknownProcess { _guard: guard });
        return answer;
    }
    if guard.release().is_err() {
        pending.insert(agent, ProbeCleanup::Release(guard));
        return unavailable();
    }
    answer
}

fn path_is_file(path: &Path) -> Result<bool, ProbeFailure> {
    match path.metadata() {
        Ok(metadata) => Ok(metadata.is_file()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err(ProbeFailure::Unanswered),
    }
}

fn path_exists(path: &Path) -> Result<bool, ProbeFailure> {
    match path.metadata() {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err(ProbeFailure::Unanswered),
    }
}

#[cfg(test)]
#[path = "../../tests/composition/current_agent.rs"]
mod tests;

/// Only confirmed process cleanup permits retrying durable release.
enum ProbeCleanup {
    Release(Box<dyn ExecutableUseGuard>),
    UnknownProcess { _guard: Box<dyn ExecutableUseGuard> },
}

fn unknown_probe() -> AgentProbeEvidence {
    AgentProbeEvidence {
        installed: Err(ProbeFailure::Unanswered),
        authenticated: Some(Err(ProbeFailure::Unanswered)),
    }
}
