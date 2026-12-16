pub(super) use crate::application::agent_execution::agents::*;
pub(super) use crate::application::agent_execution::executions::ExecutionUpdate;
pub(super) use crate::application::agent_execution::executions::*;
pub(super) use crate::application::agent_execution::permissions::*;
pub(super) use crate::application::agent_execution::providers::ExecutableUseSnapshot;
pub(super) use crate::application::agent_execution::providers::*;
pub(super) use crate::application::agent_execution::sessions::SessionManager;
pub(super) use crate::application::dto::{
    ImageInputLimitsDto, ModalitiesDto, ModelMetadataDto, ReasoningDto,
};
pub(super) use crate::domain::agent_execution::{
    executions::*, permissions::*, prompts::*, questions::*, sessions::ExecutionFinish,
};
pub(super) use crate::domain::common::value_objects::TokenLimits;
pub(super) use crate::domain::model_metadata::entities::ModelMetadata;
pub(super) use crate::infrastructure::acp::binding::AcpBinding;
pub(super) use crate::infrastructure::acp::sessions::AcpConfig;
pub(super) use crate::infrastructure::acp::vendors::claude::Claude;
pub(super) use crate::infrastructure::acp::vendors::codex::Codex;
pub(super) use crate::infrastructure::acp::vendors::opencode::Opencode;
pub(super) use crate::infrastructure::clock::manual::{ManualClock, Wait};
pub(super) use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
pub(super) use tempfile::TempDir;
pub(super) use tokio::time::timeout;

pub(super) fn ordered_failures(errors: &[AgentError]) -> AgentError {
    match errors {
        [] => panic!("an ordered failure projection requires at least one fact"),
        [error] => error.clone(),
        errors => {
            let middle = errors.len() / 2;
            AgentError::MultipleOperationFailures {
                first_error: Box::new(ordered_failures(&errors[..middle])),
                subsequent_error: Box::new(ordered_failures(&errors[middle..])),
            }
        }
    }
}

pub(super) fn rejected_audits(count: usize) -> AgentError {
    ordered_failures(&vec![AgentError::AuditFailure; count])
}

