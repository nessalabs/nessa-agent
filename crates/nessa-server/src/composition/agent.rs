#[cfg(unix)]
use super::host_adapter::HostAdapter;
#[cfg(unix)]
use crate::agents::application::AgentCredentialSource;
#[cfg(unix)]
use crate::agents::application::Capture;
#[cfg(unix)]
use crate::agents::application::{LaunchSourceChoice, LaunchSourceSelection, StartedSource};
#[cfg(unix)]
use crate::agents::infrastructure::{LaunchSourcePreferences, NativeHooksPreferences};
use crate::conversation::application::ToldStart;
#[cfg(unix)]
use crate::conversation::application::{ConversationAgent, ProviderSessionErasers};
#[cfg(any(unix, test))]
use crate::core::RunError;
use crate::mcp_servers::domain::StoredMcpServer;
#[cfg(unix)]
use nessa_auth::application::ports::Clock;
#[cfg(unix)]
use nessa_catalog::application::CatalogReader;
use nessa_catalog::application::CatalogSnapshot;
use nessa_conversation_local::mcp_servers::infrastructure::stored_servers;
#[cfg(unix)]
use nessa_sdk::acp::sessions::AcpConfig;
use nessa_sdk::permissions::{PermissionDeadlinePolicy, MAX_PERMISSION_DEADLINE};
use nessa_sdk::providers::ExecutableUseSnapshot;
use nessa_sdk::EffortLevel;
#[cfg(unix)]
use nessa_sdk::{
    models::{ImageInputLimits, ModelMetadata},
    providers::{ApprovalMode, UserImageSource},
    values::TokenLimits,
};
#[cfg(unix)]
use nessa_types::agents::launch::ShellVariableRole;
use nessa_types::agents::AgentId;
use serde::{Deserialize, Deserializer};
#[cfg(any(unix, test))]
use std::collections::HashSet;
#[cfg(unix)]
use std::{collections::BTreeMap, ffi::OsString, path::Path, sync::Arc};
use std::{collections::HashMap, path::PathBuf, time::Duration};

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AgentsConfig {
    pub workspace: PathBuf,
    #[serde(default, deserialize_with = "stored_servers")]
    pub mcp_servers: Vec<StoredMcpServer>,
    #[cfg(unix)]
    #[serde(skip)]
    pub mcp_stand_ins: nessa_sdk::acp::sessions::McpServerList,
    #[cfg(unix)]
    #[serde(skip)]
    pub stand_ins: nessa_sdk::acp::sessions::StandInSessions,
    #[serde(default)]
    pub selected: Option<String>,
    #[serde(default)]
    pub runtimes: HashMap<String, AgentRuntime>,
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub channel_instructions: Option<String>,
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub reply_style: Option<String>,
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub role_job: Option<String>,
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub saved: Option<ToldStart>,
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub who_does_what: Option<String>,
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub effort: Option<EffortLevel>,
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub account: Option<crate::agents::application::AccountLaunch>,
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub team: bool,
    #[serde(
        default = "review_deadlines",
        rename = "reviewWaitSeconds",
        deserialize_with = "review_wait"
    )]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub review_deadlines: PermissionDeadlinePolicy,
}

pub(crate) use crate::limits::REVIEW_WAIT;

pub(super) fn review_deadlines() -> PermissionDeadlinePolicy {
    PermissionDeadlinePolicy::standard_waiting(REVIEW_WAIT).expect("the default review wait")
}

fn review_wait<'de, D>(deserializer: D) -> Result<PermissionDeadlinePolicy, D::Error>
where
    D: Deserializer<'de>,
{
    let seconds = u64::deserialize(deserializer)?;
    PermissionDeadlinePolicy::standard_waiting(Duration::from_secs(seconds)).map_err(|_| {
        serde::de::Error::custom(format!(
            "reviewWaitSeconds must be from 1 to {}",
            MAX_PERMISSION_DEADLINE.as_secs()
        ))
    })
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AgentRuntime {
    #[serde(deserialize_with = "unmanaged_executable")]
    pub command: ExecutableUseSnapshot,
    #[serde(default)]
    pub staged_runtime: Vec<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[cfg_attr(
        all(not(unix), not(test)),
        expect(dead_code, reason = "non-Unix parses but cannot launch providers")
    )]
    pub model: String,
    #[serde(default = "context_tokens")]
    #[cfg_attr(
        all(not(unix), not(test)),
        expect(dead_code, reason = "non-Unix parses but cannot launch providers")
    )]
    pub context_tokens: u32,
    #[serde(default = "output_tokens")]
    #[cfg_attr(
        all(not(unix), not(test)),
        expect(dead_code, reason = "non-Unix parses but cannot launch providers")
    )]
    pub output_tokens: u32,
    #[cfg_attr(
        all(not(unix), not(test)),
        expect(dead_code, reason = "non-Unix parses but cannot launch providers")
    )]
    pub tools_enabled: bool,
    #[serde(default)]
    #[cfg_attr(
        not(unix),
        expect(dead_code, reason = "non-Unix parses but cannot launch providers")
    )]
    pub mock: bool,
}

impl AgentRuntime {
    #[cfg_attr(
        all(not(unix), not(test)),
        expect(
            dead_code,
            reason = "non-Unix production parses but cannot launch agent paths"
        )
    )]
    pub fn paths(&self) -> Vec<PathBuf> {
        self.staged_runtime
            .iter()
            .map(PathBuf::from)
            .chain(
                self.args
                    .iter()
                    .map(PathBuf::from)
                    .filter(|path| path.is_absolute()),
            )
            .collect()
    }
}

fn unmanaged_executable<'de, D>(deserializer: D) -> Result<ExecutableUseSnapshot, D::Error>
where
    D: Deserializer<'de>,
{
    PathBuf::deserialize(deserializer).map(ExecutableUseSnapshot::unmanaged)
}

impl AgentsConfig {
    #[cfg_attr(not(unix), allow(dead_code))]
    pub(super) fn on_default_account(&self) -> bool {
        self.account.is_none() && !self.team
    }

    pub(super) fn review_wait(&self) -> Duration {
        self.review_deadlines
            .for_class(nessa_sdk::permissions::PermissionToolClass::Other)
            .wait()
    }

    pub fn agents(&self) -> Vec<(AgentId, &AgentRuntime)> {
        nessa_types::agents::vendors::ids()
            .filter_map(|agent| self.runtime(agent).map(|runtime| (agent, runtime)))
            .collect()
    }

    pub fn runtime(&self, agent: AgentId) -> Option<&AgentRuntime> {
        self.runtimes.get(agent.name())
    }

    pub fn unknown(&self) -> Option<&str> {
        let mut unknown: Vec<&str> = self
            .runtimes
            .keys()
            .map(String::as_str)
            .filter(|name| {
                AgentId::parse(name)
                    .and_then(nessa_types::agents::vendors::compiled)
                    .is_none()
            })
            .collect();
        unknown.sort_unstable();
        unknown.into_iter().next()
    }

