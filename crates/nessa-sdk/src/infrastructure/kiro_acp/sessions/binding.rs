#![allow(clippy::disallowed_types)]
#![deny(missing_docs)]

use super::profile::KiroProfile;
use crate::application::agent_execution::agents::AgentError;
use crate::application::agent_execution::executions::ExecutionAudit;
use crate::application::agent_execution::providers::{
    AgentProvider, ApprovalMode, ApprovalModeChoice, HarnessHostIdentity, ProviderIdentity,
    ProviderOpenFuture, ProviderOpenRequest,
};
use crate::application::agent_execution::traces::LocalTraceStore;
use crate::domain::agent_execution::permissions::PermissionScope;
use crate::domain::common::value_objects::TokenLimits;
use crate::domain::effective_capabilities::value_objects::{
    BindingRestrictions, EffectiveCapabilities,
};
use crate::domain::model_metadata::entities::ModelMetadata;
use crate::domain::model_metadata::value_objects::{
    EffortLevel, Modalities, ModelFeatures, ModelProvider,
};
use crate::infrastructure::acp::sessions::{
    binding as acp_binding, deletion::DeletionCleanups, identity, AcpConfig,
};
use crate::infrastructure::process::ProcessScope;
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::process::Command;

/// The provider name every session this binding opens records in its
/// history, as its provider identity.
pub const PROVIDER_NAME: &str = nessa_types::providers::KIRO_ACP;

const INHERITED_SETTINGS: [&str; 9] = [
    "HOME",
    "XDG_CONFIG_HOME",
    "XDG_CACHE_HOME",
    "XDG_STATE_HOME",
    "XDG_DATA_HOME",
    "KIRO_HOME",
    "KIRO_DATA_DIR",
    "KIRO_DEFAULT_SETTINGS",
    "KIRO_DEFAULT_SETTINGS_SKIP_OWNER_CHECK",
];

/// Immutable composition factory; opening twice creates independent process scopes.
#[derive(Clone)]
pub struct KiroAcpProvider {
    config: AcpConfig,
    host: Option<Arc<dyn crate::application::agent_execution::providers::HarnessHost>>,
    capabilities: EffectiveCapabilities,
    audit: Arc<dyn ExecutionAudit>,
    deletions: DeletionCleanups,
    traces: Arc<LocalTraceStore>,
    state_directory: Option<PathBuf>,
}

impl KiroAcpProvider {
    /// The sandbox profiles this binding can set up: only the harness's own
    /// default, since it configures no sandbox of its own.
    pub const SANDBOX_PROFILES: crate::domain::agent_execution::leases::SandboxProfiles =
        crate::domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT;