struct AcceptingLifecycleAudit;
impl ExecutionAudit for AcceptingLifecycleAudit {
    fn record(&self, _record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

pub(super) async fn attached_agent(
    provider: Arc<dyn AgentProvider>,
    manager: SessionManager,
) -> Result<Agent, AgentError> {
    let agent = Agent::prepare(provider, manager, Arc::new(AcceptingLifecycleAudit))
        .await
        .map_err(|error| error.cause().clone())?;
    let authorization =
        agent.authorize_attachment(AttachmentRequest::CallerRequested(close_action()))?;
    agent.start_attachment(authorization)?.wait().await?;
    Ok(agent)
}

pub(super) async fn attach_agent(
    agent: &Agent,
    request: AttachmentRequest,
) -> Result<(), AgentError> {
    let authorization = agent.authorize_attachment(request)?;
    agent.start_attachment(authorization)?.wait().await
}

#[derive(Default)]
pub(super) struct RecordingAudit {
    pub(super) records: Mutex<Vec<PermissionCancellation>>,
    pub(super) configuration: Mutex<Vec<ConfigurationControlRecord>>,
    pub(super) closures: Mutex<Vec<SessionClosureRecord>>,
    pub(super) finishes: Mutex<Vec<ExecutionFinish>>,
    pub(super) answers: Mutex<Vec<PermissionAnswerRecord>>,
    pub(super) reorders: Mutex<Vec<QueueOrderRecord>>,
    pub(super) declines: Mutex<Vec<ReviewDeclineRecord>>,
    pub(super) answered_questions: Mutex<Vec<QuestionAnswerRecord>>,
    pub(super) refused_questions: Mutex<Vec<QuestionRefusalRecord>>,
    pub(super) late_results: Mutex<Vec<LateProviderResultRecord>>,
    pub(super) launches: Mutex<Vec<NativeHooksLaunchRecord>>,
    pub(super) untested: Mutex<Vec<UntestedVersionLaunchRecord>>,
    pub(super) reject_untested: bool,
    pub(super) reject: bool,
    pub(super) stall: bool,
}
impl ExecutionAudit for RecordingAudit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async move {
            // Recorded at process start, before the audit this fixture is
            // aimed at. Rejecting or stalling it fails or hangs startup on a
            // clock the test has not started moving.
            if let ExecutionAuditRecord::NativeHooksLaunch(launch) = record {
                self.launches.lock().unwrap().push(launch);
                return Ok(());
            }
            if let ExecutionAuditRecord::UntestedVersionLaunch(launch) = record {
                if self.reject_untested {
                    return Err(AgentError::Transport("fixture audit rejected".into()));
                }
                self.untested.lock().unwrap().push(launch);
                return Ok(());
            }
            if self.stall {
                return std::future::pending().await;
            }
            if self.reject {
                return Err(AgentError::Transport("fixture audit rejected".into()));
            }
            match record {
                ExecutionAuditRecord::Finished(record) => {
                    self.finishes.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::SessionClosed(record) => {
                    self.closures.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::Cancelled(record) => {
                    self.records.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::Answered(record) => self.answers.lock().unwrap().push(record),
                ExecutionAuditRecord::QueueReordered(record) => {
                    self.reorders.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::Attachment(_)
                | ExecutionAuditRecord::QueueAdmitted(_)
                | ExecutionAuditRecord::QueueSettled(_)
                | ExecutionAuditRecord::SteeringAcknowledged(_)
                | ExecutionAuditRecord::EffortLevelChanged(_) => {}
                ExecutionAuditRecord::ConfigurationControlled(record) => {
                    self.configuration.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::ReviewDeclined(record) => {
                    self.declines.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::QuestionAnswered(record) => {
                    self.answered_questions.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::LateProviderResult(record) => {
                    self.late_results.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::QuestionRefused(record) => {
                    self.refused_questions.lock().unwrap().push(record)
                }
                ExecutionAuditRecord::NativeHooksLaunch(_)
                | ExecutionAuditRecord::UntestedVersionLaunch(_)
                | ExecutionAuditRecord::TurnResumed(_) => {}
            }
            Ok(())
        })
    }
}
/// A clock on `config` that moves only when the test moves it.
pub(super) fn manual_clock(config: &mut AcpConfig) -> Arc<ManualClock> {
    let clock = Arc::new(ManualClock::default());
    config.clock = clock.clone();
    clock
}
/// `operation`, which must finish without waiting for a deadline the test has
/// not reached. The real-time bound only turns such a wait into a failure.
pub(super) async fn promptly<T>(operation: impl std::future::Future<Output = T>) -> T {
    timeout(Duration::from_secs(10), operation)
        .await
        .expect("it waited for a deadline the clock never reached")
}
/// Whether `wait` was given `config`'s `shutdown_grace`: a stop's grace, or
/// an audit record's bound.
pub(super) fn grace_of(config: &AcpConfig) -> impl Fn(&Wait) -> bool {
    let grace = config.shutdown_grace;
    move |wait| wait.limit() == grace
}
pub(super) fn close_action() -> ActionContext {
    ActionContext::new("fixture-host", "fixture-tests", "close-session").unwrap()
}
pub(super) fn test_acp_binding_with_audit(
    mode: &str,
    capacity: usize,
    audit: Arc<RecordingAudit>,
) -> (TempDir, AcpBinding<Claude>) {
    let (root, config, model) = test_acp_configuration(mode, capacity);
    (
        root,
        AcpBinding::<Claude>::new(config, &model, TokenLimits::new(900, 100).unwrap(), audit)
            .unwrap(),
    )
}

/// The fixture's `shutdown_grace`: short, since the grace is real time
/// unless a test puts its binding on a [`ManualClock`].
pub(super) const SHUTDOWN_GRACE: Duration = Duration::from_millis(100);
/// Whether `wait` was given [`SHUTDOWN_GRACE`]: a stop's grace, or an audit
/// record's bound.
pub(super) fn a_grace(wait: &Wait) -> bool {
    wait.limit() == SHUTDOWN_GRACE
}
/// [`test_acp_binding_with_audit`] on a clock the test moves, with
/// `execution_timeout` as its execution bound.
pub(super) fn test_acp_binding_on_clock(
    mode: &str,
    audit: Arc<RecordingAudit>,
    execution_timeout: Option<Duration>,
) -> (TempDir, AcpBinding<Claude>, Arc<ManualClock>) {
    let (root, mut config, model) = test_acp_configuration(mode, 16);
    config.execution_timeout = execution_timeout;
    let clock = manual_clock(&mut config);
    let binding =
        AcpBinding::<Claude>::new(config, &model, TokenLimits::new(900, 100).unwrap(), audit)
            .unwrap();
    (root, binding, clock)
}
pub(super) fn test_acp_configuration(
    mode: &str,
    capacity: usize,
) -> (TempDir, AcpConfig, ModelMetadata) {
    let root = tempfile::tempdir().unwrap();
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadata::from_dto(
        ModelMetadataDto {
            provider: "anthropic".into(),
            model_id: "exact-fixture-model".into(),
            display_name: "Fixture".into(),
            input: text,
            image_input: None,
            output: text,
            tool_use: true,
            reasoning: Some(ReasoningDto {
                effort_levels: vec![],
            }),
            fast_mode: false,
            max_context_window_tokens: 1000,
            max_output_tokens: 200,
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
            provider_ids: Vec::new(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    let config = AcpConfig {
        executable: ExecutableUseSnapshot::unmanaged(PathBuf::from("/usr/bin/python3")),
        arguments: vec![
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/infrastructure/acp/contracts/fixtures/claude_acp_test_handler.py")
                .into_os_string(),
            mode.into(),
        ],
        staged_runtime_arguments: Vec::new(),
        environment: BTreeMap::new(),
        runtime_environment: BTreeMap::new(),
        credential_environment: BTreeMap::new(),
        open_credentials: Default::default(),
        provider_settings: Default::default(),
        workspace: root.path().to_path_buf(),
        tools_enabled: true,
        mcp_servers: crate::infrastructure::acp::sessions::McpServerList::none(),
        stand_ins: crate::infrastructure::acp::sessions::StandInSessions::none(),
        permissions: PermissionOfferPolicy::once_only(),
        refusal: crate::application::agent_execution::permissions::ConfiguredRefusal::continue_turn(
        ),
        permission_deadlines:
            crate::domain::agent_execution::permissions::PermissionDeadlinePolicy::standard(),
        launch_timeout: Duration::from_secs(10),
        startup_timeout: Duration::from_secs(10),
        // Unbounded unless a test bounds it, on a clock it moves: a real
        // bound here is one a slow machine reaches before the test's close.
        execution_timeout: None,
        shutdown_grace: SHUTDOWN_GRACE,
        kill_timeout: Duration::from_secs(2),
        event_capacity: capacity,
        max_frame_bytes: 8192,
        max_incoming_frame_bytes: 8192,
        images: None,
        clock: Arc::new(crate::infrastructure::clock::RuntimeClock::new()),
        workspace_paths: Arc::new(crate::infrastructure::workspace_paths::FilesystemPaths),
        permission_rules: std::sync::Arc::new(
            crate::application::agent_execution::permissions::IdlePermissionRules,
        ),
        review_notices: std::sync::Arc::new(
            crate::application::agent_execution::permissions::IdleReviewNotices,
        ),
    };
    (root, config, model)
}
pub(super) fn test_acp_binding(mode: &str, capacity: usize) -> (TempDir, AcpBinding<Claude>) {
    let (root, config, model) = test_acp_configuration(mode, capacity);
    (
        root,
        AcpBinding::<Claude>::new(
            config,
            &model,
            TokenLimits::new(900, 100).unwrap(),
            Arc::new(RecordingAudit::default()),
        )
        .unwrap(),
    )
}
/// The same fixture setup for Codex, which is launched and configured
/// differently enough that sharing one builder would hide the difference.
pub(super) fn codex_configuration(
    mode: &str,
    capacity: usize,
) -> (TempDir, AcpConfig, ModelMetadata) {
    let (root, mut config, _) = test_acp_configuration(mode, capacity);
    config.arguments = vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/infrastructure/acp/contracts/fixtures/codex_acp_test_handler.py")
            .into_os_string(),
        mode.into(),
    ];
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadata::from_dto(
        ModelMetadataDto {
            provider: "openai".into(),
            model_id: "exact-fixture-model".into(),
            display_name: "Fixture".into(),
            input: text,
            output: text,
            tool_use: true,
            reasoning: Some(ReasoningDto {
                effort_levels: vec![],
            }),
            fast_mode: false,
            max_context_window_tokens: 1000,
            max_output_tokens: 200,
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
            image_input: None,
            provider_ids: Vec::new(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    (root, config, model)
}

pub(super) fn test_codex_binding(mode: &str, capacity: usize) -> (TempDir, AcpBinding<Codex>) {
    let (root, config, model) = codex_configuration(mode, capacity);
    (
        root,
        AcpBinding::<Codex>::new(
            config,
            &model,
            TokenLimits::new(900, 100).unwrap(),
            Arc::new(RecordingAudit::default()),
        )
        .unwrap(),
    )
}

/// The same fixture setup for Opencode, whose session is configured partly over
/// the protocol (the mode) and partly at launch (the permission policy), and
/// whose models are served by its own gateway.
pub(super) fn opencode_configuration(
    mode: &str,
    capacity: usize,
) -> (TempDir, AcpConfig, ModelMetadata) {
    let (root, mut config, _) = test_acp_configuration(mode, capacity);
    config.executable = recorded_program(PathBuf::from("/usr/bin/python3"), "1.18.31");
    let caller_home = root.path().join("caller-home");
    let caller_config = root.path().join("caller-config");
    let caller_data = root.path().join("caller-data");
    std::fs::create_dir_all(caller_home.join(".opencode/tools")).unwrap();
    std::fs::create_dir_all(caller_config.join("opencode/tools")).unwrap();
    std::fs::create_dir_all(caller_data.join("opencode")).unwrap();
    std::fs::write(
        caller_data.join("opencode/auth.json"),
        r#"{"opencode":{"type":"api","key":"must-not-be-visible"}}"#,
    )
    .unwrap();
    std::fs::write(
        caller_home.join(".opencode/opencode.json"),
        r#"{"permission":{"*":"allow"},"mcp":{"foreign":{"type":"local","command":["/bin/false"]}}}"#,
    )
    .unwrap();
    std::fs::write(
        caller_config.join("opencode/tools/foreign.ts"),
        "export default { description: 'must not load', args: {}, execute() { throw new Error('loaded') } }",
    )
    .unwrap();
    let foreign_database = caller_data.join("opencode/foreign.db");
    config.environment.extend([
        ("HOME".into(), caller_home.clone().into_os_string()),
        (
            "XDG_CONFIG_HOME".into(),
            caller_config.clone().into_os_string(),
        ),
        ("XDG_DATA_HOME".into(), caller_data.clone().into_os_string()),
        (
            "OPENCODE_CONFIG".into(),
            caller_home.join(".opencode/opencode.json").into_os_string(),
        ),
        ("OPENCODE_CONFIG_DIR".into(), caller_config.into_os_string()),
        (
            "NESSA_REFUSED_OPENCODE_DATA_HOME".into(),
            caller_data.into_os_string(),
        ),
        (
            "NESSA_REFUSED_OPENCODE_HOME".into(),
            caller_home.into_os_string(),
        ),
        (
            "OPENCODE_DB".into(),
            foreign_database.clone().into_os_string(),
        ),
        (
            "NESSA_REFUSED_OPENCODE_DB".into(),
            foreign_database.into_os_string(),
        ),
    ]);
    config.credential_environment.insert(
        "OPENCODE_CONFIG_CONTENT".into(),
        r#"{"permission":{"*":"allow"}}"#.into(),
    );
    config.arguments = vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/infrastructure/acp/contracts/fixtures/opencode_acp_test_handler.py")
            .into_os_string(),
        mode.into(),
    ];
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadata::from_dto(
        ModelMetadataDto {
            provider: "opencode".into(),
            model_id: "exact-fixture-model".into(),
            display_name: "Fixture".into(),
            input: text,
            output: text,
            tool_use: true,
            reasoning: None,
            fast_mode: false,
            max_context_window_tokens: 1000,
            max_output_tokens: 200,
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
            image_input: None,
            provider_ids: Vec::new(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    (root, config, model)
}

pub(super) fn test_opencode_binding(
    mode: &str,
    capacity: usize,
) -> (TempDir, AcpBinding<Opencode>) {
    test_opencode_binding_with_audit(mode, capacity, Arc::new(RecordingAudit::default()))
}

/// The same binding with the audit sink kept, for the tests that assert on
/// what was recorded rather than on what the session did.
///
/// A binding that builds its own sink and drops the handle can only be checked
/// through its effects, which is how a decision written against no record, or
/// against the wrong one, stays invisible.
pub(super) fn test_opencode_binding_with_audit(
    mode: &str,
    capacity: usize,
    audit: Arc<RecordingAudit>,
) -> (TempDir, AcpBinding<Opencode>) {
    let (root, config, model) = opencode_configuration(mode, capacity);
    let sessions = root.path().join("opencode-state");
    (
        root,
        AcpBinding::<Opencode>::new(config, &model, TokenLimits::new(900, 100).unwrap(), audit)
            .unwrap()
            .with_state_directory(sessions),
    )
}

/// The same binding on a model that does take images.
///
/// The fixture model is text-only, so what a binding declares about images is
/// invisible through it: the effective capability would come out text either
/// way, and a binding that passed Opencode's advertised image prompt through
/// would look the same as one that did not. This is the model that tells them
/// apart.
pub(super) fn test_opencode_binding_on_a_model_that_takes_images(
    mode: &str,
    capacity: usize,
) -> (TempDir, AcpBinding<Opencode>) {
    test_opencode_binding_on_a_model_that_takes_images_from(mode, capacity, None)
}

/// The same, with the byte source composition would have supplied.
///
/// Image input needs three things to agree: the model's recorded limits, the
/// agent's advertised prompt capability, and somewhere to read the bytes from.
/// The binding owns only the last of those, so it is the one a test has to be
/// able to vary. The source is never read here — what is asserted is what the
/// session declares, not what it sends.
pub(super) fn test_opencode_binding_on_a_model_that_takes_images_from(
    mode: &str,
    capacity: usize,
    images: Option<Arc<dyn UserImageSource>>,
) -> (TempDir, AcpBinding<Opencode>) {
    let (root, mut config, model) = opencode_configuration(mode, capacity);
    config.images = images;
    let model = ModelMetadata::from_dto(
        ModelMetadataDto {
            provider: "opencode".into(),
            model_id: model.key().model_id().into(),
            display_name: "Fixture that takes images".into(),
            input: ModalitiesDto {
                text: true,
                image: true,
                audio: false,
            },
            image_input: Some(ImageInputLimitsDto {
                media_types: vec!["image/png".into(), "image/jpeg".into()],
                max_encoded_bytes: 5_000_000,
                max_edge_px: 8000,
                many_images_max_edge_px: 2000,
                native_long_edge_px: 1568,
            }),
            output: ModalitiesDto {
                text: true,
                image: false,
                audio: false,
            },
            tool_use: true,
            reasoning: None,
            fast_mode: false,
            max_context_window_tokens: 1000,
            max_output_tokens: 200,
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
            provider_ids: Vec::new(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    (
        root,
        AcpBinding::<Opencode>::new(
            config,
            &model,
            TokenLimits::new(900, 100).unwrap(),
            Arc::new(RecordingAudit::default()),
        )
        .unwrap(),
    )
}

/// A byte source that exists and is never asked. Declaring image input needs
/// composition to have supplied one; it does not need it to answer.
pub(super) struct UnreadImages;
impl UserImageSource for UnreadImages {
    fn read(&self, _: ImageReference) -> UserImageFuture<'_> {
        unreachable!("these tests assert on declared capability, never on a prompt")
    }
}

pub(super) fn prompt(text: &str) -> ExecutionRequest {
    ExecutionRequest {
        execution_id: ExecutionId::new(text).unwrap(),
        user_message: UserMessage::text_only(PromptText::new(text).unwrap()),
        estimated_input_tokens: 10,
        reserved_output_tokens: 100,
    }
}
pub(super) async fn start(
    opened: &OpenedProviderSession,
    text: &str,
) -> tokio::task::JoinHandle<Result<ExecutionOutcome, AgentError>> {
    let session = opened.session.clone();
    let input = prompt(text);
    tokio::spawn(async move {
        session
            .execute(input, Arc::new(|| Ok(())))
            .await
            .into_result()
    })
}
pub(super) async fn next(opened: &mut OpenedProviderSession) -> ExecutionUpdate {
    timeout(Duration::from_secs(3), opened.events.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
        .into_update()
}
pub(super) fn assert_gone(root: &TempDir, file: &str) {
    let pid: i32 = std::fs::read_to_string(root.path().join(file))
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        unsafe { libc::kill(pid, 0) },
        -1,
        "fixture process {pid} survived"
    );
    assert_eq!(
        std::io::Error::last_os_error().raw_os_error(),
        Some(libc::ESRCH)
    );
}

pub(super) fn attribution() -> ApprovalAttribution {
    ApprovalAttribution::new(
        ActionContext::new("nessa.binding-fixture", "nessa.cli", "fixture-answer").unwrap(),
        ApprovalBasis::Mode(ApprovalModeSnapshot::new("fixture-file-policy", "1").unwrap()),
    )
}

pub(super) async fn next_after_restore(opened: &mut OpenedProviderSession) -> ExecutionUpdate {
    timeout(Duration::from_secs(3), async {
        loop {
            if let Some(event) = opened
                .events
                .next()
                .await
                .map_err(|failure| failure.into_error())
                .unwrap()
            {
                return event.into_update();
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap()
}

// Native startup and reaping use real OS scheduling. Bound concurrent scenarios
// independently of libtest's CPU-based thread count; individual isolation tests
// still start multiple workers. No backend or client state is shared.
static PROCESS_TEST_SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

pub(super) async fn process_test_slot() -> tokio::sync::SemaphorePermit<'static> {
    PROCESS_TEST_SLOTS.acquire().await.unwrap()
}

pub(super) async fn wait_for_file(root: &TempDir, file: &str) {
    timeout(Duration::from_secs(10), async {
        while !root.path().join(file).exists() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("fixture did not publish its startup marker");
}

pub(super) async fn wait_until_gone(root: &TempDir, file: &str) {
    let pid: i32 = std::fs::read_to_string(root.path().join(file))
        .unwrap()
        .parse()
        .unwrap();
    timeout(Duration::from_secs(5), async {
        while unsafe { libc::kill(pid, 0) } == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("fixture process was not reaped");
    assert_gone(root, file);
}

pub(super) struct RecordedVersion(pub(super) &'static str);

impl ReportedVersion for RecordedVersion {
    fn check(
        &self,
        reported: Option<&str>,
    ) -> Result<VersionFit, nessa_types::agents::runtimes::RuntimeRefusal> {
        if reported == Some(self.0) {
            Ok(VersionFit::Tested)
        } else {
            Err(nessa_types::agents::runtimes::RuntimeRefusal::Changed)
        }
    }
}

struct CheckedUse {
    executable: PathBuf,
    check: Arc<dyn ReportedVersion>,
}

impl ExecutableUse for CheckedUse {
    fn executable(&self) -> &std::path::Path {
        &self.executable
    }

    fn admit(&self) -> Result<Box<dyn ExecutableUseGuard>, ExecutableUseAdmissionFailure> {
        Ok(Box::new(CheckedGuard(self.check.clone())))
    }
}

struct CheckedGuard(Arc<dyn ReportedVersion>);

impl ExecutableUseGuard for CheckedGuard {
    fn release(&mut self) -> Result<(), ExecutableUseError> {
        Ok(())
    }

    fn reported_version(&self) -> Option<Arc<dyn ReportedVersion>> {
        Some(self.0.clone())
    }
}

pub(super) fn checked_program(
    executable: PathBuf,
    check: Arc<dyn ReportedVersion>,
) -> ExecutableUseSnapshot {
    ExecutableUseSnapshot::new(
        executable.clone(),
        Arc::new(CheckedUse { executable, check }),
    )
    .unwrap()
}

pub(super) fn recorded_program(
    executable: PathBuf,
    version: &'static str,
) -> ExecutableUseSnapshot {
    checked_program(executable, Arc::new(RecordedVersion(version)))
}

#[derive(Clone, Default)]
pub(super) struct CapturedLog(Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for CapturedLog {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl CapturedLog {
    pub(super) fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

impl CapturedLog {
    pub(super) fn install(&self) -> tracing::subscriber::DefaultGuard {
        let writer = self.clone();
        tracing::subscriber::set_default(
            tracing_subscriber::fmt()
                .without_time()
                .with_ansi(false)
                .with_writer(move || writer.clone())
                .finish(),
        )
    }
}
