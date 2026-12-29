//! The Opencode profile against a handler speaking Opencode's own shapes: what
//! it selects, what it refuses to proceed without, and what survives
//! translation.
//!
//! Which of the handler's frames were recorded off Opencode 1.19.6, and which
//! come from the ACP specification, is stated in the handler's own docstring.
use super::support::*;
use crate::process::ProcessScope;
use nessa_agent_domain::agent_execution::tools::ToolContent;
use nessa_agent_ports::agent_execution::agents::AgentExit;
use nessa_agent_ports::model_metadata_json::load_catalog;
use std::{fs::File, path::PathBuf, time::Duration};
use tokio::{io::AsyncReadExt, process::ChildStdout, time::timeout};

const HARNESS_DEADLINE: Duration = Duration::from_secs(60);
const MAXIMUM_HARNESS_OUTPUT_BYTES: usize = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
enum HarnessReadFailure {
    Deadline,
    OutputLimit,
    Closed,
    Read(String),
}

struct HarnessSupervisor {
    scope: ProcessScope,
    root: PathBuf,
    stdout: ChildStdout,
}

impl HarnessSupervisor {
    async fn start(arguments: &[&str]) -> Self {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/acp/contracts/fixtures/opencode_live_boundary.py");
        let arguments = arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect::<Vec<_>>();
        let started = ProcessScope::spawn_with_private_directory(move |root| {
            let mut command = tokio::process::Command::new("python3");
            command
                .arg(&fixture)
                .arg("--supervised-root")
                .arg(root)
                .args(&arguments);
            Ok(command)
        });
        let (mut scope, root) = match started {
            Ok(started) => started,
            Err(failure) => {
                let (cause, recovery) = failure.into_parts();
                if let Some(mut directory) = recovery {
                    directory
                        .release(Duration::from_secs(5))
                        .await
                        .expect("failed harness start fixture is released");
                }
                panic!("could not start Python Opencode harness: {cause}");
            }
        };
        let stdout = scope
            .stdout
            .take()
            .expect("harness stdout is piped")
            .into_local();
        Self {
            scope,
            root,
            stdout,
        }
    }

    async fn read_message(
        &mut self,
        budget: Duration,
    ) -> Result<serde_json::Value, HarnessReadFailure> {
        timeout(budget, async {
            let mut message = Vec::new();
            let mut chunk = [0_u8; 8192];
            loop {
                let count = self
                    .stdout
                    .read(&mut chunk)
                    .await
                    .map_err(|error| HarnessReadFailure::Read(error.to_string()))?;
                if count == 0 {
                    return Err(HarnessReadFailure::Closed);
                }
                let end = chunk[..count]
                    .iter()
                    .position(|byte| *byte == b'\n')
                    .unwrap_or(count);
                if message.len() + end > MAXIMUM_HARNESS_OUTPUT_BYTES {
                    return Err(HarnessReadFailure::OutputLimit);
                }
                message.extend_from_slice(&chunk[..end]);
                if end != count {
                    return serde_json::from_slice(&message)
                        .map_err(|error| HarnessReadFailure::Read(error.to_string()));
                }
            }
        })
        .await
        .map_err(|_| HarnessReadFailure::Deadline)?
    }

    async fn cleanup(&mut self) {
        self.scope
            .cleanup(Duration::ZERO, Duration::from_secs(5))
            .await
            .expect("harness process group cleanup is confirmed");
        assert!(
            !self.root.exists(),
            "fixture root remained after confirmed process cleanup"
        );
    }
}

async fn run_python_harness(arguments: &[&str]) {
    let mut supervisor = HarnessSupervisor::start(arguments).await;
    let message = supervisor.read_message(HARNESS_DEADLINE).await;
    supervisor.cleanup().await;
    let message = message.expect("Python Opencode harness did not return a bounded result");
    assert!(
        message["ok"].as_bool() == Some(true),
        "Python Opencode harness failed: {}",
        message["error"].as_str().unwrap_or("missing error")
    );
}

