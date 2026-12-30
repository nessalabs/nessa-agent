use super::support::*;
use crate::vendors::{bind, AcpProgram, BindingRequest};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_domain::model_metadata::value_objects::ModelProvider;
use nessa_agent_engine::agent_execution::hooks::{
    HookError, InvocationHook, InvocationObservationWindow, ProposedToolCall, ToolVerdict,
};
use nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock;
use nessa_agent_launch::vendors::adapter_versions;
use nessa_agent_ports::agent_execution::providers::{
    contract_tests::{agent_program_contract, ProgramHarness},
    stand_in::Conduct,
    AgentProgram, CredentialEnvironment, NativeHooksSwitch, ProcessAdmission, ProviderOpenRequest,
};
use nessa_session_store::InMemoryStorage;
use nessa_types::agents::{
    launch::{OpeningLease, OpeningPurpose, OpeningRefusal, Unrecorded},
    vendors, AgentId, AgentRegistry, EnabledLaunch, StandardAcpEntry, StandardAcpFacts,
};
use std::sync::Mutex;

struct Asked {
    purposes: Mutex<Vec<OpeningPurpose>>,
    refuses: bool,
}

impl Asked {
    fn new(refuses: bool) -> Arc<Self> {
        Arc::new(Self {
            purposes: Mutex::default(),
            refuses,
        })
    }
}

impl ProcessAdmission for Asked {
    fn admit(&self, purpose: OpeningPurpose) -> Result<Box<dyn OpeningLease>, OpeningRefusal> {
        self.purposes.lock().unwrap().push(purpose);
        if self.refuses {
            Err(OpeningRefusal { code: "refused" })
        } else {
            Ok(Box::new(Unrecorded))
        }
    }
}

fn credential(value: &str) -> CredentialEnvironment {
    CredentialEnvironment::from([("NESSA_FIXTURE_CREDENTIAL".into(), value.into())])
}

#[tokio::test]
async fn spec_program_001_bound_with_this_start() {
    let (root, mut config, model) = test_acp_configuration("identity-credentials", 16);
    config
        .environment
        .insert("CLAUDE_CONFIG_DIR".into(), "/fixture/config-a".into());
    config.credential_environment = credential("composed-long-ago");
    let program = AcpProgram::new(
        AgentId::CLAUDE,
        BindingRequest {
            config,
            model,
            limits: TokenLimits::new(900, 100).unwrap(),
            audit: Arc::new(RecordingAudit::default()),
            prompt: None,
            approval_mode: ApprovalMode::Ask,
            effort: None,
            native_hooks: NativeHooksSwitch::off(),
            state_directory: root.path().join("claude"),
            sign_in_folder: None,
            admission: None,
            standard: None,
        },
    );
    assert_eq!(program.credentials(), &credential("composed-long-ago"));
    let started = || {
        std::fs::read_to_string(root.path().join("launches")).map_or(0, |launches| {
            serde_json::from_str::<Vec<u32>>(&launches).unwrap().len()
        })
    };

    let mut identities = Vec::new();
    for (count, secret) in ["synthetic-secret-one", "synthetic-secret-two"]
        .into_iter()
        .enumerate()
    {
        let asked = Asked::new(false);
        let bound = program.bind(credential(secret), asked.clone()).unwrap();
        assert!(asked.purposes.lock().unwrap().is_empty());
        let opened = bound
            .provider
            .open(ProviderOpenRequest::without_startup_control(None))
            .await
            .expect("the program gets this start's credential");
        opened
            .session
            .shutdown(SessionCloseRequest::Explicit(close_action()))
            .await
            .into_result()
            .unwrap();
        assert_eq!(*asked.purposes.lock().unwrap(), [OpeningPurpose::Turn]);
        assert_eq!(started(), count + 1);
        identities.push(bound.provider.identity());
    }
    assert_eq!(identities[0], identities[1]);

    let refusing = Asked::new(true);
    let refused = program
        .bind(credential("synthetic-secret-one"), refusing.clone())
        .unwrap()
        .provider
        .open(ProviderOpenRequest::without_startup_control(None))
        .await;
    assert!(refused.is_err());
    assert_eq!(*refusing.purposes.lock().unwrap(), [OpeningPurpose::Turn]);
    assert_eq!(started(), 2);
}