    #[cfg(test)]
    pub fn selected(&self) -> Result<AgentId, RunError> {
        self.selected_from(&self.agents().into_iter().map(|(agent, _)| agent).collect())
    }

    #[cfg(any(unix, test))]
    pub fn selected_from(&self, configured: &HashSet<AgentId>) -> Result<AgentId, RunError> {
        if let Some(name) = self.unknown() {
            return Err(RunError::Agent(format!(
                "configured agent \"{name}\" has no adapter in Nessa"
            )));
        }
        if let Some(name) = &self.selected {
            let agent = AgentId::parse(name).ok_or_else(|| {
                RunError::Agent(format!("selected agent \"{name}\" has no adapter in Nessa"))
            })?;
            if !configured.contains(&agent) {
                return Err(RunError::Agent(format!(
                    "selected agent \"{name}\" is not configured"
                )));
            }
            return Ok(agent);
        }
        match configured.len() {
            1 => Ok(*configured.iter().next().expect("one configured agent")),
            0 => Err(RunError::Agent(
                "configure at least one agent under \"agents.runtimes\"".into(),
            )),
            _ => Err(RunError::Agent(
                "several agents are configured; name one in \"selected\"".into(),
            )),
        }
    }

    #[cfg(unix)]
    fn validate_for(&self, configured: &HashSet<AgentId>) -> Result<(), RunError> {
        self.selected_from(configured)?;
        if !self.workspace.is_absolute() {
            return Err(RunError::Agent("agent paths must be absolute".into()));
        }
        for (agent, runtime) in self.agents() {
            if !runtime.command.executable().is_absolute()
                || runtime.model.trim().is_empty()
                || runtime.output_tokens == 0
                || runtime.context_tokens <= runtime.output_tokens
            {
                return Err(RunError::Agent(format!(
                    "{}: command must be absolute, model nonempty, and token limits positive with room for input",
                    agent.name()
                )));
            }
        }
        Ok(())
    }
}
#[cfg(unix)]
pub(super) fn agent_search_path(
    captured: &Capture,
    inherited: Option<OsString>,
) -> Option<OsString> {
    let inherited = inherited.filter(|path| !path.is_empty());
    let process: Vec<PathBuf> = inherited.iter().flat_map(std::env::split_paths).collect();
    let entries = crate::agents::application::launch_search_path(captured, &process);
    if entries.is_empty() {
        return None;
    }
    std::env::join_paths(entries).ok().or(inherited)
}

fn context_tokens() -> u32 {
    100_000
}
fn output_tokens() -> u32 {
    4096
}

#[cfg(unix)]
pub(super) fn process_environment(
    agent: AgentId,
    captured: &Capture,
) -> BTreeMap<OsString, OsString> {
    let mut environment = inherited_environment(
        agent,
        agent_search_path(captured, std::env::var_os("PATH")),
        |key: &str| std::env::var_os(key),
    );
    environment.extend(shell_environment(agent, captured, |key: &str| {
        std::env::var_os(key)
    }));
    environment
}

#[cfg(unix)]
pub(super) fn shell_environment(
    agent: AgentId,
    captured: &Capture,
    lookup: impl Fn(&str) -> Option<OsString>,
) -> BTreeMap<OsString, OsString> {
    let ready = match &captured.state {
        crate::agents::application::CaptureState::Ready(environment) => Some(environment),
        _ => None,
    };
    nessa_types::agents::vendors::compiled(agent)
        .into_iter()
        .flat_map(|descriptor| descriptor.launch.shell_environment)
        .filter_map(|variable| {
            let captured = match variable.role {
                ShellVariableRole::Selector => {
                    ready.and_then(|ready| ready.selectors().get(variable.name))
                }
                ShellVariableRole::Plumbing | ShellVariableRole::ProviderFile => {
                    ready.and_then(|ready| ready.plumbing().get(variable.name))
                }
                ShellVariableRole::Credential => return None,
            };
            let value = captured
                .map(OsString::from)
                .or_else(|| lookup(variable.name))?;
            Some((OsString::from(variable.name), value))
        })
        .collect()
}

#[cfg(unix)]
fn inherited_environment(
    agent: AgentId,
    path: Option<OsString>,
    lookup: impl Fn(&str) -> Option<OsString>,
) -> BTreeMap<OsString, OsString> {
    let mut environment = BTreeMap::new();
    let vendor = nessa_types::agents::vendors::compiled(agent).map_or(&[][..], |descriptor| {
        descriptor.launch.inherited_environment
    });
    let runtime = AcpConfig::RUNTIME_ENVIRONMENT.iter().copied();
    let shared = ["HOME"]
        .into_iter()
        .chain(runtime.filter(|key| *key != "PATH"));
    for key in shared.chain(vendor.iter().copied()) {
        if let Some(value) = lookup(key) {
            environment.insert(key.into(), value);
        }
    }
    if let Some(path) = path {
        environment.insert("PATH".into(), path);
    }
    environment
}

#[cfg(unix)]
fn credential_environment(agent: AgentId) -> BTreeMap<OsString, OsString> {
    let mut environment = BTreeMap::new();
    for key in nessa_types::agents::vendors::compiled(agent)
        .into_iter()
        .flat_map(|descriptor| descriptor.credential_variables())
    {
        if let Some(value) = std::env::var_os(key) {
            environment.insert(key.into(), value);
        }
    }
    environment
}

#[cfg(unix)]
pub(super) fn discovery_config(
    agent: AgentId,
    capture: &Capture,
    config: &AgentsConfig,
    adapter: HostAdapter,
) -> AcpConfig {
    let mut environment = build::environment(agent, capture, credential_environment(agent));
    environment.process.extend(adapter.environment);
    let (environment, settings) =
        build::on_account(agent, None, environment, |name| std::env::var_os(name));
    let mut acp = build::launch_configuration(
        config,
        &adapter.runtime,
        config.workspace.clone(),
        environment.process,
        environment.credentials,
        None,
    );
    acp.provider_settings = settings;
    acp
}

#[cfg(unix)]
pub(super) fn launch_environment(
    agent: AgentId,
    captured: &Capture,
) -> BTreeMap<OsString, OsString> {
    let mut environment = process_environment(agent, captured);
    environment.extend(credential_environment(agent));
    let provider =
        crate::agents::infrastructure::provider_credentials(agent, &environment, |name: &str| {
            std::env::var_os(name)
        });
    environment.extend(provider);
    environment
}

pub(super) fn catalog_provider(agent: AgentId, catalog: &CatalogSnapshot) -> &'static str {
    catalog
        .agents()
        .get(agent)
        .map(|entry| entry.descriptor().catalog_provider)
        .or_else(|| {
            nessa_types::agents::vendors::compiled(agent)
                .map(|descriptor| descriptor.catalog_provider)
        })
        .unwrap_or("")
}

