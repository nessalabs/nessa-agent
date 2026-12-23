//! Trusted local agent configuration.
//!
//! A request may name which configured agent it wants, and nothing more: the
//! executable, its arguments, the workspace and the credentials are this file's
//! to decide. So a request chooses between processes this machine already
//! trusts; it never supplies one, and never selects a workspace.
//!
//! ```text
//!   config.json "agents"
//!     ├── shared:   catalog, workspace, mcpServers
//!     ├── selected: which agent a caller that names none runs on
//!     └── runtimes: { "<agent>": { command, args, model,
//!                                   contextTokens, outputTokens,
//!                                   toolsEnabled } , ... }
//! ```
//!
//! What every agent on this machine shares is stated once: they work in the
//! same workspace, against the same model catalog, and are offered the same
//! Nessa MCP servers, because that is what makes them alternatives rather than
//! separate installations.
//!
//! What differs is how the agent is started, which model it runs, the budget it
//! runs in, and whether its own tools are on. Started is a command and its arguments rather than a
//! runtime and an entry script: an agent that speaks ACP through a Node harness
//! is `(node, [entry.js])` and one that speaks it natively is
//! `(its own binary, ["acp"])`, and the second cannot be said at all in the
//! narrower shape. `AcpConfig` has always taken a command and arguments; this
//! is the configuration catching up with it.
//!
//! The agents are a map keyed by name rather than a field per agent, so a new
//! agent is a new [`AgentId`] and nothing here. A name no adapter exists for is
//! reported by name rather than ignored.
//!
//! An agent absent from the configuration is one this server cannot start.
//! That is reported where it is asked about — setup says the agent is not set
//! up here, which is a fact about this installation and not about the machine —
//! rather than substituted for at startup.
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
#[cfg(unix)]
use crate::conversation::application::{ConversationAgent, ProviderSessionErasers};
#[cfg(any(unix, test))]
use crate::core::RunError;
use crate::mcp_servers::{domain::StoredMcpServer, infrastructure::stored_servers};
#[cfg(unix)]
use nessa_auth::application::ports::Clock;
#[cfg(unix)]
use nessa_catalog::application::{CatalogReader, CatalogSnapshot};
use nessa_sdk::application::agent_execution::providers::ExecutableUseSnapshot;
use nessa_sdk::domain::agent_execution::permissions::{
    PermissionDeadlinePolicy, MAX_PERMISSION_DEADLINE,
};
#[cfg(unix)]
use nessa_sdk::infrastructure::acp::sessions::AcpConfig;
#[cfg(unix)]
use nessa_sdk::{
    application::agent_execution::providers::{ApprovalMode, UserImageSource},
    domain::{
        common::value_objects::TokenLimits,
        model_metadata::{entities::ModelMetadata, value_objects::ImageInputLimits},
    },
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
    /// The MCP servers configured at startup, each with whether it is on and
    /// its own variables (`mcp_servers::infrastructure::stored_servers`, the
    /// one reader of the block). Composition takes them into the gateway's
    /// live set ([`super::mcp_servers`]) before any agent is built, leaving
    /// this empty; agents read `mcp_stand_ins` instead.
    #[serde(default, deserialize_with = "stored_servers")]
    pub mcp_servers: Vec<StoredMcpServer>,
    /// What each provider open's `mcpServers` are read from: the stand-ins
    /// for the gateway's live set once MCP is composed
    /// ([`super::mcp_servers`]), none before. Never configured. Unix only,
    /// as composing MCP and launching an agent are.
    #[cfg(unix)]
    #[serde(skip)]
    pub mcp_stand_ins: nessa_sdk::infrastructure::acp::sessions::McpServerList,
    /// Where each provider open's MCP stand-ins get their session token: the
    /// gateway's grants once MCP is composed ([`super::mcp_servers`]), none
    /// before. Never configured. Unix only, as composing MCP and launching an
    /// agent are.
    #[cfg(unix)]
    #[serde(skip)]
    pub stand_ins: nessa_sdk::infrastructure::acp::sessions::StandInSessions,
    /// The agent a conversation runs on when nothing else names one.
    ///
    /// Left out where only one agent is configured, because there is nothing to
    /// choose between; required where more than one is, because guessing which
    /// of several configured agents the operator meant is not a default, it is
    /// a coin toss with someone else's work on it.
    #[serde(default)]
    pub selected: Option<String>,
    /// What this machine can start, by the name each agent is known by.
    ///
    /// Kept as written rather than as [`AgentId`] so an unfamiliar name
    /// survives parsing and can be reported as the name the operator typed.
    #[serde(default)]
    pub runtimes: HashMap<String, AgentRuntime>,
    /// What an agent started for a conversation in a stored channel is told
    /// about that channel (`Channel::instructions`), after Nessa's own
    /// instructions; `None` outside one. Set only on the copy of this
    /// configuration a channel's agent is built from, with [`Self::workspace`]
    /// set to the channel's folder. Never configured.
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub channel_instructions: Option<String>,
    /// How the agent writes to the person (`ReplyStyle::instructions`), the
    /// style its conversation was started with, after the channel's text;
    /// `None` adds nothing. Set only on the copy of this configuration one
    /// conversation's agent is built from. Never configured.
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub reply_style: Option<String>,
    /// The role's job (`StyleRole::job`, a coordinator's), pinned when its
    /// conversation was started, told after the channel's text and before the
    /// style; `None` adds nothing. Set only on the copy of this configuration
    /// one conversation's agent is built from. Never configured.
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub role_job: Option<String>,
    /// The account the agent runs on (`AgentBrief::account`), from the
    /// registry; `None` runs it on `default`, as configured. Set only on the
    /// copy of this configuration one conversation's agent is built from.
    /// Never configured.
    #[serde(skip)]
    #[cfg_attr(not(unix), allow(dead_code))]
    pub account: Option<crate::agents::application::AccountLaunch>,
    /// When an unanswered review settles (ADR 141): a read inside the
    /// workspace is allowed after eight seconds, and any other review is
    /// denied after `agents.reviewWaitSeconds`, [`REVIEW_WAIT`] when left out.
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

/// `agents.reviewWaitSeconds`, refused as the deadline refuses it: zero, or
/// longer than a day.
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

/// How one agent is started, within the shared configuration above.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AgentRuntime {
    /// The executable this server runs for this agent.
    #[serde(deserialize_with = "unmanaged_executable")]
    pub command: ExecutableUseSnapshot,
    /// Bundled runtime paths Nessa staged for this command, ahead of
    /// [`Self::args`]. The adapter entry lives here. A release moves these
    /// with `command`, and the restoration fingerprint does not hash them.
    /// Empty when this executable is the ACP implementation itself. A path
    /// in [`Self::args`] is not one of these, however absolute it is.
    #[serde(default)]
    pub staged_runtime: Vec<String>,
    /// What that executable is handed after the staged runtime paths. Every
    /// entry is a restoration-identity argument: a subcommand, a flag, or a
    /// value such as `--config /profiles/staging.toml`.
    #[serde(default)]
    pub args: Vec<String>,
    /// Kept portable as configuration data even where no provider can consume it.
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
    /// Whether this agent runs its own tools.
    ///
    /// Per agent rather than shared because it is not a preference every agent
    /// can be asked about the same way: Codex has no text-only mode and refuses
    /// to be built without it, so one shared `false` — set by someone thinking
    /// about Claude — would take the whole server down over an agent they were
    /// not configuring.
    ///
    /// Stated rather than defaulted, for the same reason. `false` is the one
    /// value Codex cannot start on, so a default would have reproduced exactly
    /// that failure for anyone who simply left the field out — and reproduced it
    /// as the whole gateway refusing to start, since every configured agent is
    /// built. Omitting it now fails to parse, naming the field.
    ///
    /// Read only where a binding is built, which is Unix alone: the whole point
    /// of the field is what it tells an agent's binding, and on a platform that
    /// builds none there is no one to tell. It is still parsed and still
    /// required there, because a configuration is either well-formed or it is
    /// not, and that does not vary by host.
    #[cfg_attr(
        all(not(unix), not(test)),
        expect(dead_code, reason = "non-Unix parses but cannot launch providers")
    )]
    pub tools_enabled: bool,
    /// Whether this agent runs its mock, the descriptor's `mock_command`
    /// found on the agent's search path, with no account and no credential.
    #[serde(default)]
    #[cfg_attr(
        not(unix),
        expect(dead_code, reason = "non-Unix parses but cannot launch providers")
    )]
    pub mock: bool,
}

