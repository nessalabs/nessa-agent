use super::*;

pub const TEST_FRAME_BYTES: u64 = 16 * 1024;

pub fn test_acp_binding_with_audit(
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

pub fn test_acp_binding_on_clock(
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

pub fn test_acp_configuration(mode: &str, capacity: usize) -> (TempDir, AcpConfig, ModelMetadata) {
    let root = tempfile::tempdir().unwrap();
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadataDto::into_metadata(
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
                .join("tests/acp/contracts/fixtures/claude_acp_test_handler.py")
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
        mcp_servers: crate::sessions::McpServerList::none(),
        stand_ins: crate::sessions::StandInSessions::none(),
        permissions: PermissionOfferPolicy::once_only(),
        refusal: nessa_agent_engine::agent_execution::permissions::ConfiguredRefusal::continue_turn(
        ),
        permission_deadlines:
            nessa_agent_domain::agent_execution::permissions::PermissionDeadlinePolicy::standard(),
        launch_timeout: Duration::from_secs(10),
        startup_timeout: Duration::from_secs(10),
        execution_timeout: None,
        shutdown_grace: SHUTDOWN_GRACE,
        kill_timeout: Duration::from_secs(2),
        event_capacity: capacity,
        max_frame_bytes: TEST_FRAME_BYTES as usize,
        max_incoming_frame_bytes: 8192,
        images: None,
        clock: Arc::new(nessa_agent_engine::clock::RuntimeClock::new()),
        workspace_paths: Arc::new(crate::workspace_paths::FilesystemPaths),
        permission_rules: std::sync::Arc::new(
            nessa_agent_engine::agent_execution::permissions::IdlePermissionRules,
        ),
        review_notices: std::sync::Arc::new(
            nessa_agent_engine::agent_execution::permissions::IdleReviewNotices,
        ),
    };
    (root, config, model)
}

pub fn test_acp_binding(mode: &str, capacity: usize) -> (TempDir, AcpBinding<Claude>) {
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

pub fn codex_configuration(mode: &str, capacity: usize) -> (TempDir, AcpConfig, ModelMetadata) {
    let (root, mut config, _) = test_acp_configuration(mode, capacity);
    config.arguments = vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/acp/contracts/fixtures/codex_acp_test_handler.py")
            .into_os_string(),
        mode.into(),
    ];
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadataDto::into_metadata(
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

pub fn test_codex_binding(mode: &str, capacity: usize) -> (TempDir, AcpBinding<Codex>) {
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

pub fn opencode_configuration(mode: &str, capacity: usize) -> (TempDir, AcpConfig, ModelMetadata) {
    let (root, mut config, _) = test_acp_configuration(mode, capacity);
    config.executable = recorded_program(PathBuf::from("/usr/bin/python3"), "1.19.6");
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
            .join("tests/acp/contracts/fixtures/opencode_acp_test_handler.py")
            .into_os_string(),
        mode.into(),
    ];
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadataDto::into_metadata(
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

pub fn test_opencode_binding(mode: &str, capacity: usize) -> (TempDir, AcpBinding<Opencode>) {
    test_opencode_binding_with_audit(mode, capacity, Arc::new(RecordingAudit::default()))
}

pub fn test_opencode_binding_with_audit(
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

pub fn test_opencode_binding_on_a_model_that_takes_images(
    mode: &str,
    capacity: usize,
) -> (TempDir, AcpBinding<Opencode>) {
    test_opencode_binding_on_a_model_that_takes_images_from(mode, capacity, None)
}

pub fn test_opencode_binding_on_a_model_that_takes_images_from(
    mode: &str,
    capacity: usize,
    images: Option<Arc<dyn UserImageSource>>,
) -> (TempDir, AcpBinding<Opencode>) {
    let (root, mut config, model) = opencode_configuration(mode, capacity);
    config.images = images;
    let model = ModelMetadataDto::into_metadata(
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

pub struct UnreadImages;

impl UserImageSource for UnreadImages {
    fn read(&self, _: ImageReference) -> UserImageFuture<'_> {
        unreachable!("these tests assert on declared capability, never on a prompt")
    }
}

pub struct RecordedVersion(pub &'static str);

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

pub fn checked_program(
    executable: PathBuf,
    check: Arc<dyn ReportedVersion>,
) -> ExecutableUseSnapshot {
    ExecutableUseSnapshot::new(
        executable.clone(),
        Arc::new(CheckedUse { executable, check }),
    )
    .unwrap()
}

pub fn recorded_program(executable: PathBuf, version: &'static str) -> ExecutableUseSnapshot {
    checked_program(executable, Arc::new(RecordedVersion(version)))
}
