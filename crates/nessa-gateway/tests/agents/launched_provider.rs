use super::*;
use crate::agents::application::AgentCredential;
use nessa_sdk::{
    application::agent_execution::{executions::ExecutionAudit, providers::NativeHooksSwitch},
    domain::{
        agent_execution::prompts::SystemPrompt, common::value_objects::TokenLimits,
        model_metadata::entities::ModelMetadata,
    },
    infrastructure::acp::{
        sessions::AcpConfig,
        vendors::{bind, AcpProgram, BindingRequest},
    },
};
use nessa_sdk::{
    application::{
        agent_execution::providers::ExecutableUseSnapshot,
        dto::{ModalitiesDto, ModelMetadataDto, ReasoningDto},
    },
    domain::agent_execution::{
        permissions::PermissionOfferPolicy,
        prompts::{PromptContribution, PromptSource, PromptSourceKind},
    },
    infrastructure::clock::RuntimeClock,
};
use nessa_types::agents::launch::AdmitAll;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Mutex,
    },
};
use tokio::sync::oneshot;

struct Credentials(Result<Option<(AgentCredentialKind, Vec<u8>)>, AgentCredentialFailure>);

impl AgentCredentialSource for Credentials {
    fn read(&self, _: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        match &self.0 {
            Ok(Some((kind, secret))) => AgentCredential::new(*kind, secret.clone())
                .map(Some)
                .map_err(|_| AgentCredentialFailure::Invalid),
            Ok(None) => Ok(None),
            Err(failure) => Err(*failure),
        }
    }
}

struct BlockingCredentials {
    entered: Mutex<Option<oneshot::Sender<()>>>,
    release: Mutex<mpsc::Receiver<()>>,
}

impl AgentCredentialSource for BlockingCredentials {
    fn read(&self, _: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        if let Some(entered) = self.entered.lock().unwrap().take() {
            let _ = entered.send(());
        }
        let _ = self.release.lock().unwrap().recv();
        Ok(None)
    }
}

fn fixture_request(root: &Path) -> BindingRequest {
    model_request(root, "anthropic", "claude-sonnet-5")
}