impl AgentRuntime {
    /// Every path this server would hand the command that has to be on this
    /// machine for the launch to work.
    ///
    /// The staged runtime paths are those composition recorded. An absolute
    /// entry of [`Self::args`] is a path too — `--config /profiles/staging.toml`
    /// has to be there — and an argument that is not a path is the agent's
    /// own vocabulary, which is nothing for this machine to be asked about.
    /// Which of those the restoration fingerprint hashes is a different
    /// question: every `args` entry, and none of `staged_runtime`.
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
    /// How long a review other than a confined read waits for a person.
    pub(super) fn review_wait(&self) -> Duration {
        self.review_deadlines
            .for_class(nessa_sdk::domain::agent_execution::permissions::PermissionToolClass::Other)
            .wait()
    }

    pub fn agents(&self) -> Vec<(AgentId, &AgentRuntime)> {
        nessa_types::agents::vendors::ids()
            .filter_map(|agent| self.runtime(agent).map(|runtime| (agent, runtime)))
            .collect()
    }

    /// What this configuration says about one agent, or nothing when it says
    /// nothing about it.
    pub fn runtime(&self, agent: AgentId) -> Option<&AgentRuntime> {
        self.runtimes.get(agent.name())
    }

    /// The first configured name this build has no adapter for, if any.
    ///
    /// Reported rather than skipped: a typo under `runtimes` would otherwise be
    /// an agent silently missing from setup, which reads as an agent that is not
    /// installed on a machine where it is.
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
        // The map has no order of its own, so the same configuration must not
        // name a different one of its mistakes on each startup.
        unknown.sort_unstable();
        unknown.into_iter().next()
    }

    /// The agent a caller that names none runs on.
    ///
    /// # Errors
    /// Returns [`RunError::Agent`] for a name no adapter exists for, a name with
    /// no configuration under it, no agents at all, or several agents with no
    /// choice stated between them.
    #[cfg(test)]
    pub fn selected(&self) -> Result<AgentId, RunError> {
        self.selected_from(&self.agents().into_iter().map(|(agent, _)| agent).collect())
    }

    /// The default agent among the identities composition can resolve.
    ///
    /// Deferred agents have no startup runtime entry, but are still concrete
    /// configured choices because their launch is resolved at cold open.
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
            // Only the command is required to be absolute. A relative argument
            // is not a path this server resolves at all — it is the agent's own
            // vocabulary, passed through untouched — so there is nothing here to
            // reject it for.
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
fn process_environment(agent: AgentId, captured: &Capture) -> BTreeMap<OsString, OsString> {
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

/// `process_environment` with the search path already decided, and the rest
/// read through `lookup` rather than from this process.
///
/// Both for the same reason: what the agent is actually launched with has to be
/// readable back without a test writing to the environment every other test is
/// reading. `path` is the entry `agent_search_path` already settled; `lookup`
/// is every other key.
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
    // `PATH` is not in this list: it is decided above rather than inherited.
    let shared = ["HOME", "USER", "LOGNAME", "TMPDIR"];
    for key in shared.into_iter().chain(vendor.iter().copied()) {
        if let Some(value) = lookup(key) {
            environment.insert(key.into(), value);
        }
    }
    if let Some(path) = path {
        environment.insert("PATH".into(), path);
    }
    environment
}