#[cfg(unix)]
pub(super) fn offered_modes(
    agent: AgentId,
    catalog: &CatalogSnapshot,
    model_id: &str,
) -> Vec<nessa_sdk::providers::ApprovalModeChoice> {
    let added = catalog.added_by_override(catalog_provider(agent, catalog), model_id);
    let modes = if catalog
        .agents()
        .get(agent)
        .is_some_and(|entry| entry.standard().is_some())
    {
        nessa_sdk::acp::vendors::standard_approval_modes(model_id)
    } else {
        nessa_sdk::acp::vendors::approval_modes(agent, model_id)
    };
    modes
        .iter()
        .filter(|choice| !added || choice.id != ApprovalMode::Auto)
        .copied()
        .collect()
}

#[cfg(unix)]
pub(super) fn model(
    agent: AgentId,
    catalog: &CatalogSnapshot,
    runtime: &AgentRuntime,
) -> Result<ModelMetadata, RunError> {
    model_by_id(agent, catalog, &runtime.model, false)
}

#[cfg(unix)]
fn model_by_id(
    agent: AgentId,
    catalog: &CatalogSnapshot,
    model_id: &str,
    on_another_account: bool,
) -> Result<ModelMetadata, RunError> {
    let models = if on_another_account {
        catalog.members().configured_models()
    } else {
        catalog.models()
    };
    let model = models
        .select(catalog_provider(agent, catalog), model_id)
        .map_err(|e| RunError::Agent(e.to_string()))?
        .into_metadata(catalog.agents())
        .map_err(|e| RunError::Agent(e.to_string()))?;
    nessa_sdk::acp::vendors::with_image_defaults(agent, model)
        .map_err(|e| RunError::Agent(e.to_string()))
}

#[cfg(unix)]
pub(super) struct ValidatedKeyedPolicy {
    agent: AgentId,
    model: ModelMetadata,
    limits: TokenLimits,
}

#[cfg(unix)]
pub(super) fn validate_keyed_policy(
    agent: AgentId,
    catalog: &CatalogSnapshot,
    runtime: &AgentRuntime,
) -> Result<ValidatedKeyedPolicy, RunError> {
    let model = model(agent, catalog, runtime)?;
    let limits = TokenLimits::new(runtime.context_tokens, runtime.output_tokens)
        .map_err(|error| RunError::Agent(error.to_string()))?;
    nessa_sdk::acp::vendors::validate_policy(agent, &model, limits, runtime.tools_enabled)
        .map_err(|error| RunError::Agent(error.to_string()))?;
    Ok(ValidatedKeyedPolicy {
        agent,
        model,
        limits,
    })
}

#[cfg(unix)]
pub(super) fn image_limits_for(
    catalog: &CatalogSnapshot,
    agent: AgentId,
    model_id: &str,
) -> Option<ImageInputLimits> {
    let limits = model_by_id(agent, catalog, model_id, false)
        .ok()?
        .image_input()
        .cloned()?;
    match nessa_attachments::infrastructure::fitted_limits(&limits) {
        Ok(_) => Some(limits),
        Err(error) => {
            tracing::warn!(agent = agent.name(), model = model_id, ?error, "a model's image limits name no encoding an image can be prepared in; it is offered no images");
            None
        }
    }
}

#[cfg(unix)]
pub(super) struct CatalogImageLimits(pub(super) Arc<dyn CatalogReader>);

#[cfg(unix)]
impl nessa_attachments::infrastructure::ModelImageLimits for CatalogImageLimits {
    fn image_limits(
        &self,
        model: &nessa_attachments::domain::ImageModel,
    ) -> Option<ImageInputLimits> {
        image_limits_for(&self.0.current(), model.agent(), model.model())
    }
}

#[cfg(unix)]
pub(super) fn built_at_start<'a>(
    config: &'a AgentsConfig,
    deferred: &HashSet<AgentId>,
) -> Vec<(AgentId, &'a AgentRuntime)> {
    config
        .agents()
        .into_iter()
        .filter(|(agent, _)| !super::keyed_profile::is_keyed(*agent) && !deferred.contains(agent))
        .collect()
}

#[cfg(unix)]
#[allow(clippy::too_many_arguments)]
pub(super) fn providers(
    config: &AgentsConfig,
    directory: &Path,
    clock: Arc<dyn Clock>,
    images: Arc<dyn UserImageSource>,
    credentials: Arc<dyn AgentCredentialSource>,
    deferred: &HashSet<AgentId>,
    telemetry: nessa_telemetry::Telemetry,
    agent_clock: Arc<dyn nessa_sdk::clock::Clock>,
    team_homes: Option<PathBuf>,
    gate: Arc<dyn nessa_types::agents::launch::OpeningGate>,
    catalog: Arc<dyn CatalogReader>,
    capture: Capture,
) -> Result<ConfiguredAgents, RunError> {
    let configured: HashSet<_> = config
        .agents()
        .into_iter()
        .filter(|(agent, _)| !super::keyed_profile::is_keyed(*agent))
        .map(|(agent, _)| agent)
        .chain(deferred.iter().copied())
        .collect();
    config.validate_for(&configured)?;
    let selected = config.selected_from(&configured)?;
    let mut providers = HashMap::new();
    let mut unavailable = HashSet::new();
    let mut erasers = ProviderSessionErasers::default();
    let native_hooks = NativeHooksPreferences::open(directory.to_owned(), clock.clone())
        .map_err(|error| RunError::Agent(error.to_string()))?;
    let launch_sources = open_launch_sources(directory, config, clock.clone())?;
    let started_sources = Arc::new(StartedSources::at_start(&launch_sources.selection()));
    let rules_path = directory.join("permission-rules.sqlite3");
    let permission_memory = Arc::new(
        nessa_conversation_stores::infrastructure::PermissionMemory::open(
            &rules_path,
            clock.clone(),
        )
        .map_err(|error| match error {
            nessa_conversation_stores::infrastructure::RulesOpenError::Store(cause) => {
                RunError::opening(crate::core::Dataset::PermissionRules, &rules_path, cause)
            }
            nessa_conversation_stores::infrastructure::RulesOpenError::Policy => {
                RunError::Agent("permission rule policy did not validate".to_owned())
            }
        })?,
    );
    let dependencies = ProviderDependencies {
        directory: directory.to_owned(),
        clock,
        images,
        credentials,
        native_hooks: native_hooks.clone(),
        permission_rules: permission_memory.clone(),
        review_notices: permission_memory.clone(),
        telemetry,
        agent_clock,
        team_homes,
        gate,
        started_sources: started_sources.clone(),
        catalog,
        capture,
        turn_numbers: None,
    };
    for (agent, runtime) in built_at_start(config, deferred) {
        let build::ProviderComposition {
            workspace,
            provider,
            execution_audit,
            sandbox,
            session_eraser,
        } = match build::provider(
            agent,
            config,
            runtime,
            ApprovalMode::Ask,
            &dependencies,
            build::environment(agent, &dependencies.capture, credential_environment(agent)),
            None,
        ) {
            Ok(provider) => provider,
            Err(failure)
                if agent == selected
                    && started_sources.get(agent) != StartedSource::MockMissing =>
            {
                return Err(failure)
            }
            Err(failure) => {
                tracing::error!(
                    agent = agent.name(),
                    %failure,
                    "configured agent is unavailable this run; the others are unaffected"
                );
                if build::present(config, runtime) {
                    unavailable.insert(agent);
                }
                continue;
            }
        };
        erasers.register(agent, session_eraser);
        providers.insert(
            agent,
            ConversationAgent {
                workspace,
                provider,
                execution_audit,
                reserved_output_tokens: runtime.output_tokens,
                readiness: None,
                sandbox,
            },
        );
    }
    Ok(ConfiguredAgents {
        providers,
        unavailable,
        erasers,
        native_hooks,
        launch_sources,
        started_sources,
        permission_memory,
    })
}