fn model_request(root: &Path, provider: &str, model_id: &str) -> BindingRequest {
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadataDto::into_metadata(
        ModelMetadataDto {
            provider: provider.into(),
            model_id: model_id.into(),
            display_name: "Sonnet 5".into(),
            input: text,
            image_input: None,
            output: text,
            tool_use: true,
            reasoning: Some(ReasoningDto {
                effort_levels: vec![],
            }),
            fast_mode: false,
            max_context_window_tokens: 1_000_000,
            max_output_tokens: 32_000,
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
            provider_ids: Vec::new(),
        },
        &nessa_protocol::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    let config = AcpConfig {
        executable: ExecutableUseSnapshot::unmanaged("/bin/true".into()),
        arguments: Vec::new(),
        staged_runtime_arguments: Vec::new(),
        environment: BTreeMap::new(),
        runtime_environment: BTreeMap::new(),
        credential_environment: BTreeMap::new(),
        open_credentials: Default::default(),
        provider_settings: Default::default(),
        workspace: root.into(),
        tools_enabled: true,
        mcp_servers: nessa_sdk::infrastructure::acp::sessions::McpServerList::none(),
        stand_ins: nessa_sdk::infrastructure::acp::sessions::StandInSessions::none(),
        permissions: PermissionOfferPolicy::once_only(),
        refusal:
            nessa_sdk::application::agent_execution::permissions::ConfiguredRefusal::continue_turn(),
        permission_deadlines:
            nessa_sdk::domain::agent_execution::permissions::PermissionDeadlinePolicy::standard(),
        launch_timeout: Duration::from_secs(10),
        startup_timeout: Duration::from_secs(10),
        execution_timeout: None,
        shutdown_grace: Duration::from_secs(1),
        kill_timeout: Duration::from_secs(1),
        event_capacity: 16,
        max_frame_bytes: 8192,
        max_incoming_frame_bytes: 8192,
        images: None,
        clock: Arc::new(RuntimeClock::new()),
        workspace_paths: Arc::new(nessa_sdk::infrastructure::workspace_paths::FilesystemPaths),
        permission_rules: std::sync::Arc::new(
            nessa_sdk::application::agent_execution::permissions::IdlePermissionRules,
        ),
        review_notices: std::sync::Arc::new(
            nessa_sdk::application::agent_execution::permissions::IdleReviewNotices,
        ),
    };
    let prompt = SystemPrompt::new(vec![PromptContribution::new(
        PromptSource::new(PromptSourceKind::Core, "test").unwrap(),
        "Be concise.",
    )])
    .unwrap();
    request(
        config,
        model,
        TokenLimits::new(100_000, 32_000).unwrap(),
        Arc::new(crate::conversation_test_support::AcceptingAudit),
        prompt,
        root,
    )
}

fn request(
    config: AcpConfig,
    model: ModelMetadata,
    limits: TokenLimits,
    audit: Arc<dyn ExecutionAudit>,
    prompt: SystemPrompt,
    root: &Path,
) -> BindingRequest {
    BindingRequest {
        config,
        model,
        limits,
        audit,
        prompt: Some(prompt),
        approval_mode: ApprovalMode::Ask,
        native_hooks: NativeHooksSwitch::off(),
        state_directory: root.join("claude"),
        sign_in_folder: None,
        admission: None,
        standard: None,
    }
}

fn launched(
    request: BindingRequest,
    credentials: Arc<dyn AgentCredentialSource>,
) -> Arc<LaunchedProvider> {
    LaunchedProvider::launch(
        LaunchIdentity::default_of(AgentId::CLAUDE),
        Arc::new(AdmitAll),
        Arc::new(AcpProgram::new(AgentId::CLAUDE, request)),
        Some(credentials),
    )
    .unwrap()
    .provider
}

fn fixture_provider(
    root: &Path,
    credentials: Arc<dyn AgentCredentialSource>,
) -> Arc<LaunchedProvider> {
    launched(fixture_request(root), credentials)
}

#[tokio::test]
async fn the_credential_wrapper_reports_the_mode_it_launches() {
    let root = tempfile::tempdir().unwrap();
    let credentials: Arc<dyn AgentCredentialSource> = Arc::new(Credentials(Ok(None)));
    let mut request = fixture_request(root.path());
    request.approval_mode = ApprovalMode::Auto;
    let provider = launched(request, credentials.clone());
    assert_eq!(provider.approval_mode(), Some(ApprovalMode::Auto));
    let context = provider
        .model_change_context()
        .expect("credential wrapper publishes the native context proof");
    let traces = LocalTraceStore::new();
    let normalized = provider
        .with_model_configuration(Some(ApprovalMode::Ask), None, Some(traces.clone()))
        .unwrap();
    assert_eq!(normalized.identity(), provider.identity());
    assert_eq!(normalized.model_change_context().as_ref(), Some(&context));
    assert_eq!(normalized.approval_mode(), Some(ApprovalMode::Ask));
    assert_eq!(normalized.capabilities(), provider.capabilities());
    assert!(Arc::ptr_eq(&normalized.traces().unwrap(), &traces));

    let first = provider.current(&credentials).await.unwrap().0.provider;
    let second = provider.current(&credentials).await.unwrap().0.provider;
    assert_eq!(first.approval_mode(), Some(ApprovalMode::Auto));
    assert_eq!(second.approval_mode(), Some(ApprovalMode::Auto));
    let store = provider.traces().unwrap();
    assert!(Arc::ptr_eq(&store, &first.traces().unwrap()));
    assert!(Arc::ptr_eq(&store, &second.traces().unwrap()));
}

struct CountingCredentials {
    reads: AtomicUsize,
    failure: Option<AgentCredentialFailure>,
}
impl AgentCredentialSource for CountingCredentials {
    fn read(&self, _: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.failure.map_or(Ok(None), Err)
    }
}

#[test]
fn context_restoration_delegates_without_reading_credentials() {
    let root = tempfile::tempdir().unwrap();
    let saved = ExecutionSessionId::new("saved-native-context").unwrap();
    for failure in [None, Some(AgentCredentialFailure::Unavailable)] {
        let credentials = Arc::new(CountingCredentials {
            reads: AtomicUsize::new(0),
            failure,
        });
        let provider = fixture_provider(root.path(), credentials.clone());
        let claude = bind(AgentId::CLAUDE, fixture_request(root.path()))
            .unwrap()
            .provider;
        for admitted in [false, true] {
            assert_eq!(claude.restores_saved_context(&saved, admitted), admitted);
            assert_eq!(
                provider.restores_saved_context(&saved, admitted),
                claude.restores_saved_context(&saved, admitted)
            );
        }
        assert_eq!(credentials.reads.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn an_invalid_configuration_is_refused_before_any_credential_read() {
    let root = tempfile::tempdir().unwrap();
    let credentials = Arc::new(CountingCredentials {
        reads: AtomicUsize::new(0),
        failure: None,
    });
    let mut request = fixture_request(root.path());
    request.config.event_capacity = 0;
    assert!(matches!(
        LaunchedProvider::launch(
            LaunchIdentity::default_of(AgentId::CLAUDE),
            Arc::new(AdmitAll),
            Arc::new(AcpProgram::new(AgentId::CLAUDE, request)),
            Some(credentials.clone()),
        ),
        Err(AgentError::Configuration(_))
    ));
    assert_eq!(credentials.reads.load(Ordering::SeqCst), 0);
}

/// Reuse the SDK's local Claude ACP contract fixture rather than defining a
/// second native protocol. Its system-prompt mode checks this wrapper's
/// instructions; removing its empty record models Claude not persisting an
/// unused context. No credential or real Claude process is needed.
#[cfg(unix)]
#[tokio::test]
async fn an_unused_kept_credential_context_reopens_without_native_history() {
    use nessa_sdk::{
        application::agent_execution::{
            agents::{Agent, AttachmentRequest},
            permissions::ActionContext,
            sessions::{SessionManager, SessionStorage},
        },
        domain::agent_execution::{prompts::SystemPromptBuilder, sessions::SessionId},
        infrastructure::session_storage::{RecordStorage, RuntimeMessageCommitClock},
    };

    fn actor(request: &str) -> ActionContext {
        ActionContext::new("fixture-host", "fixture-tests", request).unwrap()
    }
    async fn attach(
        provider: Arc<LaunchedProvider>,
        storage: Arc<RecordStorage>,
        id: SessionId,
        request: &str,
    ) -> Agent {
        let manager = SessionManager::open(
            Some(id),
            storage,
            Arc::new(RuntimeMessageCommitClock::new()),
        )
        .await
        .unwrap();
        let agent = Agent::prepare(
            provider,
            manager,
            Arc::new(crate::conversation_test_support::AcceptingAudit),
        )
        .await
        .unwrap();
        let authorization = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor(request)))
            .unwrap();
        agent
            .start_attachment(authorization)
            .unwrap()
            .wait()
            .await
            .unwrap();
        agent
    }

    let root = tempfile::tempdir().unwrap();
    let credentials = Arc::new(CountingCredentials {
        reads: AtomicUsize::new(0),
        failure: None,
    });
    let template = fixture_request(root.path());
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../nessa-acp/tests/acp/contracts/fixtures/claude_acp_test_handler.py");
    assert!(fixture.is_file(), "the shared SDK ACP fixture is present");
    let mut config = template.config.clone();
    config.executable = ExecutableUseSnapshot::unmanaged("/usr/bin/python3".into());
    config.arguments = vec![fixture.into_os_string(), "system-prompt".into()];
    let prompt = SystemPromptBuilder::new()
        .text(
            PromptSource::new(PromptSourceKind::Core, "nessa/system").unwrap(),
            "Core instructions.",
        )
        .text(
            PromptSource::new(PromptSourceKind::Plugin, "reviewer").unwrap(),
            "\nPlugin instructions.",
        )
        .build()
        .unwrap();
    let provider = launched(
        request(
            config,
            template.model,
            TokenLimits::new(900, 100).unwrap(),
            template.audit,
            prompt,
            root.path(),
        ),
        credentials.clone(),
    );
    assert_eq!(credentials.reads.load(Ordering::SeqCst), 0);
    let storage_root = tempfile::tempdir().unwrap();
    let path = storage_root.path().join("sessions");
    let id = SessionId::new("credentialed-unused-context").unwrap();
    let storage = Arc::new(RecordStorage::new(&path).unwrap());
    let first = attach(provider.clone(), storage.clone(), id.clone(), "open-first").await;
    let before = first.session_manager().snapshot().await.unwrap();
    assert!(before.invocations.is_empty());
    assert_eq!(before.provider_context.admission_watermark(), Some(0));
    assert_eq!(credentials.reads.load(Ordering::SeqCst), 1);
    first.close(actor("close-first")).await.unwrap();
    drop(first);
    storage.shutdown().await.unwrap();
    std::fs::remove_file(root.path().join("saved-session")).unwrap();

    let storage = Arc::new(RecordStorage::new(&path).unwrap());
    let second = attach(provider, storage.clone(), id, "open-second").await;
    let after = second.session_manager().snapshot().await.unwrap();
    assert!(after.invocations.is_empty());
    assert_eq!(after.provider_context.admission_watermark(), Some(0));
    assert_ne!(
        after.provider_context.recorded(),
        before.provider_context.recorded()
    );
    assert!(!root.path().join("resume-observed").exists());
    assert!(!root.path().join("prompt-observed").exists());
    let native: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.path().join("saved-session")).unwrap()).unwrap();
    assert_eq!(native["history"].as_array().unwrap().len(), 0);
    assert_eq!(
        std::fs::read_to_string(root.path().join("new-session-count")).unwrap(),
        "2"
    );
    assert_eq!(credentials.reads.load(Ordering::SeqCst), 2);
    second.close(actor("close-second")).await.unwrap();
    drop(second);
    storage.shutdown().await.unwrap();
}