/// The sign-in this agent is started with, read from this server's own
/// environment. Named per agent so none is handed another's key.
///
/// OpenCode names none here. Its one static profile chooses either the injected
/// packaged credential source or the standalone `OPENCODE_API_KEY` captured by
/// composition. Keeping that choice out of this fixed-provider helper prevents
/// ambient credentials from widening packaged policy.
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

/// Exactly what a launched agent's environment is, for anything that has to
/// ask about the agent rather than start it.
///
/// The readiness probe runs the agent's own tool to ask whether it is signed
/// in, and an answer from a different environment is an answer about a
/// different installation: `CODEX_HOME` decides which account it reads, and the
/// session-bus variables decide whether a keyring can be opened at all.
/// Inheriting this server's whole environment would let the probe find a
/// sign-in the launch then cannot use.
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

/// Which model catalog entries an agent's harness is allowed to run.
///
/// Not a preference: each harness speaks to one vendor's API and is signed in
/// to it, so a catalog entry from another vendor is a model that agent cannot
/// reach, and saying so at startup beats a provider refusing every prompt.
#[cfg(unix)]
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
) -> Vec<nessa_sdk::application::agent_execution::providers::ApprovalModeChoice> {
    let added = catalog.added_by_override(catalog_provider(agent, catalog), model_id);
    let modes = if catalog
        .agents()
        .get(agent)
        .is_some_and(|entry| entry.standard().is_some())
    {
        nessa_sdk::infrastructure::acp::vendors::standard_approval_modes(model_id)
    } else {
        nessa_sdk::infrastructure::acp::vendors::approval_modes(agent, model_id)
    };
    modes
        .iter()
        .filter(|choice| !added || choice.id == ApprovalMode::Ask)
        .copied()
        .collect()
}

/// The model this agent runs, as the catalog records it.
///
/// Read here rather than inside the provider because two things need it: the
/// provider is built for it, and uploaded images are fitted to the image
/// limits it publishes.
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
    registered: bool,
) -> Result<ModelMetadata, RunError> {
    let models = if registered {
        catalog.members().configured_models()
    } else {
        catalog.models()
    };
    let model = models
        .select(catalog_provider(agent, catalog), model_id)
        .map_err(|e| RunError::Agent(e.to_string()))?
        .into_metadata(catalog.agents())
        .map_err(|e| RunError::Agent(e.to_string()))?;
    nessa_sdk::infrastructure::acp::vendors::with_image_defaults(agent, model)
        .map_err(|e| RunError::Agent(e.to_string()))
}