#[cfg(unix)]
fn process_exists(identifier: u32) -> bool {
    let result = unsafe { libc::kill(identifier as i32, 0) };
    result == 0 || std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

#[cfg(unix)]
#[tokio::test]
async fn outer_deadline_reaps_active_acp_descendants_before_releasing_fixture_root() {
    let mut supervisor = HarnessSupervisor::start(&["outer-timeout"]).await;
    let root = supervisor.root.clone();
    let active = supervisor
        .read_message(Duration::from_secs(5))
        .await
        .expect("synthetic ACP and descendant reached their blocking state");
    assert_eq!(active["state"], "active");
    let acp = active["acpPid"].as_u64().unwrap() as u32;
    let descendant = active["descendantPid"].as_u64().unwrap() as u32;
    assert!(process_exists(acp));
    assert!(process_exists(descendant));

    assert_eq!(
        supervisor.read_message(Duration::from_millis(100)).await,
        Err(HarnessReadFailure::Deadline)
    );
    assert!(root.exists(), "fixture root was released before cleanup");
    supervisor.cleanup().await;
    assert!(!process_exists(acp));
    assert!(!process_exists(descendant));
    assert!(!root.exists());
}

#[cfg(unix)]
#[tokio::test]
async fn silent_provider_reaches_inner_rpc_deadline_and_is_reaped() {
    run_python_harness(&["silent-provider"]).await;
}

#[cfg(unix)]
#[tokio::test]
async fn immediate_inner_rpc_deadline_reaps_child_without_startup_evidence() {
    run_python_harness(&["silent-provider", "0"]).await;
}

async fn run_live_opencode_harness(mode: &str, arguments: &[PathBuf]) {
    let binary = std::env::var_os("NESSA_PINNED_OPENCODE_BINARY")
        .expect("set NESSA_PINNED_OPENCODE_BINARY to an audited 1.19.6 executable");
    let binary = binary.to_string_lossy();
    let arguments = arguments
        .iter()
        .map(|argument| argument.to_string_lossy())
        .collect::<Vec<_>>();
    let mut harness_arguments = vec![mode, binary.as_ref()];
    harness_arguments.extend(arguments.iter().map(|argument| argument.as_ref()));
    run_python_harness(&harness_arguments).await;
}

/// This is opt-in because obtaining the audited binary belongs to the installer
/// boundary. The harness itself never downloads or modifies that executable.
#[tokio::test]
#[ignore = "requires NESSA_PINNED_OPENCODE_BINARY from the audited installer"]
async fn pinned_binary_cannot_load_caller_config_tools_mcp_or_native_hooks() {
    run_live_opencode_harness("boundary", &[]).await;
}

#[tokio::test]
#[ignore = "requires NESSA_PINNED_OPENCODE_BINARY from the audited installer"]
async fn pinned_binary_asks_before_an_mcp_resource_read_under_the_shipped_policy() {
    let policy = crate::vendors::opencode::sessions::SESSION_POLICY;
    run_live_opencode_harness("resource-review", &[PathBuf::from(policy)]).await;
}

#[tokio::test]
#[ignore = "requires NESSA_PINNED_OPENCODE_BINARY from the audited installer"]
async fn pinned_binary_asks_before_it_acts_under_the_shipped_policy() {
    let policy = crate::vendors::opencode::sessions::SESSION_POLICY;
    run_live_opencode_harness("acting-review", &[PathBuf::from(policy)]).await;
}

/// The production launch disables remote model refresh, so this compares the
/// shipped catalogue with the pinned binary's embedded, credentialed options.
#[tokio::test]
#[ignore = "requires NESSA_PINNED_OPENCODE_BINARY from the audited installer"]
async fn shipped_opencode_models_remain_in_the_pinned_catalogue() {
    let catalogue = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/models.json");
    for (model, auth_tier) in [
        ("opencode/big-pickle", "public"),
        ("opencode/nemotron-3.5-lightning-free", "public"),
        ("opencode/minimax-m3", "opencode-api"),
        ("opencode/claude-fable-5-2", "opencode-api"),
        ("opencode/claude-opus-5-5", "opencode-api"),
        ("opencode/claude-sonnet-5-5", "opencode-api"),
        ("opencode/claude-haiku-5-5", "opencode-api"),
        ("opencode/gpt-6-astra", "opencode-api"),
        ("opencode/gpt-6.1-sol", "opencode-api"),
        ("opencode/gpt-6-luna", "opencode-api"),
    ] {
        run_live_opencode_harness(
            "catalogue",
            &[catalogue.clone(), model.into(), auth_tier.into()],
        )
        .await;
    }
}

/// Unlike the raw-process marker harness, this drives the compiled binding's
/// launch environment, process scope, startup ordering, and restoration path.
#[tokio::test]
#[ignore = "requires NESSA_PINNED_OPENCODE_BINARY from the audited installer"]
async fn compiled_binding_opens_and_restores_with_the_pinned_binary() {
    let _process_slot = process_test_slot().await;
    let binary = PathBuf::from(
        std::env::var_os("NESSA_PINNED_OPENCODE_BINARY")
            .expect("set NESSA_PINNED_OPENCODE_BINARY to an audited 1.19.6 executable"),
    );
    let (root, mut config, _) = opencode_configuration("unused-by-live-binary", 16);
    config.executable = recorded_program(binary, "1.19.6");
    config.arguments = vec!["acp".into()];
    config.launch_timeout = Duration::from_secs(30);
    config.startup_timeout = Duration::from_secs(15);
    let catalog = load_catalog(
        File::open(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/models.json"))
            .unwrap(),
        std::sync::Arc::new(nessa_types::agents::AgentRegistry::compiled()),
    )
    .unwrap();
    let model = ModelMetadataDto::into_metadata(
        catalog.select("opencode", "opencode/big-pickle").unwrap(),
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    let binding = AcpBinding::<Opencode>::new(
        config,
        &model,
        TokenLimits::new(128_000, 32_000).unwrap(),
        Arc::new(RecordingAudit::default()),
    )
    .unwrap()
    .with_state_directory(root.path().to_path_buf());

    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let session_id = opened.session.id().clone();
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    let restored = binding
        .open(ProviderOpenRequest::without_startup_control(Some(
            session_id.clone(),
        )))
        .await
        .unwrap();
    assert_eq!(restored.session.id(), &session_id);
    restored
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
}

#[tokio::test]
async fn a_session_is_opened_configured_and_prompted_through_the_shared_runtime() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_opencode_binding("echo", 16);
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    assert_eq!(
        opened
            .session
            .operation_capabilities()
            .incoming_elicitation(),
        IncomingElicitationCapability::Unsupported
    );
    assert_eq!(
        opened.session.capabilities().model().model_id(),
        "exact-fixture-model"
    );
    assert_eq!(
        opened
            .session
            .execute(prompt("first"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .unwrap(),
        ExecutionOutcome::Completed
    );
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Message(MessageChunk::text("first"))
    );
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Finished(ExecutionOutcome::Completed)
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

/// The handler asserts the order the selections arrive in; this asserts that
/// they arrive at all before anything can be prompted.
#[tokio::test]
async fn a_session_is_in_the_configured_mode_before_it_can_be_prompted() {
    let _process_slot = process_test_slot().await;
    let (_root, binding) = test_opencode_binding("echo", 16);
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    assert_eq!(
        opened
            .session
            .execute(prompt("first"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .unwrap(),
        ExecutionOutcome::Completed
    );
}

/// A mode change after the fact is the session leaving the policy it was opened
/// under. It arrives as an update rather than as an answer, so nothing else
/// would have questioned it.
#[tokio::test]
async fn a_session_that_leaves_its_mode_afterwards_fails_the_execution() {
    let _process_slot = process_test_slot().await;
    let (_root, binding) = test_opencode_binding("left-the-mode", 16);
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let outcome = opened
        .session
        .execute(prompt("first"), Arc::new(|| Ok(())))
        .await
        .into_result();
    assert!(outcome.is_err(), "{outcome:?}");
}

#[tokio::test]
async fn an_opencode_this_profile_was_not_written_against_is_refused() {
    for (mode, why) in [
        ("wrong-harness", "requires Opencode"),
        ("wrong-version", "agent_runtime_changed"),
        ("no-version", "agent_runtime_invalid"),
    ] {
        let _process_slot = process_test_slot().await;
        let (_root, binding) = test_opencode_binding(mode, 16);
        let refused = binding
            .open(ProviderOpenRequest::without_startup_control(None))
            .await
            .err()
            .unwrap_or_else(|| panic!("{mode} was accepted"));
        assert!(format!("{refused:?}").contains(why), "{mode}: {refused:?}");
    }
}

fn never_opened(root: &TempDir) {
    assert!(!root.path().join("sessions-opened").exists());
    assert_gone(root, "pid");
}

fn opened_with(
    executable: ExecutableUseSnapshot,
    audit: Arc<RecordingAudit>,
) -> (TempDir, AcpBinding<Opencode>) {
    let (root, mut config, model) = opencode_configuration("default", 16);
    config.executable = executable;
    let sessions = root.path().join("opencode-state");
    let binding =
        AcpBinding::<Opencode>::new(config, &model, TokenLimits::new(900, 100).unwrap(), audit)
            .unwrap()
            .with_state_directory(sessions);
    (root, binding)
}

#[tokio::test]
async fn spec_hostrt_020_reported_version_changed_refused() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = opened_with(
        recorded_program(PathBuf::from("/usr/bin/python3"), "1.18.30"),
        Arc::new(RecordingAudit::default()),
    );
    let refused = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .err()
        .expect("a program that is not the verified one never opens a session");
    assert!(
        format!("{refused:?}").contains("agent_runtime_changed"),
        "{refused:?}"
    );
    never_opened(&root);
}

#[tokio::test]
async fn spec_hostrt_020_unchecked_direct_never_opens() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = opened_with(
        ExecutableUseSnapshot::unmanaged(PathBuf::from("/usr/bin/python3")),
        Arc::new(RecordingAudit::default()),
    );
    let refused = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .err()
        .expect("a direct agent nothing checked never opens a session");
    assert!(
        format!("{refused:?}").contains("agent_runtime_unresolved"),
        "{refused:?}"
    );
    never_opened(&root);
}

struct AboveTested;

impl ReportedVersion for AboveTested {
    fn check(
        &self,
        reported: Option<&str>,
    ) -> Result<VersionFit, nessa_types::agents::runtimes::RuntimeRefusal> {
        assert_eq!(reported, Some("1.19.6"));
        Ok(VersionFit::AboveTested {
            agent: "opencode".into(),
            version: "1.19.6".into(),
            max_tested: "1.18.0".into(),
        })
    }
}

#[tokio::test]
async fn spec_hostrt_021_above_unenforced_max_audited() {
    let _process_slot = process_test_slot().await;
    let audit = Arc::new(RecordingAudit::default());
    let (_root, binding) = opened_with(
        checked_program(PathBuf::from("/usr/bin/python3"), Arc::new(AboveTested)),
        audit.clone(),
    );
    binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .expect("a version the catalog lets run above its tested one opens");
    let untested = audit.untested.lock().unwrap();
    assert_eq!(untested.len(), 1);
    assert_eq!(untested[0].agent(), "opencode");
    assert_eq!(untested[0].version(), "1.19.6");
    assert_eq!(untested[0].max_tested(), "1.18.0");
    assert_eq!(untested[0].cause(), NativeHooksLaunchCause::DirectOpen);
}

struct ReplacedAfterSpawn;

impl ReportedVersion for ReplacedAfterSpawn {
    fn check(
        &self,
        _: Option<&str>,
    ) -> Result<VersionFit, nessa_types::agents::runtimes::RuntimeRefusal> {
        Ok(VersionFit::Tested)
    }

    fn check_session(&self) -> Result<(), nessa_types::agents::runtimes::RuntimeRefusal> {
        Err(nessa_types::agents::runtimes::RuntimeRefusal::Changed)
    }
}

#[tokio::test]
async fn spec_hostrt_042_a_process_whose_file_was_replaced_opens_no_session() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = opened_with(
        checked_program(
            PathBuf::from("/usr/bin/python3"),
            Arc::new(ReplacedAfterSpawn),
        ),
        Arc::new(RecordingAudit::default()),
    );
    let refused = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .err()
        .expect("a process started from a replaced file opens no session");
    assert!(
        format!("{refused:?}").contains("agent_runtime_changed"),
        "{refused:?}"
    );
    never_opened(&root);
}

#[tokio::test]
async fn a_session_is_refused_rather_than_run_half_configured() {
    for mode in ["model-not-offered", "model-refused", "mode-refused"] {
        let _process_slot = process_test_slot().await;
        let (_root, binding) = test_opencode_binding(mode, 16);
        let opened = binding
            .open(ProviderOpenRequest::without_startup_control(None))
            .await;
        assert!(opened.is_err(), "{mode} opened a session anyway");
    }
}

/// A provider may report its prior configuration while this binding is still
/// applying a requested model, so that advisory update is not final eligibility
/// evidence and need not already name the requested model.
#[tokio::test]
async fn opencode_reporting_its_configuration_while_it_is_being_configured_is_not_a_failure() {
    let _process_slot = process_test_slot().await;
    let (_root, binding) = test_opencode_binding("startup-update-configuring", 16);
    assert!(binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .is_ok());
}

#[tokio::test]
async fn only_a_correlated_advisory_update_may_race_the_session_response() {
    for mode in [
        "wrong-session-startup-update",
        "execution-output-before-session-response",
    ] {
        let _process_slot = process_test_slot().await;
        let (_root, binding) = test_opencode_binding(mode, 16);
        assert!(
            binding
                .open(ProviderOpenRequest::without_startup_control(None))
                .await
                .is_err(),
            "{mode} was admitted"
        );
    }
}

/// Not having configured the session yet is not a hole it could be put into
/// another mode through.
#[tokio::test]
async fn a_mode_the_session_never_offered_is_refused_even_before_it_is_configured() {
    let _process_slot = process_test_slot().await;
    let (_root, binding) = test_opencode_binding("announces-unknown-mode", 16);
    assert!(binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .is_err());
}

/// Opencode reports tool calls in the protocol's own shape, so what this
/// profile adds is that they survive whole — the announcement and the update
/// that completes it are one call, not two.
#[tokio::test]
async fn a_tool_call_arrives_with_what_it_read() {
    let _process_slot = process_test_slot().await;
    let (_root, binding) = test_opencode_binding("read-tool-call", 16);
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let running = start(&opened, "first").await;
    let mut contents = Vec::new();
    loop {
        match next(&mut opened).await {
            ExecutionUpdate::Tool(update) => {
                if let Some(content) = update.content() {
                    contents.extend(content.iter().cloned());
                }
            }
            ExecutionUpdate::Finished(_) => break,
            _ => {}
        }
    }
    running.await.unwrap().unwrap();
    assert_eq!(contents, vec![ToolContent::text("fn main() {}".to_owned())]);
}

/// A permission request reaches the host naming what class of action it is and
/// carrying the arguments it would act on.
///
/// Named by its ACP kind, not by its title, which Opencode can compose out of
/// what the model supplied. An edit outside the workspace asks twice under one
/// tool call, once to leave the workspace and once to edit, and each ask is its
/// own decision. Opencode then asks Nessa to write the file too; that is
/// refused, and the turn goes on.
#[tokio::test]
async fn an_edit_approval_reaches_the_host_with_what_it_would_change() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_opencode_binding("edit-permission", 16);
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let running = start(&opened, "first").await;
    let outside = root.path().canonicalize().unwrap();
    let outside = outside.parent().unwrap().join("outside");
    let file = outside.join("main.rs");
    for (name, arguments) in [
        (
            "external_directory",
            serde_json::json!({"filepath": file, "parentDir": outside}),
        ),
        (
            "edit",
            serde_json::json!({"filepath": file, "diff": "+fn main() {}"}),
        ),
    ] {
        let ExecutionUpdate::PermissionRequested {
            id, input, options, ..
        } = next(&mut opened).await
        else {
            panic!("expected permission");
        };
        assert_eq!(input.name, name);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&input.arguments_json).unwrap(),
            arguments
        );
        let allow = options
            .choices()
            .iter()
            .find(|option| {
                option.decision().clone()
                    == PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request())
            })
            .unwrap()
            .id()
            .clone();
        opened
            .session
            .answer_permission(PermissionAnswer {
                key: None,
                attribution: attribution(),
                execution_id: ExecutionId::new("first").unwrap(),
                id,
                option_id: allow,
            })
            .await
            .map_err(|failure| failure.into_error())
            .unwrap();
    }
    assert_eq!(running.await.unwrap().unwrap(), ExecutionOutcome::Completed);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(
            &std::fs::read_to_string(root.path().join("permission-outcome")).unwrap()
        )
        .unwrap(),
        serde_json::json!([
            {"outcome": "selected", "optionId": "once"},
            {"outcome": "selected", "optionId": "once"},
        ])
    );
}