#[cfg(unix)]
pub(super) struct KeyedLaunchSignIn {
    pub(super) environment: BTreeMap<OsString, OsString>,
    pub(super) sign_in_folder: Option<PathBuf>,
}

#[cfg(unix)]
pub(super) fn provider_for(
    agent: AgentId,
    config: &AgentsConfig,
    runtime: &AgentRuntime,
    mode: ApprovalMode,
    dependencies: &ProviderDependencies,
    sign_in: KeyedLaunchSignIn,
    policy: &ValidatedKeyedPolicy,
) -> Result<ConversationAgent, RunError> {
    let build::ProviderComposition {
        workspace,
        provider,
        execution_audit,
        sandbox,
        session_eraser: _,
    } = build::provider(
        agent,
        config,
        runtime,
        mode,
        dependencies,
        build::signed_in(agent, &dependencies.capture, sign_in),
        Some(policy),
    )?;
    Ok(ConversationAgent {
        workspace,
        provider,
        execution_audit,
        reserved_output_tokens: runtime.output_tokens,
        readiness: None,
        sandbox,
    })
}

#[cfg(unix)]
pub(super) fn provider_for_fixed(
    agent: AgentId,
    config: &AgentsConfig,
    model: &str,
    mode: ApprovalMode,
    dependencies: &ProviderDependencies,
) -> Result<ConversationAgent, RunError> {
    if super::keyed_profile::is_keyed(agent) {
        return Err(RunError::Agent(format!(
            "{} uses its current profile",
            agent.name()
        )));
    }
    let configured = config
        .runtime(agent)
        .ok_or_else(|| RunError::Agent("agent runtime missing".into()))?;
    let runtime = AgentRuntime {
        model: model.into(),
        ..configured.clone()
    };
    let build::ProviderComposition {
        workspace,
        provider,
        execution_audit,
        sandbox,
        session_eraser: _,
    } = build::provider(
        agent,
        config,
        &runtime,
        mode,
        dependencies,
        build::environment(agent, &dependencies.capture, credential_environment(agent)),
        None,
    )?;
    Ok(ConversationAgent {
        workspace,
        provider,
        execution_audit,
        reserved_output_tokens: runtime.output_tokens,
        readiness: None,
        sandbox,
    })
}

#[cfg(unix)]
pub(super) fn account_launch_environment(
    agent: AgentId,
    captured: &Capture,
    account: &crate::agents::application::AccountLaunch,
) -> BTreeMap<OsString, OsString> {
    let environment = build::environment(agent, captured, credential_environment(agent));
    let account = Some(account).filter(|account| account.home.is_some());
    let (environment, _) = build::on_account(agent, account, environment, |name: &str| {
        std::env::var_os(name)
    });
    let mut launch = environment.process;
    launch.extend(environment.credentials);
    launch
}

#[cfg(unix)]
pub(super) fn provider_for_host_adapter(
    agent: AgentId,
    config: &AgentsConfig,
    model: &str,
    mode: ApprovalMode,
    dependencies: &ProviderDependencies,
    launch: super::host_adapter::HostAdapter,
) -> Result<build::ProviderComposition, RunError> {
    let runtime = AgentRuntime {
        model: model.into(),
        ..launch.runtime
    };
    let mut environment =
        build::environment(agent, &dependencies.capture, credential_environment(agent));
    environment.process.extend(launch.environment);
    build::provider(
        agent,
        config,
        &runtime,
        mode,
        dependencies,
        environment,
        None,
    )
}

#[cfg(unix)]
pub(super) fn provider_for_mocked_adapter(
    agent: AgentId,
    config: &AgentsConfig,
    model: &str,
    mode: ApprovalMode,
    dependencies: &ProviderDependencies,
) -> Result<build::ProviderComposition, RunError> {
    let configured = config
        .runtime(agent)
        .ok_or_else(|| RunError::Agent("agent adapter missing".into()))?;
    let runtime = AgentRuntime {
        model: model.into(),
        ..configured.clone()
    };
    build::provider(
        agent,
        config,
        &runtime,
        mode,
        dependencies,
        build::environment(agent, &dependencies.capture, credential_environment(agent)),
        None,
    )
}

#[cfg(unix)]
pub(super) fn provider_for_standard(
    facts: Arc<nessa_types::agents::StandardAcpFacts>,
    command: ExecutableUseSnapshot,
    config: &AgentsConfig,
    model: Option<&str>,
    dependencies: &ProviderDependencies,
) -> Result<ConversationAgent, RunError> {
    let (runtime, composed) = standard_composition(facts, command, config, model, dependencies)?;
    let build::ProviderComposition {
        workspace,
        provider,
        execution_audit,
        sandbox,
        session_eraser: _,
    } = composed;
    Ok(ConversationAgent {
        workspace,
        provider,
        execution_audit,
        reserved_output_tokens: runtime.output_tokens,
        readiness: None,
        sandbox,
    })
}

#[cfg(unix)]
pub(super) fn session_eraser_for_standard(
    facts: Arc<nessa_types::agents::StandardAcpFacts>,
    command: ExecutableUseSnapshot,
    config: &AgentsConfig,
    dependencies: &ProviderDependencies,
) -> Result<Arc<dyn crate::conversation::application::ProviderSessionEraser>, RunError> {
    standard_composition(facts, command, config, None, dependencies)
        .map(|(_, composed)| composed.session_eraser)
}

#[cfg(unix)]
fn standard_composition(
    facts: Arc<nessa_types::agents::StandardAcpFacts>,
    command: ExecutableUseSnapshot,
    config: &AgentsConfig,
    model: Option<&str>,
    dependencies: &ProviderDependencies,
) -> Result<(AgentRuntime, build::ProviderComposition), RunError> {
    let agent = facts.entry().name;
    let enabled = facts
        .enabled()
        .ok_or_else(|| RunError::Agent(format!("{} is not enabled", agent.name())))?;
    let runtime = AgentRuntime {
        command,
        staged_runtime: Vec::new(),
        args: facts.entry().arguments.clone(),
        model: model.unwrap_or(&enabled.model).to_owned(),
        context_tokens: enabled.context_tokens,
        output_tokens: enabled.output_tokens,
        tools_enabled: true,
        mock: false,
    };
    let composed = build::provider_of(
        agent,
        config,
        &runtime,
        ApprovalMode::Ask,
        dependencies,
        build::environment(agent, &dependencies.capture, BTreeMap::new()),
        None,
        Some(facts.clone()),
    )?;
    Ok((runtime, composed))
}

