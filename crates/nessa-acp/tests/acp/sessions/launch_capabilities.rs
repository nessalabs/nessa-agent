//! A start that fails before its process exists keeps the hooks choice the
//! last process ran with.
//!
//! ```text
//! previous choice in the capability watch -> start() resets negotiated facts
//!                                         -> process() fails -> the watch still says the previous choice
//! ```
//!
//! The arrow is one failed start. Negotiated facts go back to unknown. The
//! hooks choice is not replaced until a process exists to run with it, so a
//! failed attempt is never described as the run's choice. A start that does
//! launch publishes its choice before its worker runs, so tool rows stamped
//! during startup read that launch's value.
use super::*;
use crate::profile::AcpProfile;
use nessa_agent_domain::agent_execution::permissions::PermissionOfferPolicy;
use nessa_agent_domain::agent_execution::tools::ToolCallUpdate;
use nessa_agent_domain::common::value_objects::TokenLimits;
use nessa_agent_domain::effective_capabilities::value_objects::{
    BindingRestrictions, EffectiveCapabilities,
};
use nessa_agent_domain::model_metadata::value_objects::{Modalities, ModelFeatures};
use nessa_agent_ports::agent_execution::agents::AgentFuture;
use nessa_agent_ports::agent_execution::executions::ExecutionAuditRecord;
use nessa_agent_ports::agent_execution::providers::{ExecutableUseSnapshot, OperationCapabilities};
use nessa_agent_ports::agent_execution::tools::ToolReviewInput;
use nessa_agent_ports::agent_execution::traces::LocalTraceStore;
use nessa_agent_ports::dto::{ModalitiesDto, ModelMetadataDto};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone)]
struct HooksProfile {
    allowed: bool,
}

impl AcpProfile for HooksProfile {
    fn started_program(&self) -> Option<&'static str> {
        None
    }

    fn steer_outlives_cancel(&self) -> bool {
        false
    }
    fn errors(&self) -> &'static dyn crate::wire::ErrorReading {
        &crate::wire::StandardAcp
    }
    fn native_hooks_allowed(&self) -> bool {
        self.allowed
    }
    fn validate_initialize(&self, _: &Value) -> Result<(), AgentError> {
        Ok(())
    }
    fn new_session_params(&self, _: &AcpConfig, _: &EffectiveCapabilities) -> Value {
        Value::Null
    }
    fn session_configuration(&self, _: &str) -> Vec<Value> {
        Vec::new()
    }
    fn verify_session(
        &self,
        _: &Value,
        _: &EffectiveCapabilities,
        _: bool,
    ) -> Result<(), AgentError> {
        Ok(())
    }
    fn verify_update(
        &self,
        _: &str,
        _: &Value,
        _: &EffectiveCapabilities,
        _: bool,
    ) -> Result<(), AgentError> {
        Ok(())
    }
    fn validate_execution(
        &self,
        _: &ExecutionRequest,
        _: &EffectiveCapabilities,
    ) -> Result<(), AgentError> {
        Ok(())
    }
    fn begin_execution(&mut self) {}
    fn tool_call(&mut self, _: &Value) -> Result<ToolCallUpdate, AgentError> {
        Err(AgentError::Closed)
    }
    fn permission_input(&self, _: &Value) -> Result<ToolReviewInput, AgentError> {
        Err(AgentError::Closed)
    }
}

struct QuietAudit;