/// Image input is offered exactly when composition supplied a byte source, and
/// never otherwise.
///
/// This binding declared text-only for a while, because the shared worker built
/// every `session/prompt` as a single text block and an image declared here had
/// nowhere to go. The worker now carries image blocks, so the honest answer
/// flipped: withholding the modality is what would leave a caller's picture
/// behind. Both directions are asserted, because one alone passes on a binding
/// that ignores the source and hardcodes the answer either way.
///
/// The model is one that takes images. The fixture's own model is text-only,
/// and `EffectiveCapabilities` intersects the two, so through that model the
/// bit would come out text whatever the binding said.
#[tokio::test]
async fn a_session_offers_image_input_exactly_when_it_has_somewhere_to_read_bytes() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_opencode_binding_on_a_model_that_takes_images_from(
        "echo",
        16,
        Some(Arc::new(UnreadImages)),
    );
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let features = opened.session.capabilities().features();
    assert!(features.input().text());
    assert!(
        features.input().image(),
        "a binding with a byte source withheld the model's image input"
    );
    assert!(!features.output().image());
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");

    let (root, binding) = test_opencode_binding_on_a_model_that_takes_images("echo", 16);
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let features = opened.session.capabilities().features();
    assert!(features.input().text());
    assert!(
        !features.input().image(),
        "a binding with no byte source offered an image it could not read"
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

/// What the record says happened, not just that the session carried on.
///
/// The three shared contract files audit closure, finishing and cancellation
/// against the Claude binding, because the runtime that writes those records is
/// shared. The permission record is the one this adapter has a hand in: the
/// name and the arguments in it come out of `acp::vendors::opencode::tools::wire`, and
/// nothing else re-derives them. So this asserts the record, not the outcome —
/// a translation that answered Opencode correctly while filing the decision
/// under another session, another tool, or no attribution would pass every
/// other test in this file.
#[tokio::test]
async fn an_answered_permission_is_recorded_against_the_session_and_the_tool_that_asked() {
    let _process_slot = process_test_slot().await;
    let audit = Arc::new(RecordingAudit::default());
    let (root, binding) = test_opencode_binding_with_audit("edit-permission", 16, audit.clone());
    let outside = root.path().canonicalize().unwrap();
    let outside = outside.parent().unwrap().join("outside");
    let mut harness = SessionHarness::open(root, &binding).await;
    let session_id = harness.session().id().clone();
    let running = harness.start("first").await;
    for _ in 0..2 {
        let ExecutionUpdate::PermissionRequested { id, options, .. } = harness.next().await else {
            panic!("expected permission");
        };
        let allow = options
            .choices()
            .iter()
            .find(|option| {
                option.decision().clone()
                    == PermissionDecision::new(PermissionEffect::Allow, PermissionScope::request())
            })
            .unwrap()
            .id()
            .clone();
        harness
            .session()
            .answer_permission(PermissionAnswer {
                key: None,
                attribution: attribution(),
                execution_id: ExecutionId::new("first").unwrap(),
                id,
                option_id: allow,
            })
            .await
            .map_err(|failure| failure.into_error())
            .unwrap();
    }
    assert_eq!(running.await.unwrap().unwrap(), ExecutionOutcome::Completed);
    let answers = audit.answers.lock().unwrap().clone();
    let [left_selected, left_written, selected, written] = &answers[..] else {
        panic!(
            "expected a selected and a written record for each ask, got {}",
            answers.len()
        );
    };
    let file = outside.join("main.rs");
    let asks = [
        (
            [left_selected, left_written],
            "external_directory",
            serde_json::json!({"filepath": file, "parentDir": outside}),
        ),
        (
            [selected, written],
            "edit",
            serde_json::json!({"filepath": file, "diff": "+fn main() {}"}),
        ),
    ];
    for ([selected, written], name, arguments) in asks {
        assert_eq!(selected.delivery(), &PermissionAnswerDelivery::Selected);
        assert_eq!(written.delivery(), &PermissionAnswerDelivery::Written);
        for answer in [selected, written] {
            assert_eq!(answer.session_id(), &session_id);
            let resolution = answer.resolution();
            assert_eq!(resolution.session_id(), &session_id);
            assert_eq!(resolution.input().name, name);
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&resolution.input().arguments_json)
                    .unwrap(),
                arguments
            );
            assert_eq!(
                resolution.attribution().actor(),
                attribution().actor(),
                "the record credits somebody other than the actor that answered"
            );
        }
    }
    harness.close().await;
}