/// A keyed agent's model, budgets, and tool policy, validated without effects.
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
    nessa_sdk::infrastructure::acp::vendors::validate_policy(
        agent,
        &model,
        limits,
        runtime.tools_enabled,
    )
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

/// Build a provider for every configured agent that can be built.
///
/// All of them, not only the selected one: a conversation records the agent it
/// was created on and is reopened on that same agent afterwards, so a server
/// that had only built the selected one could not reopen the conversations
/// already on disk.
///
/// Every one that can be, and not every one: an agent whose provider cannot be
/// built is left out of the map rather than ending the build of the rest. What
/// [`build::provider`] refuses on is ordinary and local to one agent — a model
/// the catalog does not serve under that agent's vendor, a command that is not
/// an existing file, token limits the pair will not take — and none of that is
/// a statement about the other agents. Failing all of them together meant a
/// person with Claude installed and Codex merely configured got a gateway that
/// would not start, with a message about Codex and no way to reach the setup
/// page that would have fixed it.
///
/// Left out is a real answer downstream rather than a silence: the conversation
/// service refuses an agent it has no provider for with
/// `ConversationError::AgentNotConfigured`, which reaches a client as
/// `agent_not_configured` on the one conversation that asked for it. What is
/// *not* downgraded is the agent the installation is set to use. That one is
/// still fatal, because a server that cannot start a conversation on the agent
/// it is set to is not a degraded server.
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
    agent_clock: Arc<dyn nessa_sdk::infrastructure::clock::Clock>,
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
    };
    for (agent, runtime) in config.agents() {
        if super::keyed_profile::is_keyed(agent) || deferred.contains(&agent) {
            continue;
        }
        // Every agent is given the source, not only the one whose profile is
        // known to use it: the runtime sends an image only to an agent that
        // advertised `promptCapabilities.image`, so an agent that takes none is
        // offered none without this having to know which those are.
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
                // Loud, because it is the only place the reason is said. A
                // person who never opens a conversation on this agent will see
                // nothing else, and the refusal downstream knows only that
                // there is no provider.
                tracing::error!(
                    agent = agent.name(),
                    %failure,
                    "configured agent is unavailable this run; the others are unaffected"
                );
                // Asked after the failure rather than before it, because it is
                // not a second opinion on the failure. It is the one question
                // about it readiness needs answered: is this something
                // installing the agent would fix?
                if build::present(config, runtime) {
                    unavailable.insert(agent);
                }
                continue;
            }
        };
        // The one place an agent's way of deleting its own record of a session
        // is registered: whichever agent `build::provider` built, keyed by it.
        // One that could not be built this run is left out, which the
        // registry answers as temporary (`AgentNotConfigured`), not as an
        // agent it can never ask.
        erasers.register(agent, session_eraser);
        providers.insert(
            agent,
            ConversationAgent {
                workspace,
                provider,
                execution_audit,
                reserved_output_tokens: runtime.output_tokens,
                // Filled in by whoever has somewhere to keep warm-up records.
                // This builds providers and knows nothing about the durable
                // directories a warm-up writes to.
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

/// What a keyed launch signs in with: its credential variables, and the
/// agent's own login folder when it runs on that login instead.
#[cfg(unix)]
pub(super) struct KeyedLaunchSignIn {
    pub(super) environment: BTreeMap<OsString, OsString>,
    pub(super) sign_in_folder: Option<PathBuf>,
}

/// Build one provider from a launch and credential observation owned by composition.
#[cfg(unix)]
pub(super) fn provider_for(
    agent: AgentId,
    config: &AgentsConfig,
    runtime: &AgentRuntime,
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
        ApprovalMode::Ask,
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

/// Build a fixed agent for one conversation's catalog model and approval
/// preset. Its launch and credential inputs remain composition-owned.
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

/// How one agent built from a current observation deletes its own record of a
/// session: the same binding [`provider_for`] would build, for the eraser
/// alone.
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
/// What building every configured agent settled.
#[cfg(unix)]
pub(super) struct ConfiguredAgents {
    /// Every agent a conversation can be created on or reopened on this run.
    pub providers: HashMap<AgentId, ConversationAgent>,
    /// The configured agents that could not be built although everything they
    /// launch was already on the machine.
    ///
    /// A narrower set than "absent from [`Self::providers`]", and the
    /// difference is the whole reason it is carried separately. An agent
    /// missing only because its command is not installed yet is one an install
    /// fixes, and readiness has to go on saying `not-installed` for it, or
    /// setup stops offering the install button for the one agent it would help.
    /// An agent whose command is right there and which still could not be built
    /// failed on something no amount of installing re-asks: a model its vendor
    /// does not serve, token limits the pair will not take, a catalog that will
    /// not parse. Reporting that one `ready` offers a person a conversation
    /// that cannot be opened, so composition drops it from the launch files the
    /// probe reads and readiness answers `not-configured` — not set up on this
    /// installation, which is what happened.
    ///
    /// Empty in the ordinary case, including the one this whole path exists
    /// for: an agent in the configuration that nobody has installed.
    pub unavailable: HashSet<AgentId>,
    /// How each agent in [`Self::providers`] deletes its own record of a
    /// session, keyed by agent.
    pub erasers: ProviderSessionErasers,
    /// The choice Claude and Codex launches read. The same value is given to
    /// later provider builds and to the product command that changes it.
    pub native_hooks: Arc<NativeHooksPreferences>,
    /// The stored launch sources, which `agents.setLaunchSource` changes for
    /// the next start.
    pub launch_sources: Arc<LaunchSourcePreferences>,
    /// The source each agent started from this run.
    pub started_sources: Arc<StartedSources>,
    /// Rules Claude and Codex remember, and the notices a waiting review raises.
    pub permission_memory: Arc<nessa_conversation_stores::infrastructure::PermissionMemory>,
}

/// Effects shared by every provider generation built for one conversation root.
#[derive(Clone)]
#[cfg(unix)]
pub(super) struct ProviderDependencies {
    pub(super) directory: PathBuf,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) images: Arc<dyn UserImageSource>,
    pub(super) credentials: Arc<dyn AgentCredentialSource>,
    pub(super) native_hooks: Arc<NativeHooksPreferences>,
    /// Rules offered to Claude and Codex. OpenCode is given none.
    pub(super) permission_rules:
        Arc<dyn nessa_sdk::application::agent_execution::permissions::PermissionRules>,
    pub(super) review_notices:
        Arc<dyn nessa_sdk::application::agent_execution::permissions::ReviewNotices>,
    /// Where each agent's written execution audit is also told as turn spans.
    pub(super) telemetry: nessa_telemetry::Telemetry,
    /// The one clock every agent binding measures on. One, not one per
    /// binding: a model change hands the new binding the old one's trace
    /// store, whose telemetry exporter turns span times into wall time with
    /// the clock it was installed with, so every binding must share it.
    pub(super) agent_clock: Arc<dyn nessa_sdk::infrastructure::clock::Clock>,
    /// Where team chats run here keep their agents' native homes, when local
    /// team turns are on: a deletion asks there before the agent's own home.
    pub(super) team_homes: Option<PathBuf>,
    /// Admits or refuses each opening of an agent before its process starts.
    pub(super) gate: Arc<dyn nessa_types::agents::launch::OpeningGate>,
    /// The program each agent starts from this run, read once at start.
    pub(super) started_sources: Arc<StartedSources>,
    pub(super) catalog: Arc<dyn CatalogReader>,
    pub(super) capture: Capture,
}

/// The source each agent's providers are built from this run: the stored
/// launch source as it was at start, and whether a chosen mock was found.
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

    /// The agents among `agents` started on a mock that was not found. They
    /// stay configured, with no provider, so a selected one still lets the
    /// gateway start and serve the switch back; each launch on one is refused.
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

/// The stored launch sources, seeded once from the agents config.json marks
/// `"mock": true` when nothing is stored yet.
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

/// The variables that put `agent` in the native home team chats run in
/// under `team_homes`, for an agent the launch spec names.
#[cfg(unix)]
fn team_context(team_homes: &Path, agent: AgentId) -> Option<Vec<(OsString, OsString)>> {
    let launch = nessa_agent_launch::spec::LaunchAgent::named(agent.name())?;
    Some(vec![(
        nessa_agent_launch::spec::launch_spec(launch)
            .native_home
            .variable
            .into(),
        team_homes
            .join(nessa_gateway::local_team::native_home_name(launch))
            .into_os_string(),
    )])
}

/// Claude and Codex keep the composed rules. OpenCode is given none, so it
/// neither offers a remember choice nor answers a review from one.
#[cfg(unix)]
pub(super) fn remembered_rules(
    agent: AgentId,
    dependencies: &ProviderDependencies,
) -> (
    Arc<dyn nessa_sdk::application::agent_execution::permissions::PermissionRules>,
    Arc<dyn nessa_sdk::application::agent_execution::permissions::ReviewNotices>,
) {
    use nessa_sdk::application::agent_execution::permissions::{
        IdlePermissionRules, IdleReviewNotices,
    };
    if nessa_types::agents::vendors::compiled(agent)
        .is_some_and(|descriptor| descriptor.launch.remembers_rules)
    {
        (
            dependencies.permission_rules.clone(),
            dependencies.review_notices.clone(),
        )
    } else {
        (Arc::new(IdlePermissionRules), Arc::new(IdleReviewNotices))
    }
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
    use nessa_protocol::product_contract::generated::MAX_MCP_MESSAGE_BYTES;
    use nessa_sdk::domain::agent_execution::leases::SandboxProfiles;
    use nessa_sdk::{
        application::agent_execution::{
            agents::AgentError,
            executions::ExecutionAudit,
            providers::{AgentProvider, ApprovalMode, ProviderSessionDeleter, UserImageSource},
            sessions::ArtifactName,
        },
        domain::{
            agent_execution::{
                permissions::PermissionOfferPolicy,
                prompts::{
                    AppModelContext, ArtifactAsk, CarriedHistory, LinkedFile, McpAppSource,
                    NoteContext, PromptSource, PromptSourceKind, SystemPrompt, SystemPromptBuilder,
                    UserMessage,
                },
                tools::MAX_MCP_NAME_BYTES,
            },
            common::value_objects::{MediaType, TokenLimits},
        },
        infrastructure::{
            acp::sessions::{AcpConfig, McpServerList, StandInSessions},
            acp::vendors::{AcpProgram, BindingRequest},
            clock::RuntimeClock,
        },
    };
    use nessa_types::agents::launch::{AccountRef, LaunchIdentity};
    use std::{collections::BTreeMap, ffi::OsString, path::PathBuf, sync::Arc};

    pub(in crate::composition) struct ProviderComposition {
        pub(in crate::composition) workspace: Option<String>,
        pub(in crate::composition) provider: Arc<dyn AgentProvider>,
        pub(in crate::composition) execution_audit: Arc<dyn ExecutionAudit>,
        /// The sandbox profiles the binding declares it can set up.
        pub(in crate::composition) sandbox: SandboxProfiles,
        /// How this agent deletes its own record of a session: its binding,
        /// whose own module says what a delete means for it.
        pub(in crate::composition) session_eraser: Arc<dyn ProviderSessionEraser>,
    }

    /// The largest ACP frame, derived from the largest message rather than
    /// chosen beside it. One `session/prompt` carries every image of a message
    /// as base64, which grows bytes by a third: `UserMessage::MAX_IMAGE_BYTES`
    /// (10 MiB) becomes 13⅓ MiB. 16 MiB is the round number that also holds
    /// the rest of the largest message ([`LARGEST_MESSAGE_FRAME_BYTES`]), and
    /// the most `AcpConfig` accepts, so the image budget cannot grow without
    /// the SDK's ceiling growing first.
    const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;

    /// The most bytes one input byte takes once written as a JSON string: a
    /// control byte becomes `\u00XX`. Every other byte takes two at most.
    const ESCAPED_ONCE: usize = 6;
    /// The most bytes one input byte takes once written as a JSON string
    /// inside a JSON string. An app's context is: each of its strings is
    /// escaped into the JSON array of contexts, and that array is the string
    /// of one text block. `\u00XX`'s backslash is then escaped again, `\\u00XX`;
    /// a quote or a backslash takes four.
    const ESCAPED_TWICE: usize = ESCAPED_ONCE + 1;
    /// The most the SDK can measure the largest message at
    /// (`fits_one_frame`), so it never refuses as `MessageTooLarge` a message
    /// this gateway admitted, whatever an app's context adds to it.
    ///
    /// - Images: `MAX_IMAGE_BYTES` (10 MiB) across at most `MAX_IMAGES` (10),
    ///   each rounded up to whole base64 quanta: (10 485 760 + 2 × 10) / 3 × 4
    ///   = 13 981 040.
    /// - Text: `MAX_MCP_MESSAGE_BYTES` (8 KiB), which the conversation's own
    ///   input bound never exceeds (a larger one is refused when the
    ///   conversation service is built), escaped once: 6 × 8 192 = 49 152.
    /// - App contexts, which a message admitted while the conversation is
    ///   idle takes: `UserMessage::MAX_APP_MODEL_CONTEXTS` (4), each at most
    ///   `AppModelContext::MAX_BYTES` (8 KiB) of text and structured content,
    ///   naming its server and tool (`MAX_MCP_NAME_BYTES`, 128 each) and its
    ///   tool call (`McpAppSource::MAX_TOOL_ID_BYTES`, 256), all escaped
    ///   twice: 4 × 7 × (8 192 + 128 + 128 + 256) = 243 712.
    /// - Files: `UserMessage::MAX_FILES` (10) links, each a percent-encoded
    ///   URI (3 bytes for each path byte, never escaped again) and a label
    ///   (the path's last component, punctuation backslash-escaped and then
    ///   escaped once, 6 bytes at most for each byte), both from at most
    ///   `LinkedFile::MAX_PATH_BYTES` (4 096): 10 × 9 × 4 096 = 368 640.
    /// - The earlier turns the first turn after a fork or an agent switch is
    ///   given: at most `CarriedHistory::MAX_TEXT_BYTES` (64 KiB) of text,
    ///   escaped twice: 7 × 65 536 = 458 752.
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
            + ESCAPED_TWICE * CarriedHistory::MAX_TEXT_BYTES
            + ESCAPED_TWICE
                * (ArtifactAsk::MAX_QUOTE_BYTES + ArtifactName::MAX_BYTES + MediaType::MAX_BYTES)
            + AcpConfig::LARGEST_MESSAGE_SYNTAX_BYTES;
    const _: () = assert!(
        LARGEST_MESSAGE_FRAME_BYTES <= MAX_FRAME_BYTES,
        "the largest message, with its images encoded and the most app context, notes and carried history it may carry, must fit one ACP frame"
    );
    /// What an agent may send us, which is the buffer this host can be made to
    /// allocate for one frame and has nothing to do with the prompts it writes.
    /// An agent answers in text, so it keeps the mebibyte it had before images.
    const MAX_INCOMING_FRAME_BYTES: usize = 1024 * 1024;

    /// Nessa's own instructions, attributed to Nessa rather than to the agent.
    ///
    /// The same text for either agent: it describes what Nessa is and how its
    /// tools are reached, and none of that changes with the harness underneath.
    pub(super) fn system_prompt(config: &AgentsConfig) -> Result<SystemPrompt, RunError> {
        let builder = SystemPromptBuilder::new()
            .text(
                PromptSource::new(PromptSourceKind::Core, "nessa/gateway")
                    .map_err(|e| RunError::Agent(e.to_string()))?,
                format!(
                    "You are Nessa, a helpful assistant. Follow the user's request. Use your native tools for file operations and web research. All Nessa tools are provided through MCP. For shell commands use the Nessa MCP shell tool, which tracks execution through Shepherd; never substitute an unmanaged shell path. Report tool failures accurately. When work takes more than a couple of steps, keep your plan with the Nessa update_plan tool instead of any todo or plan tool of your own: call it when you start, and again each time a step starts, finishes, fails or is dropped. Mark a step you decide not to do as skipped with a short note rather than removing it. When you make a file the person should see, show it with the Nessa {PUBLISH_FILE_TOOL} tool, whose description says which files, and refer to it in your reply by its name, never by its path: the chat shows it as a card they open. When your reply names a thread, write its full threadId in backticks, exactly as a Nessa tool gave it, all 36 characters and never shortened: the chat shows it as a pill that opens that thread.",
                ),
            );
        let builder = match &config.channel_instructions {
            Some(channel) => builder.text(
                PromptSource::new(PromptSourceKind::User, "nessa/channel")
                    .map_err(|e| RunError::Agent(e.to_string()))?,
                format!("\n\n{channel}"),
            ),
            None => builder,
        };
        let builder = match &config.role_job {
            Some(job) => builder.text(
                PromptSource::new(PromptSourceKind::User, "nessa/role")
                    .map_err(|e| RunError::Agent(e.to_string()))?,
                format!("\n\n{job}"),
            ),
            None => builder,
        };
        let builder = match &config.reply_style {
            Some(style) => builder.text(
                PromptSource::new(PromptSourceKind::User, "nessa/reply-style")
                    .map_err(|e| RunError::Agent(e.to_string()))?,
                format!("\n\n{style}"),
            ),
            None => builder,
        };
        builder.build().map_err(|e| RunError::Agent(e.to_string()))
    }

    /// Whether everything this agent would launch is on the machine now.
    ///
    /// Asked in two places and written once, because the two have to agree.
    /// [`provider`] refuses when the answer is no, and [`super::providers`] uses
    /// it to tell that refusal apart from every other one: a command that is not
    /// there yet becomes a command that is there the moment somebody installs
    /// it, and nothing else [`provider`] refuses on works that way.
    ///
    /// Re-asked of the filesystem each time rather than remembered. That is the
    /// whole point of it: the answer is allowed to change while the gateway
    /// runs.
    pub(super) fn present(config: &AgentsConfig, runtime: &AgentRuntime) -> bool {
        config
            .workspace
            .canonicalize()
            .is_ok_and(|workspace| workspace.is_dir())
            && runtime.command.executable().is_file()
            && runtime.paths().iter().all(|path| path.exists())
    }

    /// Keys composition collects for the process and that do not select a saved
    /// native session. They move into `AcpConfig::runtime_environment`. Every
    /// key left in the identity environment is hashed, including an endpoint
    /// or profile selector.
    /// The program variable of every bundled adapter is one of them.
    const RUNTIME_ENVIRONMENT: &[&str] = &["PATH", "TMPDIR", "USER", "LOGNAME"];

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
        for key in RUNTIME_ENVIRONMENT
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

    /// The launch configuration composition injects, separated from resolving
    /// what goes into it so a test can read back the values actually used.
    /// Everything here is a decision; nothing here reads the filesystem or this
    /// process's own environment.
    ///
    /// `images` is the one dependency passed in rather than decided: the
    /// source a binding reads a message's uploads from, and `None` is a
    /// binding that sends none. The clock its budgets run on is the runtime's.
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
            open_credentials: nessa_sdk::infrastructure::acp::sessions::OpenCredentials::none(),
            provider_settings: Default::default(),
            workspace,
            tools_enabled: runtime.tools_enabled,
            // MCP servers are tools: a runtime with tools off is given none,
            // so a server saved later cannot break its opens or deletes,
            // which the SDK refuses with servers and no tools
            // (`a_tools_disabled_agent_opens_and_deletes_with_a_server_saved`).
            mcp_servers: if runtime.tools_enabled {
                config.mcp_stand_ins.clone()
            } else {
                McpServerList::none()
            },
            stand_ins: if runtime.tools_enabled {
                config.stand_ins.clone()
            } else {
                StandInSessions::none()
            },
            permissions: PermissionOfferPolicy::once_only(),
            refusal: nessa_sdk::application::agent_execution::permissions::ConfiguredRefusal::continue_turn(),
            permission_deadlines: config.review_deadlines.clone(),
            // All four from protocol/defaults/agent-startup-budgets.json,
            // which the client compiles in too: a client that gives up before
            // the gateway has finished failing never sees the typed answer.
            // Spawning is the operating system's work — a runtime staged by a
            // fresh install is scanned on its first execution — so it has its
            // own, far larger budget than protocol work.
            //
            // One table for every agent, because a budget here is the user's
            // patience with a cold runtime rather than anything a vendor
            // decides.
            launch_timeout: budgets::launch_timeout(),
            startup_timeout: budgets::startup_timeout(),
            execution_timeout: None,
            shutdown_grace: budgets::shutdown_grace(),
            kill_timeout: budgets::kill_timeout(),
            event_capacity: 256,
            max_frame_bytes: MAX_FRAME_BYTES,
            max_incoming_frame_bytes: MAX_INCOMING_FRAME_BYTES,
            images,
            clock: Arc::new(RuntimeClock::new()),
            workspace_paths: Arc::new(nessa_sdk::infrastructure::workspace_paths::FilesystemPaths),
            permission_rules: std::sync::Arc::new(nessa_sdk::application::agent_execution::permissions::IdlePermissionRules),
            review_notices: std::sync::Arc::new(nessa_sdk::application::agent_execution::permissions::IdleReviewNotices),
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
                command: nessa_sdk::application::agent_execution::providers::ExecutableUseSnapshot::unmanaged(found),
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
        nessa_sdk::infrastructure::acp::sessions::ProviderSettings,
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
    ) -> nessa_sdk::infrastructure::acp::sessions::ProviderSettings {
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
    ) -> nessa_sdk::infrastructure::acp::sessions::ProviderSettings {
        let mut forwarded = nessa_sdk::infrastructure::acp::sessions::ProviderSettings::default();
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
                super::model_by_id(agent, &snapshot, &runtime.model, config.account.is_some())?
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
        // Each record written is then told as the turn's span
        // (`ObservedExecutionAudit`); with telemetry off it is the audit alone.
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
        if config.account.is_none() {
            let snapshot = dependencies.catalog.current();
            acp.provider_settings.model_ids =
                snapshot.served_ids(super::catalog_provider(agent, &snapshot));
        }
        let (permission_rules, review_notices) = super::remembered_rules(agent, dependencies);
        acp.permission_rules = permission_rules;
        acp.review_notices = review_notices;
        // Shared by every binding, so the trace store a model change hands
        // over keeps measuring on the clock its exporter converts with.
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
        // The SDK's tool and model spans, told inside each turn's span. With
        // telemetry off the store keeps them for views only. A store that
        // captures content is never forwarded: a captured tool title can be
        // built from the model's arguments, and it names the span.
        if dependencies.telemetry.keeps_spans() {
            if let Some(traces) = provider
                .traces()
                .filter(|traces| !traces.capture().enabled())
            {
                traces.set_exporter(Arc::new(GenAiTelemetry::new(
                    dependencies.telemetry.clone(),
                    dependencies.agent_clock.clone(),
                )));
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
                    Some(context) => Arc::new(
                        nessa_sdk::application::agent_execution::providers::BothContexts::new(
                            binding, context,
                        ),
                    ),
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