#[cfg(unix)]
pub(super) fn session_eraser_for(
    agent: AgentId,
    config: &AgentsConfig,
    runtime: &AgentRuntime,
    dependencies: &ProviderDependencies,
    sign_in: KeyedLaunchSignIn,
    policy: &ValidatedKeyedPolicy,
) -> Result<Arc<dyn crate::conversation::application::ProviderSessionEraser>, RunError> {
    build::provider(
        agent,
        config,
        runtime,
        ApprovalMode::Ask,
        dependencies,
        build::signed_in(agent, &dependencies.capture, sign_in),
        Some(policy),
    )
    .map(|built| built.session_eraser)
}
#[cfg(unix)]
pub(super) struct ConfiguredAgents {
    pub providers: HashMap<AgentId, ConversationAgent>,
    pub unavailable: HashSet<AgentId>,
    pub erasers: ProviderSessionErasers,
    pub native_hooks: Arc<NativeHooksPreferences>,
    pub launch_sources: Arc<LaunchSourcePreferences>,
    pub started_sources: Arc<StartedSources>,
    pub permission_memory: Arc<nessa_conversation_stores::infrastructure::PermissionMemory>,
}

#[derive(Clone)]
#[cfg(unix)]
pub(super) struct ProviderDependencies {
    pub(super) directory: PathBuf,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) images: Arc<dyn UserImageSource>,
    pub(super) credentials: Arc<dyn AgentCredentialSource>,
    pub(super) native_hooks: Arc<NativeHooksPreferences>,
    pub(super) permission_rules: Arc<dyn nessa_sdk::permissions::PermissionRules>,
    pub(super) review_notices: Arc<dyn nessa_sdk::permissions::ReviewNotices>,
    pub(super) telemetry: nessa_telemetry::Telemetry,
    pub(super) agent_clock: Arc<dyn nessa_sdk::clock::Clock>,
    pub(super) team_homes: Option<PathBuf>,
    pub(super) gate: Arc<dyn nessa_types::agents::launch::OpeningGate>,
    pub(super) started_sources: Arc<StartedSources>,
    pub(super) catalog: Arc<dyn CatalogReader>,
    pub(super) capture: Capture,
    pub(super) turn_numbers: Option<nessa_chat_definitions::TurnNumbers>,
}

#[cfg(unix)]
#[derive(Debug, Default)]
pub(super) struct StartedSources(HashMap<AgentId, StartedSource>);

#[cfg(all(unix, test))]
impl From<HashMap<AgentId, StartedSource>> for StartedSources {
    fn from(sources: HashMap<AgentId, StartedSource>) -> Self {
        Self(sources)
    }
}

#[cfg(unix)]
impl StartedSources {
    pub(super) fn at_start(selection: &LaunchSourceSelection) -> Self {
        Self(
            nessa_types::agents::vendors::ids()
                .map(|agent| {
                    let choice = selection.get(agent);
                    let found = choice == LaunchSourceChoice::Mock
                        && build::mock_command(agent, std::env::var_os("PATH")).is_some();
                    (agent, StartedSource::at_start(choice, found))
                })
                .collect(),
        )
    }

    pub(super) fn mock_missing(
        &self,
        agents: impl IntoIterator<Item = AgentId>,
    ) -> impl Iterator<Item = AgentId> + '_ {
        agents
            .into_iter()
            .filter(|agent| self.get(*agent) == StartedSource::MockMissing)
            .collect::<Vec<_>>()
            .into_iter()
    }

    pub(super) fn get(&self, agent: AgentId) -> StartedSource {
        self.0
            .get(&agent)
            .copied()
            .unwrap_or(StartedSource::Default)
    }
}

#[cfg(unix)]
fn open_launch_sources(
    directory: &Path,
    config: &AgentsConfig,
    clock: Arc<dyn Clock>,
) -> Result<Arc<LaunchSourcePreferences>, RunError> {
    let seed: Vec<AgentId> = config
        .agents()
        .into_iter()
        .filter(|(_, runtime)| runtime.mock)
        .map(|(agent, _)| agent)
        .collect();
    let audit = nessa_gateway_machines::agents::infrastructure::DurableLaunchSourceAudit::new(
        directory, clock,
    )
    .map_err(|_| RunError::Agent("launch source audit could not be opened".into()))?;
    LaunchSourcePreferences::open(directory.to_owned(), &seed, Arc::new(audit))
        .map_err(|_| RunError::Agent("launch-sources.json could not be stored".into()))
}

#[cfg(unix)]
fn team_context(team_homes: &Path, agent: AgentId) -> Option<Vec<(OsString, OsString)>> {
    let launch = nessa_agent_launch::spec::LaunchAgent::named(agent.name())?;
    Some(vec![(
        nessa_agent_launch::spec::launch_spec(launch)
            .native_home
            .variable
            .into(),
        team_homes
            .join(nessa_sandbox_host::local_team::native_home_name(launch))
            .into_os_string(),
    )])
}

#[cfg(unix)]
pub(super) fn permission_ports(
    agent: AgentId,
    dependencies: &ProviderDependencies,
) -> (
    Arc<dyn nessa_sdk::permissions::PermissionRules>,
    Arc<dyn nessa_sdk::permissions::ReviewNotices>,
) {
    let remembers = nessa_types::agents::vendors::compiled(agent)
        .is_some_and(|descriptor| descriptor.launch.remembers_rules);
    let notices: Arc<dyn nessa_sdk::permissions::ReviewNotices> = if remembers {
        dependencies.review_notices.clone()
    } else {
        Arc::new(nessa_sdk::permissions::IdleReviewNotices)
    };
    (dependencies.permission_rules.clone(), notices)
}
#[cfg(unix)]
pub(super) mod build {
    use super::super::agent_budgets as budgets;
    use super::{
        AgentId, AgentRuntime, AgentsConfig, ProviderDependencies, RunError, ShellVariableRole,
        StartedSource, ValidatedKeyedPolicy,
    };
    use crate::agents::infrastructure::{Launch, LaunchedProvider};
    use crate::conversation::application::{ProviderSessionEraser, PUBLISH_FILE_TOOL};
    use nessa_conversation_stores::infrastructure::{
        BindingSessionEraser, DurableExecutionAudit, GenAiTelemetry, ObservedExecutionAudit,
    };
    use nessa_product_values::limits::MAX_MCP_MESSAGE_BYTES;
    use nessa_sdk::leases::SandboxProfiles;
    use nessa_sdk::traces::SpanExporter;
    use nessa_sdk::{
        acp::{
            sessions::{AcpConfig, McpServerList, StandInSessions},
            vendors::{AcpProgram, BindingRequest},
        },
        agents::AgentError,
        clock::RuntimeClock,
        executions::{ExecutionAudit, ExecutionId},
        permissions::PermissionOfferPolicy,
        prompts::{
            AppModelContext, ArtifactAsk, CarriedHistory, LinkedFile, McpAppSource, NoteContext,
            PromptSource, PromptSourceKind, SystemPrompt, SystemPromptBuilder, UserMessage,
            ViewPress,
        },
        providers::{AgentProvider, ApprovalMode, ProviderSessionDeleter, UserImageSource},
        sessions::ArtifactName,
        tools::MAX_MCP_NAME_BYTES,
        values::{MediaType, TokenLimits},
    };
    use nessa_types::agents::launch::{AccountRef, LaunchIdentity};
    use std::{collections::BTreeMap, ffi::OsString, path::PathBuf, sync::Arc};