/// Opencode volunteers its command list the instant `session/new` is answered,
/// before Nessa has configured anything, and the session has to survive it.
///
/// It arrives in the startup window, where the runtime is still reading frames
/// against a session it may not have admitted yet and refusing execution output
/// that has no prompt behind it. An advisory update mistaken for either of
/// those fails `open()` outright, so the agent never starts at all — which is
/// why this is worth a test of its own even though the handler now sends it in
/// every mode.
#[tokio::test]
async fn the_command_list_opencode_volunteers_at_startup_does_not_stop_the_session() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = test_opencode_binding("startup-update-before-session-response", 16);
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    let running = start(&opened, "first").await;
    let ExecutionUpdate::Message { .. } = next(&mut opened).await else {
        panic!("expected the echoed message");
    };
    assert_eq!(running.await.unwrap().unwrap(), ExecutionOutcome::Completed);
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn spec_hostrt_021_unaudited_above_tested_never_opens() {
    let _process_slot = process_test_slot().await;
    let (root, binding) = opened_with(
        checked_program(PathBuf::from("/usr/bin/python3"), Arc::new(AboveTested)),
        Arc::new(RecordingAudit {
            reject_untested: true,
            ..RecordingAudit::default()
        }),
    );
    let refused = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .err()
        .expect("an open whose untested-version record was not written never opens");
    assert!(
        matches!(refused.cause(), AgentError::AuditFailure),
        "{refused:?}"
    );
    never_opened(&root);
}