#[test]
fn api_keys_and_oauth_tokens_keep_their_distinct_launch_meaning() {
    for (kind, variable) in [
        (AgentCredentialKind::ApiKey, "ANTHROPIC_API_KEY"),
        (AgentCredentialKind::OAuthToken, "CLAUDE_CODE_OAUTH_TOKEN"),
    ] {
        let environment = credential_environment(
            AgentId::CLAUDE,
            BTreeMap::new(),
            &Credentials(Ok(Some((kind, b"private".to_vec())))),
        )
        .unwrap();
        assert_eq!(environment.len(), 1);
        assert_eq!(
            environment.get(&OsString::from(variable)).unwrap(),
            "private"
        );
        assert_eq!(launched_kind(AgentId::CLAUDE, &environment), Some(kind));
    }
    let none =
        credential_environment(AgentId::CLAUDE, BTreeMap::new(), &Credentials(Ok(None))).unwrap();
    assert_eq!(launched_kind(AgentId::CLAUDE, &none), None);
}

#[test]
fn absent_and_unavailable_credentials_remain_different_answers() {
    assert!(
        credential_environment(AgentId::CLAUDE, BTreeMap::new(), &Credentials(Ok(None)))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        credential_environment(
            AgentId::CLAUDE,
            BTreeMap::new(),
            &Credentials(Err(AgentCredentialFailure::Unavailable)),
        ),
        Err(AgentCredentialFailure::Unavailable)
    );
}