    pub(in crate::composition) struct ProviderComposition {
        pub(in crate::composition) workspace: Option<String>,
        pub(in crate::composition) provider: Arc<dyn AgentProvider>,
        pub(in crate::composition) execution_audit: Arc<dyn ExecutionAudit>,
        pub(in crate::composition) sandbox: SandboxProfiles,
        pub(in crate::composition) session_eraser: Arc<dyn ProviderSessionEraser>,
    }

    const MAX_FRAME_BYTES: usize = AcpConfig::MAX_FRAME_BYTES;

    const ESCAPED_ONCE: usize = 6;
    const ESCAPED_TWICE: usize = ESCAPED_ONCE + 1;
    const LARGEST_MESSAGE_FRAME_BYTES: usize =
        (UserMessage::MAX_IMAGE_BYTES as usize + 2 * UserMessage::MAX_IMAGES) / 3 * 4
            + ESCAPED_ONCE * MAX_MCP_MESSAGE_BYTES
            + UserMessage::MAX_APP_MODEL_CONTEXTS
                * ESCAPED_TWICE
                * (AppModelContext::MAX_BYTES
                    + 2 * MAX_MCP_NAME_BYTES
                    + McpAppSource::MAX_TOOL_ID_BYTES)
            + UserMessage::MAX_FILES * (3 + ESCAPED_ONCE) * LinkedFile::MAX_PATH_BYTES
            + UserMessage::MAX_NOTES
                * ESCAPED_TWICE
                * (NoteContext::MAX_TEXT_BYTES
                    + NoteContext::MAX_SURFACE_BYTES
                    + NoteContext::MAX_ABOUT_KIND_BYTES
                    + NoteContext::MAX_ABOUT_KEY_BYTES)
            + ESCAPED_TWICE * (CarriedHistory::MAX_TEXT_BYTES + ViewPress::MAX_WORDS_BYTES)
            + ESCAPED_TWICE
                * (ArtifactAsk::MAX_QUOTE_BYTES + ArtifactName::MAX_BYTES + MediaType::MAX_BYTES)
            + ESCAPED_TWICE
                * (UserMessage::MAX_PERSON_WORDS_BYTES
                    + UserMessage::MAX_PERSON_WORDS * ExecutionId::MAX_BYTES)
            + AcpConfig::LARGEST_MESSAGE_SYNTAX_BYTES;
    const _: () = assert!(
        LARGEST_MESSAGE_FRAME_BYTES <= MAX_FRAME_BYTES,
        "the largest message, with its images encoded and the most app context, notes and carried history it may carry, must fit one ACP frame"
    );

    pub(super) fn system_prompt(config: &AgentsConfig) -> Result<SystemPrompt, RunError> {
        let mut builder = SystemPromptBuilder::new()
            .text(
                PromptSource::new(PromptSourceKind::Core, "nessa/gateway")
                    .map_err(|e| RunError::Agent(e.to_string()))?,
                format!(
                    "You are Nessa, a helpful assistant. Follow the user's request. Use your native tools for file operations and web research. All Nessa tools are provided through MCP. For shell commands use the Nessa MCP shell tool, which tracks execution through Shepherd; never substitute an unmanaged shell path. Report tool failures accurately. When work is long enough for the person to follow along, such as a change to a project or a piece of research, keep your plan with the Nessa update_plan tool instead of any todo or plan tool of your own: call it when you start, and again each time a step starts, finishes, fails or is dropped. Mark a step you decide not to do as skipped with a short note rather than removing it. When you make a file the person should see, show it with the Nessa {PUBLISH_FILE_TOOL} tool, whose description says which files, and refer to it in your reply by its name, never by its path: the chat shows it as a card they open. Write a document with several sections where the person can watch it grow: publish it as a .md file with only its title and headings before you research or write the rest, then fill in one section after another, from top to bottom, with edit_artifact. When your reply names a thread, write its full threadId in backticks, exactly as a Nessa tool gave it, all 36 characters and never shortened: the chat shows it as a pill that opens that thread.",
                ),
            );
        let saved = config.saved.as_ref().map(|saved| saved.text.clone());
        let parts = [
            ("nessa/channel", &config.channel_instructions),
            ("nessa/role", &config.role_job),
            ("nessa/saved-agent", &saved),
            ("nessa/who-does-what", &config.who_does_what),
            ("nessa/reply-style", &config.reply_style),
        ];
        for (name, text) in parts {
            if let Some(text) = text {
                let source = PromptSource::new(PromptSourceKind::User, name)
                    .map_err(|e| RunError::Agent(e.to_string()))?;
                builder = builder.text(source, format!("\n\n{text}"));
            }
        }
        builder.build().map_err(|e| RunError::Agent(e.to_string()))
    }

    pub(super) fn present(config: &AgentsConfig, runtime: &AgentRuntime) -> bool {
        config
            .workspace
            .canonicalize()
            .is_ok_and(|workspace| workspace.is_dir())
            && runtime.command.executable().is_file()
            && runtime.paths().iter().all(|path| path.exists())
    }

    fn split_runtime_environment(
        mut environment: BTreeMap<OsString, OsString>,
    ) -> (BTreeMap<OsString, OsString>, BTreeMap<OsString, OsString>) {
        let mut runtime = BTreeMap::new();
        let adapters = nessa_types::agents::vendors::ids()
            .filter_map(nessa_types::agents::vendors::compiled)
            .filter_map(|descriptor| {
                descriptor
                    .launch
                    .bundled
                    .as_ref()
                    .map(|adapter| adapter.executable_variable)
            });
        let plumbing = nessa_types::agents::vendors::ids()
            .filter_map(nessa_types::agents::vendors::compiled)
            .flat_map(|descriptor| {
                descriptor
                    .launch
                    .shell_environment
                    .iter()
                    .filter(|variable| variable.role != ShellVariableRole::Selector)
                    .map(|variable| variable.name)
            });
        for key in AcpConfig::RUNTIME_ENVIRONMENT
            .iter()
            .copied()
            .chain(adapters)
            .chain(plumbing)
        {
            if let Some(value) = environment.remove(std::ffi::OsStr::new(key)) {
                runtime.insert(OsString::from(key), value);
            }
        }
        (environment, runtime)
    }