struct TurnGate {
    program: ExecutableUseSnapshot,
    listed: Arc<std::sync::atomic::AtomicBool>,
    refused_at: Option<GateCheck>,
}

#[derive(Clone, Copy, Debug)]
enum GateCheck {
    Admission,
    Session,
}

impl ExecutableUse for TurnGate {
    fn executable(&self) -> &std::path::Path {
        self.program.executable()
    }

    fn admit(&self) -> Result<Box<dyn ExecutableUseGuard>, ExecutableUseAdmissionFailure> {
        if matches!(self.refused_at, Some(GateCheck::Admission)) {
            return Err(ExecutableUseAdmissionFailure::without_owner(
                ExecutableUseError::agent_unavailable(),
            ));
        }
        self.program.admit()
    }

    fn check_session(&self) -> Result<(), ExecutableUseError> {
        if matches!(self.refused_at, Some(GateCheck::Session)) {
            return Err(ExecutableUseError::agent_unavailable());
        }
        self.program.check_session()
    }

    fn offered(&self) -> bool {
        self.listed.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn check_turn(&self) -> Result<(), ExecutableUseError> {
        if self.listed.load(std::sync::atomic::Ordering::SeqCst) {
            Ok(())
        } else {
            Err(ExecutableUseError::agent_unavailable())
        }
    }
}

#[tokio::test]
async fn spec_agent_031_a_warm_session_sends_no_prompt_once_its_agent_is_unlisted() {
    let _process_slot = process_test_slot().await;
    let (root, mut config, model) = opencode_configuration("echo", 16);
    let listed = Arc::new(std::sync::atomic::AtomicBool::new(true));
    config.executable = ExecutableUseSnapshot::new(
        config.executable.executable().to_owned(),
        Arc::new(TurnGate {
            program: config.executable.clone(),
            listed: listed.clone(),
            refused_at: None,
        }),
    )
    .unwrap();
    let binding = AcpBinding::<Opencode>::new(
        config,
        &model,
        TokenLimits::new(900, 100).unwrap(),
        Arc::new(RecordingAudit::default()),
    )
    .unwrap()
    .with_state_directory(root.path().join("opencode-state"));
    let mut opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .unwrap();
    assert_eq!(
        opened
            .session
            .execute(prompt("first"), Arc::new(|| Ok(())))
            .await
            .into_result()
            .unwrap(),
        ExecutionOutcome::Completed
    );
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Message(MessageChunk::text("first"))
    );
    assert_eq!(
        next(&mut opened).await,
        ExecutionUpdate::Finished(ExecutionOutcome::Completed)
    );
    assert!(AgentProvider::offered(&binding));
    listed.store(false, std::sync::atomic::Ordering::SeqCst);
    assert!(!AgentProvider::offered(&binding));
    let refused = opened
        .session
        .execute(prompt("second"), Arc::new(|| Ok(())))
        .await
        .into_result();
    assert_eq!(refused, Err(AgentError::AgentUnavailable));
    assert!(
        timeout(Duration::from_millis(300), opened.events.next())
            .await
            .is_err(),
        "the agent answered a prompt it was never sent"
    );
    opened
        .session
        .shutdown(SessionCloseRequest::Explicit(close_action()))
        .await
        .into_result()
        .unwrap();
    assert_gone(&root, "pid");
}

