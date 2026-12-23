//! Claude, through the shared ACP binding.

use super::Wanted;
use nessa_acp::{
    binding::AcpBinding,
    sessions::AcpConfig,
    vendors::{claude, BUNDLED_CONTEXT_TOKENS, BUNDLED_OUTPUT_TOKENS},
};
use nessa_agent_domain::agent_execution::permissions::{
    PermissionDeadlinePolicy, PermissionOfferPolicy,
};
use nessa_agent_domain::common::value_objects::TokenLimits;
use nessa_agent_engine::handles::StartFault;
use nessa_agent_ports::{
    agent_execution::{
        agents::AgentError,
        permissions::{ConfiguredRefusal, IdlePermissionRules, IdleReviewNotices},
        providers::{AgentProvider, ExecutableUseSnapshot},
    },
    clock::RuntimeClock,
};
use std::{
    collections::BTreeMap,
    env,
    ffi::OsString,
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const LAUNCH: Duration = Duration::from_secs(120);
const STARTUP: Duration = Duration::from_secs(45);
const SHUTDOWN_GRACE: Duration = Duration::from_secs(3);
const KILL: Duration = Duration::from_secs(2);

type Binding = AcpBinding<claude::Claude>;

/// Claude, through its Agent Client Protocol program.
///
/// It runs with `PATH`, `HOME`, `USER`, `LOGNAME`, `TMPDIR` and
/// `CLAUDE_CONFIG_DIR` of this process, and signs in with `ANTHROPIC_API_KEY` or
/// `CLAUDE_CODE_OAUTH_TOKEN`, or with what `claude auth login` saved. It gets no
/// other variable. A turn reads at most 200,000 tokens and writes at most 64,000.
///
/// It runs on macOS and Linux only.
///
/// It reads, searches and changes files in the workspace. **It cannot run shell
/// commands**: its own shell is always refused, because nothing here could stop
/// what such a command leaves running.
#[derive(Clone, Debug)]
pub struct Claude {
    program: PathBuf,
    arguments: Vec<OsString>,
}

impl Claude {
    /// The program `claude-agent-acp`, as a path or as a name to look up in `PATH`.
    pub fn at(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            arguments: Vec::new(),
        }
    }

    /// Give the program one more argument. Never a secret: other programs of
    /// this computer can read it.
    #[must_use]
    pub fn argument(mut self, argument: impl Into<OsString>) -> Self {
        self.arguments.push(argument.into());
        self
    }

    /// Nothing is started or read from the agent here.
    pub(crate) fn provider(self, wanted: Wanted) -> Result<Arc<dyn AgentProvider>, StartFault> {
        let id = wanted
            .model
            .or_else(|| Binding::default_model().map(str::to_owned));
        let limits =
            TokenLimits::new(BUNDLED_CONTEXT_TOKENS, BUNDLED_OUTPUT_TOKENS).map_err(setting)?;
        let model = Binding::model_named(id.unwrap_or_default(), limits).map_err(setting)?;
        let config = config(&program(&self.program)?, self.arguments, &wanted.workspace)?;
        let mut binding = Binding::new(config, &model, limits, wanted.audit)
            .and_then(|binding| binding.with_approval_mode(wanted.access))
            .map_err(refused)?;
        if let Some(prompt) = wanted.instructions {
            binding = binding.with_system_prompt(prompt).map_err(refused)?;
        }
        Ok(Arc::new(binding))
    }
}

fn setting(error: impl fmt::Display) -> StartFault {
    StartFault::Settings(error.to_string())
}

fn refused(error: AgentError) -> StartFault {
    match error {
        AgentError::Unsupported(what) => StartFault::Unsupported(what),
        AgentError::Configuration(why) => StartFault::Settings(why),
        other => setting(other),
    }
}