    pub(super) fn launch_configuration(
        config: &AgentsConfig,
        runtime: &AgentRuntime,
        workspace: PathBuf,
        environment: BTreeMap<OsString, OsString>,
        credential_environment: BTreeMap<OsString, OsString>,
        images: Option<Arc<dyn UserImageSource>>,
    ) -> AcpConfig {
        let (environment, runtime_environment) = split_runtime_environment(environment);
        AcpConfig {
            executable: runtime.command.clone(),
            staged_runtime_arguments: runtime.staged_runtime.iter().map(Into::into).collect(),
            arguments: runtime.args.iter().map(Into::into).collect(),
            environment,
            runtime_environment,
            credential_environment,
            open_credentials: nessa_sdk::acp::sessions::OpenCredentials::none(),
            provider_settings: Default::default(),
            workspace,
            tools_enabled: runtime.tools_enabled,
            mcp_servers: if runtime.tools_enabled {
                crate::composition::chat_tools::servers(
                    config.mcp_stand_ins.clone(),
                    config.saved.as_ref(),
                )
            } else {
                McpServerList::none()
            },
            stand_ins: if runtime.tools_enabled {
                config.stand_ins.clone()
            } else {
                StandInSessions::none()
            },
            permissions: PermissionOfferPolicy::once_only(),
            refusal: nessa_sdk::permissions::ConfiguredRefusal::continue_turn(),
            permission_deadlines: config.review_deadlines.clone(),
            launch_timeout: budgets::launch_timeout(),
            startup_timeout: budgets::startup_timeout(),
            execution_timeout: None,
            shutdown_grace: budgets::shutdown_grace(),
            kill_timeout: budgets::kill_timeout(),
            event_capacity: AcpConfig::EVENT_CAPACITY,
            max_frame_bytes: MAX_FRAME_BYTES,
            max_incoming_frame_bytes: AcpConfig::INCOMING_FRAME_BYTES,
            images,
            clock: Arc::new(RuntimeClock::new()),
            workspace_paths: Arc::new(nessa_sdk::workspace_paths::FilesystemPaths),
            permission_rules: std::sync::Arc::new(nessa_sdk::permissions::IdlePermissionRules),
            review_notices: std::sync::Arc::new(nessa_sdk::permissions::IdleReviewNotices),
        }
    }

    fn mock(
        agent: AgentId,
        runtime: &AgentRuntime,
        mut environment: LaunchEnvironment,
    ) -> Result<(AgentRuntime, LaunchEnvironment), RunError> {
        let descriptor = nessa_types::agents::vendors::compiled(agent)
            .ok_or_else(|| RunError::Agent(format!("{} has no driver", agent.name())))?;
        let name = descriptor
            .mock_command
            .ok_or_else(|| RunError::Agent(format!("{} has no mock", agent.name())))?;
        let found = mock_command(agent, std::env::var_os("PATH")).ok_or_else(|| {
            RunError::Agent(format!(
                "{name} is not on {}'s search path; its launch source is the mock",
                agent.name()
            ))
        })?;
        environment.credentials.clear();
        environment.sign_in_folder = None;
        let runtime = match &descriptor.launch.bundled {
            Some(adapter) => {
                environment
                    .process
                    .insert(adapter.executable_variable.into(), found.into_os_string());
                runtime.clone()
            }
            None => AgentRuntime {
                command: nessa_sdk::providers::ExecutableUseSnapshot::unmanaged(found),
                staged_runtime: Vec::new(),
                ..runtime.clone()
            },
        };
        Ok((runtime, environment))
    }

    pub(in crate::composition) fn mock_command(
        agent: AgentId,
        gateway_path: Option<OsString>,
    ) -> Option<PathBuf> {
        let name = nessa_types::agents::vendors::compiled(agent)?.mock_command?;
        gateway_path
            .iter()
            .flat_map(std::env::split_paths)
            .map(|directory| directory.join(name))
            .find(|candidate| candidate.is_file())
    }

    pub(super) fn on_account(
        agent: AgentId,
        account: Option<&crate::agents::application::AccountLaunch>,
        mut environment: LaunchEnvironment,
        gateway: impl Fn(&str) -> Option<OsString>,
    ) -> (
        LaunchEnvironment,
        nessa_sdk::acp::sessions::ProviderSettings,
    ) {
        match account {
            Some(account) => {
                crate::agents::application::account_environment(
                    account,
                    &mut environment.process,
                    &mut environment.credentials,
                );
                environment.sign_in_folder = None;
            }
            None => {
                let provider = crate::agents::infrastructure::provider_credentials(
                    agent,
                    &environment.process,
                    gateway,
                );
                environment.credentials.extend(provider);
            }
        }
        let provider_settings = provider_settings(agent, &mut environment);
        (environment, provider_settings)
    }

    fn provider_settings(
        agent: AgentId,
        environment: &mut LaunchEnvironment,
    ) -> nessa_sdk::acp::sessions::ProviderSettings {
        crate::agents::infrastructure::account_settings(agent, &environment.process)
            .map(|settings| {
                user_settings(
                    agent,
                    settings,
                    &mut environment.process,
                    &mut environment.credentials,
                )
            })
            .unwrap_or_default()
    }

    pub(super) fn user_settings(
        agent: AgentId,
        settings: crate::agents::infrastructure::UserSettings,
        process: &mut BTreeMap<OsString, OsString>,
        credentials: &mut BTreeMap<OsString, OsString>,
    ) -> nessa_sdk::acp::sessions::ProviderSettings {
        let mut forwarded = nessa_sdk::acp::sessions::ProviderSettings::default();
        let shell = nessa_types::agents::vendors::compiled(agent)
            .map_or(&[][..], |descriptor| descriptor.launch.shell_environment);
        for (name, value) in settings.env {
            let named = shell
                .iter()
                .find(|variable| variable.name == name)
                .map(|variable| variable.role);
            match named {
                Some(
                    ShellVariableRole::Selector
                    | ShellVariableRole::Plumbing
                    | ShellVariableRole::ProviderFile,
                ) => {
                    credentials.remove(std::ffi::OsStr::new(&name));
                    process.insert(name.into(), value.into());
                }
                Some(ShellVariableRole::Credential) | None => {
                    forwarded.environment.insert(name.into(), value.into());
                }
            }
        }
        forwarded.session = settings.session;
        forwarded
    }

    pub(super) struct LaunchEnvironment {
        pub process: BTreeMap<OsString, OsString>,
        pub credentials: BTreeMap<OsString, OsString>,
        sign_in_folder: Option<PathBuf>,
    }

    pub(super) fn environment(
        agent: AgentId,
        captured: &crate::agents::application::Capture,
        credentials: BTreeMap<OsString, OsString>,
    ) -> LaunchEnvironment {
        LaunchEnvironment {
            process: super::process_environment(agent, captured),
            credentials,
            sign_in_folder: None,
        }
    }

    pub(super) fn signed_in(
        agent: AgentId,
        captured: &crate::agents::application::Capture,
        sign_in: super::KeyedLaunchSignIn,
    ) -> LaunchEnvironment {
        LaunchEnvironment {
            sign_in_folder: sign_in.sign_in_folder,
            ..environment(agent, captured, sign_in.environment)
        }
    }