#[tokio::test]
async fn spec_agent_031_an_unlisted_agent_opens_no_session_whichever_check_notices() {
    for check in [GateCheck::Admission, GateCheck::Session] {
        let _process_slot = process_test_slot().await;
        let (root, mut config, model) = opencode_configuration("echo", 16);
        config.executable = ExecutableUseSnapshot::new(
            config.executable.executable().to_owned(),
            Arc::new(TurnGate {
                program: config.executable.clone(),
                listed: Arc::new(std::sync::atomic::AtomicBool::new(true)),
                refused_at: Some(check),
            }),
        )
        .unwrap();
        let binding = AcpBinding::<Opencode>::new(
            config,
            &model,
            TokenLimits::new(900, 100).unwrap(),
            Arc::new(RecordingAudit::default()),
        )
        .unwrap()
        .with_state_directory(root.path().join("opencode-state"));
        let refused = binding
            .open(ProviderOpenRequest::without_startup_control(None))
            .await
            .err()
            .expect("an unlisted agent opens no session");
        assert!(
            matches!(refused.cause(), AgentError::AgentUnavailable),
            "{check:?}: {refused:?}"
        );
    }
}

async fn open_logged(mode: &str) -> (Result<(), String>, String) {
    let captured = CapturedLog::default();
    let _logging = captured.install();
    let (_root, binding) = test_opencode_binding(mode, 16);
    let opened = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .map(|_| ())
        .map_err(|error| format!("{error:?}"));
    (opened, captured.text())
}