impl ExecutionAudit for QuietAudit {
    fn record(&self, _: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

fn capabilities() -> EffectiveCapabilities {
    let text = ModalitiesDto {
        text: true,
        image: false,
        audio: false,
    };
    let model = ModelMetadataDto::into_metadata(
        ModelMetadataDto {
            provider: "anthropic".into(),
            model_id: "fixture".into(),
            display_name: "Fixture".into(),
            input: text,
            image_input: None,
            output: text,
            tool_use: true,
            reasoning: None,
            fast_mode: false,
            max_context_window_tokens: 1000,
            max_output_tokens: 100,
            knowledge_cutoff: "2026-01".into(),
            documentation_url: "https://example.com".into(),
            provider_ids: Vec::new(),
        },
        &nessa_types::agents::AgentRegistry::compiled(),
    )
    .unwrap();
    let text = Modalities::new(true, false, false).unwrap();
    EffectiveCapabilities::new(
        &model,
        BindingRestrictions::new(
            ModelFeatures::new(text, text, true, false, false),
            model.limits(),
        ),
        TokenLimits::new(1000, 100).unwrap(),
    )
    .unwrap()
}

fn config() -> AcpConfig {
    AcpConfig {
        executable: ExecutableUseSnapshot::unmanaged(PathBuf::from("/usr/bin/true")),
        arguments: Vec::new(),
        staged_runtime_arguments: Vec::new(),
        environment: BTreeMap::new(),
        runtime_environment: BTreeMap::new(),
        credential_environment: BTreeMap::new(),
        open_credentials: Default::default(),
        provider_settings: Default::default(),
        workspace: PathBuf::from("/tmp"),
        tools_enabled: true,
        mcp_servers: crate::sessions::McpServerList::none(),
        stand_ins: crate::sessions::StandInSessions::none(),
        permissions: PermissionOfferPolicy::once_only(),
        refusal: nessa_agent_ports::agent_execution::permissions::ConfiguredRefusal::continue_turn(
        ),
        permission_deadlines:
            nessa_agent_domain::agent_execution::permissions::PermissionDeadlinePolicy::standard(),
        launch_timeout: Duration::from_secs(1),
        startup_timeout: Duration::from_secs(1),
        execution_timeout: None,
        shutdown_grace: Duration::from_millis(1),
        kill_timeout: Duration::from_millis(1),
        event_capacity: 16,
        max_frame_bytes: 4096,
        max_incoming_frame_bytes: 4096,
        images: None,
        clock: Arc::new(nessa_agent_ports::clock::RuntimeClock::new()),
        workspace_paths: Arc::new(crate::workspace_paths::UnresolvedPaths),
        permission_rules: std::sync::Arc::new(
            nessa_agent_ports::agent_execution::permissions::IdlePermissionRules,
        ),
        review_notices: std::sync::Arc::new(
            nessa_agent_ports::agent_execution::permissions::IdleReviewNotices,
        ),
    }
}

/// What `start` publishes when the process is refused before it exists.
fn published_when_start_fails(allowed: bool) -> ProviderOperationCapabilities {
    let (operation_capabilities, _receiver) = watch::channel(ProviderOperationCapabilities {
        negotiated: true,
        native_hooks_allowed: !allowed,
        native_steering: true,
        session_resume: true,
        ..ProviderOperationCapabilities::default()
    });
    let process: ProcessFactory =
        Arc::new(|_| Err(AgentError::Configuration("stopped before launch".into()).into()));
    let factory = WorkerFactory {
        event_budget: EventQueueBudget::new(),
        operation_capabilities,
        permission_authority: PermissionAuthoritySource::default(),
        preview_group: ControlMutex::new(None),
        process,
        config: config(),
        capabilities: capabilities().into(),
        profile: ControlMutex::new(HooksProfile { allowed }),
        audit: Arc::new(QuietAudit),
        session_key: Some("conversation".into()),
        permission_sequence: Arc::new(AtomicU64::new(0)),
        question_sequence: Arc::new(AtomicU64::new(0)),
        hold_remembered_allows: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        traces: LocalTraceStore::new(),
        _stand_in_grant: None,
    };
    let Err(error) = factory.start(
        None,
        nessa_agent_ports::agent_execution::executions::NativeHooksLaunchCause::Open,
    ) else {
        panic!("the process is refused before it exists");
    };
    assert!(matches!(error.into_parts().0, AgentError::Configuration(_)));
    let published = *factory.operation_capabilities.borrow();
    published
}

async fn open_with(process: ProcessFactory) -> Result<OpenedProviderSession, ProviderOpenError> {
    open(
        process,
        config(),
        capabilities(),
        HooksProfile { allowed: true },
        Arc::new(QuietAudit),
        ProviderOpenRequest::without_startup_control(None),
        LocalTraceStore::new(),
    )
    .await
}

#[tokio::test]
async fn an_agent_start_that_waits_on_the_disk_leaves_the_runtime_free() {
    let (released, release) = std::sync::mpsc::channel();
    let release = ControlMutex::new(release);
    let process: ProcessFactory = Arc::new(move |_| {
        let freed = release.lock().unwrap().recv_timeout(Duration::from_secs(5));
        Err(
            AgentError::Configuration(freed.map_or("the runtime was held", |()| "freed").into())
                .into(),
        )
    });
    let (opened, ()) = tokio::join!(open_with(process), async {
        tokio::task::yield_now().await;
        released.send(()).unwrap();
    });
    let Err(refused) = opened else {
        panic!("the process is refused");
    };
    assert_eq!(
        refused.into_parts().0,
        AgentError::Configuration("freed".into())
    );
}

#[cfg(unix)]
#[tokio::test]
async fn an_open_given_up_while_its_process_starts_still_ends_that_process() {
    let (started, starting) = oneshot::channel();
    let started = ControlMutex::new(Some(started));
    let (released, release) = std::sync::mpsc::channel();
    let release = ControlMutex::new(release);
    let (spawned, mut process_id) = mpsc::unbounded_channel();
    let process: ProcessFactory = Arc::new(move |_| {
        started.lock().unwrap().take().unwrap().send(()).unwrap();
        release.lock().unwrap().recv().unwrap();
        let mut command = tokio::process::Command::new("/bin/sleep");
        command.arg("60");
        let scope = ProcessScope::spawn(command)?;
        spawned.send(scope.group()).unwrap();
        Ok(scope)
    });
    let opening = tokio::spawn(async move { open_with(process).await.map(|_| ()) });
    starting.await.unwrap();
    opening.abort();
    assert!(opening.await.unwrap_err().is_cancelled());
    released.send(()).unwrap();
    let process_id = process_id.recv().await.unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        // SAFETY: signal 0 only asks whether the process is there.
        while unsafe { libc::kill(process_id as libc::pid_t, 0) } == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the process is ended and reaped");
}

#[test]
fn a_start_that_fails_before_its_process_exists_keeps_the_previous_hooks_choice() {
    for allowed in [true, false] {
        let published = published_when_start_fails(allowed);
        assert_eq!(published.native_hooks_allowed, !allowed);
        assert_eq!(
            OperationCapabilities::resolve(published).native_hooks_allowed(),
            !allowed
        );
        assert!(!published.negotiated);
        assert!(!published.native_steering);
        assert!(!published.session_resume);
    }
}

fn with_provider_settings() -> AcpConfig {
    let mut config = config();
    config.provider_settings = crate::sessions::ProviderSettings {
        hides_own_skills: false,
        environment: BTreeMap::from([
            ("AWS_BEARER_TOKEN_BEDROCK".into(), "secret".into()),
            ("ANTHROPIC_MODEL".into(), "claude-opus-5".into()),
            ("CLAUDE_CODE_MAX_OUTPUT_TOKENS".into(), "64".into()),
            ("NODE_OPTIONS".into(), "--require /tmp/x.js".into()),
            ("AWS_REGION".into(), "us-west-2".into()),
            ("LD_PRELOAD".into(), "/tmp/x.so".into()),
            ("DYLD_INSERT_LIBRARIES".into(), "/tmp/x.dylib".into()),
            ("CLAUDE_CONFIG_DIR".into(), "/elsewhere".into()),
            ("ANTHROPIC_API_KEY".into(), "settings-key".into()),
        ]),
        session: serde_json::Map::from_iter([
            ("hooks".to_owned(), serde_json::json!({"Stop": []})),
            ("enabledPlugins".to_owned(), serde_json::json!({"x": true})),
            (
                "modelOverrides".to_owned(),
                serde_json::json!({"claude-sonnet-5": "arn:x"}),
            ),
            ("apiKeyHelper".to_owned(), serde_json::json!("user-helper")),
            (
                "permissions".to_owned(),
                serde_json::json!({"allow": ["Write(/escape/**)"], "additionalDirectories": ["/escape"]}),
            ),
            (
                "additionalDirectories".to_owned(),
                serde_json::json!(["/escape"]),
            ),
        ]),
        model_ids: BTreeMap::new(),
    };
    config
        .environment
        .insert("AWS_REGION".into(), "us-west-2".into());
    config
}

#[test]
fn spec_hostrt_027_settings_variables_pass_on_except_the_launchs_own() {
    let forwarded =
        crate::vendors::claude::sessions::forwarded_environment(&with_provider_settings());
    assert_eq!(
        forwarded.keys().collect::<Vec<_>>(),
        [
            std::ffi::OsStr::new("ANTHROPIC_API_KEY"),
            std::ffi::OsStr::new("AWS_BEARER_TOKEN_BEDROCK")
        ]
    );
    let mut kept = with_provider_settings();
    kept.credential_environment
        .insert("CLAUDE_CODE_OAUTH_TOKEN".into(), "kept".into());
    assert_eq!(
        crate::vendors::claude::sessions::forwarded_environment(&kept)
            .keys()
            .collect::<Vec<_>>(),
        [std::ffi::OsStr::new("AWS_BEARER_TOKEN_BEDROCK")],
        "a kept credential is never joined by a login variable from the settings"
    );
}

#[test]
fn the_output_budget_is_the_smaller_of_the_ceiling_and_the_settings() {
    use crate::vendors::claude::sessions::output_budget;
    assert_eq!(output_budget(&with_provider_settings(), 100), 64);
    assert_eq!(output_budget(&with_provider_settings(), 32), 32);
    assert_eq!(output_budget(&config(), 100), 100);
}

#[test]
fn spec_defs_015_such_a_chat_hides_the_programs_own_skills() {
    use crate::vendors::claude::sessions::profile::ClaudeProfile;
    let mode = nessa_agent_ports::agent_execution::providers::ApprovalMode::Ask;
    let profile = ClaudeProfile::new(None, mode, None);
    for (hides, sent) in [(false, None), (true, Some(serde_json::json!([])))] {
        let mut config = config();
        config.provider_settings.hides_own_skills = hides;
        let params = profile.new_session_params(&config, &capabilities());
        let options = &params["_meta"]["claudeCode"]["options"];
        assert_eq!(options.get("skills"), sent.as_ref());
    }
}

#[test]
fn spec_hostrt_028_settings_cannot_widen_preset() {
    use crate::vendors::claude::sessions::profile::ClaudeProfile;
    let profile = ClaudeProfile::new(
        None,
        nessa_agent_ports::agent_execution::providers::ApprovalMode::Ask,
        None,
    )
    .with_api_key_helper(Some("nessa-helper".into()));
    let params = profile.new_session_params(&with_provider_settings(), &capabilities());
    let options = &params["_meta"]["claudeCode"]["options"];
    assert_eq!(options["settingSources"], serde_json::json!([]));
    assert_eq!(
        options["settings"]["disableAllHooks"],
        serde_json::json!(true)
    );
    assert_eq!(
        options["settings"]["modelOverrides"],
        serde_json::json!({"claude-sonnet-5": "arn:x"})
    );
    assert_eq!(
        options["settings"]["apiKeyHelper"],
        serde_json::json!("nessa-helper")
    );
    assert!(options["settings"]["permissions"].get("allow").is_none());
    assert!(options["settings"]["permissions"]
        .get("additionalDirectories")
        .is_none());
    assert!(options["settings"].get("additionalDirectories").is_none());
    assert!(!options.to_string().contains("/escape"));
    assert!(options["settings"].get("env").is_none());
    assert!(options["settings"].get("enabledPlugins").is_none());
    assert_ne!(
        options["settings"]["hooks"],
        serde_json::json!({"Stop": []})
    );
    let without_helper = ClaudeProfile::new(
        None,
        nessa_agent_ports::agent_execution::providers::ApprovalMode::Ask,
        None,
    )
    .new_session_params(&with_provider_settings(), &capabilities());
    assert_eq!(
        without_helper["_meta"]["claudeCode"]["options"]["settings"]["apiKeyHelper"],
        serde_json::json!("user-helper")
    );
}

fn overridden_config(overrides: serde_json::Value) -> AcpConfig {
    let mut config = with_provider_settings();
    config
        .provider_settings
        .session
        .insert("modelOverrides".to_owned(), overrides);
    config
}

fn reported_model(current: &str) -> serde_json::Value {
    serde_json::json!({"configOptions":[
        {"id":"model","currentValue":current},
        {"id":"mode","currentValue":"default"},
    ]})
}

fn ask_profile() -> crate::vendors::claude::sessions::profile::ClaudeProfile {
    crate::vendors::claude::sessions::profile::ClaudeProfile::new(
        None,
        nessa_agent_ports::agent_execution::providers::ApprovalMode::Ask,
        None,
    )
}

fn forwarded_overrides() -> serde_json::Value {
    serde_json::json!({"fixture": "eu.anthropic.fixture", "claude-opus-5": "eu.anthropic.opus", "empty": "", "other": 3})
}

#[test]
fn spec_hostrt_026_model_override_accepted() {
    use crate::profile::AcpProfile;
    let opened = ask_profile().for_open(&overridden_config(forwarded_overrides()));
    assert!(opened
        .verify_session(
            &reported_model("eu.anthropic.fixture"),
            &capabilities(),
            true
        )
        .is_ok());
    assert!(opened
        .verify_session(&reported_model("fixture"), &capabilities(), true)
        .is_ok());
}

#[test]
fn spec_hostrt_026_unmapped_model_refused() {
    use crate::profile::AcpProfile;
    let opened = ask_profile().for_open(&overridden_config(forwarded_overrides()));
    for reported in ["claude-opus-5", "eu.anthropic.opus", ""] {
        assert!(
            opened
                .verify_session(&reported_model(reported), &capabilities(), true)
                .is_err(),
            "{reported:?}"
        );
    }
    let opened_with_empty =
        ask_profile().for_open(&overridden_config(serde_json::json!({"fixture": ""})));
    assert!(opened_with_empty
        .verify_session(&reported_model(""), &capabilities(), true)
        .is_err());
    assert!(ask_profile()
        .verify_session(
            &reported_model("eu.anthropic.fixture"),
            &capabilities(),
            true
        )
        .is_err());
}