/// Where `program` is, as an absolute path.
fn program(program: &Path) -> Result<PathBuf, StartFault> {
    let missing = || StartFault::Settings(format!("there is no program {}", program.display()));
    if program.components().count() > 1 {
        return std::path::absolute(program)
            .ok()
            .filter(|path| runs(path))
            .ok_or_else(missing);
    }
    env::var_os("PATH")
        .iter()
        .flat_map(env::split_paths)
        .map(|folder| folder.join(program))
        .find(|path| path.is_absolute() && runs(path))
        .ok_or_else(missing)
}

/// Whether `path` is a program. Without Unix permissions, any file may be.
fn runs(path: &Path) -> bool {
    #[cfg(unix)]
    let permitted = |file: &std::fs::Metadata| {
        use std::os::unix::fs::PermissionsExt;
        file.permissions().mode() & 0o111 != 0
    };
    #[cfg(not(unix))]
    let permitted = |_: &std::fs::Metadata| true;
    path.metadata()
        .is_ok_and(|file| file.is_file() && permitted(&file))
}

fn from_this_process(
    names: impl IntoIterator<Item = &'static str>,
) -> BTreeMap<OsString, OsString> {
    names
        .into_iter()
        .filter_map(|name| Some((name.into(), env::var_os(name)?)))
        .collect()
}

fn config(
    program: &Path,
    arguments: Vec<OsString>,
    workspace: &Path,
) -> Result<AcpConfig, StartFault> {
    let folder = workspace
        .canonicalize()
        .ok()
        .filter(|folder| folder.is_dir())
        .ok_or_else(|| {
            StartFault::Settings(format!("there is no folder {}", workspace.display()))
        })?;
    Ok(AcpConfig {
        executable: ExecutableUseSnapshot::unmanaged(program.to_owned()),
        arguments,
        staged_runtime_arguments: Vec::new(),
        environment: from_this_process(
            Binding::settings_variables()
                .iter()
                .copied()
                .chain(["HOME"]),
        ),
        runtime_environment: from_this_process(AcpConfig::RUNTIME_ENVIRONMENT.iter().copied()),
        credential_environment: from_this_process(Binding::credential_variables()),
        open_credentials: Default::default(),
        provider_settings: Default::default(),
        workspace: folder,
        tools_enabled: true,
        mcp_servers: nessa_acp::sessions::McpServerList::none(),
        stand_ins: nessa_acp::sessions::StandInSessions::none(),
        permissions: PermissionOfferPolicy::once_only(),
        refusal: ConfiguredRefusal::continue_turn(),
        permission_deadlines: PermissionDeadlinePolicy::standard(),
        launch_timeout: LAUNCH,
        startup_timeout: STARTUP,
        execution_timeout: None,
        shutdown_grace: SHUTDOWN_GRACE,
        kill_timeout: KILL,
        event_capacity: AcpConfig::EVENT_CAPACITY,
        max_frame_bytes: AcpConfig::MAX_FRAME_BYTES,
        max_incoming_frame_bytes: AcpConfig::INCOMING_FRAME_BYTES,
        images: None,
        clock: Arc::new(RuntimeClock::new()),
        workspace_paths: Arc::new(nessa_acp::workspace_paths::FilesystemPaths),
        permission_rules: Arc::new(IdlePermissionRules),
        review_notices: Arc::new(IdleReviewNotices),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUDGETS: &str = include_str!("../../../../protocol/defaults/agent-startup-budgets.json");

    #[test]
    fn spec_embed_016_an_agent_has_as_long_to_start_as_in_the_gateway() {
        let table: serde_json::Value = serde_json::from_str(BUDGETS).unwrap();
        for (name, limit) in [
            ("launchMs", LAUNCH),
            ("startupMs", STARTUP),
            ("shutdownGraceMs", SHUTDOWN_GRACE),
            ("killTimeoutMs", KILL),
        ] {
            assert_eq!(table["agent"][name], limit.as_millis() as u64, "{name}");
        }
    }

    #[test]
    fn spec_embed_016_a_program_is_looked_up_by_name() {
        let found = program(Path::new("sh")).unwrap();
        assert!(found.is_absolute() && found.is_file());
    }
}