#[tokio::test(flavor = "current_thread")]
async fn spec_hostrt_043_an_agent_that_dies_at_start_leaves_its_stderr_in_the_log() {
    let _process_slot = process_test_slot().await;
    let (opened, log) = open_logged("dies-at-start").await;
    assert!(opened.is_err());
    let line = log
        .lines()
        .find(|line| line.contains("agent failed before it answered initialize"))
        .unwrap_or_else(|| panic!("no failed start logged: {log}"));
    assert!(
        line.contains("sandbox: nested sandbox refused under $HOME"),
        "{line}"
    );
    assert!(!line.contains("caller-home"), "{line}");
    assert!(line.contains("exit status: 3"), "{line}");
}

#[tokio::test(flavor = "current_thread")]
async fn spec_hostrt_044_an_agent_that_dies_at_start_fails_with_its_exit_code() {
    let _process_slot = process_test_slot().await;
    let (_root, binding) = test_opencode_binding("dies-at-start", 16);
    let refused = binding
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .err()
        .expect("an agent that exits at start opens no session");
    assert_eq!(
        refused.cause(),
        &AgentError::AgentExited(AgentExit {
            code: Some(3),
            signal: None
        }),
        "{refused:?}"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn spec_hostrt_043_an_agent_that_starts_logs_nothing_of_its_stderr() {
    let _process_slot = process_test_slot().await;
    let (opened, log) = open_logged("talks-on-stderr").await;
    opened.expect("an agent that writes to stderr and answers still opens");
    assert!(!log.contains("starting under"), "{log}");
    assert!(
        !log.contains("agent failed before it answered initialize"),
        "{log}"
    );
}