    /// Variables a remote gateway may set. None: Kiro's agent travels through
    /// ACP, and its credentials and launch policy are owned by the host.
    pub const LAUNCH_VARIABLES: &'static [&'static str] = &[];

    /// The approval presets offered for a Kiro agent: Ask alone. Kiro asks
    /// before every shell command and file write, and each ask is answered by
    /// Nessa's permission owner.
    pub fn approval_modes() -> &'static [ApprovalModeChoice] {
        const ASK: ApprovalModeChoice = ApprovalModeChoice {
            id: ApprovalMode::Ask,
            name: "Ask",
            description: "Kiro asks before it runs a command or changes a file.",
        };
        &[ASK]
    }

    /// Check the model, token ceilings, and tool policy without constructing a
    /// process factory or performing effects.
    ///
    /// # Examples
    ///
    /// ```
    /// use nessa_sdk::{
    ///     application::dto::{ModalitiesDto, ModelMetadataDto},
    ///     domain::{
    ///         common::value_objects::TokenLimits,
    ///         model_metadata::entities::ModelMetadata,
    ///     },
    ///     infrastructure::kiro_acp::sessions::KiroAcpProvider,
    /// };
    ///
    /// let text = ModalitiesDto { text: true, image: false, audio: false };
    /// let model = ModelMetadata::try_from(ModelMetadataDto {
    ///     provider: "kiro".into(),
    ///     model_id: "kiro_default".into(),
    ///     display_name: "Kiro".into(),
    ///     input: text,
    ///     image_input: None,
    ///     output: text,
    ///     tool_use: true,
    ///     reasoning: None,
    ///     fast_mode: false,
    ///     max_context_window_tokens: 200_000,
    ///     max_output_tokens: 32_000,
    ///     knowledge_cutoff: "2025-01".into(),
    ///     documentation_url: "https://kiro.dev/docs/cli/".into(),
    /// })?;
    /// KiroAcpProvider::validate_policy(&model, TokenLimits::new(72_000, 3072)?, true, false)?;
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    /// Returns the same model, limit, and tool-policy errors as [`Self::new`].
    pub fn validate_policy(
        model: &ModelMetadata,
        limits: TokenLimits,
        tools_enabled: bool,
        image_input: bool,
    ) -> Result<(), AgentError> {
        capabilities(model, limits, tools_enabled, image_input).map(|_| ())
    }

    /// Configure a Kiro ACP execution factory without starting a process.
    ///
    /// `model` names the Kiro agent every session runs as (`kiro_default`,
    /// `kiro_planner`, `kiro_guide`); each session selects it with
    /// `session/set_mode` and is refused when Kiro does not offer it.
    /// `config` supplies the executable, environment, workspace, permission
    /// offers, and runtime bounds. Every process starts in a private home of
    /// its own, so Kiro signs in only from the credential environment.
    ///
    /// # Errors
    /// Returns [`AgentError::Configuration`] for invalid process settings, a
    /// model not served by Kiro, or incompatible token limits, and
    /// [`AgentError::Unsupported`] for reusable permission scopes or a binding
    /// with tools disabled. No process or network operation occurs.
    pub fn new(
        config: AcpConfig,
        model: &ModelMetadata,
        limits: TokenLimits,
        audit: Arc<dyn ExecutionAudit>,
    ) -> Result<Self, AgentError> {
        config.validate()?;
        let config = isolated_config(config);
        if config
            .permissions
            .decisions()
            .iter()
            .any(|decision| decision.scope() != &PermissionScope::request())
        {
            return Err(AgentError::Unsupported(
                "Kiro permissions support exact-request scope only".into(),
            ));
        }
        let capabilities =
            capabilities(model, limits, config.tools_enabled, config.images.is_some())?;
        ProviderIdentity::new(PROVIDER_NAME, capabilities.model().model_id(), "")?;
        Ok(Self {
            config,
            host: None,
            capabilities,
            audit,
            deletions: DeletionCleanups::default(),
            traces: LocalTraceStore::new(),
            state_directory: None,
        })
    }

    /// Keep Kiro's own directory (`KIRO_HOME`: its sessions, and the agents
    /// and settings a person could add there) at `path` for every process
    /// this factory launches, so a session outlives the process that opened
    /// it. Without this it lives in each process's private home and goes with
    /// it. The path is not part of the provider fingerprint.
    pub fn with_state_directory(mut self, path: PathBuf) -> Self {
        self.state_directory = Some(path);
        self
    }

    /// Record this factory's turns into `traces`.
    pub fn with_traces(mut self, traces: Arc<LocalTraceStore>) -> Self {
        self.traces = traces;
        self
    }

    fn isolate_command(command: &mut Command, private_home: &Path, state_directory: Option<&Path>) {
        for key in INHERITED_SETTINGS {
            command.env_remove(key);
        }
        let kiro_home =
            state_directory.map_or_else(|| private_home.join("kiro"), Path::to_path_buf);
        command
            .env("HOME", private_home)
            .env("XDG_CONFIG_HOME", private_home.join("config"))
            .env("XDG_CACHE_HOME", private_home.join("cache"))
            .env("XDG_STATE_HOME", private_home.join("state"))
            .env("XDG_DATA_HOME", private_home.join("data"))
            .env("KIRO_HOME", kiro_home)
            .env("KIRO_NO_AUTO_UPDATE", "1");
    }

    fn launch_command(&self, private_home: &Path) -> Command {
        let mut command = Command::new(self.config.executable.executable());
        command
            .args(self.config.command_arguments())
            .current_dir(&self.config.workspace)
            .env_clear()
            .envs(&self.config.environment)
            .envs(&self.config.runtime_environment)
            .envs(&self.config.credential_environment);
        Self::isolate_command(&mut command, private_home, self.state_directory.as_deref());
        command
    }

    /// Start a host-owned command under the same private-home policy as a
    /// local Kiro. The host owns the executable and credentials.
    ///
    /// # Errors
    /// Typed process-start failure from the supervised harness boundary.
    pub fn start_on_host(
        command: Command,
    ) -> Result<crate::application::agent_execution::providers::HarnessProcess, AgentError> {
        crate::infrastructure::harness_process::SupervisedHarness::start_private(move |home| {
            let mut command = command;
            let state = command
                .as_std()
                .get_envs()
                .find_map(|(key, value)| (key == "KIRO_HOME").then(|| value.map(OsStr::to_owned)))
                .flatten()
                .map(PathBuf::from);
            Self::isolate_command(&mut command, home, state.as_deref());
            command
        })
    }
}

