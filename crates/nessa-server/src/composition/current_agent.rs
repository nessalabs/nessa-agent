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

use super::model_offer_audit::Requester;
use nessa_auth::application::ports::Clock;
use nessa_gateway_machines::agents::domain::SignInVersion;
use nessa_sdk::application::agent_execution::providers::{
    ApprovalMode, ExecutableUseGuard, ExecutableUseSnapshot, UserImageSource,
};
use nessa_sdk::infrastructure::acp::vendors::own_login;
use nessa_types::agents::runtimes::RuntimeRefusal;
use tokio::sync::Semaphore;

use super::{
    agent::{self, AgentRuntime, AgentsConfig, ProviderDependencies, ValidatedKeyedPolicy},
    host_adapter::{HostAdapter, HostLaunch, HostProgram},
    keyed_profile::{
        captured_credential_environment, is_keyed, EffectiveKeyedProfile, KeyedCredentialMode,
        KeyedProfile,
    },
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
use nessa_session_view::domain::ConversationApprovalMode;
use nessa_types::agents::AgentId;

pub(super) const RESOLUTION_DEADLINE: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub(super) struct CurrentAgentResolver {
    fixed: HashMap<AgentId, ConversationAgent>,
    host_adapters: HashSet<AgentId>,
    probe_cleanup: Arc<Mutex<HashMap<AgentId, ProbeCleanup>>>,
    fixed_probe: Arc<LocalAgentProbe>,
    config: AgentsConfig,
    keyed: Arc<HashMap<AgentId, EffectiveKeyedProfile>>,
    host: HostLaunch,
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
    pub(super) host_adapters: HashSet<AgentId>,
    pub(super) fixed_probe: LocalAgentProbe,
    pub(super) config: AgentsConfig,
    pub(super) keyed: Vec<(AgentId, EffectiveKeyedProfile)>,
    pub(super) host: HostLaunch,
    pub(super) credentials: Arc<dyn AgentCredentialSource>,
    pub(super) provider_directory: PathBuf,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) images: Arc<dyn UserImageSource>,
    pub(super) native_hooks: Arc<crate::agents::infrastructure::NativeHooksPreferences>,
    pub(super) started_sources: Arc<super::agent::StartedSources>,
    pub(super) catalog: Arc<dyn nessa_catalog::application::CatalogReader>,
    pub(super) permission_memory: Arc<nessa_conversation_stores::infrastructure::PermissionMemory>,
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
            host_adapters: input.host_adapters,
            probe_cleanup: Arc::new(Mutex::new(HashMap::new())),
            fixed_probe: Arc::new(input.fixed_probe),
            config: input.config,
            keyed: Arc::new(input.keyed.into_iter().collect()),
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
                catalog: input.catalog,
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
            .chain(self.host_adapters.iter().copied())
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
        for agent in &self.host_adapters {
            erasers.register(
                *agent,
                Arc::new(CurrentAgentEraser::new(self.clone(), *agent)),
            );
        }
        let resolver = self.clone();
        erasers.register_others(move |agent| {
            resolver.standard(agent).map(|_| {
                Arc::new(CurrentAgentEraser::new(resolver.clone(), agent))
                    as Arc<dyn ProviderSessionEraser>
            })
        });
    }

    pub(super) fn default_agent(&self) -> Result<AgentId, RunError> {
        self.config.selected_from(&self.configured())
    }

    fn host_program(&self, agent: AgentId) -> Result<Option<PathBuf>, ConversationError> {
        match self.host.program(agent) {
            HostProgram::Ready(program) => Ok(Some(program)),
            HostProgram::Absent => Ok(None),
            HostProgram::NotRunnable(refusal) => {
                tracing::info!(
                    agent = agent.name(),
                    refusal = refusal.code(),
                    "agent program on this computer cannot run"
                );
                Err(ConversationError::Unavailable)
            }
        }
    }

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

    fn at_current_capture(&self) -> Option<AtCapture> {
        let capture = self.host_environment.current();
        if matches!(
            capture.state,
            crate::agents::application::CaptureState::InFlight
        ) {
            return None;
        }
        let mut current = self.clone();
        current.provider.capture = capture;
        Some(AtCapture(current))
    }

    async fn settled(&self) -> AtCapture {
        let mut settled = self.clone();
        settled.provider.capture =
            crate::agents::application::settled(&*self.host_environment).await;
        AtCapture(settled)
    }

    async fn resolve_host(
        &self,
        agent: AgentId,
        model: String,
        mode: ApprovalMode,
    ) -> Result<Option<ConversationAgent>, ConversationError> {
        self.settled()
            .await
            .resolve_host_settled(agent, model, mode)
            .await
    }

    fn keyed_profile(&self, agent: AgentId) -> Option<&KeyedProfile> {
        self.keyed
            .get(&agent)
            .and_then(EffectiveKeyedProfile::configured)
    }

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
        let policy = agent::validate_keyed_policy(
            profile.spec().agent,
            &self.provider.catalog.current(),
            &runtime,
        )
        .map_err(|error| {
            tracing::warn!(%error, "a conversation's keyed agent model could not be composed");
            ConversationError::ModelUnavailable
        })?;
        Ok((runtime, Some(policy)))
    }

    async fn settle_keyed(&self, agent: AgentId) {
        if self
            .keyed_profile(agent)
            .is_some_and(KeyedProfile::runs_host_program)
        {
            self.host.settled(agent, RESOLUTION_DEADLINE).await;
        }
    }

    fn started(&self, profile: &KeyedProfile) -> crate::agents::application::StartedSource {
        self.provider.started_sources.get(profile.spec().agent)
    }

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

    pub(super) fn warm_up_may_hold_resources(&self) -> bool {
        self.warm_up_resolving.load(Ordering::SeqCst) > 0 || self.warm_up.may_hold_resources()
    }

    pub(super) fn start_warm_up(self: &Arc<Self>) {
        let source = self.clone();
        self.warm_up_resolving.fetch_add(1, Ordering::SeqCst);
        tokio::spawn(async move {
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

#[derive(Clone)]
struct AtCapture(CurrentAgentResolver);

impl std::ops::Deref for AtCapture {
    type Target = CurrentAgentResolver;

    fn deref(&self) -> &CurrentAgentResolver {
        &self.0
    }
}

impl AtCapture {
    fn host_provider(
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
        let Some(program) = self.host_program(agent)? else {
            return Ok(None);
        };
        let adapter = self
            .config
            .runtime(agent)
            .ok_or(ConversationError::AgentNotConfigured)?;
        HostAdapter::new(agent, adapter, program, &self.host, &self.provider.capture)
            .and_then(|launch| {
                agent::provider_for_host_adapter(
                    agent,
                    &self.config,
                    model,
                    mode,
                    &self.provider,
                    launch,
                )
            })
            .map(Some)
            .map_err(|error| {
                tracing::warn!(%error, "agent adapter could not be composed");
                ConversationError::ModelUnavailable
            })
    }

    fn host_evidence(&self, agent: AgentId) -> AgentProbeEvidence {
        self.host_evidence_with(agent, |probe| probe.evidence(agent))
    }

    fn host_evidence_with(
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
        let program = match found_program(self.host.program(agent)) {
            Ok(Some(program)) => program,
            Err(ProbeFailure::Unanswered) => return unavailable(),
            found => {
                return AgentProbeEvidence {
                    installed: found.map(|_| false),
                    authenticated: None,
                }
            }
        };
        let Some(runtime) = self.config.runtime(agent) else {
            return unavailable();
        };
        let Ok(launch) =
            HostAdapter::new(agent, runtime, program, &self.host, &self.provider.capture)
        else {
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

    async fn resolve_host_settled(
        &self,
        agent: AgentId,
        model: String,
        mode: ApprovalMode,
    ) -> Result<Option<ConversationAgent>, ConversationError> {
        self.host.settled(agent, RESOLUTION_DEADLINE).await;
        nessa_timer::clock::timeout(RESOLUTION_DEADLINE, async {
            let permit = self
                .slots
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| ConversationError::Unavailable)?;
            let source = self.clone();
            nessa_telemetry::blocking(move || {
                let _permit = permit;
                let Some(built) = source.host_provider(agent, &model, mode)? else {
                    return Ok(None);
                };
                Ok(Some(ConversationAgent {
                    workspace: built.workspace,
                    provider: built.provider,
                    execution_audit: built.execution_audit,
                    reserved_output_tokens: source
                        .config
                        .runtime(agent)
                        .expect("configured host adapter")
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

    fn keyed_runtime(&self, profile: &KeyedProfile) -> Result<Option<AgentRuntime>, ProbeFailure> {
        if let Some(runtime) = profile.mock_runtime(self.started(profile)) {
            return Ok(Some(runtime));
        }
        let agent = profile.spec().agent;
        if profile.runs_host_program() {
            return found_program(self.host.program(agent)).map(|found| {
                found.and_then(|program| {
                    profile.host_runtime(self.host.use_of(
                        agent,
                        program.clone(),
                        program,
                        &self.provider.capture,
                        None,
                    ))
                })
            });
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
        let own = profile
            .spec()
            .launch
            .own_sign_in
            .then(|| own_sign_in(agent).zip(own_login(agent)))
            .flatten();
        let Some((status, login)) = own else {
            return Ok(None);
        };
        let runtime = match launch {
            Ok(Some(runtime)) => runtime,
            Ok(None) => return Ok(None),
            Err(_) => return Err(ProbeFailure::Unanswered),
        };
        let launched = agent::launch_environment(agent, &self.provider.capture);
        let files = AgentLaunchFiles {
            command: runtime.command.executable().to_owned(),
            paths: runtime.paths(),
            environment: (login.environment)(&launched),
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
            || status(&files),
        )?;
        if !signed_in {
            return Ok(None);
        }
        (login.folder)(&launched)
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
        self.settle_keyed(agent).await;
        loop {
            let permit = self
                .slots
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| ConversationError::Unavailable)?;
            let source = self.clone();
            let requested = model.clone();
            let observation = nessa_telemetry::blocking(move || {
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
}

impl AgentProbe for CurrentAgentResolver {
    fn evidence(&self, agent: AgentId) -> Option<AgentProbeEvidence> {
        if !is_keyed(agent) && self.configured().contains(&agent) {
            if let Some(mocked) = self.mock_evidence(agent) {
                return Some(mocked);
            }
        }
        if self.host_adapters.contains(&agent) {
            let Ok(_permit) = self.slots.clone().try_acquire_owned() else {
                return Some(unknown_probe());
            };
            let Some(source) = self.at_current_capture() else {
                return Some(unknown_probe());
            };
            return Some(source.host_evidence(agent));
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
        let Some(source) = self.at_current_capture() else {
            return Some(AgentProbeEvidence {
                installed: Err(ProbeFailure::Unanswered),
                authenticated: Some(Err(ProbeFailure::Unanswered)),
            });
        };
        let observation = source.observe_keyed(agent, None).evidence;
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
        requester: Requester,
    ) -> Result<Option<ConversationAgent>, ConversationError> {
        let selected = match mode {
            ConversationApprovalMode::Ask => ApprovalMode::Ask,
            ConversationApprovalMode::Auto => ApprovalMode::Auto,
            ConversationApprovalMode::Full => ApprovalMode::Full,
        };
        if !self.listed(agent) {
            return Err(ConversationError::AgentUnavailable);
        }
        if let Some(facts) = self.standard(agent) {
            return self.resolve_standard(facts, Some(model), mode).await;
        }
        if is_keyed(agent) {
            if self.keyed_profile(agent).is_none() {
                return Ok(None);
            }
            if mode != ConversationApprovalMode::Ask {
                return Err(ConversationError::ApprovalModeUnavailable);
            }
            let source = self.settled().await;
            source.settle_keyed(agent).await;
            let permit = self
                .slots
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| ConversationError::Unavailable)?;
            let requested = model.clone();
            let observed = nessa_timer::clock::timeout(
                RESOLUTION_DEADLINE,
                nessa_telemetry::blocking(move || {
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
        let hosted = self.host_adapters.contains(&agent);
        if !hosted && !self.fixed.contains_key(&agent) {
            return Ok(None);
        }
        let offered = super::agent::offered_modes(agent, &self.provider.catalog.current(), &model);
        if !offered.iter().any(|choice| choice.id == selected) {
            return Err(ConversationError::ApprovalModeUnavailable);
        }
        if self.config.account.is_none() {
            if let Some(refused) = self.offer_refusal(agent, &model, requester) {
                return refused.await;
            }
        }
        if hosted {
            return self.resolve_host(agent, model, selected).await;
        }
        let readiness = self
            .fixed
            .get(&agent)
            .expect("configured fixed agent")
            .readiness
            .clone();
        let mut configured = nessa_telemetry::blocking(move || {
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

impl CurrentAgentResolver {
    fn admits_offer_check(&self, agent: AgentId, default_account: bool) -> bool {
        default_account
            && self.listed(agent)
            && self.standard(agent).is_none()
            && !is_keyed(agent)
            && (self.host_adapters.contains(&agent) || self.fixed.contains_key(&agent))
    }

    fn offer_refusal_error(
        &self,
        agent: AgentId,
        model: &str,
        requester: Requester,
    ) -> Option<std::pin::Pin<Box<dyn std::future::Future<Output = ConversationError> + Send>>>
    {
        let snapshot = self.provider.catalog.current();
        if !super::model_offer_audit::not_offered(&snapshot, agent, model) {
            return None;
        }
        let directory = self
            .provider
            .directory
            .join("audit")
            .join(super::model_offer_audit::DIRECTORY);
        let observed_at_ms = self.provider.clock.unix_milliseconds();
        let model = model.to_owned();
        Some(Box::pin(async move {
            let recorded = nessa_telemetry::blocking(move || {
                super::model_offer_audit::record_refusal(
                    &directory,
                    &snapshot,
                    agent,
                    &model,
                    &requester,
                    observed_at_ms,
                )
            })
            .await;
            if !matches!(recorded, Ok(Ok(()))) {
                tracing::warn!(
                    agent = agent.name(),
                    "a refused model could not be recorded"
                );
                return ConversationError::Audit;
            }
            ConversationError::ModelNotOfferedByProvider
        }))
    }

    fn offer_refusal(
        &self,
        agent: AgentId,
        model: &str,
        requester: Requester,
    ) -> Option<ConversationAgentFuture<'static>> {
        let error = self.offer_refusal_error(agent, model, requester)?;
        Some(Box::pin(async move { Err(error.await) }))
    }

    fn standard(&self, agent: AgentId) -> Option<Arc<nessa_types::agents::StandardAcpFacts>> {
        self.provider
            .catalog
            .current()
            .agents()
            .get(agent)?
            .standard()
            .cloned()
            .map(Arc::new)
    }

    fn standard_command(
        &self,
        facts: &nessa_types::agents::StandardAcpFacts,
    ) -> Result<ExecutableUseSnapshot, ConversationError> {
        let agent = facts.entry().name;
        if let Some(program) = nessa_eval_control::program(&facts.entry().program) {
            return Ok(ExecutableUseSnapshot::unmanaged(program));
        }
        let Some(program) = self.host_program(agent)? else {
            return Err(ConversationError::AgentUnavailable);
        };
        Ok(self.host.use_of(
            agent,
            program.clone(),
            program,
            &self.provider.capture,
            Some(facts.entry().launch_digest.clone()),
        ))
    }

    fn standard_session_eraser(
        &self,
        facts: Arc<nessa_types::agents::StandardAcpFacts>,
    ) -> Result<Arc<dyn ProviderSessionEraser>, ConversationError> {
        let command = self.standard_command(&facts)?;
        agent::session_eraser_for_standard(facts, command, &self.config, &self.provider).map_err(
            |error| {
                tracing::warn!(%error, "a catalog agent could not be composed to delete a session");
                ConversationError::AgentUnavailable
            },
        )
    }

    async fn resolve_standard(
        self,
        facts: Arc<nessa_types::agents::StandardAcpFacts>,
        model: Option<String>,
        mode: ConversationApprovalMode,
    ) -> Result<Option<ConversationAgent>, ConversationError> {
        if mode != ConversationApprovalMode::Ask {
            return Err(ConversationError::ApprovalModeUnavailable);
        }
        let agent = facts.entry().name;
        let source = self.settled().await;
        let stand_in = nessa_eval_control::program(&facts.entry().program);
        if stand_in.is_none() {
            source.host.settled(agent, RESOLUTION_DEADLINE).await;
        }
        nessa_timer::clock::timeout(RESOLUTION_DEADLINE, async move {
            let permit = source
                .slots
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| ConversationError::Unavailable)?;
            nessa_telemetry::blocking(move || {
                let _permit = permit;
                let command = source.standard_command(&facts)?;
                agent::provider_for_standard(
                    facts,
                    command,
                    &source.config,
                    model.as_deref(),
                    &source.provider,
                )
                .map(Some)
                .map_err(|error| {
                    tracing::warn!(%error, "a catalog agent could not be composed");
                    ConversationError::ModelUnavailable
                })
            })
            .await
            .map_err(|_| ConversationError::Unavailable)?
        })
        .await
        .map_err(|_| ConversationError::Unavailable)?
    }

    fn listed(&self, agent: AgentId) -> bool {
        self.provider
            .catalog
            .current()
            .agents()
            .get(agent)
            .is_some()
    }

    fn resolve_for_by<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
        requester: Requester,
    ) -> ConversationAgentFuture<'a> {
        let selected = match mode {
            ConversationApprovalMode::Ask => ApprovalMode::Ask,
            ConversationApprovalMode::Auto => ApprovalMode::Auto,
            ConversationApprovalMode::Full => ApprovalMode::Full,
        };
        if !self.listed(agent) {
            return Box::pin(async { Err(ConversationError::AgentUnavailable) });
        }
        if let Some(facts) = self.standard(agent) {
            return Box::pin(
                self.clone()
                    .resolve_standard(facts, Some(model.to_owned()), mode),
            );
        }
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
        let hosted = self.host_adapters.contains(&agent);
        if !hosted && !self.fixed.contains_key(&agent) {
            return Box::pin(async { Ok(None) });
        }
        let offered = super::agent::offered_modes(agent, &self.provider.catalog.current(), model);
        if !offered.iter().any(|choice| choice.id == selected) {
            return Box::pin(async { Err(ConversationError::ApprovalModeUnavailable) });
        }
        if let Some(refused) = self.offer_refusal(agent, model, requester) {
            return refused;
        }
        if hosted {
            return Box::pin(self.resolve_host(agent, model.to_owned(), selected));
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
            let mut configured = nessa_telemetry::blocking(move || {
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
}

impl ConversationAgentSource for CurrentAgentResolver {
    fn offers(&self, agent: AgentId) -> bool {
        self.standard(agent)
            .is_some_and(|facts| facts.enabled().is_some())
    }

    fn admit_model<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        brief: &'a AgentBrief,
    ) -> ConversationFuture<'a, ()> {
        let default_account = brief
            .account
            .as_ref()
            .is_none_or(nessa_types::agents::accounts::AgentAccountId::is_default);
        if !self.admits_offer_check(agent, default_account) {
            return Box::pin(async { Ok(()) });
        }
        match self.offer_refusal_error(agent, model, Requester::of(brief)) {
            Some(error) => Box::pin(async move { Err(error.await) }),
            None => Box::pin(async { Ok(()) }),
        }
    }

    fn unresolved(&self, agent: AgentId) -> ConversationError {
        let compiled = nessa_types::agents::vendors::compiled(agent).is_some();
        if compiled && self.listed(agent) {
            ConversationError::AgentNotConfigured
        } else {
            ConversationError::AgentUnavailable
        }
    }

    fn resolve(&self, agent: AgentId) -> ConversationAgentFuture<'_> {
        if !self.listed(agent) {
            return Box::pin(async { Err(ConversationError::AgentUnavailable) });
        }
        if let Some(facts) = self.standard(agent) {
            return Box::pin(self.clone().resolve_standard(
                facts,
                None,
                ConversationApprovalMode::Ask,
            ));
        }
        if self.host_adapters.contains(&agent) {
            let model = self
                .config
                .runtime(agent)
                .expect("configured host adapter")
                .model
                .clone();
            return Box::pin(self.resolve_host(agent, model, ApprovalMode::Ask));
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
        self.resolve_for_by(agent, model, mode, Requester::default())
    }

    fn resolve_in<'a>(
        &'a self,
        agent: AgentId,
        model: &'a str,
        mode: ConversationApprovalMode,
        place: &'a AgentPlace,
    ) -> ConversationAgentFuture<'a> {
        Box::pin(self.placed(place).resolve_placed(
            agent,
            model.to_owned(),
            mode,
            Requester::default(),
        ))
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
            if brief.is_decision_helper {
                accounted.provider.permission_rules = Arc::new(HelperPermissionRules::new());
            }
            return Box::pin(accounted.resolve_placed(
                agent,
                model.to_owned(),
                mode,
                Requester::of(brief),
            ));
        }
        if brief.style.is_none() && brief.job.is_none() && !brief.is_decision_helper {
            return match &brief.place {
                None => self.resolve_for_by(agent, model, mode, Requester::of(brief)),
                Some(place) => Box::pin(self.placed(place).resolve_placed(
                    agent,
                    model.to_owned(),
                    mode,
                    Requester::of(brief),
                )),
            };
        }
        let mut briefed = match &brief.place {
            None => self.clone(),
            Some(place) => self.placed(place),
        };
        briefed.config.role_job.clone_from(&brief.job);
        briefed.config.reply_style.clone_from(&brief.style);
        if brief.is_decision_helper {
            briefed.provider.permission_rules = Arc::new(HelperPermissionRules::new());
        }
        Box::pin(briefed.resolve_placed(agent, model.to_owned(), mode, Requester::of(brief)))
    }
}

struct HelperPermissionRules {
    evaluator: Option<nessa_conversation_stores::infrastructure::CedarToolPolicyEvaluator>,
}

impl HelperPermissionRules {
    fn new() -> Self {
        Self {
            evaluator: nessa_conversation_stores::infrastructure::CedarToolPolicyEvaluator::new()
                .ok(),
        }
    }
}

impl nessa_sdk::application::agent_execution::permissions::PermissionRules
    for HelperPermissionRules
{
    fn settle(
        &self,
        _caller: nessa_sdk::application::agent_execution::permissions::PermissionCaller,
        _workspace: &str,
        source: &str,
        tool: &str,
        _site: Option<&str>,
    ) -> Option<nessa_sdk::application::agent_execution::permissions::SettledRule> {
        use nessa_conversation::application::ToolPolicyEvaluator;
        let evaluator = self.evaluator.as_ref()?;
        let tool_source = if source == "gateway" {
            nessa_conversation::domain::ToolSource::Gateway
        } else {
            nessa_conversation::domain::ToolSource::Agent(nessa_types::agents::AgentId::parse(
                source,
            )?)
        };
        let call = nessa_conversation::application::helper_tool_call(tool_source, tool);
        match evaluator.evaluate(nessa_conversation::application::ToolInitiator::Helper, call) {
            Ok(nessa_conversation::application::ToolDecision::Allow { .. }) => {
                let granted_by =
                    nessa_sdk::application::agent_execution::permissions::ActionContext::new(
                        "decision-helper",
                        "helper-policy",
                        "tool-helper",
                    )
                    .ok()?;
                let reference =
                    nessa_sdk::application::agent_execution::permissions::ApprovalRuleReference::new(
                        "tool.helper",
                        "1",
                        granted_by,
                    )
                    .ok()?;
                Some(
                    nessa_sdk::application::agent_execution::permissions::SettledRule::new(
                        reference,
                        nessa_sdk::domain::agent_execution::permissions::PermissionEffect::Allow,
                    ),
                )
            }
            _ => None,
        }
    }

    fn offers_remember(
        &self,
        _conversation_id: &str,
        _execution: &nessa_sdk::domain::agent_execution::executions::ExecutionId,
    ) -> bool {
        false
    }

    fn arm(
        &self,
        _conversation_id: &str,
        _execution: &nessa_sdk::domain::agent_execution::executions::ExecutionId,
        _owner: bool,
    ) {
    }

    fn remember(
        &self,
        _request: nessa_sdk::application::agent_execution::permissions::RememberRequest<'_>,
    ) -> Result<
        nessa_sdk::application::agent_execution::permissions::SettledRule,
        nessa_sdk::application::agent_execution::permissions::RememberError,
    > {
        Err(nessa_sdk::application::agent_execution::permissions::RememberError::Refused)
    }
}

impl crate::agents::application::StandardAgentSessions for CurrentAgentResolver {
    fn agents(&self) -> Vec<AgentId> {
        let snapshot = self.provider.catalog.current();
        snapshot
            .agents()
            .ids()
            .filter(|agent| {
                snapshot
                    .agents()
                    .get(*agent)
                    .is_some_and(|entry| entry.standard().is_some())
            })
            .collect()
    }

    fn launch(
        &self,
        agent: AgentId,
    ) -> Result<Option<crate::agents::application::StandardLaunch>, ProbeFailure> {
        let Some(facts) = self.standard(agent) else {
            return Ok(None);
        };
        let capture = self.host_environment.current();
        if matches!(
            capture.state,
            crate::agents::application::CaptureState::InFlight
        ) {
            return Err(ProbeFailure::Unanswered);
        }
        Ok(self
            .standard_program(agent, &facts.entry().program)?
            .map(|program| crate::agents::application::StandardLaunch {
                digest: facts.entry().launch_digest.clone(),
                program,
                capture: capture.generation,
            }))
    }

    fn settled_launch(&self, agent: AgentId) -> crate::agents::application::StandardLaunchFuture {
        let source = self.clone();
        Box::pin(async move {
            let Some(facts) = source.standard(agent) else {
                return Ok(None);
            };
            crate::agents::application::settled(&*source.host_environment).await;
            if nessa_eval_control::program(&facts.entry().program).is_none() {
                source.host.settled(agent, RESOLUTION_DEADLINE).await;
            }
            crate::agents::application::StandardAgentSessions::launch(&source, agent)
        })
    }

    fn try_session(
        &self,
        agent: AgentId,
        launch: crate::agents::application::StandardLaunch,
    ) -> crate::agents::application::StandardSessionFuture {
        Box::pin(self.clone().standard_session(agent, launch))
    }
}

impl CurrentAgentResolver {
    fn standard_program(
        &self,
        agent: AgentId,
        name: &str,
    ) -> Result<Option<PathBuf>, ProbeFailure> {
        if let Some(program) = nessa_eval_control::program(name) {
            return Ok(Some(program));
        }
        found_program(self.host.program(agent))
    }

    async fn standard_session(
        self,
        agent: AgentId,
        launch: crate::agents::application::StandardLaunch,
    ) -> crate::agents::application::StandardSignIn {
        use crate::agents::application::StandardSignIn;
        let Some(facts) = self
            .standard(agent)
            .filter(|facts| facts.entry().launch_digest == launch.digest)
        else {
            return StandardSignIn::Undetermined;
        };
        let Some(scratch) = fresh_scratch(&self.provider.directory, agent).await else {
            return StandardSignIn::Undetermined;
        };
        let mut checking = self.clone();
        checking.config.workspace = scratch;
        checking.config.mcp_servers = Vec::new();
        checking.config.mcp_stand_ins = Default::default();
        checking.config.channel_instructions = None;
        checking.config.reply_style = None;
        let composed = checking
            .resolve_standard(facts, None, ConversationApprovalMode::Ask)
            .await;
        let still = crate::agents::application::StandardAgentSessions::launch(&self, agent);
        match composed {
            Ok(Some(composed)) if still == Ok(Some(launch)) => {
                opened_sign_in(composed.provider.as_ref()).await
            }
            Ok(_) | Err(_) => StandardSignIn::Undetermined,
        }
    }
}

async fn fresh_scratch(directory: &Path, agent: AgentId) -> Option<PathBuf> {
    let folder = directory.join("sign-in-checks").join(agent.name());
    let mut numbers = Vec::new();
    if let Ok(mut earlier) = tokio::fs::read_dir(&folder).await {
        while let Ok(Some(entry)) = earlier.next_entry().await {
            if let Some(number) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse::<u64>().ok())
            {
                numbers.push(number);
            }
        }
    }
    numbers.sort_unstable();
    let next = numbers.last().map_or(0, |last| last.saturating_add(1));
    numbers.pop();
    for number in numbers {
        if let Err(error) = tokio::fs::remove_dir_all(folder.join(number.to_string())).await {
            tracing::debug!(%error, agent = agent.name(), "an old sign-in check folder stays");
        }
    }
    let scratch = folder.join(next.to_string());
    match tokio::fs::create_dir_all(&scratch).await {
        Ok(()) => Some(scratch),
        Err(error) => {
            tracing::warn!(%error, agent = agent.name(), "no folder for a catalog agent sign-in check");
            None
        }
    }
}

async fn opened_sign_in(
    provider: &dyn nessa_sdk::application::agent_execution::providers::AgentProvider,
) -> crate::agents::application::StandardSignIn {
    use nessa_sdk::application::agent_execution::providers::ProviderOpenRequest;
    match provider
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
    {
        Ok(session) => {
            drop(session);
            standard_sign_in(None)
        }
        Err(refused) => {
            let sign_in = standard_sign_in(Some(refused.cause()));
            if let Some(cleanup) = refused.cleanup() {
                let mut confirmed = false;
                for attempt in 0..3 {
                    if attempt > 0 {
                        nessa_timer::clock::sleep(Duration::from_secs(1)).await;
                    }
                    if cleanup.retry_cleanup().await.is_confirmed() {
                        confirmed = true;
                        break;
                    }
                }
                if !confirmed {
                    tracing::warn!(
                        "a catalog agent sign-in check could not confirm its process ended"
                    );
                }
            }
            sign_in
        }
    }
}

pub(super) fn standard_sign_in(
    refusal: Option<&nessa_sdk::application::agent_execution::agents::AgentError>,
) -> crate::agents::application::StandardSignIn {
    use crate::agents::application::StandardSignIn;
    match refusal {
        None => StandardSignIn::SignedIn,
        Some(error) if error.authentication_required() => StandardSignIn::SignedOut,
        Some(_) => StandardSignIn::Undetermined,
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
    launched: crate::conversation::application::LaunchedDeletions<dyn ProviderSessionEraser>,
}

impl CurrentAgentEraser {
    pub(super) fn new(resolver: Arc<CurrentAgentResolver>, agent: AgentId) -> Self {
        Self {
            agent,
            resolver,
            launched: crate::conversation::application::LaunchedDeletions::default(),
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
        let resolver = resolver.settled().await;
        let standard = resolver.standard(agent);
        if let Some(facts) = &standard {
            if facts.enabled().is_none() {
                return Err(ConversationError::AgentUnavailable);
            }
            if nessa_eval_control::program(&facts.entry().program).is_none() {
                resolver.host.settled(agent, RESOLUTION_DEADLINE).await;
            }
        }
        let permit = resolver
            .slots
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| ConversationError::Unavailable)?;
        let eraser = nessa_telemetry::blocking(move || {
            let _permit = permit;
            if let Some(facts) = standard {
                resolver.standard_session_eraser(facts).map(Some)
            } else if is_keyed(agent) {
                resolver.keyed_session_eraser(agent)
            } else {
                let runtime = resolver
                    .config
                    .runtime(agent)
                    .ok_or(ConversationError::AgentNotConfigured)?;
                resolver
                    .host_provider(agent, &runtime.model, ApprovalMode::Ask)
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
    guard.spawned();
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

fn found_program(program: HostProgram) -> Result<Option<PathBuf>, ProbeFailure> {
    match program {
        HostProgram::Ready(program) => Ok(Some(program)),
        HostProgram::Absent
        | HostProgram::NotRunnable(RuntimeRefusal::Missing | RuntimeRefusal::Unresolved) => {
            Ok(None)
        }
        HostProgram::NotRunnable(RuntimeRefusal::Resolving) => Err(ProbeFailure::Unanswered),
        HostProgram::NotRunnable(_) => Err(ProbeFailure::Unusable),
    }
}