struct RealProgram {
    agent: AgentId,
    standard: Option<Arc<StandardAcpFacts>>,
    roots: Mutex<Vec<TempDir>>,
}

impl RealProgram {
    fn new(agent: AgentId, standard: Option<Arc<StandardAcpFacts>>) -> Self {
        Self {
            agent,
            standard,
            roots: Mutex::default(),
        }
    }

    fn model(&self) -> ModelMetadata {
        let compiled = AgentRegistry::compiled();
        let registry = match &self.standard {
            Some(facts) => compiled.with_standard(vec![(**facts).clone()]).unwrap(),
            None => compiled,
        };
        let descriptor = match &self.standard {
            Some(facts) => facts.descriptor(),
            None => vendors::compiled(self.agent).unwrap(),
        };
        let text = ModalitiesDto {
            text: true,
            image: false,
            audio: false,
        };
        ModelMetadataDto::into_metadata(
            ModelMetadataDto {
                provider: ModelProvider::of(descriptor).as_str().into(),
                model_id: "contract-model".into(),
                display_name: "Contract".into(),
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
                provider_ids: Vec::new(),
            },
            &registry,
        )
        .unwrap()
    }
}

impl ProgramHarness for RealProgram {
    fn program(&self, conduct: Conduct) -> Arc<dyn AgentProvider> {
        let conduct = match conduct {
            Conduct::Answers => "answers",
            Conduct::Stalls => "stalls",
            Conduct::Dies => "dies",
            Conduct::Malformed => "malformed",
            Conduct::LosesAnswer => "loses-answer",
        };
        self.bound(
            conduct,
            ApprovalMode::Ask,
            Arc::new(RecordingAudit::default()),
        )
    }
}

/// A host whose policy lets Full access answer, and that stores no rule.
struct FullSkipsReviews;

impl PermissionRules for FullSkipsReviews {
    fn settle(
        &self,
        _: PermissionCaller,
        _: &str,
        _: &str,
        _: &str,
        _: Option<&str>,
    ) -> Option<SettledRule> {
        None
    }
    fn preset_allows(&self, _: PermissionCaller, preset: ApprovalMode) -> bool {
        preset == ApprovalMode::Full
    }
    fn offers_remember(&self, _: &str, _: &ExecutionId) -> bool {
        false
    }
    fn arm(&self, _: &str, _: &ExecutionId, _: TurnStanding) {}
    fn remember(&self, _: RememberRequest<'_>) -> Result<SettledRule, RememberError> {
        Err(RememberError::Refused)
    }
}

impl RealProgram {
    fn bound(
        &self,
        conduct: &str,
        approval_mode: ApprovalMode,
        audit: Arc<dyn ExecutionAudit>,
    ) -> Arc<dyn AgentProvider> {
        let (root, mut config, _) = test_acp_configuration("", 16);
        let model = self.model();
        let adapter = adapter_versions()
            .into_iter()
            .find_map(|(agent, version)| (agent == self.agent).then_some(version));
        if adapter.is_none() {
            config.executable = recorded_program(PathBuf::from("/usr/bin/python3"), "1.0.0");
        }
        config.arguments = vec![
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/acp/contracts/fixtures/program_contract_handler.py")
                .into_os_string(),
            self.agent.name().into(),
            adapter.unwrap_or("1.0.0").into(),
            conduct.into(),
            model.key().model_id().into(),
        ];
        config.shutdown_grace = Duration::from_secs(30);
        config.max_frame_bytes = 128 * 1024;
        config.permission_rules = Arc::new(FullSkipsReviews);
        let state_directory = root.path().join("state");
        std::fs::create_dir(&state_directory).unwrap();
        let bound = bind(
            self.agent,
            BindingRequest {
                config,
                model,
                limits: TokenLimits::new(900, 100).unwrap(),
                audit,
                prompt: None,
                approval_mode,
                effort: None,
                native_hooks: NativeHooksSwitch::off(),
                state_directory,
                sign_in_folder: None,
                admission: None,
                standard: self.standard.clone(),
            },
        )
        .unwrap();
        self.roots.lock().unwrap().push(root);
        bound.provider
    }
}