    pub(super) fn provider(
        agent: AgentId,
        config: &AgentsConfig,
        runtime: &AgentRuntime,
        approval_mode: ApprovalMode,
        dependencies: &ProviderDependencies,
        environment: LaunchEnvironment,
        validated_keyed: Option<&ValidatedKeyedPolicy>,
    ) -> Result<ProviderComposition, RunError> {
        provider_of(
            agent,
            config,
            runtime,
            approval_mode,
            dependencies,
            environment,
            validated_keyed,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn provider_of(
        agent: AgentId,
        config: &AgentsConfig,
        runtime: &AgentRuntime,
        approval_mode: ApprovalMode,
        dependencies: &ProviderDependencies,
        environment: LaunchEnvironment,
        validated_keyed: Option<&ValidatedKeyedPolicy>,
        standard: Option<Arc<nessa_types::agents::StandardAcpFacts>>,
    ) -> Result<ProviderComposition, RunError> {
        let started = dependencies.started_sources.get(agent);
        let (mocked, environment) = match started {
            StartedSource::Default => (runtime.clone(), environment),
            StartedSource::Mock | StartedSource::MockMissing => mock(agent, runtime, environment)?,
        };
        let account = config
            .account
            .as_ref()
            .filter(|account| account.home.is_some());
        let (environment, provider_settings) =
            on_account(agent, account, environment, |name: &str| {
                std::env::var_os(name)
            });
        let launch_digest = standard
            .as_ref()
            .map(|facts| facts.entry().launch_digest.clone());
        let command = match nessa_types::agents::vendors::compiled(agent)
            .and_then(|descriptor| descriptor.launch.bundled.as_ref())
        {
            Some(_) => crate::composition::host_adapter::listed_program_use(
                agent,
                mocked.command.clone(),
                dependencies.catalog.clone(),
            ),
            None => crate::composition::host_adapter::direct_program_use(
                agent,
                mocked.command.clone(),
                dependencies.catalog.clone(),
                launch_digest,
            ),
        };
        let mocked = AgentRuntime { command, ..mocked };
        let runtime = &mocked;
        let invalid = |error| RunError::Agent(format!("{error}"));
        let model = match validated_keyed {
            Some(policy) if policy.agent == agent => policy.model.clone(),
            Some(_) => {
                return Err(RunError::Agent(
                    "a keyed agent's policy was supplied to another agent".into(),
                ));
            }
            None => {
                let snapshot = dependencies.catalog.current();
                super::model_by_id(
                    agent,
                    &snapshot,
                    &runtime.model,
                    !config.on_default_account(),
                )?
            }
        };
        let workspace = config
            .workspace
            .canonicalize()
            .map_err(|_| RunError::Agent("workspace must exist".into()))?;
        if !present(config, runtime) {
            return Err(RunError::Agent(format!(
                "{}: its command must be an existing file and every absolute path it is given must exist; workspace must be a directory",
                agent.name()
            )));
        }
        let limits = match validated_keyed {
            Some(policy) => policy.limits,
            None => TokenLimits::new(runtime.context_tokens, runtime.output_tokens)
                .map_err(|e| RunError::Agent(e.to_string()))?,
        };
        let audit = Arc::new(ObservedExecutionAudit::new(
            Arc::new(
                DurableExecutionAudit::new(
                    dependencies.directory.join("audit"),
                    dependencies.clock.clone(),
                )
                .map_err(invalid)?,
            ),
            dependencies.telemetry.clone(),
            dependencies.clock.clone(),
        ));
        let published_workspace = workspace.to_str().map(str::to_owned);
        let mut acp = launch_configuration(
            config,
            runtime,
            workspace,
            environment.process,
            environment.credentials,
            Some(dependencies.images.clone()),
        );
        acp.runtime_environment
            .extend(nessa_eval_control::agent_environment());
        acp.provider_settings = provider_settings;
        acp.provider_settings.hides_own_skills = config.saved.is_some();
        if config.on_default_account() {
            let snapshot = dependencies.catalog.current();
            acp.provider_settings.model_ids =
                snapshot.served_ids(super::catalog_provider(agent, &snapshot));
        }
        let (permission_rules, review_notices) = super::permission_ports(agent, dependencies);
        acp.permission_rules = permission_rules;
        acp.review_notices = review_notices;
        acp.clock = dependencies.agent_clock.clone();
        let prompt = system_prompt(config)?;
        let failed = |e: AgentError| RunError::Agent(format!("{}: {e}", agent.name()));
        let state_directory = dependencies.directory.join(agent.name());
        nessa_local_storage::create_directory(&state_directory).map_err(|error| {
            RunError::Agent(format!("{}'s state directory: {error}", agent.name()))
        })?;
        let identity = LaunchIdentity {
            agent,
            account: account.map_or(AccountRef::Default, |account| {
                AccountRef::Registered(account.id.clone())
            }),
            model: Some(runtime.model.clone()),
        };
        let Launch {
            provider: launched,
            sandbox,
        } = LaunchedProvider::launch(
            identity,
            dependencies.gate.clone(),
            Arc::new(AcpProgram::new(
                agent,
                BindingRequest {
                    config: acp,
                    model,
                    limits,
                    audit: audit.clone(),
                    prompt: Some(prompt),
                    approval_mode,
                    effort: config.effort.clone(),
                    native_hooks: dependencies.native_hooks.switch(agent),
                    state_directory,
                    sign_in_folder: environment.sign_in_folder.clone(),
                    admission: None,
                    standard,
                },
            )),
            match account {
                _ if started != StartedSource::Default => None,
                None => Some(dependencies.credentials.clone()),
                Some(account) => Some(dependencies.credentials.recording(
                    match account.key.clone() {
                        Some(key) => Arc::new(key),
                        None => Arc::new(crate::agents::application::NoCredential),
                    },
                )),
            },
        )
        .map_err(failed)?;
        let provider: Arc<dyn AgentProvider> = launched.clone();
        let binding: Arc<dyn ProviderSessionDeleter> = launched;
        if let Some(traces) = provider.traces() {
            let mut readers: Vec<Arc<dyn SpanExporter>> = Vec::new();
            if dependencies.telemetry.keeps_spans() && !traces.capture().enabled() {
                readers.push(Arc::new(GenAiTelemetry::new(
                    dependencies.telemetry.clone(),
                    dependencies.agent_clock.clone(),
                )));
            }
            if let (Some(numbers), Some(saved)) = (&dependencies.turn_numbers, &config.saved) {
                readers.push(Arc::new(
                    numbers.of_chat(&saved.start, dependencies.agent_clock.clone()),
                ));
            }
            if !readers.is_empty() {
                traces.set_exporter(Arc::new(nessa_chat_definitions::Readers(readers)));
            }
        }
        Ok(ProviderComposition {
            workspace: published_workspace,
            provider,
            execution_audit: audit,
            sandbox,
            session_eraser: Arc::new(BindingSessionEraser::new(
                match dependencies
                    .team_homes
                    .as_deref()
                    .and_then(|homes| super::team_context(homes, agent))
                {
                    Some(context) => {
                        Arc::new(nessa_sdk::providers::BothContexts::new(binding, context))
                    }
                    None => binding,
                },
            )),
        })
    }
}

#[cfg(test)]
#[path = "../../tests/conversation/configuration.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "../../tests/conversation/launch_configuration.rs"]
mod launch_configuration_tests;
