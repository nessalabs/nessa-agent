//! What composition actually injects, read back from the configuration it
//! builds.
//!
//! The client derives its own deadline from the same table on the assumption
//! that these are the gateway's real budgets. Checking the table against itself
//! cannot catch a literal written here instead, which is the drift that puts
//! the client back under the gateway and loses the typed answer again.
use super::{build::launch_configuration, AgentRuntime, AgentsConfig};
use crate::composition::agent_budgets;
use crate::composition::desktop::{bundled_launch, configure};
use crate::composition::runtime_config::RuntimeConfig;
use nessa_protocol::agents::AgentId;
use nessa_sdk::application::agent_execution::providers::{
    ApprovalMode, ExecutableUseSnapshot, UserImageSource,
};
use nessa_sdk::application::agent_execution::{
    agents::AgentFuture,
    executions::{ExecutionAudit, ExecutionAuditRecord},
    providers::{
        AgentProvider, ProviderOpenRequest, ProviderSessionDeleter, ProviderSessionDeletion,
    },
};
use nessa_sdk::application::dto::{ModalitiesDto, ModelMetadataDto};
use nessa_sdk::domain::{
    agent_execution::sessions::ExecutionSessionId, common::value_objects::TokenLimits,
    model_metadata::entities::ModelMetadata,
};
use nessa_sdk::infrastructure::{
    acp::binding::AcpBinding,
    acp::sessions::{McpServerList, StandInSessions},
    acp::vendors::claude::Claude,
};
use std::{
    collections::{BTreeMap, HashMap},
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const BUDGETS_JSON: &str = include_str!("../../../../protocol/defaults/agent-startup-budgets.json");

fn agents_config() -> AgentsConfig {
    AgentsConfig {
        workspace: PathBuf::from("/workspace"),
        mcp_servers: Vec::new(),
        stand_ins: Default::default(),
        mcp_stand_ins: Default::default(),
        channel_instructions: None,
        reply_style: None,
        role_job: None,
        account: None,
        review_deadlines: crate::composition::agent::review_deadlines(),
        selected: None,
        runtimes: HashMap::new(),
    }
}

fn runtime() -> AgentRuntime {
    AgentRuntime {
        command: ExecutableUseSnapshot::unmanaged(PathBuf::from("/runtime/node")),
        staged_runtime: vec!["/runtime/acp/index.js".into()],
        args: vec!["--config".into(), "/profiles/staging.toml".into()],
        model: "claude-sonnet-5".into(),
        context_tokens: 100_000,
        output_tokens: 4096,
        tools_enabled: true,
        mock: false,
    }
}

fn millis(table: &serde_json::Value, key: &str) -> Duration {
    Duration::from_millis(
        table["agent"][key]
            .as_u64()
            .unwrap_or_else(|| panic!("the budgets table states {key}")),
    )
}

#[test]
fn the_budgets_injected_are_the_ones_the_shared_table_states() {
    let table: serde_json::Value =
        serde_json::from_str(BUDGETS_JSON).expect("bundled budgets table must parse");
    let injected = launch_configuration(
        &agents_config(),
        &runtime(),
        PathBuf::from("/workspace"),
        BTreeMap::new(),
        BTreeMap::new(),
        None,
    );
    // The largest of the four, and the one the warm-up turns on: 120 s of the
    // 170 s one-launch worst case the client's deadline is derived from.
    assert_eq!(injected.launch_timeout, millis(&table, "launchMs"));
    assert_eq!(injected.startup_timeout, millis(&table, "startupMs"));
    assert_eq!(injected.shutdown_grace, millis(&table, "shutdownGraceMs"));
    assert_eq!(injected.kill_timeout, millis(&table, "killTimeoutMs"));
}

/// The client waits for the gateway's worst case, which is the sum of these.
/// A zero anywhere makes that sum describe something the gateway never does.
#[test]
fn every_injected_budget_is_a_positive_interval() {
    let injected = launch_configuration(
        &agents_config(),
        &runtime(),
        PathBuf::from("/workspace"),
        BTreeMap::new(),
        BTreeMap::new(),
        None,
    );
    for budget in [
        injected.launch_timeout,
        injected.startup_timeout,
        injected.shutdown_grace,
        injected.kill_timeout,
    ] {
        assert!(
            !budget.is_zero(),
            "a zero budget expires before it is waited on"
        );
    }
}

/// Everything an agent is launched with that differs per agent now arrives as
/// an argument, so this is where it is checked to arrive unchanged.
///
/// It used to be two calls, one per agent, asserting the budgets matched; the
/// budgets cannot differ per agent any more, because nothing here knows which
/// agent it is building for. What can still be got wrong is dropping one of
/// these on the way into `AcpConfig`, which is what the launch would then be
/// missing: the vendor directory, the sign-in keys, or the images.
#[test]
fn what_the_launch_is_given_is_what_it_carries() {
    let environment = BTreeMap::from([(OsString::from("CODEX_HOME"), OsString::from("/home/x"))]);
    let credentials = BTreeMap::from([(OsString::from("CODEX_API_KEY"), OsString::from("k"))]);
    let images: Arc<dyn UserImageSource> = Arc::new(NoImages);
    let injected = launch_configuration(
        &agents_config(),
        &runtime(),
        PathBuf::from("/workspace"),
        environment.clone(),
        credentials.clone(),
        Some(images),
    );
    assert_eq!(injected.environment, environment);
    assert!(injected.runtime_environment.is_empty());
    assert_eq!(injected.credential_environment, credentials);
    assert!(injected.images.is_some());
    // And a binding given no source offers no image input at all.
    assert!(launch_configuration(
        &agents_config(),
        &runtime(),
        PathBuf::from("/workspace"),
        BTreeMap::new(),
        BTreeMap::new(),
        None,
    )
    .images
    .is_none());
}

/// A review waits long enough to be answered from the phone, and the
/// configuration file can say how long: what it says is what the launch arms.
#[test]
fn a_review_waits_the_configured_time_and_five_minutes_by_default() {
    use nessa_sdk::domain::agent_execution::permissions::PermissionToolClass;
    let wait = |config: &AgentsConfig| {
        launch_configuration(
            config,
            &runtime(),
            PathBuf::from("/workspace"),
            BTreeMap::new(),
            BTreeMap::new(),
            None,
        )
        .permission_deadlines
        .for_class(PermissionToolClass::Other)
        .wait()
    };
    let read = |extra: &str| {
        serde_json::from_str::<AgentsConfig>(&format!(r#"{{"workspace":"/workspace"{extra}}}"#))
    };
    assert_eq!(wait(&read("").unwrap()), Duration::from_secs(300));
    assert_eq!(
        wait(&read(r#","reviewWaitSeconds":45"#).unwrap()),
        Duration::from_secs(45)
    );
    for refused in ["0", "86401"] {
        let error = read(&format!(r#","reviewWaitSeconds":{refused}"#)).unwrap_err();
        assert!(error
            .to_string()
            .contains("reviewWaitSeconds must be from 1 to 86400"));
    }
}

/// Process plumbing and the native executable locator are the runtime, not
/// the account the saved conversation resumes.
#[test]
fn plumbing_keys_are_the_runtime_and_the_vendor_directory_stays() {
    let mut environment = BTreeMap::from([
        (OsString::from("CODEX_HOME"), OsString::from("/home/x")),
        (OsString::from("PATH"), OsString::from("/usr/bin")),
        (OsString::from("TMPDIR"), OsString::from("/tmp/drift")),
        (OsString::from("USER"), OsString::from("someone")),
        (OsString::from("LOGNAME"), OsString::from("someone")),
        (
            OsString::from("CLAUDE_CODE_EXECUTABLE"),
            OsString::from("/opt/claude"),
        ),
        (OsString::from("CODEX_PATH"), OsString::from("/opt/codex")),
    ]);
    let injected = launch_configuration(
        &agents_config(),
        &runtime(),
        PathBuf::from("/workspace"),
        environment.clone(),
        BTreeMap::new(),
        None,
    );
    environment.remove(OsStr::new("PATH"));
    environment.remove(OsStr::new("TMPDIR"));
    environment.remove(OsStr::new("USER"));
    environment.remove(OsStr::new("LOGNAME"));
    environment.remove(OsStr::new("CLAUDE_CODE_EXECUTABLE"));
    environment.remove(OsStr::new("CODEX_PATH"));
    assert_eq!(injected.environment, environment);
    assert_eq!(
        injected
            .runtime_environment
            .get(OsStr::new("PATH"))
            .map(OsString::as_os_str),
        Some(OsStr::new("/usr/bin"))
    );
    assert_eq!(
        injected
            .runtime_environment
            .get(OsStr::new("TMPDIR"))
            .map(OsString::as_os_str),
        Some(OsStr::new("/tmp/drift"))
    );
    assert_eq!(
        injected
            .runtime_environment
            .get(OsStr::new("USER"))
            .map(OsString::as_os_str),
        Some(OsStr::new("someone"))
    );
    assert_eq!(
        injected
            .runtime_environment
            .get(OsStr::new("LOGNAME"))
            .map(OsString::as_os_str),
        Some(OsStr::new("someone"))
    );
    assert_eq!(
        injected
            .runtime_environment
            .get(OsStr::new("CLAUDE_CODE_EXECUTABLE"))
            .map(OsString::as_os_str),
        Some(OsStr::new("/opt/claude"))
    );
    assert_eq!(
        injected
            .runtime_environment
            .get(OsStr::new("CODEX_PATH"))
            .map(OsString::as_os_str),
        Some(OsStr::new("/opt/codex"))
    );
    assert_eq!(injected.runtime_environment.len(), 6);
    assert_eq!(
        injected.staged_runtime_arguments,
        vec![OsString::from("/runtime/acp/index.js")]
    );
    assert_eq!(
        injected.arguments,
        vec![
            OsString::from("--config"),
            OsString::from("/profiles/staging.toml")
        ]
    );
}

/// A source nothing in this test reads: what is asserted is that it arrives,
/// not what it answers.
struct NoImages;
impl UserImageSource for NoImages {
    fn read(
        &self,
        _: nessa_sdk::domain::agent_execution::prompts::ImageReference,
    ) -> nessa_sdk::application::agent_execution::providers::UserImageFuture<'_> {
        unreachable!("the launch configuration never reads its image source")
    }
}

/// What composition gives the conversation service to spend on a delete
/// before the agent is asked: the table's `deletion` entries, read from the
/// same bytes the client derives its delete wait from.
#[test]
fn the_deletion_budgets_are_the_ones_the_shared_table_states() {
    let table: serde_json::Value =
        serde_json::from_str(BUDGETS_JSON).expect("bundled budgets table must parse");
    let stated = |key: &str| {
        Duration::from_millis(
            table["deletion"][key]
                .as_u64()
                .unwrap_or_else(|| panic!("the budgets table states deletion.{key}")),
        )
    };
    let injected = agent_budgets::deletion();
    assert_eq!(injected.stop, stated("stopMs"));
    assert_eq!(injected.history_lease, stated("historyLeaseMs"));
    assert!(!injected.stop.is_zero() && !injected.history_lease.is_zero());
}

/// The one published bound on a delete is exactly what composition configures
/// it to spend: its own stop and lease waits, and the agent exchange as the
/// SDK states it for the launch configuration the gateway builds. The client
/// waits for `deletion.worstCaseMs`, so a change on either side that is not
/// made on the other fails here.
#[test]
fn the_published_delete_bound_is_what_a_delete_can_spend() {
    let table: serde_json::Value =
        serde_json::from_str(BUDGETS_JSON).expect("bundled budgets table must parse");
    let published = Duration::from_millis(
        table["deletion"]["worstCaseMs"]
            .as_u64()
            .expect("the budgets table states deletion.worstCaseMs"),
    );
    let exchange = launch_configuration(
        &agents_config(),
        &runtime(),
        PathBuf::from("/workspace"),
        BTreeMap::new(),
        BTreeMap::new(),
        None,
    )
    .session_deletion_limit();
    let deletion = agent_budgets::deletion();
    assert_eq!(deletion.stop + deletion.history_lease + exchange, published);
}

/// Grants that give every open one variable.
struct OneVariable;
impl nessa_sdk::infrastructure::acp::sessions::StandInGrants for OneVariable {
    fn grant(
        &self,
        _: &nessa_sdk::domain::agent_execution::sessions::SessionId,
    ) -> nessa_sdk::infrastructure::acp::sessions::StandInGrant {
        nessa_sdk::infrastructure::acp::sessions::StandInGrant::new(
            vec![("NESSA_MCP_SESSION".into(), "token".into())],
            Box::new(()),
        )
    }
}

#[test]
fn the_launch_configuration_carries_the_agents_grants() {
    let mut config = agents_config();
    config.stand_ins = nessa_sdk::infrastructure::acp::sessions::StandInSessions::granted_by(
        std::sync::Arc::new(OneVariable),
    );
    let injected = launch_configuration(
        &config,
        &runtime(),
        PathBuf::from("/workspace"),
        BTreeMap::new(),
        BTreeMap::new(),
        None,
    );
    let session = nessa_sdk::domain::agent_execution::sessions::SessionId::new("c").unwrap();
    let (opened, _grant) = injected.stand_ins.opened(Some(&session));
    assert_eq!(
        opened.environment(),
        [("NESSA_MCP_SESSION".to_owned(), "token".to_owned())]
    );
}

/// What the live set holds now: empty until a test saves a server into it.
#[derive(Default)]
struct LiveSet(std::sync::Mutex<Vec<nessa_sdk::infrastructure::acp::sessions::StdioMcpServer>>);
impl nessa_sdk::infrastructure::acp::sessions::McpServerSource for LiveSet {
    fn servers(&self) -> Vec<nessa_sdk::infrastructure::acp::sessions::StdioMcpServer> {
        self.0.lock().unwrap().clone()
    }
}

struct AcceptingAudit;
impl ExecutionAudit for AcceptingAudit {
    fn record(&self, _: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

fn anthropic_model() -> ModelMetadata {
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    ModelMetadata::from_dto(
        ModelMetadataDto {
            provider: "anthropic".into(),
            model_id: "exact-fixture-model".into(),
            display_name: "Fixture".into(),
            input: text,
            image_input: None,
            output: text,
            tool_use: true,
            reasoning: None,
            fast_mode: false,
            max_context_window_tokens: 1000,
            max_output_tokens: 200,
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap()
}

/// MCP servers are tools: a runtime with tools off is given none — and no
/// grants for them — whatever the live set holds, where one with tools on is
/// given the live set's stand-ins. So a server saved after the agent was
/// composed cannot break its opens or its deletes, which the SDK refuses
/// with servers and no tools: both go ahead against real ACP fixtures (the
/// SDK's), the open's harness asserting it was handed no server.
#[tokio::test]
async fn a_tools_disabled_agent_opens_and_deletes_with_a_server_saved() {
    let live = Arc::new(LiveSet::default());
    let mut config = agents_config();
    config.mcp_stand_ins = McpServerList::read_from(live.clone());
    config.stand_ins = StandInSessions::granted_by(Arc::new(OneVariable));
    let disabled = AgentRuntime {
        tools_enabled: false,
        ..runtime()
    };
    let workspace = tempfile::tempdir().unwrap();
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../nessa-sdk/tests/infrastructure/acp/contracts/fixtures");
    // Composed before anything is saved, as the gateway composes it.
    let composed = |handler: &str, arguments: &[&str]| {
        let mut acp = launch_configuration(
            &config,
            &disabled,
            workspace.path().to_owned(),
            BTreeMap::new(),
            BTreeMap::new(),
            None,
        );
        acp.executable = ExecutableUseSnapshot::unmanaged(PathBuf::from("/usr/bin/python3"));
        acp.staged_runtime_arguments.clear();
        acp.arguments = std::iter::once(fixtures.join(handler).into_os_string())
            .chain(arguments.iter().map(OsString::from))
            .collect();
        AcpBinding::<Claude>::new(
            acp,
            &anthropic_model(),
            TokenLimits::new(900, 100).unwrap(),
            Arc::new(AcceptingAudit),
        )
        .expect("composed with tools off")
    };
    let opening = composed("claude_acp_test_handler.py", &["questions-disabled"]);
    let session = ExecutionSessionId::new("provider-session-7").unwrap();
    let deleting = composed(
        "session_delete_test_handler.py",
        &["advertised", "claude", session.as_str(), "1"],
    );
    // Then a server is saved into the live set.
    live.0
        .lock()
        .unwrap()
        .push(nessa_sdk::infrastructure::acp::sessions::StdioMcpServer {
            name: "saved".into(),
            command: PathBuf::from("/usr/bin/python3"),
            args: vec!["/saved.py".into()],
        });
    let enabled = launch_configuration(
        &config,
        &runtime(),
        PathBuf::from("/workspace"),
        BTreeMap::new(),
        BTreeMap::new(),
        None,
    );
    assert_eq!(enabled.mcp_servers.current().len(), 1);
    let opened = opening
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .expect("opened with a server saved");
    // Its harness was handed no server: the fixture refuses a `session/new`
    // that carries one. Dropped, the binding stops its process.
    assert!(!opened.session.id().as_str().is_empty());
    drop(opened);
    assert_eq!(
        deleting.delete_session(session).await.unwrap(),
        ProviderSessionDeletion::Deleted
    );
}

struct NoCredentials;

impl crate::agents::application::AgentCredentialSource for NoCredentials {
    fn read(
        &self,
        _: nessa_protocol::agents::AgentId,
    ) -> Result<
        Option<crate::agents::application::AgentCredential>,
        crate::agents::application::AgentCredentialFailure,
    > {
        Ok(None)
    }
}

/// Composition used to build Claude and Codex with a switch that ignored the
/// stored choice: replacing `.with_native_hooks(...)` with
/// `NativeHooksSwitch::off()` still passed every test. The provider this
/// module's `build::provider` returns is the one a launch reads, so turning
/// the stored choice on has to show up on that provider, and OpenCode, which
/// is given no switch, stays off.
#[tokio::test]
async fn turning_the_switch_on_reaches_the_next_claude_and_codex_provider() {
    let root = tempfile::tempdir().unwrap();
    let workspace = root.path().join("workspace");
    std::fs::create_dir(&workspace).unwrap();
    let executable = root.path().join("agent");
    std::fs::write(&executable, "").unwrap();
    let dependencies = provider_dependencies(root.path());
    let preferences = dependencies.native_hooks.clone();
    let claude = composed_provider(
        &dependencies,
        nessa_protocol::agents::AgentId::CLAUDE,
        "claude-sonnet-5",
        &workspace,
        &executable,
    );
    let codex = composed_provider(
        &dependencies,
        nessa_protocol::agents::AgentId::CODEX,
        "gpt-6-astra",
        &workspace,
        &executable,
    );
    let opencode = composed_provider(
        &dependencies,
        nessa_protocol::agents::AgentId::OPENCODE,
        "opencode/minimax-m3",
        &workspace,
        &executable,
    );
    assert!(!claude.native_hooks_allowed());
    assert!(!codex.native_hooks_allowed());
    assert!(!opencode.native_hooks_allowed());

    for (agent, request_id) in [
        (
            crate::agents::application::NativeHooksAgent::named("claude").unwrap(),
            "claude-on",
        ),
        (
            crate::agents::application::NativeHooksAgent::named("codex").unwrap(),
            "codex-on",
        ),
    ] {
        preferences
            .set(crate::agents::application::NativeHooksChange {
                agent,
                enabled: true,
                request_id: request_id.into(),
                organization_id: "organization".into(),
                principal_id: "principal".into(),
                surface_id: "credential".into(),
                caller_kind: "person".into(),
            })
            .await
            .unwrap();
    }

    assert!(claude.native_hooks_allowed());
    assert!(codex.native_hooks_allowed());
    assert!(!opencode.native_hooks_allowed());
}

/// The desktop app writes the launch of its bundled adapters (`configure`), and
/// an update stages that bundle under a new directory. A conversation saved
/// before the update resumes only if its restoration identity is the same, so
/// the identity the desktop's own launch leads to must not follow the bundle's
/// directory (#1071). The conversation stress step that moves the runtime
/// writes its gateway's launch itself, so it never reaches `configure`.
#[test]
fn a_bundle_staged_under_a_new_directory_keeps_the_desktop_launch_identity() {
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let dependencies = provider_dependencies(root.path());
    // One configuration staged twice, as an upgrade does: the second bundle
    // updates the entries the first one inserted.
    let mut settings = RuntimeConfig::default();
    let mut identity = |release: &str| {
        let bundle = root.path().join(release).join("runtime");
        for adapter in nessa_types::agents::vendors::ids().filter_map(bundled_launch) {
            for name in [adapter.command, adapter.entry] {
                let path = bundle.join(name);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, "").unwrap();
            }
        }
        std::fs::write(bundle.join("nessa-mcp"), "").unwrap();
        configure(&mut settings, &bundle, &data).unwrap();
        let agents = settings.agents.clone().unwrap();
        nessa_types::agents::vendors::ids()
            .filter(|agent| bundled_launch(*agent).is_some())
            .map(|agent| {
                let runtime = agents.runtime(agent).unwrap();
                let provider = super::build::provider(
                    agent,
                    &agents,
                    runtime,
                    ApprovalMode::Ask,
                    &dependencies,
                    super::build::environment(agent, &uncaptured(), BTreeMap::new()),
                    None,
                )
                .unwrap_or_else(|error| panic!("{agent:?} provider: {error}"))
                .provider;
                (agent, provider.identity().clone())
            })
            .collect::<Vec<_>>()
    };
    let before = identity("Nessa-1.0.app");
    assert!(!before.is_empty());
    assert_eq!(identity("Nessa-1.1.app"), before);
}

/// What `build::provider` needs, with nothing configured: no images, no
/// credentials, native hooks off, and idle permission rules and notices.
fn provider_dependencies(root: &Path) -> super::ProviderDependencies {
    let providers = root.join("providers");
    std::fs::create_dir(&providers).unwrap();
    let clock = Arc::new(crate::composition::local_auth::SystemClock);
    let native_hooks = crate::agents::infrastructure::NativeHooksPreferences::open(
        root.join("hooks"),
        clock.clone(),
    )
    .unwrap();
    super::ProviderDependencies {
        directory: providers,
        clock,
        images: Arc::new(NoImages),
        credentials: Arc::new(NoCredentials),
        native_hooks,
        permission_rules: Arc::new(
            nessa_sdk::application::agent_execution::permissions::IdlePermissionRules,
        ),
        review_notices: Arc::new(
            nessa_sdk::application::agent_execution::permissions::IdleReviewNotices,
        ),
        telemetry: nessa_telemetry::Telemetry::off(),
        agent_clock: Arc::new(nessa_sdk::infrastructure::clock::RuntimeClock::new()),
        team_homes: None,
        gate: Arc::new(nessa_types::agents::launch::AdmitAll),
        started_sources: Arc::default(),
        catalog: Arc::new(nessa_catalog::infrastructure::baseline().unwrap()),
        capture: crate::agents::application::HostEnvironment::current(
            &crate::agents::application::UncapturedEnvironment::default(),
        ),
    }
}

fn composed_provider(
    dependencies: &super::ProviderDependencies,
    agent: nessa_protocol::agents::AgentId,
    model: &str,
    workspace: &std::path::Path,
    executable: &std::path::Path,
) -> Arc<dyn AgentProvider> {
    let config = AgentsConfig {
        workspace: workspace.to_owned(),
        mcp_servers: Vec::new(),
        stand_ins: Default::default(),
        mcp_stand_ins: Default::default(),
        channel_instructions: None,
        reply_style: None,
        role_job: None,
        account: None,
        review_deadlines: crate::composition::agent::review_deadlines(),
        selected: None,
        runtimes: HashMap::new(),
    };
    let runtime = AgentRuntime {
        command: ExecutableUseSnapshot::unmanaged(executable.to_owned()),
        staged_runtime: Vec::new(),
        args: Vec::new(),
        model: model.into(),
        context_tokens: 100_000,
        output_tokens: 4096,
        tools_enabled: true,
        mock: false,
    };
    super::build::provider(
        agent,
        &config,
        &runtime,
        nessa_sdk::application::agent_execution::providers::ApprovalMode::Ask,
        dependencies,
        super::build::environment(agent, &uncaptured(), BTreeMap::new()),
        None,
    )
    .unwrap_or_else(|error| panic!("{agent:?} provider: {error}"))
    .provider
}

#[test]
fn a_reply_style_is_told_after_the_channel_and_only_when_one_was_started_with() {
    let plain = super::build::system_prompt(&agents_config()).unwrap();
    assert!(plain
        .contributions()
        .all(|part| part.source().name() != "nessa/reply-style"));
    let styled = super::build::system_prompt(&AgentsConfig {
        channel_instructions: Some("This conversation is in the person's channel \"x\".".into()),
        reply_style: Some("Answer in one line.".into()),
        ..agents_config()
    })
    .unwrap();
    let names: Vec<_> = styled
        .contributions()
        .map(|part| part.source().name().to_owned())
        .collect();
    assert_eq!(
        names,
        ["nessa/gateway", "nessa/channel", "nessa/reply-style"]
    );
    let last = styled.contributions().last().unwrap();
    assert_eq!(last.text(), "\n\nAnswer in one line.");
}

#[test]
fn a_coordinators_job_is_told_after_the_channel_and_before_its_style() {
    let thread = super::build::system_prompt(&AgentsConfig {
        channel_instructions: Some("This conversation is in the person's channel \"x\".".into()),
        reply_style: Some("Answer in one line.".into()),
        ..agents_config()
    })
    .unwrap();
    assert!(thread
        .contributions()
        .all(|part| part.source().name() != "nessa/role"));
    let coordinator = super::build::system_prompt(&AgentsConfig {
        channel_instructions: Some("This conversation is in the person's channel \"x\".".into()),
        role_job: Some("You are this channel's coordinator.".into()),
        reply_style: Some("Answer in one line.".into()),
        ..agents_config()
    })
    .unwrap();
    let names: Vec<_> = coordinator
        .contributions()
        .map(|part| part.source().name().to_owned())
        .collect();
    assert_eq!(
        names,
        [
            "nessa/gateway",
            "nessa/channel",
            "nessa/role",
            "nessa/reply-style"
        ]
    );
    let job = coordinator.contributions().nth(2).unwrap();
    assert_eq!(job.text(), "\n\nYou are this channel's coordinator.");
}

#[test]
fn a_team_launch_removes_every_credential_a_personal_launch_passes_on() {
    use nessa_agent_launch::spec::{launch_spec, LaunchAgent};
    for (agent, launched) in [
        (AgentId::CLAUDE, LaunchAgent::named("claude").unwrap()),
        (AgentId::CODEX, LaunchAgent::named("codex").unwrap()),
    ] {
        let removed = launch_spec(launched).removed_credentials;
        for name in nessa_types::agents::vendors::compiled(agent)
            .expect("compiled")
            .credential_variables()
        {
            assert!(removed.iter().any(|kept| kept == name), "{agent:?} {name}");
        }
    }
}

/// The fixture agent, launched from its descriptor's bundled facts as the
/// desktop stages them, runs a turn against the scripted ACP agent.
#[cfg(feature = "fixture-agent")]
#[tokio::test]
async fn spec_agent_002_fixture_agent_runs() {
    let scripts =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures/scripted-agent");
    fixture_turn(&scripts.join("text-reply.json"), |_| None).await;
}

/// The environment a launch of `agent` starts from with a sign-in of the
/// gateway's own in it: an ambient login variable in the process, and a
/// kept credential in the sign-in it is handed.
#[cfg(feature = "fixture-agent")]
fn handed(agent: AgentId) -> super::build::LaunchEnvironment {
    let facts = &nessa_types::agents::vendors::compiled(agent)
        .expect("compiled")
        .launch;
    let mut environment = super::build::environment(
        agent,
        &uncaptured(),
        BTreeMap::from([(
            OsString::from(
                nessa_types::agents::vendors::compiled(agent)
                    .expect("compiled")
                    .kept_environment()[0]
                    .0,
            ),
            OsString::from("gateway-token"),
        )]),
    );
    environment.process.insert(
        OsString::from(*facts.login_variables.last().unwrap()),
        OsString::from("gateway-key"),
    );
    environment
}

/// A chat on a folder account starts the agent with its home pointed at
/// that account's folder, and hands it none of the gateway's own sign-ins,
/// which a launch on `default` is handed. The stress step `accountLaunch`
/// runs this test and reads the evidence line it prints.
#[cfg(feature = "fixture-agent")]
#[tokio::test]
async fn a_launch_on_a_folder_account_runs_in_that_accounts_folder() {
    let root = tempfile::tempdir().unwrap();
    let scenario = root.path().join("account.json");
    std::fs::write(
        &scenario,
        r#"{"turns":[{"steps":[{"do":"text","chunks":["home=${session.accountFolder};signIns=${session.signIns};"]},{"do":"end"}]}]}"#,
    )
    .unwrap();
    let home = root.path().join("accounts").join("acct_abcdefghij");
    let launched = home.clone();
    let on_account = fixture_turn(&scenario, move |agent| {
        Some(crate::agents::application::AccountLaunch {
            agent,
            id: nessa_types::agents::accounts::AgentAccountId::parse("acct_abcdefghij").unwrap(),
            kind: nessa_types::agents::AccountKind::Folder,
            home: Some(launched),
            key: None,
        })
    })
    .await;
    let on_default = fixture_turn(&scenario, |_| None).await;
    let said = |events: &str, field: &str| {
        let start = events.find(&format!("{field}=")).expect(field) + field.len() + 1;
        events[start..start + events[start..].find(';').unwrap()].to_owned()
    };
    let logins = nessa_types::agents::vendors::fixture::DESCRIPTOR
        .launch
        .login_variables;
    let leaked = |events: &str| {
        said(events, "signIns")
            .split(',')
            .filter(|name| logins.contains(name))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    println!(
        "account-launch {}",
        serde_json::json!({
            "folder": home.display().to_string(),
            "home": said(&on_account, "home"),
            "leaked": leaked(&on_account),
            "defaultHome": said(&on_default, "home"),
            "defaultSignIns": leaked(&on_default),
        })
    );
    assert_eq!(said(&on_account, "home"), home.display().to_string());
    assert_eq!(leaked(&on_account), Vec::<String>::new(), "{on_account}");
    assert_eq!(said(&on_default, "home"), "default");
    assert!(!leaked(&on_default).is_empty(), "the control: {on_default}");
}

/// The one key an API key account keeps, which the test changes between
/// starts.
#[cfg(feature = "fixture-agent")]
struct OneKey(std::sync::Mutex<Option<Vec<u8>>>);

#[cfg(feature = "fixture-agent")]
impl crate::agents::application::AccountKeys for OneKey {
    fn read(
        &self,
        _: AgentId,
        _: &nessa_types::agents::accounts::AgentAccountId,
    ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, crate::agents::application::KeyFailed> {
        Ok(self.0.lock().unwrap().clone().map(zeroize::Zeroizing::new))
    }
    fn write(
        &self,
        _: AgentId,
        _: &nessa_types::agents::accounts::AgentAccountId,
        key: &[u8],
    ) -> Result<(), crate::agents::application::KeyFailed> {
        *self.0.lock().unwrap() = Some(key.to_vec());
        Ok(())
    }
    fn delete(
        &self,
        _: AgentId,
        _: &nessa_types::agents::accounts::AgentAccountId,
    ) -> Result<(), crate::agents::application::KeyFailed> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

/// A chat on an API key account runs its agent in the account's folder with
/// that account's key as its one sign-in, read at each start: a key set
/// between two starts is the second start's key. The stress step
/// `accountLaunch` runs this test and reads the evidence line it prints.
#[cfg(feature = "fixture-agent")]
#[tokio::test]
async fn a_launch_on_a_key_account_is_handed_its_own_key_read_at_each_start() {
    use crate::agents::application::{AccountKey, AccountKeys, AccountLaunch};
    use nessa_types::agents::accounts::AgentAccountId;
    let root = tempfile::tempdir().unwrap();
    let scenario = root.path().join("account.json");
    std::fs::write(
        &scenario,
        r#"{"turns":[{"steps":[{"do":"text","chunks":["home=${session.accountFolder};tails=${session.signInTails};"]},{"do":"end"}]}]}"#,
    )
    .unwrap();
    let home = root.path().join("accounts").join("acct_abcdefghij");
    let keys = std::sync::Arc::new(OneKey(std::sync::Mutex::new(Some(
        b"sk-first-1111".to_vec(),
    ))));
    let on = |keys: std::sync::Arc<OneKey>, home: std::path::PathBuf| {
        move |agent| {
            let id = AgentAccountId::parse("acct_abcdefghij").unwrap();
            Some(AccountLaunch {
                agent,
                id: id.clone(),
                kind: nessa_types::agents::AccountKind::ApiKey,
                home: Some(home),
                key: Some(AccountKey::new(keys, agent, id)),
            })
        }
    };
    let first = fixture_turn(&scenario, on(keys.clone(), home.clone())).await;
    let id = AgentAccountId::parse("acct_abcdefghij").unwrap();
    keys.write(AgentId::FIXTURE, &id, b"sk-second-2222")
        .unwrap();
    let second = fixture_turn(&scenario, on(keys.clone(), home.clone())).await;
    keys.delete(AgentId::FIXTURE, &id).unwrap();
    let none = fixture_turn(&scenario, on(keys, home.clone())).await;
    let said = |events: &str, field: &str| {
        let start = events.find(&format!("{field}=")).expect(field) + field.len() + 1;
        events[start..start + events[start..].find(';').unwrap()].to_owned()
    };
    let variable = nessa_types::agents::vendors::named_back("QUOKKA_API_KEY");
    let tails = |events: &str| {
        said(events, "tails")
            .split(',')
            .filter(|tail| *tail != "none")
            .map(nessa_types::agents::vendors::named_back)
            .collect::<Vec<_>>()
    };
    println!(
        "account-key-launch {}",
        serde_json::json!({
            "folder": home.display().to_string(),
            "home": said(&first, "home"),
            "first": tails(&first),
            "second": tails(&second),
            "removed": tails(&none),
        })
    );
    assert_eq!(said(&first, "home"), home.display().to_string());
    assert_eq!(tails(&first), [format!("{variable}:1111")], "{first}");
    assert_eq!(tails(&second), [format!("{variable}:2222")], "{second}");
    assert_eq!(tails(&none), Vec::<String>::new(), "{none}");
}

/// Run one turn of the fixture agent on `scenario`, launched on the account
/// `account` names for it, and answer its events as text.
#[cfg(feature = "fixture-agent")]
async fn fixture_turn(
    scenario: &Path,
    account: impl FnOnce(AgentId) -> Option<crate::agents::application::AccountLaunch>,
) -> String {
    use nessa_sdk::application::agent_execution::{
        agents::{Agent, AttachmentRequest},
        executions::{ExecutionRequest, Submitter},
        permissions::ActionContext,
        sessions::{SessionManager, SessionStorage},
    };
    use nessa_sdk::domain::agent_execution::{
        executions::value_objects::{ExecutionId, ExecutionOutcome},
        prompts::value_objects::{PromptText, UserMessage},
        sessions::SessionId,
    };
    use nessa_sdk::infrastructure::session_storage::{RecordStorage, RuntimeMessageCommitClock};

    use nessa_types::agents::vendors::named_back;
    let agent = AgentId::FIXTURE;
    let adapter = bundled_launch(agent).expect("the fixture agent is bundled");
    let scripts =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/fixtures/scripted-agent");
    let node = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|directory| directory.join(named_back(adapter.command)))
        .find(|candidate| candidate.is_file())
        .expect("node is on the search path");
    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("data");
    nessa_local_storage::create_directory(&data).unwrap();
    let bundle = root.path().join("runtime");
    for other in nessa_types::agents::vendors::ids().filter_map(bundled_launch) {
        for name in [other.command, other.entry] {
            let path = bundle.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
    }
    for (name, target) in [
        (adapter.command, node),
        (adapter.entry, scripts.join("scripted-agent.mjs")),
    ] {
        std::fs::remove_file(bundle.join(name)).unwrap();
        std::os::unix::fs::symlink(target, bundle.join(name)).unwrap();
    }
    std::fs::write(bundle.join("nessa-mcp"), "").unwrap();
    let mut settings = RuntimeConfig::default();
    configure(&mut settings, &bundle, &data).unwrap();
    let mut agents = settings.agents.unwrap();
    agents.account = account(agent);
    let runtime = AgentRuntime {
        args: vec![
            named_back(agent.name()),
            "--scenario".into(),
            scenario.to_string_lossy().into_owned(),
        ],
        ..agents.runtime(agent).unwrap().clone()
    };
    let dependencies = provider_dependencies(root.path());
    let provider = super::build::provider(
        agent,
        &agents,
        &runtime,
        ApprovalMode::Ask,
        &dependencies,
        handed(agent),
        None,
    )
    .unwrap_or_else(|error| panic!("fixture provider: {error}"))
    .provider;

    let actor =
        |request: &str| ActionContext::new("fixture-host", "fixture-tests", request).unwrap();
    let storage = Arc::new(RecordStorage::new(root.path().join("sessions")).unwrap());
    let manager = SessionManager::open(
        Some(SessionId::new("fixture-agent").unwrap()),
        storage.clone(),
        Arc::new(RuntimeMessageCommitClock::new()),
    )
    .await
    .unwrap();
    let session = Agent::prepare(provider, manager, Arc::new(AcceptingAudit))
        .await
        .unwrap();
    let attachment = session
        .authorize_attachment(AttachmentRequest::CallerRequested(actor("attach")))
        .unwrap();
    session
        .start_attachment(attachment)
        .unwrap()
        .wait()
        .await
        .unwrap();
    let outcome = session
        .invoke(
            ExecutionRequest {
                execution_id: ExecutionId::new("fixture-turn").unwrap(),
                user_message: UserMessage::text_only(PromptText::new("hello").unwrap()),
                estimated_input_tokens: 1,
                reserved_output_tokens: runtime.output_tokens,
            },
            Submitter::owner(actor("turn")),
        )
        .await;
    assert_eq!(outcome, Ok(ExecutionOutcome::Completed));
    let invocations = session
        .session_manager()
        .snapshot()
        .await
        .unwrap()
        .invocations;
    assert_eq!(invocations.len(), 1);
    let events = format!("{:?}", invocations[0].events);
    session.close(actor("close")).await.unwrap();
    drop(session);
    storage.shutdown().await.unwrap();
    events
}

fn uncaptured() -> crate::agents::application::Capture {
    use crate::agents::application::HostEnvironment;
    crate::agents::application::UncapturedEnvironment::default().current()
}

#[test]
fn spec_hostrt_007_provider_selectors_are_hashed_and_plumbing_is_not() {
    let injected = launch_configuration(
        &agents_config(),
        &runtime(),
        PathBuf::from("/workspace"),
        BTreeMap::from([
            (
                OsString::from("CLAUDE_CODE_USE_BEDROCK"),
                OsString::from("1"),
            ),
            (OsString::from("AWS_PROFILE"), OsString::from("work")),
            (
                OsString::from("HTTPS_PROXY"),
                OsString::from("http://proxy:3128"),
            ),
            (
                OsString::from("NODE_EXTRA_CA_CERTS"),
                OsString::from("/ca.pem"),
            ),
        ]),
        BTreeMap::new(),
        None,
    );
    assert_eq!(
        injected.environment.keys().collect::<Vec<_>>(),
        [
            OsStr::new("AWS_PROFILE"),
            OsStr::new("CLAUDE_CODE_USE_BEDROCK")
        ]
    );
    assert!(injected
        .runtime_environment
        .contains_key(OsStr::new("HTTPS_PROXY")));
    assert!(injected
        .runtime_environment
        .contains_key(OsStr::new("NODE_EXTRA_CA_CERTS")));
}