#[tokio::test]
async fn spec_program_004_every_program() {
    let _process_slot = process_test_slot().await;
    let mut broken = Vec::new();
    for agent in vendors::ids() {
        let kept = tokio::spawn(async move {
            agent_program_contract(&RealProgram::new(agent, None)).await;
        })
        .await;
        if kept.is_err() {
            broken.push(agent);
        }
    }
    assert!(broken.is_empty(), "these break the contract: {broken:?}");
}

#[tokio::test]
async fn spec_program_004_a_catalog_agent() {
    let _process_slot = process_test_slot().await;
    let entry = StandardAcpEntry {
        name: AgentId::parse("quokka").unwrap(),
        display_name: "Quokka".into(),
        program: "quokka".into(),
        arguments: vec!["acp".into()],
        harness: "Quokka ACP".into(),
        default_model: "contract-model".into(),
        context_tokens: 200_000,
        output_tokens: 32_000,
        terminal_sign_in: "quokka sign-in".into(),
        offered_at_setup: false,
        mark: None,
        launch_digest: "digest".into(),
    };
    let enabled = EnabledLaunch {
        launch_digest: "digest".into(),
        model: "contract-model".into(),
        context_tokens: 200_000,
        output_tokens: 32_000,
    };
    let agent = entry.name;
    let facts = Arc::new(StandardAcpFacts::new(entry, Some(enabled)).unwrap());
    agent_program_contract(&RealProgram::new(agent, Some(facts))).await;
}

async fn told(agent: &Agent) -> String {
    let outcome = timeout(
        Duration::from_secs(20),
        agent.invoke(prompt("test it"), Submitter::owner(close_action())),
    )
    .await
    .expect("the turn did not finish");
    assert_eq!(outcome, Ok(ExecutionOutcome::Completed));
    let snapshot = agent.session_manager().snapshot().await.unwrap();
    format!("{:?}", snapshot.invocations.last().unwrap().events)
}

struct Reviewed(ToolVerdict);
impl InvocationHook for Reviewed {
    fn before_permission_review(
        &self,
        _: &ProposedToolCall<'_>,
        _: &InvocationObservationWindow<'_>,
    ) -> Result<ToolVerdict, HookError> {
        Ok(self.0.clone())
    }
}

#[tokio::test]
async fn full_allows_each_ask_once_as_the_preset() {
    let _process_slot = process_test_slot().await;
    for id in [AgentId::KIRO, AgentId::ANTIGRAVITY, AgentId::OPENCODE] {
        for hook in [
            None,
            Some(ToolVerdict::Allow),
            Some(ToolVerdict::refuse(
                "not this one",
                RefusalOutcome::Continue,
            )),
        ] {
            let program = RealProgram::new(id, None);
            let audit = Arc::new(RecordingAudit::default());
            let provider = program.bound("asks", ApprovalMode::Full, audit.clone());
            let manager = SessionManager::open(
                Some(SessionId::new("full-access").unwrap()),
                Arc::new(InMemoryStorage::new()),
                Arc::new(RuntimeMessageCommitClock::new()),
            )
            .await
            .unwrap();
            let agent = attached_agent(provider, manager).await.unwrap();
            let refused = hook
                .as_ref()
                .is_some_and(|verdict| *verdict != ToolVerdict::Allow);
            if let Some(verdict) = hook {
                agent.add_invocation_hook(Arc::new(Reviewed(verdict)));
            }
            let told = told(&agent).await;
            let _ = agent.close(close_action()).await;
            let answers = format!("{:?}", audit.answers.lock().unwrap());
            if refused {
                assert!(told.contains("told no"), "{id}: {told}");
                assert!(!answers.contains("approval-preset"), "{id}: {answers}");
            } else {
                assert!(told.contains("told once"), "{id}: {told}");
                assert!(answers.contains("approval-preset"), "{id}: {answers}");
            }
        }
    }
}