#[test]
fn the_source_replaces_every_inherited_claude_auth_combination() {
    let base = |variable: &str| {
        BTreeMap::from([
            (OsString::from(variable), OsString::from("inherited")),
            (OsString::from("PATH"), OsString::from("/usr/bin")),
        ])
    };
    for (inherited, kind, expected) in [
        (
            "CLAUDE_CODE_OAUTH_TOKEN",
            AgentCredentialKind::ApiKey,
            "ANTHROPIC_API_KEY",
        ),
        (
            "ANTHROPIC_API_KEY",
            AgentCredentialKind::OAuthToken,
            "CLAUDE_CODE_OAUTH_TOKEN",
        ),
    ] {
        let environment = credential_environment(
            AgentId::CLAUDE,
            base(inherited),
            &Credentials(Ok(Some((kind, b"current".to_vec())))),
        )
        .unwrap();
        assert_eq!(
            environment.get(&OsString::from(expected)).unwrap(),
            "current"
        );
        assert!(!environment.contains_key(&OsString::from(inherited)));
        assert_eq!(
            environment.get(&OsString::from("PATH")).unwrap(),
            "/usr/bin"
        );
    }

    let environment = credential_environment(
        AgentId::CLAUDE,
        BTreeMap::from([
            (
                OsString::from("ANTHROPIC_API_KEY"),
                OsString::from("inherited-key"),
            ),
            (
                OsString::from("CLAUDE_CODE_OAUTH_TOKEN"),
                OsString::from("inherited-token"),
            ),
        ]),
        &Credentials(Ok(None)),
    )
    .unwrap();
    assert!(environment.is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_blocked_credential_store_cannot_block_provider_opening() {
    let (entered_tx, entered_rx) = oneshot::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let credentials = Arc::new(BlockingCredentials {
        entered: Mutex::new(Some(entered_tx)),
        release: Mutex::new(release_rx),
    });
    let read = tokio::spawn(read_credential_environment(
        AgentId::CLAUDE,
        BTreeMap::new(),
        credentials,
        Duration::from_secs(3),
    ));
    entered_rx.await.unwrap();
    tokio::time::advance(Duration::from_secs(3)).await;

    let error = read.await.unwrap().unwrap_err();

    assert!(matches!(error.cause(), AgentError::Configuration(_)));
    release_tx.send(()).unwrap();
}

struct RecordingGate {
    admitted: Mutex<Vec<OpeningPurpose>>,
    groups: Arc<Mutex<Vec<u32>>>,
    live: Arc<AtomicUsize>,
    refuse: bool,
}

struct RecordingLease {
    groups: Arc<Mutex<Vec<u32>>>,
    live: Arc<AtomicUsize>,
}

impl OpeningLease for RecordingLease {
    fn spawned(&mut self, group: u32) -> Result<(), OpeningRefusal> {
        self.groups.lock().unwrap().push(group);
        Ok(())
    }
}

impl Drop for RecordingLease {
    fn drop(&mut self) {
        self.live.fetch_sub(1, Ordering::SeqCst);
    }
}

impl OpeningGate for RecordingGate {
    fn admit(
        &self,
        identity: &LaunchIdentity,
        purpose: OpeningPurpose,
    ) -> Result<Box<dyn OpeningLease>, OpeningRefusal> {
        assert_eq!(identity.agent, AgentId::CLAUDE);
        self.admitted.lock().unwrap().push(purpose);
        if self.refuse {
            return Err(OpeningRefusal {
                code: "account_unavailable",
            });
        }
        self.live.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(RecordingLease {
            groups: self.groups.clone(),
            live: self.live.clone(),
        }))
    }
}

fn recording_gate(refuse: bool) -> Arc<RecordingGate> {
    Arc::new(RecordingGate {
        admitted: Mutex::new(Vec::new()),
        groups: Arc::new(Mutex::new(Vec::new())),
        live: Arc::new(AtomicUsize::new(0)),
        refuse,
    })
}

fn gated_fixture(root: &Path, gate: Arc<RecordingGate>) -> Arc<LaunchedProvider> {
    let template = fixture_request(root);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../nessa-acp/tests/acp/contracts/fixtures/claude_acp_test_handler.py");
    let mut config = template.config.clone();
    config.executable = ExecutableUseSnapshot::unmanaged("/usr/bin/python3".into());
    config.arguments = vec![fixture.into_os_string(), "system-prompt".into()];
    let prompt = nessa_sdk::domain::agent_execution::prompts::SystemPromptBuilder::new()
        .text(
            PromptSource::new(PromptSourceKind::Core, "nessa/system").unwrap(),
            "Core instructions.",
        )
        .text(
            PromptSource::new(PromptSourceKind::Plugin, "reviewer").unwrap(),
            "\nPlugin instructions.",
        )
        .build()
        .unwrap();
    LaunchedProvider::launch(
        LaunchIdentity::default_of(AgentId::CLAUDE),
        gate,
        Arc::new(AcpProgram::new(
            AgentId::CLAUDE,
            request(
                config,
                template.model,
                TokenLimits::new(900, 100).unwrap(),
                template.audit,
                prompt,
                root,
            ),
        )),
        None,
    )
    .unwrap()
    .provider
}

/// docs/state/services/gateway/agent-accounts.md (`OneAdmission`): every
/// process a launch starts is admitted by the gate, held until its lease
/// recorded its group, and gives its lease back when it ends.
#[tokio::test]
async fn each_harness_process_is_admitted_and_holds_its_lease_while_it_runs() {
    use nessa_sdk::application::agent_execution::providers::ProviderOpenRequest;
    let root = tempfile::tempdir().unwrap();
    let gate = recording_gate(false);
    let provider = gated_fixture(root.path(), gate.clone());
    let opened = provider
        .open(ProviderOpenRequest::without_startup_control(None))
        .await
        .expect("an admitted harness opens");
    assert_eq!(*gate.admitted.lock().unwrap(), vec![OpeningPurpose::Turn]);
    assert_eq!(
        gate.groups.lock().unwrap().len(),
        1,
        "its group was recorded"
    );
    assert_eq!(gate.live.load(Ordering::SeqCst), 1, "held while it runs");
    drop(opened);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while gate.live.load(Ordering::SeqCst) != 0 {
        assert!(
            std::time::Instant::now() < deadline,
            "the lease goes with the process"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn a_refused_admission_starts_no_harness() {
    use nessa_sdk::application::agent_execution::providers::ProviderOpenRequest;
    let root = tempfile::tempdir().unwrap();
    let gate = recording_gate(true);
    let provider = gated_fixture(root.path(), gate.clone());
    let refused = provider
        .open(ProviderOpenRequest::without_startup_control(None))
        .await;
    assert!(refused.is_err());
    assert_eq!(*gate.admitted.lock().unwrap(), vec![OpeningPurpose::Turn]);
    assert!(gate.groups.lock().unwrap().is_empty());
    assert!(
        !root.path().join("new-session-count").exists(),
        "nothing ran"
    );
}

#[test]
fn spec_kirosi_007_recorded() {
    let key = BTreeMap::from([(OsString::from("KIRO_API_KEY"), OsString::from("k"))]);
    assert_eq!(
        keyed_kind(AgentId::KIRO, &key),
        Some(Some(AgentCredentialKind::ApiKey))
    );
    assert_eq!(keyed_kind(AgentId::KIRO, &BTreeMap::new()), Some(None));
    assert_eq!(keyed_kind(AgentId::CLAUDE, &key), None);
    assert_eq!(keyed_kind(AgentId::CODEX, &BTreeMap::new()), None);
}

#[tokio::test]
async fn spec_kirosi_007_opened() {
    let root = tempfile::tempdir().unwrap();
    let records = Arc::new(
        crate::agents::infrastructure::LaunchedAgentCredentials::new(Arc::new(
            crate::agents::application::NoCredential,
        )),
    );
    let kiro = |request: BindingRequest| {
        LaunchedProvider::launch(
            LaunchIdentity::default_of(AgentId::KIRO),
            Arc::new(AdmitAll),
            Arc::new(AcpProgram::new(AgentId::KIRO, request)),
            Some(records.clone()),
        )
        .unwrap()
        .provider
    };
    let on_login = kiro(model_request(root.path(), "kiro", "kiro_default"));
    let (_, lease) = on_login.opening(Some("login")).await.unwrap();
    assert_eq!(records.started_with("login", AgentId::KIRO), Some(None));
    drop(lease);
    assert_eq!(records.started_with("login", AgentId::KIRO), None);
    let mut keyed = model_request(root.path(), "kiro", "kiro_default");
    keyed
        .config
        .credential_environment
        .insert("KIRO_API_KEY".into(), "k".into());
    let (_, _lease) = kiro(keyed).opening(Some("key")).await.unwrap();
    assert_eq!(
        records.started_with("key", AgentId::KIRO),
        Some(Some(AgentCredentialKind::ApiKey))
    );
}

#[tokio::test]
async fn native_in_process_launch_records_a_subscription_lease_until_retired() {
    let root = tempfile::tempdir().unwrap();
    let records = Arc::new(
        crate::agents::infrastructure::LaunchedAgentCredentials::new(Arc::new(
            crate::agents::application::NoCredential,
        )),
    );
    let codex = LaunchedProvider::launch(
        LaunchIdentity::default_of(AgentId::CODEX),
        Arc::new(AdmitAll),
        Arc::new(AcpProgram::new(
            AgentId::CODEX,
            model_request(root.path(), "openai", "gpt-5.4"),
        )),
        Some(records.clone()),
    )
    .unwrap()
    .provider;
    let (_, lease) = codex.opening(Some("personal-codex")).await.unwrap();
    assert_eq!(
        records.started_with("personal-codex", AgentId::CODEX),
        Some(None)
    );
    drop(lease);
    assert_eq!(records.started_with("personal-codex", AgentId::CODEX), None);
}

struct RecordingProgram {
    program: AcpProgram,
    bound: Mutex<Vec<(CredentialEnvironment, Arc<dyn ProcessAdmission>)>>,
}

impl AgentProgram for RecordingProgram {
    fn agent(&self) -> AgentId {
        self.program.agent()
    }

    fn credentials(&self) -> &CredentialEnvironment {
        self.program.credentials()
    }

    fn bind(
        &self,
        credentials: CredentialEnvironment,
        admission: Arc<dyn ProcessAdmission>,
    ) -> Result<BoundProgram, AgentError> {
        self.bound
            .lock()
            .unwrap()
            .push((credentials.clone(), admission.clone()));
        self.program.bind(credentials, admission)
    }
}

struct RotatingCredentials(AtomicUsize);

impl AgentCredentialSource for RotatingCredentials {
    fn read(&self, _: AgentId) -> Result<Option<AgentCredential>, AgentCredentialFailure> {
        let read = self.0.fetch_add(1, Ordering::SeqCst) + 1;
        AgentCredential::new(
            AgentCredentialKind::ApiKey,
            format!("key-{read}").into_bytes(),
        )
        .map(Some)
        .map_err(|_| AgentCredentialFailure::Invalid)
    }
}

#[tokio::test]
async fn spec_program_001_each_start_binds_the_credential_it_read_and_the_gate() {
    let root = tempfile::tempdir().unwrap();
    let mut request = fixture_request(root.path());
    request.config.credential_environment =
        BTreeMap::from([("ANTHROPIC_API_KEY".into(), "composed".into())]);
    let program = Arc::new(RecordingProgram {
        program: AcpProgram::new(AgentId::CLAUDE, request),
        bound: Mutex::default(),
    });
    let gate = recording_gate(false);
    let provider = LaunchedProvider::launch(
        LaunchIdentity::default_of(AgentId::CLAUDE),
        gate.clone(),
        program.clone(),
        Some(Arc::new(RotatingCredentials(AtomicUsize::new(0)))),
    )
    .unwrap()
    .provider;
    provider.opening(None).await.unwrap();
    provider.opening(None).await.unwrap();
    provider.deleter().await.unwrap();

    let bound = program.bound.lock().unwrap();
    let keys: Vec<_> = bound
        .iter()
        .map(|(credentials, _)| credentials.clone())
        .collect();
    let key = |value: &str| BTreeMap::from([("ANTHROPIC_API_KEY".into(), value.into())]);
    assert_eq!(
        keys,
        [key("composed"), key("key-1"), key("key-2"), key("key-3")]
    );
    for (_, admission) in bound.iter() {
        drop(admission.admit(OpeningPurpose::Turn).unwrap());
    }
    assert_eq!(
        *gate.admitted.lock().unwrap(),
        vec![OpeningPurpose::Turn; bound.len()]
    );
}

#[test]
fn spec_program_001_a_program_for_another_agent_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let credentials = Arc::new(CountingCredentials {
        reads: AtomicUsize::new(0),
        failure: None,
    });
    let launched = LaunchedProvider::launch(
        LaunchIdentity::default_of(AgentId::CODEX),
        Arc::new(AdmitAll),
        Arc::new(AcpProgram::new(
            AgentId::CLAUDE,
            fixture_request(root.path()),
        )),
        Some(credentials.clone()),
    );
    assert!(matches!(launched, Err(AgentError::Configuration(_))));
    assert_eq!(credentials.reads.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn spec_program_001_discovery_reads_the_credential_and_stops_when_it_cannot() {
    let composed = || BTreeMap::from([("ANTHROPIC_API_KEY".into(), "composed".into())]);
    let rotating = Arc::new(RotatingCredentials(AtomicUsize::new(0)));
    assert_eq!(
        current_credentials(AgentId::CLAUDE, composed(), rotating).await,
        Some(BTreeMap::from([(
            "ANTHROPIC_API_KEY".into(),
            "key-1".into()
        )]))
    );
    let unreadable = Arc::new(CountingCredentials {
        reads: AtomicUsize::new(0),
        failure: Some(AgentCredentialFailure::Unavailable),
    });
    assert_eq!(
        current_credentials(AgentId::CLAUDE, composed(), unreadable.clone()).await,
        None
    );
    assert_eq!(
        current_credentials(AgentId::CODEX, composed(), unreadable.clone()).await,
        Some(composed())
    );
    assert_eq!(unreadable.reads.load(Ordering::SeqCst), 1);
}