fn capabilities(
    model: &ModelMetadata,
    limits: TokenLimits,
    tools_enabled: bool,
    image_input: bool,
) -> Result<EffectiveCapabilities, AgentError> {
    if !tools_enabled {
        return Err(AgentError::Unsupported(
            "Kiro always runs its own tools; a text-only Kiro binding cannot be configured".into(),
        ));
    }
    if model.key().provider() != ModelProvider::Kiro {
        return Err(AgentError::Configuration(
            "Kiro runs only the Kiro agents in the catalog".into(),
        ));
    }
    let text = Modalities::new(true, false, false).expect("text modality is nonempty");
    let input = Modalities::new(true, image_input, false).expect("text modality is nonempty");
    let restrictions = BindingRestrictions::new(
        ModelFeatures::new(input, text, true, false, false),
        TokenLimits::new(128_000, 32_000).expect("valid native profile ceilings"),
    );
    let capabilities = EffectiveCapabilities::new(model, restrictions, limits)
        .map_err(|error| AgentError::Configuration(error.to_string()))?;
    if !capabilities.features().tool_use() {
        return Err(AgentError::Configuration(
            "selected Kiro agent does not support tools".into(),
        ));
    }
    Ok(capabilities)
}

impl AgentProvider for KiroAcpProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        self.host
            .as_ref()
            .map_or_else(HarnessHostIdentity::local, HarnessHostIdentity::hosted)
    }
    fn approval_mode(&self) -> Option<ApprovalMode> {
        Some(ApprovalMode::Ask)
    }
    fn launch_fingerprint(&self) -> String {
        identity::launch_fingerprint(&self.config)
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new(
            PROVIDER_NAME,
            self.capabilities.model().model_id(),
            identity::fingerprint(&self.config, self.capabilities.limits(), None),
        )
        .expect("validated model and fixed-size context fingerprint")
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        &self.capabilities
    }
    fn on_host(
        &self,
        host: Arc<dyn crate::application::agent_execution::providers::HarnessHost>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        let config = self.config.on_host(
            host.workspace().to_path_buf(),
            crate::application::agent_execution::providers::relay_of(&host),
        );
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
    fn model_change_context(&self) -> Option<String> {
        Some(identity::model_change_context(&self.config, None))
    }
    fn with_model_configuration(
        &self,
        mode: Option<ApprovalMode>,
        effort: Option<EffortLevel>,
        traces: Option<Arc<LocalTraceStore>>,
    ) -> Result<Arc<dyn AgentProvider>, AgentError> {
        if mode != Some(ApprovalMode::Ask) || effort.is_some() {
            return Err(AgentError::Configuration(
                "a Kiro agent runs in Ask with no effort level".into(),
            ));
        }
        Ok(Arc::new(Self {
            traces: traces.unwrap_or_else(|| self.traces.clone()),
            ..self.clone()
        }))
    }
    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        let traces = self.traces.clone();
        let opened = Self {
            config: self.config.with_open_credentials(),
            ..self.clone()
        };
        Box::pin(async move {
            acp_binding::open(
                opened.process_factory(),
                opened.config.clone(),
                self.capabilities.clone(),
                self.profile(),
                self.audit.clone(),
                request,
                traces,
            )
            .await
        })
    }
}

impl KiroAcpProvider {
    pub(super) fn config(&self) -> &AcpConfig {
        &self.config
    }
    pub(super) fn deletions(&self) -> &DeletionCleanups {
        &self.deletions
    }
    pub(super) fn profile(&self) -> KiroProfile {
        KiroProfile::new(self.capabilities.model().model_id())
    }
    pub(super) fn process_factory(&self) -> acp_binding::ProcessFactory {
        if let Some(host) = &self.host {
            let host = host.clone();
            return Arc::new(move || {
                Ok(ProcessScope::remote(host.start(
                    crate::application::agent_execution::providers::HarnessLaunch::default(),
                )?))
            });
        }
        let factory = self.clone();
        Arc::new(move || {
            ProcessScope::spawn_with_private_directory(|private_home| {
                factory.launch_command(private_home)
            })
            .map(|(scope, _)| scope)
        })
    }
}

fn isolated_config(mut config: AcpConfig) -> AcpConfig {
    for key in INHERITED_SETTINGS {
        config.environment.remove(OsStr::new(key));
        config.runtime_environment.remove(OsStr::new(key));
        config.credential_environment.remove(OsStr::new(key));
    }
    config
}
