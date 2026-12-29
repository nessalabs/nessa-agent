use super::*;
use crate::application::{
    ConversationAgentSwitch, ConversationAgentSwitchState, FailureBackoff, HistoryGeneration,
    PlanToken, RequestedConversation, ScheduleActor, ScheduleSettlement, ScheduledMessageStore,
    SelectionChange, SelectionRecord, SelectionRequest, SubmittedMessage, SwitchOrigin,
    UnfinishedTurns,
};
use crate::conversation_test_support::{
    claude_erasers, AcceptingCreationAudit, AcceptingDeletionAudit, AcceptingModeAudit,
    ColdHistory, Provider, ProviderFactory, RecordingFileLinkAudit, RecordingTurnOriginAudit,
    TestClock, DELETION_BUDGETS,
};
use crate::infrastructure::{LocalConversationStore, LocalScheduledMessages};
use nessa_agent_domain::agent_execution::tools::{McpTool, ToolCallId};
use nessa_agent_engine::handles::StartFault;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::agents::{UsageLimit, UsageLimitKind, UsageLimitProvider};
use nessa_agent_ports::agent_execution::commands::{
    CreationFailure, CreationStorage, MutationOutcome,
};
use nessa_agent_ports::agent_execution::providers::{
    ExecutionReport, ObservationFailure, ObservationFailureCause, ProviderExecutionReply,
    ProviderSessionState,
};
use nessa_agent_ports::agent_execution::sessions::queued_turn;
use nessa_agent_ports::agent_execution::sessions::HandoffKind;
use nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock;
use nessa_agent_ports::agent_execution::sessions::StorageError;
use nessa_auth_ports::{
    application::ports::Clock,
    domain::{OrganizationId, PrincipalId},
};
use nessa_data::local::rusqlite::Connection;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_session_store::RecordStorage;
use nessa_session_view::domain::ConversationModelId;
use nessa_session_view::domain::ConversationTitle;
use nessa_session_view::nudge;
use nessa_session_view::view::{ConversationHandoffKind, ConversationMessageStatus, RaisedAccess};
use uuid::Uuid;

const BOUND: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(5);

#[derive(Default)]
struct Seen(
    std::sync::Mutex<Option<(String, std::time::Instant)>>,
    std::sync::OnceLock<std::time::Instant>,
);

impl Seen {
    fn note(&self, what: String) {
        let now = std::time::Instant::now();
        self.1.get_or_init(|| now);
        let mut last = self.0.lock().unwrap();
        if last.as_ref().map(|(seen, _)| seen) != Some(&what) {
            *last = Some((what, now));
        }
    }
}

impl std::fmt::Display for Seen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Some(started) = self.1.get() else {
            return f.write_str("its first look never answered");
        };
        match &*self.0.lock().unwrap() {
            Some((what, since)) => write!(
                f,
                "last saw {what} from {} ms of {} ms",
                since.duration_since(*started).as_millis(),
                started.elapsed().as_millis(),
            ),
            None => f.write_str("it saw nothing"),
        }
    }
}
const CODEX_MODEL: &str = "codex-model";

#[derive(Default)]
struct FixtureClock {
    at_next_reading: std::sync::Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl Clock for FixtureClock {
    fn unix_milliseconds(&self) -> u64 {
        if let Some(act) = self.at_next_reading.lock().unwrap().take() {
            act();
        }
        TestClock.unix_milliseconds()
    }
}

struct Fixture {
    clock: Arc<FixtureClock>,
    service: ConversationService,
    claude: Arc<ProviderFactory>,
    codex: Arc<ProviderFactory>,
    storage: Arc<RecordStorage>,
    metadata: Arc<LocalConversationStore>,
    schedule: Arc<LocalScheduledMessages>,
    _directory: tempfile::TempDir,
}

fn caller(action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "panel".into(),
        action_id: action.into(),
        person: None,
    }
}
fn new_id() -> ConversationId {
    ConversationId::new(&Uuid::new_v4().to_string()).unwrap()
}

impl Fixture {
    fn new() -> Self {
        Self::in_directory(tempfile::tempdir().unwrap())
    }

    fn with_wiring(
        configure: impl FnOnce(
            &Arc<RecordStorage>,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        Self::in_directory_with_wiring(tempfile::tempdir().unwrap(), configure)
    }

    fn in_directory(directory: tempfile::TempDir) -> Self {
        Self::in_directory_with_wiring(directory, |_, _, _| {})
    }

    fn in_directory_with_wiring(
        directory: tempfile::TempDir,
        configure: impl FnOnce(
            &Arc<RecordStorage>,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        let root = &directory.path().join("gateway");
        nessa_local_storage::create_directory(root).unwrap();
        let storage = Arc::new(RecordStorage::new(root.join("records")).unwrap());
        let metadata = Arc::new(
            LocalConversationStore::open(&root.join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let schedule =
            Arc::new(LocalScheduledMessages::open(&root.join("scheduled.sqlite3")).unwrap());
        let claude = Arc::new(ProviderFactory::default());
        let codex = Arc::new(ProviderFactory::default());
        let agent = |provider: Arc<
            dyn nessa_agent_ports::agent_execution::providers::AgentProvider,
        >| ConversationAgent {
            workspace: None,
            provider,
            execution_audit: Arc::new(crate::conversation_test_support::AcceptingAudit),
            reserved_output_tokens: 4096,
            readiness: None,
            sandbox: nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
        };
        let clock = Arc::new(FixtureClock::default());
        let agents = ConversationAgents::new(
            HashMap::from([
                (
                    AgentId::CLAUDE,
                    agent(Arc::new(Provider::new(claude.clone()))),
                ),
                (
                    AgentId::CODEX,
                    agent(Arc::new(
                        Provider::new(codex.clone())
                            .with_model(CODEX_MODEL)
                            .with_name("codex-acp"),
                    )),
                ),
            ]),
            AgentId::CLAUDE,
        )
        .unwrap();
        let mut wiring = crate::application::ConversationWiring {
            commands: Some(storage.clone()),
            scheduled_messages: Some(schedule.clone()),
            ..Default::default()
        };
        configure(&storage, &metadata, &mut wiring);
        let service = ConversationService::with_wiring(
            ConversationDependencies {
                input_files: None,
                access_policy: crate::conversation_test_support::access_policy(),
                agents,
                storage: storage.clone(),
                metadata: metadata.clone(),
                mode_audit: Arc::new(AcceptingModeAudit),
                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                attachments: None,
                summaries: metadata.clone(),
                listing: metadata.clone(),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: claude_erasers(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
                clock: clock.clone(),
                environment: crate::infrastructure::in_process_environment().into(),
            },
            ConversationLimits::default(),
            None,
            {
                let mut wiring = wiring;
                if wiring.chat_parts.is_none() {
                    wiring.chat_parts = Some(crate::application::ChatPartsWiring::disabled());
                }
                wiring
            },
        )
        .unwrap();
        Self {
            clock,
            service,
            claude,
            codex,
            storage,
            metadata,
            schedule,
            _directory: directory,
        }
    }

    async fn create(&self) -> ConversationId {
        let id = new_id();
        self.service
            .create(
                id.clone(),
                caller("create"),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        id
    }

    async fn turn(&self, id: &ConversationId, action: &str) {
        tokio::time::timeout(
            BOUND,
            self.service.submit(
                id.clone(),
                caller(action),
                action.to_owned(),
                SubmittedMessage {
                    uploads: Vec::new(),
                    text: format!("said {action}"),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
            ),
        )
        .await
        .expect("the message is answered")
        .unwrap();
        let seen = Seen::default();
        tokio::time::timeout(BOUND, async {
            loop {
                let view = self.service.read(id.clone(), caller("read")).await.unwrap();
                let status = view
                    .messages
                    .iter()
                    .find(|message| message.execution_id == action)
                    .map(|message| message.status);
                seen.note(format!("message status {status:?}"));
                if view.messages.iter().any(|message| {
                    message.execution_id == action
                        && message.status == ConversationMessageStatus::Completed
                }) {
                    break;
                }
                tokio::time::sleep(POLL).await;
            }
            seen.note("completed; waiting for the agent to be idle".into());
            let slot = self
                .service
                .inner
                .conversations
                .lock()
                .await
                .get(id)
                .cloned()
                .unwrap();
            let live = self.service.wait_for_slot(id, slot).await.unwrap();
            while !live.agent.state().unfinished().is_empty() {
                tokio::time::sleep(POLL).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("{action} completes; {seen}"));
    }

    async fn switch(&self, id: &ConversationId, action: &str) -> Result<bool, ConversationError> {
        tokio::time::timeout(
            BOUND,
            self.service.switch_agent(
                id.clone(),
                caller(action),
                AgentId::CODEX,
                ConversationModelId::new(CODEX_MODEL).unwrap(),
            ),
        )
        .await
        .expect("the switch is answered")
        .map(|mode| mode.is_some())
    }

    async fn record(&self, id: &ConversationId) -> crate::domain::Conversation {
        load_conversation(self.metadata.as_ref(), id)
            .await
            .unwrap()
            .unwrap()
    }

    async fn snapshot(&self, id: &ConversationId) -> SessionSnapshot {
        self.service
            .read_committed(id)
            .await
            .unwrap()
            .unwrap()
            .snapshot()
            .cloned()
            .unwrap()
    }

    async fn interrupt_switch(&self, id: &ConversationId) {
        let slot = self
            .service
            .inner
            .conversations
            .lock()
            .await
            .get(id)
            .cloned()
            .unwrap();
        let actor = caller("stop").actor().unwrap();
        self.service
            .stop_and_release(
                id,
                slot,
                &actor,
                &McpAppInitiator::System,
                LeaseEndCause::Stopped,
                AgentEnd::Suspend,
            )
            .await
            .unwrap();
        self.metadata
            .begin_agent_switch(ConversationAgentSwitch {
                conversation_id: id.clone(),
                organization_id: OrganizationId::new("org").unwrap(),
                request_id: "interrupted".into(),
                initiator_principal_id: PrincipalId::new("person").unwrap(),
                initiator_surface_id: "panel".into(),
                origin: SwitchOrigin::SwitchAgent,
                prior_mode: ConversationApprovalMode::Ask,
                target_mode: ConversationApprovalMode::Ask,
                failure_code: None,
                prior_identity: ProviderIdentity::new("gateway-test", "test", "test").unwrap(),
                requested_identity: None,
                catalog_identity: ProviderIdentity::new("codex-acp", CODEX_MODEL, "test").unwrap(),
                prior_agent: AgentId::CLAUDE,
                prior_model: ConversationModelId::new("test").unwrap(),
                requested_agent: AgentId::CODEX,
                requested_model: ConversationModelId::new(CODEX_MODEL).unwrap(),
                state: ConversationAgentSwitchState::Pending,
                requested_at_ms: 5,
            })
            .await
            .unwrap();
    }

    async fn schedules(&self, enabled: bool) -> Arc<LocalScheduledMessages> {
        self.schedule
            .set_preference(enabled, ScheduleActor::system(), 1)
            .await
            .unwrap();
        self.schedule.clone()
    }

    async fn blocked(&self, id: &ConversationId, action: &str, agent: AgentId) {
        let provider = match agent {
            AgentId::CLAUDE => &self.claude,
            AgentId::CODEX => &self.codex,
            _ => unreachable!(),
        };
        let kind = match agent {
            AgentId::CLAUDE => UsageLimitProvider::of(nessa_types::agents::AgentId::CLAUDE),
            AgentId::CODEX => UsageLimitProvider::of(nessa_types::agents::AgentId::CODEX),
            _ => unreachable!(),
        };
        let error = AgentError::UsageLimitReached(UsageLimit::timed_reset(
            kind,
            UsageLimitKind::FiveHour,
            TestClock.unix_milliseconds() + 60_000,
            None,
        ));
        *provider.execution_reply.lock().unwrap() = Some(ProviderExecutionReply::Finished(
            ExecutionReport::new(Some(Err(error.clone())), None, ProviderSessionState::Usable),
        ));
        *provider.execution_observation_failure.lock().unwrap() = Some(ObservationFailure::new(
            error,
            ObservationFailureCause::ExecutionFailed,
        ));
        self.service
            .submit(
                id.clone(),
                caller(action),
                action.into(),
                SubmittedMessage {
                    uploads: Vec::new(),
                    text: format!("blocked {action}"),
                    ..Default::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        let seen = Seen::default();
        tokio::time::timeout(BOUND, async {
            loop {
                let snapshot = self.snapshot(id).await;
                let invocation = snapshot
                    .invocations
                    .iter()
                    .find(|invocation| invocation.request.execution_id.as_str() == action);
                seen.note(match invocation {
                    None => "no invocation saved".into(),
                    Some(invocation) => format!("saved result {:?}", invocation.result),
                });
                if snapshot.invocations.iter().any(|invocation| {
                    invocation.request.execution_id.as_str() == action
                        && invocation.result.as_ref().is_some_and(|result| {
                            result
                                .as_ref()
                                .err()
                                .and_then(AgentError::usage_limit)
                                .is_some()
                        })
                }) {
                    break;
                }
                tokio::time::sleep(POLL).await;
            }
            seen.note("limit saved; waiting for the agent to be idle".into());
            let live = self.service.resolve(id, &caller("read")).await.unwrap();
            while !live.agent.state().unfinished().is_empty() {
                tokio::time::sleep(POLL).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("usage-limit turn settles; {seen}"));
    }

    fn without_schedules() -> Self {
        Self::with_wiring(|_, _, wiring| wiring.scheduled_messages = None)
    }

    async fn restart(self) -> Self {
        self.restart_with_wiring(|_, _, _| {}).await
    }

    async fn restart_without_schedules(self) -> Self {
        self.restart_with_wiring(|_, _, wiring| wiring.scheduled_messages = None)
            .await
    }

    async fn restart_with_wiring(
        self,
        configure: impl FnOnce(
            &Arc<RecordStorage>,
            &Arc<LocalConversationStore>,
            &mut crate::application::ConversationWiring,
        ),
    ) -> Self {
        let Self {
            clock: _,
            service,
            storage,
            metadata,
            claude,
            codex,
            schedule: _,
            _directory,
        } = self;
        service.shutdown().await.unwrap();
        drop(service);
        storage.shutdown().await.unwrap();
        drop((storage, metadata, claude, codex));
        Self::in_directory_with_wiring(_directory, configure)
    }

    async fn retire(self) {
        self.service.shutdown().await.unwrap();
        drop(self.service);
        self.storage.shutdown().await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_033_s14_handoff_applied() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;

    assert!(matches!(fixture.switch(&id, "switch").await, Ok(true)));
    let record = fixture.record(&id).await;
    assert_eq!(record.agent(), Some(AgentId::CODEX));
    assert_eq!(record.model().as_str(), CODEX_MODEL);
    let opens = fixture.codex.provider_opens.lock().unwrap().clone();
    assert_eq!(opens.len(), 1);
    assert_eq!(opens[0].1, None, "a fresh native session");
    let snapshot = fixture.snapshot(&id).await;
    assert_eq!(snapshot.provider.name(), "codex-acp");
    let handoff = snapshot.handoff("person", "switch").expect("the switch");
    assert!(matches!(handoff.kind, HandoffKind::Switch { .. }));

    let view = fixture
        .service
        .read(id.clone(), caller("read"))
        .await
        .unwrap();
    assert_eq!(view.handoffs.len(), 1);
    assert_eq!(view.handoffs[0].kind, ConversationHandoffKind::Switch);
    assert_eq!(
        view.handoffs[0].after_execution_id.as_deref(),
        Some("first")
    );
    let to = view.handoffs[0].to.as_ref().unwrap();
    assert_eq!(
        (to.agent.as_deref(), to.model.as_str()),
        (Some("codex"), CODEX_MODEL)
    );

    fixture.turn(&id, "second").await;
    let given = fixture
        .codex
        .messages
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    let history = given.history().expect("the turns before the switch");
    assert_eq!(history.turns().len(), 1);
    assert_eq!(history.turns()[0].said(), Some("said first"));
    fixture.turn(&id, "third").await;
    let given = fixture
        .codex
        .messages
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    assert!(given.history().is_none(), "only the first turn after it");
    assert_eq!(fixture.claude.messages.lock().unwrap().len(), 1);

    assert!(matches!(fixture.switch(&id, "switch").await, Ok(true)));
    assert_eq!(fixture.codex.provider_opens.lock().unwrap().len(), 1);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_switch_is_refused_to_the_same_agent_and_while_a_turn_runs() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;
    assert!(matches!(
        fixture
            .service
            .switch_agent(
                id.clone(),
                caller("same"),
                AgentId::CLAUDE,
                ConversationModelId::new("test").unwrap(),
            )
            .await,
        Err(ConversationError::InvalidInput)
    ));
    assert!(matches!(
        fixture
            .service
            .switch_agent(
                id.clone(),
                caller("unknown model"),
                AgentId::CODEX,
                ConversationModelId::new("missing").unwrap(),
            )
            .await,
        Err(ConversationError::ModelUnavailable)
    ));

    let (release, gate) = tokio::sync::oneshot::channel();
    *fixture.claude.execution_gate.lock().unwrap() = Some(gate);
    let service = fixture.service.clone();
    let running = id.clone();
    let sent = tokio::spawn(async move {
        service
            .submit(
                running,
                caller("running"),
                "running".into(),
                SubmittedMessage {
                    uploads: Vec::new(),
                    text: "hold on".into(),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
            )
            .await
    });
    tokio::time::timeout(BOUND, async {
        while !fixture
            .claude
            .executions
            .lock()
            .unwrap()
            .iter()
            .any(|execution| execution == "running")
        {
            tokio::time::sleep(POLL).await;
        }
    })
    .await
    .unwrap();
    let busy = fixture.switch(&id, "busy").await;
    assert!(
        matches!(busy, Err(ConversationError::TurnRunning)),
        "{busy:?}"
    );
    assert_eq!(fixture.record(&id).await.agent(), Some(AgentId::CLAUDE));
    release.send(()).unwrap();
    sent.await.unwrap().unwrap();
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_033_s16_resume_pending() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;
    fixture.interrupt_switch(&id).await;

    fixture.turn(&id, "second").await;
    let settled = fixture
        .metadata
        .selection(&id, "interrupted")
        .await
        .unwrap()
        .and_then(SelectionRecord::switch)
        .unwrap();
    assert_eq!(settled.state, ConversationAgentSwitchState::Applied);
    assert_eq!(fixture.record(&id).await.agent(), Some(AgentId::CODEX));
    let given = fixture
        .codex
        .messages
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    assert_eq!(given.history().unwrap().turns().len(), 1);
    fixture.retire().await;
}

#[tokio::test]
async fn changed_context_cannot_attach_a_pending_switch() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.interrupt_switch(&id).await;
    let db = Connection::open(fixture._directory.path().join("gateway/metadata.sqlite3")).unwrap();
    db.execute(
        "UPDATE agent_switches SET catalog_context='other' WHERE request_id='interrupted'",
        [],
    )
    .unwrap();
    for _ in 0..2 {
        assert!(matches!(
            fixture.switch(&id, "interrupted").await,
            Err(ConversationError::SelectionNotApplied {
                code: SessionErrorCode::ApprovalModeUncertain
            })
        ));
    }
    assert_eq!(fixture.codex.open_calls.load(Ordering::SeqCst), 0);
    assert_eq!(fixture.record(&id).await.agent(), Some(AgentId::CLAUDE));
    assert!(fixture.snapshot(&id).await.handoffs.is_empty());
    fixture.retire().await;
}

async fn submit_after_switch_stopped(
    fixture: Fixture,
    id: ConversationId,
    execution: String,
    writer: Writer,
) {
    fixture.interrupt_switch(&id).await;
    let opens = || {
        (
            fixture.claude.open_calls.load(Ordering::SeqCst),
            fixture.codex.open_calls.load(Ordering::SeqCst),
        )
    };
    let before = opens();
    let result = fixture
        .service
        .submit_as(
            id.clone(),
            caller("late"),
            execution,
            SubmittedMessage {
                text: "late".into(),
                ..Default::default()
            },
            SubmissionMode::Queue,
            writer,
        )
        .await;
    assert_eq!(opens(), before);
    assert!(matches!(
        result,
        Err(SubmitFailure::NotAsked(ConversationError::McpApp(
            McpAppError::Cancelled
        )))
    ));
    assert!(fixture
        .metadata
        .pending_agent_switch(&id)
        .await
        .unwrap()
        .is_some());
    assert!(!fixture
        .service
        .inner
        .conversations
        .lock()
        .await
        .contains_key(&id));
    fixture.retire().await;
}

#[tokio::test]
async fn app_messages_leave_a_stopped_switch_pending() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    let writer = Writer::App {
        sender: McpAppSource::new(
            ExecutionId::new("turn").unwrap(),
            ToolCallId::new("tool").unwrap(),
            McpTool::new("server", "widget").unwrap(),
        )
        .unwrap(),
        apps: fixture.service.apps_of(&id),
        epoch: fixture
            .service
            .resolve(&id, &caller("app"))
            .await
            .unwrap()
            .app_epoch,
        mount: McpAppRef {
            execution_id: "turn".into(),
            tool_id: "tool".into(),
            instance_id: "widget".into(),
        },
    };
    submit_after_switch_stopped(fixture, id, "app-message".into(), writer).await;
}

#[tokio::test]
async fn named_file_nudges_leave_a_stopped_switch_pending() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    submit_after_switch_stopped(
        fixture,
        id,
        nudge::nudge_execution("turn"),
        Writer::Nudge(Initiation::owner()),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fork_starts_a_new_conversation_from_the_sources_turns() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    fixture.turn(&source, "second").await;

    let fork = new_id();
    let store = fixture.service.commands().unwrap();
    fixture
        .service
        .fork(
            store.clone(),
            fork.clone(),
            caller("fork"),
            source.clone(),
            None,
            false,
        )
        .await
        .unwrap();
    let record = fixture.record(&fork).await;
    assert_eq!(record.agent(), Some(AgentId::CLAUDE));
    assert_eq!(record.model().as_str(), "test");
    let view = fixture
        .service
        .read(fork.clone(), caller("read"))
        .await
        .unwrap();
    assert_eq!(view.handoffs.len(), 1);
    assert_eq!(view.handoffs[0].kind, ConversationHandoffKind::Fork);
    let said: Vec<_> = view.handoffs[0]
        .turns
        .iter()
        .map(|turn| turn.said.clone().unwrap())
        .collect();
    assert_eq!(said, vec!["said first", "said second"]);
    assert!(view.messages.is_empty());
    assert_eq!(
        view.title.as_deref(),
        fixture.service.title(&source).await.as_deref()
    );

    fixture.turn(&fork, "third").await;
    let given = fixture
        .claude
        .messages
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    assert_eq!(given.history().unwrap().turns().len(), 2);
    assert!(fixture.snapshot(&source).await.handoffs.is_empty());

    fixture
        .service
        .fork(
            store.clone(),
            fork.clone(),
            caller("fork"),
            source.clone(),
            None,
            false,
        )
        .await
        .unwrap();
    assert_eq!(fixture.snapshot(&fork).await.handoffs.len(), 1);
    assert!(matches!(
        fixture
            .service
            .fork(
                store.clone(),
                source.clone(),
                caller("self"),
                source.clone(),
                None,
                false
            )
            .await,
        Err(CreationFailure::Target(ConversationError::InvalidInput))
    ));
    let deleted = fixture
        .service
        .delete(source.clone(), caller("delete"))
        .await;
    assert!(
        matches!(
            deleted,
            Ok(_) | Err(ConversationError::DeletionIncomplete(_))
        ),
        "{deleted:?}"
    );
    fixture
        .service
        .fork(
            store,
            fork.clone(),
            caller("fork"),
            source.clone(),
            None,
            false,
        )
        .await
        .unwrap();
    assert_eq!(fixture.snapshot(&fork).await.handoffs.len(), 1);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fork_left_unlisted_is_listed_by_a_retry_under_its_title() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    let fork = new_id();
    let store = fixture.service.commands().unwrap();
    let title = ConversationTitle::new("Side chat").unwrap();
    for listed_before in [true, false] {
        fixture
            .service
            .fork(
                store.clone(),
                fork.clone(),
                caller("fork"),
                source.clone(),
                Some(title.clone()),
                true,
            )
            .await
            .unwrap();
        assert_eq!(
            fixture.service.title(&fork).await.as_deref(),
            Some("Side chat")
        );
        if listed_before {
            fixture.service.inner.summaries.erase(&fork).await.unwrap();
        }
    }
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_side_chat_names_its_source_and_shows_only_what_is_said_in_it() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    let side = new_id();
    let store = fixture.service.commands().unwrap();
    fixture
        .service
        .fork(
            store.clone(),
            side.clone(),
            caller("fork"),
            source.clone(),
            None,
            true,
        )
        .await
        .unwrap();
    let listed = fixture
        .service
        .inner
        .summaries
        .load(&side)
        .await
        .unwrap()
        .unwrap();
    assert!(listed.title().is_some());
    assert_eq!(listed.preview(), None);
    fixture.turn(&side, "second").await;
    let given = fixture
        .claude
        .messages
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    assert_eq!(given.history().unwrap().turns().len(), 1);
    let read = |id: &ConversationId| fixture.service.read(id.clone(), caller("read"));
    let view = read(&side).await.unwrap();
    assert_eq!(view.side_of, Some(source.to_string()));
    assert!(view.handoffs.is_empty());
    assert_eq!(view.messages.len(), 1);
    assert_eq!(read(&source).await.unwrap().side_of, None);

    let fork = new_id();
    fixture
        .service
        .fork(store, fork.clone(), caller("again"), side, None, false)
        .await
        .unwrap();
    let view = read(&fork).await.unwrap();
    assert_eq!(view.side_of, None);
    assert_eq!(view.handoffs[0].turns.len(), 2);
    fixture.retire().await;
}

async fn beside(
    fixture: &Fixture,
    source: &ConversationId,
    side: &ConversationId,
) -> Result<(), CreationFailure<ConversationError>> {
    let store = fixture.service.commands().unwrap();
    let action = format!("beside {side}");
    fixture
        .service
        .fork(
            store,
            side.clone(),
            caller(&action),
            source.clone(),
            None,
            true,
        )
        .await
        .map(|_| ())
}

async fn side_chat(fixture: &Fixture, source: &ConversationId) -> Option<String> {
    let read = fixture.service.read(source.clone(), caller("read")).await;
    read.unwrap().side_session
}

async fn is_deleted(fixture: &Fixture, id: &ConversationId) -> bool {
    fixture.record(id).await.deletion().is_some()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_001_a_chat_names_its_one_side_chat_until_it_is_closed() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    assert_eq!(side_chat(&fixture, &source).await, None);
    let side = new_id();
    let mut told = fixture.service.live_changes(&source);
    told.borrow_and_update();
    beside(&fixture, &source, &side).await.unwrap();
    assert!(told.has_changed().unwrap());
    assert_eq!(side_chat(&fixture, &source).await, Some(side.to_string()));
    beside(&fixture, &source, &side).await.unwrap();
    fixture.turn(&side, "second").await;
    beside(&fixture, &source, &side).await.unwrap();

    assert!(matches!(
        beside(&fixture, &source, &new_id()).await,
        Err(CreationFailure::Target(ConversationError::RequestConflict))
    ));
    let beside_the_side = beside(&fixture, &side, &new_id()).await;
    assert!(
        matches!(
            beside_the_side,
            Err(CreationFailure::Target(ConversationError::InvalidInput))
        ),
        "{beside_the_side:?}"
    );

    told.borrow_and_update();
    let closed = fixture.service.delete(side.clone(), caller("close")).await;
    assert!(closed.unwrap());
    assert!(told.has_changed().unwrap());
    assert_eq!(side_chat(&fixture, &source).await, None);
    let another = new_id();
    beside(&fixture, &source, &another).await.unwrap();
    assert_eq!(
        side_chat(&fixture, &source).await,
        Some(another.to_string())
    );
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_002_what_a_side_chats_agent_asks_is_told_by_its_own_view() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    let side = new_id();
    beside(&fixture, &source, &side).await.unwrap();
    let asked = |id: &ConversationId| {
        let read = fixture.service.read(id.clone(), caller("read"));
        async move { read.await.unwrap().side_ask.map(|ask| ask.ask_id) }
    };
    assert_eq!(asked(&side).await, None);

    let asker = caller("ask").principal_id;
    let ask = |key: &str| RaisedAccess::Auto.ask(key.repeat(32), "Run the tests.".into());
    let mut told = fixture.service.live_changes(&side);
    told.borrow_and_update();
    for (chat, key) in [(&source, "a"), (&side, "b")] {
        let kept = fixture.service.ask_owner(chat, &asker, ask(key)).await;
        kept.unwrap();
    }
    assert!(told.has_changed().unwrap());
    assert_eq!(asked(&side).await, Some("b".repeat(32)));
    assert_eq!(asked(&source).await, None);

    told.borrow_and_update();
    fixture.turn(&side, "answer").await;
    assert!(told.has_changed().unwrap());
    assert_eq!(asked(&side).await, None);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_001_a_side_chat_continues_when_its_limit_resets() {
    let fixture = Fixture::new();
    let schedule = fixture.schedules(false).await;
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    let side = new_id();
    beside(&fixture, &source, &side).await.unwrap();
    fixture.blocked(&side, "limit", AgentId::CLAUDE).await;
    assert!(schedule.open(&side.to_string()).await.unwrap().is_none());
    schedule
        .set_preference(true, ScheduleActor::system(), 2)
        .await
        .unwrap();
    let service = fixture.service.clone();
    let scan = tokio::spawn(async move { service.run_scheduled_messages().await });
    tokio::time::timeout(BOUND, async {
        while schedule.open(&side.to_string()).await.unwrap().is_none() {
            tokio::time::sleep(POLL).await;
        }
    })
    .await
    .expect("the scan finds the side chat");
    scan.abort();
    assert!(schedule.open(&source.to_string()).await.unwrap().is_none());
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_001_a_side_chat_is_shown_where_its_chat_is() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    let side = new_id();
    beside(&fixture, &source, &side).await.unwrap();
    for id in [&source, &side] {
        assert_eq!(fixture.service.chat_holding(id).await.unwrap(), source);
    }
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_004_a_side_chat_goes_with_its_chat() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    let put_away = new_id();
    beside(&fixture, &source, &put_away).await.unwrap();
    let archive = |archived| {
        let asked = caller(if archived { "archive" } else { "restore" });
        fixture.service.archive(source.clone(), asked, archived)
    };
    assert!(archive(true).await.unwrap());
    assert!(is_deleted(&fixture, &put_away).await);
    assert!(archive(false).await.unwrap());
    assert_eq!(side_chat(&fixture, &source).await, None);

    let side = new_id();
    beside(&fixture, &source, &side).await.unwrap();
    let deleted = fixture.service.delete(source.clone(), caller("delete"));
    assert!(deleted.await.unwrap());
    let record = fixture.record(&side).await;
    let deletion = record.deletion().unwrap();
    assert!(deletion.erased());
    assert_eq!(deletion.request(), "delete");
    assert!(beside(&fixture, &source, &new_id()).await.is_err());
    fixture.retire().await;
}

fn database(fixture: &Fixture) -> Connection {
    Connection::open(fixture._directory.path().join("gateway/metadata.sqlite3")).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_001_a_start_that_failed_halfway_is_replaced_by_the_next() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    *fixture.claude.open_failure.lock().unwrap() =
        Some(AgentError::Protocol("will not open".into()));
    let halfway = new_id();
    assert!(beside(&fixture, &source, &halfway).await.is_err());
    assert!(!is_deleted(&fixture, &halfway).await);
    assert_eq!(side_chat(&fixture, &source).await, None);

    let side = new_id();
    beside(&fixture, &source, &side).await.unwrap();
    assert_eq!(side_chat(&fixture, &source).await, Some(side.to_string()));
    assert!(is_deleted(&fixture, &halfway).await);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_001_a_start_whose_agent_is_still_opening_is_not_replaced() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    let (open, gate) = tokio::sync::oneshot::channel();
    *fixture.claude.open_gate.lock().unwrap() = Some(gate);
    let side = new_id();
    let opens = async {
        while fixture
            .metadata
            .side_chats(&source)
            .await
            .unwrap()
            .is_empty()
        {
            tokio::time::sleep(POLL).await;
        }
        let refused = beside(&fixture, &source, &new_id()).await;
        open.send(()).unwrap();
        refused
    };
    let (started, refused) = tokio::join!(beside(&fixture, &source, &side), opens);
    assert!(matches!(
        refused,
        Err(CreationFailure::Target(ConversationError::RequestConflict))
    ));
    started.unwrap();
    assert_eq!(side_chat(&fixture, &source).await, Some(side.to_string()));
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_004_closing_a_side_chat_does_not_wait_for_a_backup_that_waits_for_it() {
    let fixture = Fixture::new();
    for how in ["archive", "delete", "replace"] {
        let source = fixture.create().await;
        fixture.turn(&source, "first").await;
        if how == "replace" {
            *fixture.claude.open_failure.lock().unwrap() =
                Some(AgentError::Protocol("will not open".into()));
        }
        let side = new_id();
        let started = beside(&fixture, &source, &side).await;
        assert_eq!(started.is_err(), how == "replace");

        let service = &fixture.service;
        let starts = service.inner.records.creation().lock(&source).await;
        let closes = async {
            match how {
                "archive" => service
                    .archive(source.clone(), caller("archive"), true)
                    .await
                    .map(|_| ())
                    .unwrap(),
                "delete" => service
                    .delete(source.clone(), caller("delete"))
                    .await
                    .map(|_| ())
                    .unwrap(),
                _ => beside(&fixture, &source, &new_id()).await.unwrap(),
            }
        };
        let backs_up = async {
            while service
                .inner
                .records
                .creation()
                .holders_and_waiters(&source)
                < 2
            {
                tokio::time::sleep(POLL).await;
            }
            let held = service.hold_for_export();
            let releases = async {
                while service.inner.admission.try_read().is_ok() {
                    tokio::time::sleep(POLL).await;
                }
                drop(starts);
            };
            let (held, ()) = tokio::join!(held, releases);
            drop(held.unwrap());
        };
        tokio::time::timeout(BOUND, async { tokio::join!(closes, backs_up) })
            .await
            .unwrap_or_else(|_| panic!("{how} and the backup wait for each other"));
        assert!(is_deleted(&fixture, &side).await, "{how}");
    }
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_004_an_archive_that_cannot_close_the_side_chat_is_refused_and_can_be_retried(
) {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    let side = new_id();
    beside(&fixture, &source, &side).await.unwrap();
    let archive = || {
        fixture
            .service
            .archive(source.clone(), caller("archive"), true)
    };
    let is_archived = async || {
        let summary = fixture.service.inner.summaries.load(&source).await.unwrap();
        summary.unwrap().archived()
    };
    database(&fixture)
        .execute_batch("CREATE TRIGGER no_deletion BEFORE INSERT ON deletions BEGIN SELECT RAISE(ABORT, 'injected'); END;")
        .unwrap();
    assert!(archive().await.is_err());
    assert!(!is_archived().await);
    assert_eq!(side_chat(&fixture, &source).await, Some(side.to_string()));

    database(&fixture)
        .execute_batch("DROP TRIGGER no_deletion;")
        .unwrap();
    assert!(archive().await.unwrap());
    assert!(is_archived().await);
    assert!(is_deleted(&fixture, &side).await);
    assert!(matches!(
        beside(&fixture, &source, &new_id()).await,
        Err(CreationFailure::Target(ConversationError::InvalidInput))
    ));
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_004_archiving_while_a_side_chat_starts_leaves_none_open() {
    let fixture = Fixture::new();
    for _ in 0..8 {
        let source = fixture.create().await;
        fixture.turn(&source, "first").await;
        let side = new_id();
        let (started, archived) = tokio::join!(
            beside(&fixture, &source, &side),
            fixture
                .service
                .archive(source.clone(), caller("archive"), true)
        );
        assert!(archived.unwrap());
        let open = fixture.metadata.side_chats(&source).await.unwrap();
        assert!(open.is_empty(), "{started:?}");
    }
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_004_a_side_chat_of_someone_else_goes_with_its_chat() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    let side = new_id();
    beside(&fixture, &source, &side).await.unwrap();
    let owner = |name: &str| {
        nessa_auth_ports::domain::Owner::person(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new(name).unwrap(),
        )
    };
    let transfer = crate::application::OwnerTransfer {
        from: owner("person"),
        to: owner("another"),
        initiator: PrincipalId::new("person").unwrap(),
        surface: "panel".into(),
        action: "move".into(),
        at_ms: 1,
    };
    let moving = fixture.service.inner.owner_moves.moving().await;
    let moved =
        ConversationRepository::transfer(fixture.metadata.as_ref(), &side, &transfer, &moving);
    assert!(moved.await.unwrap());
    drop(moving);
    let theirs = fixture.service.delete(side.clone(), caller("close")).await;
    assert!(matches!(theirs, Err(ConversationError::NotFound)));

    let deleted = fixture.service.delete(source.clone(), caller("delete"));
    assert!(deleted.await.unwrap());
    let record = fixture.record(&side).await;
    let deletion = record.deletion().unwrap();
    assert!(deletion.erased());
    assert_eq!(deletion.initiator().as_str(), "person");
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_004_a_deletion_cut_short_before_the_side_chat_is_finished_later() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    let side = new_id();
    beside(&fixture, &source, &side).await.unwrap();
    database(&fixture)
        .execute_batch(&format!("CREATE TRIGGER no_deletion BEFORE INSERT ON deletions WHEN NEW.conversation_id = '{side}' BEGIN SELECT RAISE(ABORT, 'injected'); END;"))
        .unwrap();
    let deleted = fixture.service.delete(source.clone(), caller("delete"));
    assert!(matches!(
        deleted.await,
        Err(ConversationError::DeletionIncomplete(_))
    ));
    assert!(is_deleted(&fixture, &source).await);
    assert!(!is_deleted(&fixture, &side).await);

    database(&fixture)
        .execute_batch("DROP TRIGGER no_deletion;")
        .unwrap();
    let left = fixture.service.finish_deletions().await.unwrap();
    assert!(left.unfinished.is_empty());
    assert!(is_deleted(&fixture, &side).await);
    assert!(fixture
        .record(&source)
        .await
        .deletion()
        .is_some_and(|deletion| deletion.erased()));
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sidechat_002_an_apps_side_chat_stays_an_ordinary_chat() {
    let fixture = Fixture::new();
    let app = |action: &str| ConversationCaller {
        principal_id: PrincipalId::new("app:org:side-chat").unwrap(),
        ..caller(action)
    };
    let source = new_id();
    fixture
        .service
        .create(
            source.clone(),
            app("create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    for _ in 0..2 {
        let side = new_id();
        fixture
            .service
            .fork(
                fixture.service.commands().unwrap(),
                side.clone(),
                app(&format!("fork {side}")),
                source.clone(),
                None,
                true,
            )
            .await
            .unwrap();
        assert_eq!(fixture.record(&side).await.side_of(), None);
    }
    let view = fixture.service.read(source, app("read")).await.unwrap();
    assert_eq!(view.side_session, None);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fork_is_listed_under_the_title_it_was_given() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    let before = fixture.service.title(&source).await;
    let fork = new_id();
    let store = fixture.service.commands().unwrap();
    for title in ["Side chat: first", "Another name"] {
        fixture
            .service
            .fork(
                store.clone(),
                fork.clone(),
                caller("fork"),
                source.clone(),
                Some(ConversationTitle::new(title).unwrap()),
                false,
            )
            .await
            .unwrap();
        assert_eq!(
            fixture.service.title(&fork).await.as_deref(),
            Some("Side chat: first")
        );
    }
    fixture.turn(&fork, "second").await;
    assert_eq!(
        fixture.service.title(&fork).await.as_deref(),
        Some("Side chat: first")
    );
    assert_eq!(fixture.service.title(&source).await, before);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_033_s19_settle_before_new_request() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;
    fixture.interrupt_switch(&id).await;

    assert!(matches!(
        fixture.switch(&id, "another").await,
        Err(ConversationError::InvalidInput)
    ));
    let settled = fixture
        .metadata
        .selection(&id, "interrupted")
        .await
        .unwrap()
        .and_then(SelectionRecord::switch)
        .unwrap();
    assert_eq!(settled.state, ConversationAgentSwitchState::Applied);
    assert!(fixture
        .metadata
        .selection(&id, "another")
        .await
        .unwrap()
        .and_then(SelectionRecord::switch)
        .is_none());
    assert_eq!(fixture.record(&id).await.agent(), Some(AgentId::CODEX));
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_033_s15_handoff_not_applied() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;
    *fixture.codex.open_failure.lock().unwrap() =
        Some(AgentError::Protocol("will not open".into()));

    assert!(matches!(
        fixture.switch(&id, "switch").await,
        Err(ConversationError::SelectionNotApplied {
            code: SessionErrorCode::AgentOperationFailed
        })
    ));
    let settled = fixture
        .metadata
        .selection(&id, "switch")
        .await
        .unwrap()
        .and_then(SelectionRecord::switch)
        .unwrap();
    assert_eq!(settled.state, ConversationAgentSwitchState::NotApplied);
    let record = fixture.record(&id).await;
    assert_eq!(record.agent(), Some(AgentId::CLAUDE));
    assert_eq!(record.model().as_str(), "test");
    assert!(fixture.snapshot(&id).await.handoffs.is_empty());
    assert!(matches!(
        fixture.switch(&id, "switch").await,
        Err(ConversationError::SelectionNotApplied {
            code: SessionErrorCode::AgentOperationFailed
        })
    ));

    fixture.turn(&id, "second").await;
    let given = fixture
        .claude
        .messages
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    assert!(given.history().is_none());
    assert!(fixture.codex.messages.lock().unwrap().is_empty());
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_040_failure_code_before_slot_publish() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;
    *fixture.codex.open_failure.lock().unwrap() =
        Some(AgentError::AuthenticationRequired { diagnostic: None });

    let refused = fixture.switch(&id, "switch").await;
    assert!(
        matches!(
            refused,
            Err(ConversationError::SelectionNotApplied {
                code: SessionErrorCode::AgentSignInRequired
            })
        ),
        "{refused:?}"
    );
    let settled = fixture
        .metadata
        .selection(&id, "switch")
        .await
        .unwrap()
        .and_then(SelectionRecord::switch)
        .unwrap();
    assert_eq!(settled.state, ConversationAgentSwitchState::NotApplied);
    assert_eq!(fixture.record(&id).await.agent(), Some(AgentId::CLAUDE));
    fixture.turn(&id, "second").await;
    assert!(fixture.codex.messages.lock().unwrap().is_empty());
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fork_of_a_source_not_its_own_or_into_a_conversation_with_turns_is_refused() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    let store = fixture.service.commands().unwrap();

    let stranger = ConversationCaller {
        principal_id: PrincipalId::new("stranger").unwrap(),
        ..caller("fork")
    };
    let fork = new_id();
    assert!(fixture
        .service
        .fork(
            store.clone(),
            fork.clone(),
            stranger,
            source.clone(),
            None,
            false
        )
        .await
        .is_err());
    assert!(load_conversation(fixture.metadata.as_ref(), &fork)
        .await
        .unwrap()
        .is_none());

    let target = fixture.create().await;
    fixture.turn(&target, "own").await;
    let refused = fixture
        .service
        .fork(
            store,
            target.clone(),
            caller("fork"),
            source.clone(),
            None,
            false,
        )
        .await;
    assert!(
        matches!(refused, Err(CreationFailure::Conflict)),
        "{refused:?}"
    );
    assert!(fixture.snapshot(&target).await.handoffs.is_empty());
    assert_eq!(fixture.service.inner.records.forks_waiting(), 0);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fork_reaching_a_target_another_fork_just_made_is_refused() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    let store = fixture.service.commands().unwrap();
    let fork = new_id();
    fixture
        .service
        .fork(
            store.clone(),
            fork.clone(),
            caller("fork"),
            source.clone(),
            None,
            false,
        )
        .await
        .unwrap();

    let late = fixture
        .service
        .create_command(
            store.clone(),
            fork.clone(),
            caller("late"),
            RequestedConversation {
                fork: true,
                ..RequestedConversation::default()
            },
        )
        .await;
    assert!(matches!(late, Err(CreationFailure::Conflict)), "{late:?}");
    fixture
        .service
        .fork(store, fork.clone(), caller("fork"), source, None, false)
        .await
        .unwrap();
    let handoffs = fixture.snapshot(&fork).await.handoffs;
    assert_eq!(handoffs.len(), 1);
    assert!(matches!(handoffs[0].kind, HandoffKind::Fork { .. }));
    assert_eq!(fixture.service.inner.records.forks_waiting(), 0);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_switch_is_refused_while_a_restart_left_a_turn_owed() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;
    let fixture = fixture
        .restart_with_wiring(|_, metadata, wiring| {
            wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
                marks: metadata.clone(),
                backoff: FailureBackoff {
                    first: Duration::ZERO,
                    most: Duration::ZERO,
                    attempts: 8,
                },
            });
        })
        .await;
    let marks: Arc<dyn UnfinishedTurns> = fixture.metadata.clone();
    marks.mark(&id).await.unwrap();

    let owed = fixture.switch(&id, "owed").await;
    assert!(
        matches!(owed, Err(ConversationError::TurnRunning)),
        "{owed:?}"
    );
    assert!(fixture
        .metadata
        .selection(&id, "owed")
        .await
        .unwrap()
        .and_then(SelectionRecord::switch)
        .is_none());
    assert_eq!(fixture.record(&id).await.agent(), Some(AgentId::CLAUDE));
    marks.clear(&id).await.unwrap();
    assert!(matches!(fixture.switch(&id, "cleared").await, Ok(true)));
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fork_retried_while_the_first_runs_is_saved_once() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.turn(&source, "first").await;
    let store = fixture.service.commands().unwrap();
    let fork = new_id();

    let (release, gate) = tokio::sync::oneshot::channel();
    *fixture.claude.open_gate.lock().unwrap() = Some(gate);
    let opened = fixture.claude.open_calls.load(Ordering::SeqCst);
    let first = tokio::spawn({
        let service = fixture.service.clone();
        let (store, fork, source) = (store.clone(), fork.clone(), source.clone());
        async move {
            service
                .fork(store, fork, caller("fork"), source, None, false)
                .await
        }
    });
    tokio::time::timeout(BOUND, async {
        while fixture.claude.open_calls.load(Ordering::SeqCst) == opened {
            tokio::time::sleep(POLL).await;
        }
    })
    .await
    .unwrap();
    let retried = fixture
        .service
        .fork(
            store.clone(),
            fork.clone(),
            caller("fork"),
            source.clone(),
            None,
            false,
        )
        .await;
    assert!(
        matches!(
            retried,
            Err(CreationFailure::Storage(
                nessa_agent_ports::agent_execution::commands::CreationStorageError::Storage(
                    nessa_agent_ports::agent_execution::sessions::StorageError::Busy
                )
            ))
        ),
        "{retried:?}"
    );
    release.send(()).unwrap();
    tokio::time::timeout(BOUND, first)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let handoffs = fixture.snapshot(&fork).await.handoffs;
    assert_eq!(handoffs.len(), 1);
    assert!(matches!(handoffs[0].kind, HandoffKind::Fork { .. }));
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_switch_invalidates_the_original_limit_before_applying() {
    for (enabled, schedule_before_limit) in [(true, true), (false, true), (true, false)] {
        let fixture = Fixture::new();
        let id = fixture.create().await;
        let before = if schedule_before_limit {
            Some(fixture.schedules(enabled).await)
        } else {
            None
        };
        fixture
            .blocked(&id, "original-limit", AgentId::CLAUDE)
            .await;
        let schedule = match before {
            Some(store) => store,
            None => fixture.schedules(enabled).await,
        };
        if schedule_before_limit {
            fixture
                .service
                .reconcile_usage_limit_schedule(&id)
                .await
                .unwrap();
        }
        assert_eq!(
            schedule.open(&id.to_string()).await.unwrap().is_some(),
            enabled && schedule_before_limit
        );
        assert!(fixture.switch(&id, "agent-switch").await.unwrap());
        assert_eq!(fixture.record(&id).await.agent(), Some(AgentId::CODEX));
        schedule
            .set_preference(true, ScheduleActor::system(), 2)
            .await
            .unwrap();
        fixture
            .service
            .reconcile_usage_limit_schedule(&id)
            .await
            .unwrap();
        assert!(schedule.open(&id.to_string()).await.unwrap().is_none());
        let connection =
            Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
        let receipt: String = connection.query_row("SELECT causal_execution FROM usage_limit_invalidation WHERE selection_kind = 'agent' AND request_id = 'agent-switch'", [], |row| row.get(0)).unwrap();
        assert_eq!(receipt, "original-limit");
        let audit: (String, String, String, String) = connection.query_row("SELECT cause, principal_id, surface_id, action_id FROM audit WHERE after_status = 'invalidated' ORDER BY id DESC LIMIT 1", [], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))).unwrap();
        assert_eq!(
            audit,
            (
                "agent_changed".into(),
                "person".into(),
                "panel".into(),
                "agent-switch".into()
            )
        );
        fixture
            .service
            .switch_agent(
                id.clone(),
                caller("back"),
                AgentId::CLAUDE,
                ConversationModelId::new("test").unwrap(),
            )
            .await
            .unwrap();
        fixture
            .service
            .reconcile_usage_limit_schedule(&id)
            .await
            .unwrap();
        assert!(schedule.open(&id.to_string()).await.unwrap().is_none());
        fixture.retire().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cold_history_invalidates_the_limit_beyond_the_first_page() {
    let mut fixture = Fixture::new();
    let history = Arc::new(ColdHistory::new(
        fixture._directory.path().join("gateway/cold"),
    ));
    Arc::get_mut(&mut fixture.service.inner).unwrap().storage = history.clone();
    let id = fixture.create().await;
    fixture
        .service
        .close(id.clone(), caller("close"))
        .await
        .unwrap();
    history.extend(&id).await;
    fixture.blocked(&id, "late-limit", AgentId::CLAUDE).await;

    fixture
        .service
        .close(id.clone(), caller("stop"))
        .await
        .unwrap();
    history.restart().await;
    assert!(fixture
        .service
        .execution_saved(&id, "late-limit")
        .await
        .unwrap());
    assert!(history
        .first_prefix()
        .snapshot()
        .is_none_or(|snapshot| snapshot.invocations.is_empty()));
    history.restart().await;
    let schedule = fixture.schedules(true).await;
    fixture
        .service
        .invalidate_selection_usage_limit(
            SelectionChange::Agent,
            &id,
            "switch",
            ScheduleActor::system(),
        )
        .await
        .unwrap();
    let db = Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
    let causal: Option<String> = db
        .query_row(
            "SELECT causal_execution FROM usage_limit_invalidation WHERE request_id='switch'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(causal.as_deref(), Some("late-limit"));
    assert!(history
        .first_prefix()
        .snapshot()
        .is_none_or(|snapshot| snapshot.invocations.is_empty()));
    fixture
        .service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    assert!(schedule.open(&id.to_string()).await.unwrap().is_none());
    fixture.retire().await;
    history.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pending_agent_switch_retries_invalidation_as_its_original_request() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    let schedule = fixture.schedules(false).await;
    fixture
        .blocked(&id, "original-limit", AgentId::CLAUDE)
        .await;
    let path = fixture._directory.path().join("gateway/scheduled.sqlite3");
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch("CREATE TRIGGER fail_agent_invalidation BEFORE INSERT ON usage_limit_invalidation WHEN NEW.selection_kind = 'agent' BEGIN SELECT RAISE(ABORT, 'injected invalidation failure'); END;").unwrap();
    assert!(matches!(
        fixture.switch(&id, "original-switch").await,
        Err(ConversationError::Metadata)
    ));
    assert_eq!(
        fixture
            .metadata
            .selection(&id, "original-switch")
            .await
            .unwrap()
            .and_then(SelectionRecord::switch)
            .unwrap()
            .state,
        ConversationAgentSwitchState::Pending
    );
    assert_eq!(fixture.record(&id).await.agent(), Some(AgentId::CLAUDE));
    assert!(fixture
        .snapshot(&id)
        .await
        .handoff("person", "original-switch")
        .is_some());
    drop(schedule);
    drop(connection);
    let fixture = fixture.restart().await;
    let schedule = fixture.schedules(false).await;
    let _ = fixture
        .service
        .read(id.clone(), caller("read-after-restart"))
        .await;
    let refused = fixture
        .service
        .submit(
            id.clone(),
            caller("new-work"),
            "new-work".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "must wait".into(),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await;
    assert!(matches!(refused, Err(ConversationError::Metadata)));
    assert!(!fixture
        .snapshot(&id)
        .await
        .invocations
        .iter()
        .any(|invocation| invocation.request.execution_id.as_str() == "new-work"));
    assert!(!fixture
        .codex
        .executions
        .lock()
        .unwrap()
        .iter()
        .any(|execution| execution == "new-work"));
    let connection = Connection::open(&path).unwrap();
    connection
        .execute_batch("DROP TRIGGER fail_agent_invalidation;")
        .unwrap();
    let metadata =
        Connection::open(fixture._directory.path().join("gateway/metadata.sqlite3")).unwrap();
    metadata.execute_batch("CREATE TRIGGER fail_agent_applied BEFORE UPDATE ON agent_switches WHEN NEW.state = 'applied' BEGIN SELECT RAISE(ABORT, 'injected Applied failure'); END;").unwrap();
    let unfinished = fixture
        .service
        .submit(
            id.clone(),
            caller("new-work"),
            "new-work".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "still must wait".into(),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await;
    assert!(matches!(unfinished, Err(ConversationError::Metadata)));
    assert_eq!(
        fixture
            .metadata
            .selection(&id, "original-switch")
            .await
            .unwrap()
            .and_then(SelectionRecord::switch)
            .unwrap()
            .state,
        ConversationAgentSwitchState::Pending
    );
    let committed: (i64, String) = connection.query_row(
        "SELECT count(*), causal_execution FROM usage_limit_invalidation WHERE selection_kind = 'agent' AND request_id = 'original-switch'",
        [], |row| Ok((row.get(0)?, row.get(1)?)),
    ).unwrap();
    assert_eq!(committed, (1, "original-limit".into()));
    let audits: i64 = connection.query_row(
        "SELECT count(*) FROM audit WHERE after_status = 'invalidated' AND cause = 'agent_changed' AND action_id = 'original-switch'",
        [], |row| row.get(0),
    ).unwrap();
    assert_eq!(audits, 1);
    assert!(!fixture
        .snapshot(&id)
        .await
        .invocations
        .iter()
        .any(|invocation| invocation.request.execution_id.as_str() == "new-work"));
    metadata
        .execute_batch("DROP TRIGGER fail_agent_applied;")
        .unwrap();
    let mut recovering = caller("new-work");
    recovering.surface_id = "different-surface".into();
    fixture
        .service
        .submit(
            id.clone(),
            recovering,
            "new-work".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "now allowed".into(),
                ..Default::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(
        fixture
            .metadata
            .selection(&id, "original-switch")
            .await
            .unwrap()
            .and_then(SelectionRecord::switch)
            .unwrap()
            .state,
        ConversationAgentSwitchState::Applied
    );
    let audit: (String, String, String) = connection.query_row("SELECT principal_id,surface_id,action_id FROM audit WHERE after_status='invalidated' AND cause='agent_changed' ORDER BY id DESC LIMIT 1", [], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?))).unwrap();
    assert_eq!(
        audit,
        ("person".into(), "panel".into(), "original-switch".into())
    );
    tokio::time::timeout(BOUND, async {
        loop {
            let live = fixture.service.resolve(&id, &caller("read")).await.unwrap();
            if live.agent.state().unfinished().is_empty() {
                break;
            }
            tokio::time::sleep(POLL).await;
        }
    })
    .await
    .unwrap();
    fixture.blocked(&id, "later-limit", AgentId::CODEX).await;
    assert!(fixture.switch(&id, "original-switch").await.unwrap());
    schedule
        .set_preference(true, ScheduleActor::system(), 3)
        .await
        .unwrap();
    fixture
        .service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    assert_eq!(
        schedule
            .open(&id.to_string())
            .await
            .unwrap()
            .unwrap()
            .causal_execution,
        "later-limit"
    );
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_agent_switch_seals_a_crash_left_unattempted_continuation() {
    for enabled in [true, false] {
        let fixture = Fixture::new();
        let id = fixture.create().await;
        let schedule = fixture.schedules(true).await;
        fixture
            .blocked(&id, "original-limit", AgentId::CLAUDE)
            .await;
        fixture
            .service
            .reconcile_usage_limit_schedule(&id)
            .await
            .unwrap();
        let row = schedule.open(&id.to_string()).await.unwrap().unwrap();
        assert_eq!(schedule.claim_due(row.due_at_ms, 8).await.unwrap().len(), 1);
        assert!(schedule
            .begin_submit(&row.execution_id, row.due_at_ms)
            .await
            .unwrap());
        schedule.release_submit(&row.execution_id).await.unwrap();
        schedule
            .set_preference(
                enabled,
                crate::application::ScheduleActor::system(),
                row.due_at_ms,
            )
            .await
            .unwrap();
        assert!(fixture.switch(&id, "switch-after-crash").await.unwrap());
        let lease = fixture
            .storage
            .open_creation(row.principal_id.clone(), row.execution_id.clone(), false)
            .await
            .unwrap()
            .unwrap();
        let receipt = lease
            .load_mutation(&row.execution_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            receipt.outcome(),
            Some(MutationOutcome::AgentChangedBeforeAttempt)
        );
        drop(lease);
        fixture
            .service
            .switch_agent(
                id.clone(),
                caller("back-after-crash"),
                AgentId::CLAUDE,
                ConversationModelId::new("test").unwrap(),
            )
            .await
            .unwrap();
        let lease = fixture
            .storage
            .open_creation(row.principal_id.clone(), row.execution_id.clone(), false)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            lease
                .load_mutation(&row.execution_id)
                .await
                .unwrap()
                .unwrap(),
            receipt
        );
        drop(lease);
        assert!(
            !fixture.snapshot(&id).await.invocations.iter().any(|inv| inv
                .request
                .execution_id
                .as_str()
                == row.execution_id)
        );
        fixture.retire().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn scheduled_delivery_recovers_pending_selection_before_fresh_classification() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    let schedule = fixture.schedules(true).await;
    fixture.blocked(&id, "pending-limit", AgentId::CLAUDE).await;
    fixture
        .service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    let row = schedule.open(&id.to_string()).await.unwrap().unwrap();
    let connection =
        Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
    connection.execute_batch("CREATE TRIGGER fail_pending_selection BEFORE INSERT ON usage_limit_invalidation BEGIN SELECT RAISE(ABORT, 'injected invalidation failure'); END;").unwrap();
    assert!(fixture.switch(&id, "pending-selection").await.is_err());
    let now = i64::try_from(TestClock.unix_milliseconds()).unwrap();
    connection
        .execute(
            "UPDATE message SET due_at_ms = ?1 WHERE execution_id = ?2",
            nessa_data::local::rusqlite::params![now, row.execution_id],
        )
        .unwrap();
    fixture.service.deliver_due_scheduled().await;
    let state: (String, i64) = connection
        .query_row(
            "SELECT status,due_at_ms FROM message WHERE execution_id = ?1",
            [&row.execution_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(state, ("delivering".into(), now));
    assert!(
        !fixture.snapshot(&id).await.invocations.iter().any(|inv| inv
            .request
            .execution_id
            .as_str()
            == row.execution_id)
    );
    connection
        .execute_batch("DROP TRIGGER fail_pending_selection;")
        .unwrap();
    assert!(fixture.switch(&id, "pending-selection").await.unwrap());
    assert_eq!(
        fixture
            .metadata
            .selection(&id, "pending-selection")
            .await
            .unwrap()
            .and_then(SelectionRecord::switch)
            .unwrap()
            .state,
        ConversationAgentSwitchState::Applied
    );
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pending_selection_recovery_retains_its_refusal_when_selection_matches_again() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    let schedule = fixture.schedules(true).await;
    fixture.blocked(&id, "old-limit", AgentId::CLAUDE).await;
    fixture
        .service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    let row = schedule.open(&id.to_string()).await.unwrap().unwrap();
    schedule.claim_due(row.due_at_ms, 8).await.unwrap();
    assert!(schedule
        .begin_submit(&row.execution_id, row.due_at_ms)
        .await
        .unwrap());
    schedule.release_submit(&row.execution_id).await.unwrap();
    drop(schedule);
    let fixture = fixture.restart_without_schedules().await;
    assert!(fixture.switch(&id, "away-before-recovery").await.unwrap());
    let fixture = fixture.restart().await;
    let schedule = fixture.schedules(true).await;
    let connection =
        Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
    connection.execute_batch("CREATE TRIGGER fail_return_selection BEFORE INSERT ON usage_limit_invalidation BEGIN SELECT RAISE(ABORT, 'injected invalidation failure'); END;").unwrap();
    assert!(fixture
        .service
        .switch_agent(
            id.clone(),
            caller("back-pending"),
            AgentId::CLAUDE,
            ConversationModelId::new("test").unwrap()
        )
        .await
        .is_err());
    connection
        .execute_batch("DROP TRIGGER fail_return_selection;")
        .unwrap();
    let now = i64::try_from(TestClock.unix_milliseconds()).unwrap();
    connection
        .execute(
            "UPDATE message SET due_at_ms=?1, fence_until_ms=?1-1 WHERE execution_id=?2",
            nessa_data::local::rusqlite::params![now, row.execution_id],
        )
        .unwrap();
    fixture.service.deliver_due_scheduled().await;
    assert_eq!(fixture.record(&id).await.agent(), Some(AgentId::CLAUDE));
    assert_eq!(
        schedule.status(&row.execution_id).await.unwrap().as_deref(),
        Some("refused")
    );
    let cause: String = connection.query_row("SELECT cause FROM audit WHERE execution_id=?1 AND after_status='refused' ORDER BY id DESC LIMIT 1", [&row.execution_id], |r| r.get(0)).unwrap();
    assert_eq!(cause, "agent_changed");
    assert!(
        !fixture.snapshot(&id).await.invocations.iter().any(|inv| inv
            .request
            .execution_id
            .as_str()
            == row.execution_id)
    );
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_unchanged_selection_admits_one_recovered_continuation() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    let schedule = fixture.schedules(true).await;
    fixture.blocked(&id, "valid-limit", AgentId::CLAUDE).await;
    fixture
        .service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    let row = schedule.open(&id.to_string()).await.unwrap().unwrap();
    schedule.claim_due(row.due_at_ms, 8).await.unwrap();
    assert!(schedule
        .begin_submit(&row.execution_id, row.due_at_ms)
        .await
        .unwrap());
    schedule.release_submit(&row.execution_id).await.unwrap();
    let connection =
        Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
    let now = i64::try_from(TestClock.unix_milliseconds()).unwrap();
    connection
        .execute(
            "UPDATE message SET due_at_ms=?1, fence_until_ms=?1-1 WHERE execution_id=?2",
            nessa_data::local::rusqlite::params![now, row.execution_id],
        )
        .unwrap();
    tokio::time::timeout(BOUND, fixture.service.deliver_due_scheduled())
        .await
        .expect("owned permit reaches enqueue without reacquiring its lock");
    assert_eq!(
        schedule.status(&row.execution_id).await.unwrap().as_deref(),
        Some("delivered")
    );
    assert_eq!(
        fixture
            .snapshot(&id)
            .await
            .invocations
            .iter()
            .filter(|inv| inv.request.execution_id.as_str() == row.execution_id)
            .count(),
        1
    );
    fixture.service.deliver_due_scheduled().await;
    assert_eq!(
        fixture
            .snapshot(&id)
            .await
            .invocations
            .iter()
            .filter(|inv| inv.request.execution_id.as_str() == row.execution_id)
            .count(),
        1
    );
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn retrying_an_old_selection_does_not_seal_a_later_submit() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    let schedule = fixture.schedules(true).await;
    fixture.blocked(&id, "first-limit", AgentId::CLAUDE).await;
    fixture
        .service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    let first = schedule.open(&id.to_string()).await.unwrap().unwrap();
    schedule.claim_due(first.due_at_ms, 8).await.unwrap();
    assert!(schedule
        .begin_submit(&first.execution_id, first.due_at_ms)
        .await
        .unwrap());
    assert!(fixture.switch(&id, "original-selection").await.unwrap());
    schedule
        .record_outcome(
            &first.execution_id,
            ScheduleSettlement::Refused,
            "agent_changed",
            first.due_at_ms,
        )
        .await
        .unwrap();
    schedule.release_submit(&first.execution_id).await.unwrap();
    fixture.blocked(&id, "later-limit", AgentId::CODEX).await;
    fixture
        .service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    let later = schedule.open(&id.to_string()).await.unwrap().unwrap();
    schedule.claim_due(later.due_at_ms, 8).await.unwrap();
    assert!(schedule
        .begin_submit(&later.execution_id, later.due_at_ms)
        .await
        .unwrap());
    fixture
        .service
        .invalidate_selection_usage_limit(
            SelectionChange::Agent,
            &id,
            "original-selection",
            ScheduleActor::person(&caller("original-selection")),
        )
        .await
        .unwrap();
    assert!(fixture
        .storage
        .open_creation(
            later.principal_id.clone(),
            later.execution_id.clone(),
            false
        )
        .await
        .unwrap()
        .is_none());
    assert_eq!(
        schedule
            .status(&later.execution_id)
            .await
            .unwrap()
            .as_deref(),
        Some("submitting")
    );
    schedule.release_submit(&later.execution_id).await.unwrap();
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_applied_pre_fix_selection_still_refuses_its_continuation_after_returning() {
    for enabled in [false, true] {
        let fixture = Fixture::new();
        let id = fixture.create().await;
        let schedule = fixture.schedules(true).await;
        fixture.blocked(&id, "legacy-limit", AgentId::CLAUDE).await;
        fixture
            .service
            .reconcile_usage_limit_schedule(&id)
            .await
            .unwrap();
        let row = schedule.open(&id.to_string()).await.unwrap().unwrap();
        schedule.claim_due(row.due_at_ms, 8).await.unwrap();
        assert!(schedule
            .begin_submit(&row.execution_id, row.due_at_ms)
            .await
            .unwrap());
        schedule.release_submit(&row.execution_id).await.unwrap();
        let connection =
            Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
        let token = connection.query_row("SELECT incarnation,position,generation,agent,model FROM history_fence WHERE conversation=?1", [id.to_string()], |r| {
        Ok(PlanToken { history: HistoryGeneration { incarnation: r.get(0)?, position: u64::try_from(r.get::<_, i64>(1)?).unwrap(), generation: u64::try_from(r.get::<_, i64>(2)?).unwrap() }, preference_revision: 0, agent: r.get(3)?, model: r.get(4)? })
    }).unwrap();
        let token = PlanToken {
            preference_revision: schedule.preference().await.unwrap().revision,
            ..token
        };
        assert!(schedule
            .invalidate_usage_limit(
                SelectionRequest {
                    change: SelectionChange::Agent,
                    id: "old-away"
                },
                &id.to_string(),
                Some(&row.causal_execution),
                &token,
                ScheduleActor::person(&caller("old-away")),
                row.due_at_ms
            )
            .await
            .unwrap());
        drop(connection);
        drop(schedule);
        let fixture = fixture.restart_without_schedules().await;
        assert!(fixture.switch(&id, "old-away").await.unwrap());
        assert!(fixture
            .service
            .switch_agent(
                id.clone(),
                caller("old-back"),
                AgentId::CLAUDE,
                ConversationModelId::new("test").unwrap()
            )
            .await
            .unwrap()
            .is_some());
        for request in ["old-away", "old-back"] {
            assert_eq!(
                fixture
                    .metadata
                    .selection(&id, request)
                    .await
                    .unwrap()
                    .and_then(SelectionRecord::switch)
                    .unwrap()
                    .state,
                ConversationAgentSwitchState::Applied
            );
        }
        assert!(fixture
            .metadata
            .pending_agent_switch(&id)
            .await
            .unwrap()
            .is_none());
        assert!(fixture
            .storage
            .open_creation(row.principal_id.clone(), row.execution_id.clone(), false)
            .await
            .unwrap()
            .is_none());
        let fixture = fixture.restart().await;
        let schedule = fixture.schedules(enabled).await;
        let connection =
            Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
        let now = i64::try_from(TestClock.unix_milliseconds()).unwrap();
        connection
            .execute(
                "UPDATE message SET due_at_ms=?1, fence_until_ms=?1-1 WHERE execution_id=?2",
                nessa_data::local::rusqlite::params![now, row.execution_id],
            )
            .unwrap();
        tokio::time::timeout(BOUND, fixture.service.deliver_due_scheduled())
            .await
            .unwrap();
        assert_eq!(
            schedule.status(&row.execution_id).await.unwrap().as_deref(),
            Some("refused")
        );
        let lease = fixture
            .storage
            .open_creation(row.principal_id.clone(), row.execution_id.clone(), false)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            lease
                .load_mutation(&row.execution_id)
                .await
                .unwrap()
                .unwrap()
                .outcome(),
            Some(MutationOutcome::AgentChangedBeforeAttempt)
        );
        drop(lease);
        let cause: String = connection.query_row("SELECT cause FROM audit WHERE execution_id=?1 AND after_status='refused' ORDER BY id DESC LIMIT 1", [&row.execution_id], |r| r.get(0)).unwrap();
        assert_eq!(cause, "agent_changed");
        assert!(
            !fixture.snapshot(&id).await.invocations.iter().any(|inv| inv
                .request
                .execution_id
                .as_str()
                == row.execution_id)
        );
        fixture.retire().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unread_retained_selection_evidence_holds_admission_for_bounded_retry() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    let schedule = fixture.schedules(true).await;
    fixture.blocked(&id, "unread-limit", AgentId::CLAUDE).await;
    fixture
        .service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    let row = schedule.open(&id.to_string()).await.unwrap().unwrap();
    schedule.claim_due(row.due_at_ms, 8).await.unwrap();
    assert!(schedule
        .begin_submit(&row.execution_id, row.due_at_ms)
        .await
        .unwrap());
    schedule.release_submit(&row.execution_id).await.unwrap();
    let connection =
        Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
    let now = i64::try_from(TestClock.unix_milliseconds()).unwrap();
    connection
        .execute(
            "UPDATE message SET due_at_ms=?1, fence_until_ms=?1-1 WHERE execution_id=?2",
            nessa_data::local::rusqlite::params![now, row.execution_id],
        )
        .unwrap();
    connection
        .execute_batch("DROP TABLE usage_limit_invalidation;")
        .unwrap();
    assert_eq!(fixture.service.deliver_due_scheduled().await, Some(1_000));
    let state: (String, i64, i64) = connection
        .query_row(
            "SELECT status,retry_at_ms,retry_failures FROM message WHERE execution_id=?1",
            [&row.execution_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(state, ("submitting".into(), now + 1_000, 1));
    assert!(fixture
        .storage
        .open_creation(row.principal_id.clone(), row.execution_id.clone(), false)
        .await
        .unwrap()
        .is_none());
    assert!(
        !fixture.snapshot(&id).await.invocations.iter().any(|inv| inv
            .request
            .execution_id
            .as_str()
            == row.execution_id)
    );
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fork_fetches_deferred_source_history_before_copying_it() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture
        .service
        .close(source.clone(), caller("close"))
        .await
        .unwrap();
    fixture.service.shutdown().await.unwrap();
    let handle = tokio::runtime::Handle::current();
    let fixture = Fixture::in_directory_with_wiring(fixture._directory, |storage, _, wiring| {
        wiring.before_open = Some(Arc::new(FetchingHistory {
            handle,
            storage: storage.clone(),
            source: source.to_string(),
        }));
    });
    let fork = new_id();
    let store = fixture.service.commands().unwrap();
    fixture
        .service
        .fork(
            store,
            fork.clone(),
            caller("fork"),
            source.clone(),
            None,
            false,
        )
        .await
        .unwrap();
    let view = fixture.service.read(fork, caller("read")).await.unwrap();
    let said: Vec<_> = view.handoffs[0]
        .turns
        .iter()
        .map(|turn| turn.said.clone().unwrap_or_default())
        .collect();
    assert_eq!(said, vec!["deferred history".to_owned()]);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fork_stops_when_the_deferred_source_cannot_be_fetched() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    fixture.service.shutdown().await.unwrap();
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let fixture = Fixture::in_directory_with_wiring(fixture._directory, |_, _, wiring| {
        wiring.before_open = Some(Arc::new(RefusingHistory(calls.clone())));
    });
    let store = fixture.service.commands().unwrap();
    let error = fixture
        .service
        .fork(
            store.clone(),
            new_id(),
            caller("fork"),
            source.clone(),
            None,
            false,
        )
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            CreationFailure::Target(ConversationError::DeferredSourceUnavailable)
        ),
        "{error:?}"
    );
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    let stranger = ConversationCaller {
        organization_id: OrganizationId::new("other").unwrap(),
        principal_id: PrincipalId::new("stranger").unwrap(),
        surface_id: "panel".into(),
        action_id: "fork".into(),
        person: None,
    };
    let _ = fixture
        .service
        .fork(store, new_id(), stranger, source, None, false)
        .await;
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 1);
    fixture.retire().await;
}

struct FetchingHistory {
    handle: tokio::runtime::Handle,
    storage: Arc<RecordStorage>,
    source: String,
}

impl OpenPreparation for FetchingHistory {
    fn prepare(&self, conversation_id: &str) -> Result<(), ConversationError> {
        if conversation_id != self.source {
            return Ok(());
        }
        let storage = self.storage.clone();
        let id = self.source.clone();
        self.handle
            .block_on(async move { write_deferred_turn(&storage, &id).await })
            .map_err(|_| ConversationError::Unavailable)
    }
}

struct RefusingHistory(Arc<std::sync::atomic::AtomicUsize>);

impl OpenPreparation for RefusingHistory {
    fn prepare(&self, _: &str) -> Result<(), ConversationError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(ConversationError::DeferredSourceUnavailable)
    }
}

async fn write_deferred_turn(storage: &RecordStorage, id: &str) -> Result<(), String> {
    use nessa_agent_domain::agent_execution::executions::{
        ExecutionId, Initiation, SubmissionMode,
    };
    use nessa_agent_domain::agent_execution::prompts::{PromptText, UserMessage};
    use nessa_agent_domain::agent_execution::sessions::SessionId;
    use nessa_agent_ports::agent_execution::executions::ExecutionRequest;
    use nessa_agent_ports::agent_execution::permissions::ActionContext;
    use nessa_agent_ports::agent_execution::sessions::{
        InvocationRecord, SessionChange, SessionSaveUnit, SessionStorage, SubmissionAcknowledgement,
    };

    let session = SessionId::new(id).map_err(|error| error.to_string())?;
    let lease = storage
        .open(session)
        .await
        .map_err(|error| error.to_string())?;
    let binding = lease
        .load()
        .await
        .map_err(|error| error.to_string())?
        .binding()
        .clone();
    let execution = ExecutionId::new("deferred-turn").map_err(|error| error.to_string())?;
    let record = queued_turn::waiting(InvocationRecord {
        decline: None,
        cancellation_delivery: None,
        resumed_from: None,
        target_event_offset: None,
        submission: SubmissionMode::Queued,
        request: ExecutionRequest {
            execution_id: execution.clone(),
            user_message: UserMessage::text_only(
                PromptText::new("deferred history").map_err(|error| error.to_string())?,
            ),
            estimated_input_tokens: 1,
            reserved_output_tokens: 1,
        },
        actor: ActionContext::new("person", "panel", "deferred-turn")
            .map_err(|error| error.to_string())?,
        initiation: Initiation::owner(),
        host_facts: None,
        notes: Vec::new(),
        handoff: None,
        acknowledgement: SubmissionAcknowledgement::Acknowledged,
        events: Vec::new(),
        scheduling: Vec::new(),
        provider_report: None,
        local_cancellation: None,
        stop_asked: None,
        local_outcome: None,
        result: None,
    });
    let unit = SessionSaveUnit::new(vec![SessionChange::InputAccepted(Box::new(record))])
        .map_err(|error| error.to_string())?;
    lease
        .save_changes(binding, vec![unit])
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}

struct Devices;
impl nessa_auth_pairing::application::pairing::CredentialDeviceSource for Devices {
    fn credential_device<'a>(
        &'a self,
        credential: &'a nessa_auth_ports::domain::CredentialId,
    ) -> nessa_auth_ports::application::ports::PortFuture<
        'a,
        Option<nessa_auth_pairing::application::pairing::CredentialDevice>,
    > {
        let device = (credential.as_str() == "panel")
            .then_some(nessa_auth_pairing::application::pairing::CredentialDevice::Phone);
        Box::pin(async move { Ok(device) })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_continuation_reads_back_to_the_persons_turn_and_its_device() {
    use crate::application::{
        ChainEnd, Device, TurnOrigin, EVENT_SURFACE_PREFIX, WORKFLOW_SURFACE_PREFIX,
    };
    let fixture = Fixture::with_wiring(|_, _, wiring| {
        wiring.credential_devices = Some(Arc::new(Devices));
    });
    let id = fixture.create().await;
    let schedule = fixture.schedules(true).await;
    fixture.blocked(&id, "typed-turn", AgentId::CLAUDE).await;
    fixture
        .service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    let row = schedule.open(&id.to_string()).await.unwrap().unwrap();
    assert_eq!(row.causal_execution, "typed-turn");
    schedule.claim_due(row.due_at_ms, 8).await.unwrap();
    assert!(schedule
        .begin_submit(&row.execution_id, row.due_at_ms)
        .await
        .unwrap());
    schedule.release_submit(&row.execution_id).await.unwrap();
    let connection =
        Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
    let now = i64::try_from(TestClock.unix_milliseconds()).unwrap();
    connection
        .execute(
            "UPDATE message SET due_at_ms=?1, fence_until_ms=?1-1 WHERE execution_id=?2",
            nessa_data::local::rusqlite::params![now, row.execution_id],
        )
        .unwrap();
    tokio::time::timeout(BOUND, fixture.service.deliver_due_scheduled())
        .await
        .unwrap();
    assert_eq!(
        schedule.status(&row.execution_id).await.unwrap().as_deref(),
        Some("delivered")
    );

    let chain = fixture
        .service
        .read_turn_chain(&caller("read"), id.clone(), row.execution_id.clone(), 0)
        .await
        .unwrap();
    assert_eq!(chain.end, ChainEnd::Start);
    let origins: Vec<_> = chain.turns.iter().map(|turn| turn.origin.clone()).collect();
    assert_eq!(
        origins,
        [
            TurnOrigin::Continued {
                execution: "typed-turn".into()
            },
            TurnOrigin::Person {
                device: Device::Phone
            },
        ]
    );
    assert_eq!(chain.turns[1].said, "blocked typed-turn");

    for (surface, origin) in [
        (
            format!("{EVENT_SURFACE_PREFIX}build-hook"),
            TurnOrigin::Event {
                source: "build-hook".into(),
            },
        ),
        (
            format!("{WORKFLOW_SURFACE_PREFIX}nightly"),
            TurnOrigin::Workflow {
                workflow: "nightly".into(),
            },
        ),
    ] {
        let turn = format!("{}-turn", origin.kind());
        let sender = ConversationCaller {
            surface_id: surface,
            ..caller(&turn)
        };
        fixture
            .service
            .submit(
                id.clone(),
                sender,
                turn.clone(),
                SubmittedMessage {
                    text: "build failed".into(),
                    ..Default::default()
                },
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        let chain = tokio::time::timeout(BOUND, async {
            loop {
                let reader = caller("read");
                let service = &fixture.service;
                let read = service.read_turn_chain(&reader, id.clone(), turn.clone(), 0);
                if let Ok(chain) = read.await {
                    return chain;
                }
                tokio::time::sleep(POLL).await;
            }
        })
        .await
        .expect("the turn is saved");
        assert_eq!(chain.turns[0].origin, origin);
    }
    fixture.retire().await;
}

async fn resume_refused(fixture: &Fixture, id: &ConversationId) {
    use nessa_session_view::view::ConversationStartupFailureCode;
    fixture.turn(id, "first").await;
    let slot = fixture
        .service
        .inner
        .conversations
        .lock()
        .await
        .get(id)
        .cloned()
        .unwrap();
    fixture
        .service
        .stop_and_release(
            id,
            slot,
            &caller("stop").actor().unwrap(),
            &McpAppInitiator::System,
            LeaseEndCause::Stopped,
            AgentEnd::Suspend,
        )
        .await
        .unwrap();
    assert!(matches!(
        fixture
            .service
            .start_fresh(id.clone(), caller("early"))
            .await,
        Err(ConversationError::InvalidInput)
    ));

    *fixture.claude.open_failure.lock().unwrap() =
        Some(AgentError::ContextNotRestored { diagnostic: None });
    *fixture.claude.then_open_failure.lock().unwrap() =
        Some(AgentError::Protocol("the new session did not open".into()));
    let _ = tokio::time::timeout(
        BOUND,
        fixture.service.submit(
            id.clone(),
            caller("second"),
            "second".into(),
            SubmittedMessage {
                text: "said second".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        ),
    )
    .await
    .unwrap();
    tokio::time::timeout(BOUND, async {
        loop {
            let view = fixture
                .service
                .read(id.clone(), caller("read"))
                .await
                .unwrap();
            if view.lifecycle.failure.as_ref().map(|failure| failure.code)
                == Some(ConversationStartupFailureCode::ContextNotRestored)
            {
                break;
            }
            tokio::time::sleep(POLL).await;
        }
    })
    .await
    .expect("the refused resume is shown");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_sessarea_016_a_start_fresh_that_stopped_the_agent_and_opened_none_may_have_happened()
{
    let fixture = Fixture::new();
    let id = fixture.create().await;
    resume_refused(&fixture, &id).await;
    let (metadata, deleted) = (fixture.metadata.clone(), id.clone());
    let delete = move || {
        let deletion = ConversationDeletion::new(
            OrganizationId::new("org").unwrap(),
            PrincipalId::new("person").unwrap(),
            "panel".into(),
            "delete".into(),
            1_700_000_000_200,
        )
        .unwrap();
        std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(metadata.record_deletion(&deleted, deletion))
                .unwrap()
        })
        .join()
        .unwrap();
    };
    *fixture.clock.at_next_reading.lock().unwrap() = Some(Box::new(delete));
    let failed = tokio::time::timeout(
        BOUND,
        fixture.service.start_fresh(id.clone(), caller("fresh")),
    )
    .await
    .unwrap();
    match failed {
        Err(ConversationError::AfterItBegan(cause)) => {
            assert!(matches!(*cause, ConversationError::Deleted));
        }
        other => panic!("{other:?}"),
    }
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_refused_resume_whose_new_session_fails_waits_for_start_fresh() {
    use std::sync::atomic::Ordering;
    let fixture = Fixture::new();
    let id = fixture.create().await;
    resume_refused(&fixture, &id).await;
    let submit = |action: &'static str| {
        fixture.service.submit(
            id.clone(),
            caller(action),
            action.to_owned(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: format!("said {action}"),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
    };
    let opens = fixture.claude.open_calls.load(Ordering::SeqCst);
    match tokio::time::timeout(BOUND, submit("third")).await.unwrap() {
        Err(ConversationError::Start(StartFault::ContextNotRestored { .. })) => {}
        other => panic!("a message after a refused resume is refused: {other:?}"),
    }
    assert_eq!(
        fixture.claude.open_calls.load(Ordering::SeqCst),
        opens,
        "a refused message opens nothing"
    );
    let replay = tokio::time::timeout(BOUND, submit("first")).await.unwrap();
    assert!(
        replay.is_ok(),
        "a retry of a message the agent already took is answered from its record: {replay:?}"
    );
    assert!(fixture.snapshot(&id).await.handoffs.is_empty());

    assert!(fixture
        .service
        .start_fresh(id.clone(), caller("fresh"))
        .await
        .unwrap());
    let (_, restored) = fixture
        .claude
        .provider_opens
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    assert_eq!(restored, None, "start fresh never asks to resume");
    let view = fixture
        .service
        .read(id.clone(), caller("read"))
        .await
        .unwrap();
    assert_eq!(view.handoffs.len(), 1);
    assert_eq!(view.handoffs[0].kind, ConversationHandoffKind::Restart);
    assert!(fixture
        .service
        .start_fresh(id.clone(), caller("fresh"))
        .await
        .unwrap());
    assert!(matches!(
        fixture
            .service
            .start_fresh(id.clone(), caller("stale"))
            .await,
        Err(ConversationError::InvalidInput)
    ));
    assert_eq!(fixture.snapshot(&id).await.handoffs.len(), 1);
    assert!(matches!(
        fixture.snapshot(&id).await.handoffs[0].kind,
        HandoffKind::Restart { .. }
    ));

    fixture.turn(&id, "fourth").await;
    let given = fixture
        .claude
        .messages
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    assert_eq!(given.history().unwrap().turns().len(), 1);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_refused_resume_opens_a_new_session_once_and_the_message_goes_on() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;
    let slot = fixture
        .service
        .inner
        .conversations
        .lock()
        .await
        .get(&id)
        .cloned()
        .unwrap();
    fixture
        .service
        .stop_and_release(
            &id,
            slot,
            &caller("stop").actor().unwrap(),
            &McpAppInitiator::System,
            LeaseEndCause::Stopped,
            AgentEnd::Suspend,
        )
        .await
        .unwrap();
    *fixture.claude.open_failure.lock().unwrap() =
        Some(AgentError::ContextNotRestored { diagnostic: None });

    fixture.turn(&id, "second").await;

    let opens = fixture.claude.provider_opens.lock().unwrap().clone();
    assert_eq!(
        opens.last().map(|(_, restored)| restored.clone()),
        Some(None),
        "the open after the refusal asks for a new session"
    );
    let snapshot = fixture.snapshot(&id).await;
    assert_eq!(snapshot.handoffs.len(), 1);
    assert!(matches!(
        snapshot.handoffs[0].kind,
        HandoffKind::Restart { .. }
    ));
    let given = fixture
        .claude
        .messages
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    assert_eq!(
        given.history().unwrap().turns().len(),
        1,
        "the new session is given the turn before it"
    );
    let view = fixture
        .service
        .read(id.clone(), caller("read"))
        .await
        .unwrap();
    assert_eq!(view.lifecycle.failure, None);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_040_diagnostic_not_persisted_stays_pending() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;
    let raw = Connection::open(fixture._directory.path().join("gateway/metadata.sqlite3")).unwrap();
    raw.execute_batch("CREATE TRIGGER block_code BEFORE UPDATE OF failure_code ON agent_switches BEGIN SELECT RAISE(ABORT,'fail'); END;").unwrap();
    *fixture.codex.open_failure.lock().unwrap() =
        Some(AgentError::AuthenticationRequired { diagnostic: None });
    let result = fixture.switch(&id, "switch").await;
    assert!(
        matches!(result, Err(ConversationError::Unavailable)),
        "{result:?}"
    );
    let pending = fixture
        .metadata
        .pending_agent_switch(&id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(pending.failure_code, None);
    assert_eq!(pending.request_id, "switch");
    raw.execute_batch("DROP TRIGGER block_code").unwrap();
    drop(raw);
    *fixture.codex.open_failure.lock().unwrap() =
        Some(AgentError::AuthenticationRequired { diagnostic: None });
    for _ in 0..2 {
        let retry = fixture.switch(&id, "switch").await;
        assert!(
            matches!(
                retry,
                Err(ConversationError::SelectionNotApplied {
                    code: SessionErrorCode::AgentSignInRequired
                })
            ),
            "{retry:?}"
        );
    }
    assert!(fixture
        .metadata
        .pending_agent_switch(&id)
        .await
        .unwrap()
        .is_none());
    assert!(fixture.snapshot(&id).await.handoffs.is_empty());
    fixture.retire().await;
}

impl Fixture {
    fn with_models(mut self) -> Self {
        Arc::get_mut(&mut self.service.inner).unwrap().agents =
            crate::conversation_test_support::mode_agents(
                self.claude.clone(),
                Arc::new(crate::conversation_test_support::AcceptingAudit),
            );
        self
    }

    fn invalidations(&self, request: &str) -> Vec<String> {
        let db =
            Connection::open(self._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
        let mut query = db
            .prepare("SELECT selection_kind FROM usage_limit_invalidation WHERE request_id = ?1")
            .unwrap();
        query
            .query_map([request], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }
}

async fn recover_scheduled_fallback(transferred: bool) {
    use crate::application::{
        ConversationModelApplication, ConversationModelRequest, ConversationModelRequestState,
    };
    use nessa_agent_ports::agent_execution::providers::ProviderIdentity;
    use nessa_conversation_core::selection::Cause;

    let fixture = Fixture::new().with_models();
    let id = fixture.create().await;
    let schedule = fixture.schedules(true).await;
    fixture.blocked(&id, "blocked-turn", AgentId::CLAUDE).await;
    fixture
        .service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    let row = schedule.open(&id.to_string()).await.unwrap().unwrap();
    drop(schedule);
    let before = fixture.snapshot(&id).await.provider;
    let actor = caller("scheduled-choice");
    let m = ConversationModelRequest {
        conversation_id: id.clone(),
        organization_id: actor.organization_id,
        initiator_principal_id: actor.principal_id,
        initiator_surface_id: actor.surface_id,
        request_id: actor.action_id,
        agent: AgentId::CLAUDE,
        prior_model: ConversationModelId::new("test").unwrap(),
        requested_model: ConversationModelId::new("second-model").unwrap(),
        prior_approval_mode: ConversationApprovalMode::Ask,
        requested_identity: ProviderIdentity::new(before.name(), "second-model", before.context())
            .unwrap(),
        prior_identity: before,
        state: ConversationModelRequestState::Pending,
        requested_at_ms: 42,
        application: None,
        recovery: None,
        terminal_failure_code: None,
    };
    fixture
        .metadata
        .begin_model_change(m.clone())
        .await
        .unwrap();
    fixture
        .metadata
        .observe_model_application(
            &id,
            &m.request_id,
            ConversationModelApplication::Refused(Cause::ProviderDeclined),
        )
        .await
        .unwrap();
    if transferred {
        fixture
            .metadata
            .hand_off_model_request(ConversationAgentSwitch {
                conversation_id: id.clone(),
                organization_id: m.organization_id,
                initiator_principal_id: m.initiator_principal_id,
                initiator_surface_id: m.initiator_surface_id,
                request_id: m.request_id.clone(),
                prior_identity: m.prior_identity,
                catalog_identity: m.requested_identity.clone(),
                requested_identity: Some(m.requested_identity),
                prior_agent: m.agent,
                requested_agent: m.agent,
                prior_model: m.prior_model,
                requested_model: m.requested_model,
                prior_mode: m.prior_approval_mode,
                target_mode: ConversationApprovalMode::Ask,
                origin: SwitchOrigin::SetModelFallback,
                state: ConversationAgentSwitchState::Pending,
                failure_code: None,
                requested_at_ms: m.requested_at_ms,
            })
            .await
            .unwrap();
    }
    let fixture = fixture.restart().await.with_models();
    let schedule = fixture.schedules(true).await;
    let db = Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
    db.execute(
        "UPDATE message SET due_at_ms = ?1 WHERE execution_id = ?2",
        nessa_data::local::rusqlite::params![
            i64::try_from(TestClock.unix_milliseconds()).unwrap(),
            row.execution_id
        ],
    )
    .unwrap();
    fixture.service.deliver_due_scheduled().await;
    let saved = fixture
        .metadata
        .selection(&id, &m.request_id)
        .await
        .unwrap()
        .unwrap();
    let SelectionRecord::Switch(s, Some(native)) = saved else {
        panic!("{saved:?}")
    };
    assert_eq!(native.state, ConversationModelRequestState::HandedOff);
    assert_eq!(s.state, ConversationAgentSwitchState::Applied);
    assert_eq!(s.origin, SwitchOrigin::SetModelFallback);
    assert_eq!(fixture.record(&id).await.model().as_str(), "second-model");
    assert!(fixture.claude.model_updates.lock().unwrap().is_empty());
    assert_eq!(fixture.invalidations(&m.request_id), ["agent"]);
    assert!(schedule.open(&id.to_string()).await.unwrap().is_none());
    assert!(
        !fixture.snapshot(&id).await.invocations.iter().any(|inv| inv
            .request
            .execution_id
            .as_str()
            == row.execution_id)
    );
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_060_scheduled_delivery_meets_pending_fallback() {
    recover_scheduled_fallback(true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_060_scheduled_delivery_meets_s13() {
    recover_scheduled_fallback(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_040_one_invalidation_per_selection() {
    for (direct, fallback, kind) in [
        (false, false, "model"),
        (true, false, "agent"),
        (false, true, "agent"),
    ] {
        let fixture = Fixture::new().with_models();
        let id = fixture.create().await;
        let _schedule = fixture.schedules(true).await;
        fixture.blocked(&id, "blocked-turn", AgentId::CLAUDE).await;
        fixture.claude.no_live_model.store(direct, Ordering::SeqCst);
        fixture
            .claude
            .decline_model
            .store(fallback, Ordering::SeqCst);
        for attempt in 0..2 {
            let result = fixture
                .service
                .set_model(
                    id.clone(),
                    caller("invalidation"),
                    Some(AgentId::CLAUDE),
                    ConversationModelId::new("second-model").unwrap(),
                )
                .await;
            if let Err(error) = result {
                let saved = fixture.metadata.selection(&id, "invalidation").await;
                let live = fixture
                    .service
                    .live_now(&id, &caller("status"))
                    .await
                    .unwrap();
                let phase = live.map(|session| session.agent.state().phase());
                panic!("direct={direct} fallback={fallback} attempt={attempt} {phase:?} {error:?} {saved:?}");
            }
            assert_eq!(fixture.invalidations("invalidation"), [kind]);
        }
        fixture.retire().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_060_competing_settlement_one_invalidation() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    let _schedule = fixture.schedules(true).await;
    fixture.blocked(&id, "blocked-turn", AgentId::CLAUDE).await;
    let db = Connection::open(fixture._directory.path().join("gateway/metadata.sqlite3")).unwrap();
    db.execute_batch("CREATE TRIGGER block_applied BEFORE UPDATE ON agent_switches WHEN NEW.state = 'applied' BEGIN SELECT RAISE(ABORT,'fail'); END;").unwrap();
    assert!(fixture.switch(&id, "compete").await.is_err());
    let s = fixture
        .metadata
        .pending_agent_switch(&id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fixture.snapshot(&id).await.handoffs.len(), 1);
    db.execute_batch("DROP TRIGGER block_applied").unwrap();
    let actor = caller("compete").actor().unwrap();
    let (completion, waiter) = tokio::join!(
        fixture.service.settle_if_saved(&id, &s),
        fixture.service.settle_switch(&id, &s, &actor, None)
    );
    let applied = completion.unwrap().unwrap();
    assert_eq!(applied, waiter.unwrap());
    assert_eq!(applied.state, ConversationAgentSwitchState::Applied);
    assert_eq!(fixture.invalidations("compete"), ["agent"]);
    fixture.retire().await;
}

async fn saved_mode_before_commit() -> (Fixture, ConversationId, ConversationModelId) {
    let fixture = Fixture::without_schedules().with_models();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;
    fixture
        .service
        .set_approval_mode(id.clone(), caller("full"), ConversationApprovalMode::Full)
        .await
        .unwrap();
    fixture.claude.no_live_model.store(true, Ordering::SeqCst);
    let db = Connection::open(fixture._directory.path().join("gateway/metadata.sqlite3")).unwrap();
    db.execute_batch("CREATE TRIGGER block_applied BEFORE UPDATE ON agent_switches WHEN NEW.state = 'applied' BEGIN SELECT RAISE(ABORT,'fail'); END;").unwrap();
    let model = ConversationModelId::new("second-model").unwrap();
    assert!(fixture
        .service
        .set_model(
            id.clone(),
            caller("saved"),
            Some(AgentId::CLAUDE),
            model.clone()
        )
        .await
        .is_err());
    assert_eq!(fixture.snapshot(&id).await.handoffs.len(), 1);
    assert_eq!(
        fixture.record(&id).await.approval_mode(),
        ConversationApprovalMode::Full
    );
    let fixture = fixture.restart().await.with_models();
    db.execute_batch("DROP TRIGGER block_applied").unwrap();
    (fixture, id, model)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn restored_switch_requires_both_admitted_provider_identities() {
    let (fixture, id, model) = saved_mode_before_commit().await;
    let db = Connection::open(fixture._directory.path().join("gateway/metadata.sqlite3")).unwrap();
    let _schedule = fixture.schedules(true).await;
    for field in [
        "prior_provider",
        "requested_provider",
        "prior_context",
        "requested_context",
    ] {
        let original: String = db
            .query_row(
                &format!("SELECT {field} FROM agent_switches WHERE request_id='saved'"),
                [],
                |row| row.get(0),
            )
            .unwrap();
        let update = format!("UPDATE agent_switches SET {field}=?1 WHERE request_id='saved'");
        db.execute(&update, ["other"]).unwrap();
        let result = fixture
            .service
            .set_model(
                id.clone(),
                caller("saved"),
                Some(AgentId::CLAUDE),
                model.clone(),
            )
            .await;
        assert!(
            matches!(
                result,
                Err(ConversationError::Storage(StorageError::IdentityMismatch))
            ),
            "{field}: {result:?}"
        );
        let current = fixture.record(&id).await;
        assert_eq!(current.model().as_str(), "test");
        assert_eq!(current.approval_mode(), ConversationApprovalMode::Full);
        assert!(fixture
            .metadata
            .pending_agent_switch(&id)
            .await
            .unwrap()
            .is_some());
        assert_eq!(fixture.claude.open_calls.load(Ordering::SeqCst), 0);
        assert!(fixture.invalidations("saved").is_empty());
        db.execute(&update, [original]).unwrap();
    }
    fixture.retire().await;
}

async fn recover_saved_mode(drop_target: bool) {
    let (fixture, id, model) = saved_mode_before_commit().await;
    if drop_target {
        *fixture.claude.target_error.lock().unwrap() =
            Some(ConversationError::ApprovalModeUnavailable);
    }
    let selected = fixture
        .service
        .set_model(
            id.clone(),
            caller("saved"),
            Some(AgentId::CLAUDE),
            model.clone(),
        )
        .await
        .unwrap();
    assert_eq!(selected.approval_mode, ConversationApprovalMode::Ask);
    assert_eq!(fixture.claude.open_calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        fixture.record(&id).await.approval_mode(),
        selected.approval_mode
    );
    assert_eq!(fixture.record(&id).await.model(), &model);
    if drop_target {
        let view = fixture.service.read(id, caller("read")).await.unwrap();
        assert_eq!(
            view.lifecycle.phase,
            nessa_session_view::view::ConversationLifecyclePhase::Absent
        );
        assert_eq!(
            view.selection.map(|selection| selection.model),
            Some(model.as_str().to_owned())
        );
        assert_eq!(fixture.claude.open_calls.load(Ordering::SeqCst), 0);
    }
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_050_crash_after_attach_settles_target_mode() {
    recover_saved_mode(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_050_catalog_drops_target_after_save() {
    recover_saved_mode(true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_060_prior_stop_audit_blocks_opening_across_reopen_and_delivery() {
    use crate::application::SwitchAuditPhase;
    use crate::conversation_test_support::RecordingModeAudit;
    let audit = Arc::new(RecordingModeAudit::default());
    *audit.refuse_switch_phase.lock().unwrap() = Some(SwitchAuditPhase::PriorStopped);
    let mut fixture = Fixture::new();
    Arc::get_mut(&mut fixture.service.inner).unwrap().mode_audit = audit.clone();
    let id = fixture.create().await;
    let schedule = fixture.schedules(true).await;
    fixture.blocked(&id, "blocked", AgentId::CLAUDE).await;
    fixture
        .service
        .reconcile_usage_limit_schedule(&id)
        .await
        .unwrap();
    let row = schedule.open(&id.to_string()).await.unwrap().unwrap();
    drop(schedule);
    assert!(matches!(
        fixture.switch(&id, "audit").await,
        Err(ConversationError::Audit)
    ));
    assert_eq!(fixture.codex.open_calls.load(Ordering::SeqCst), 0);
    let mut fixture = fixture.restart().await;
    Arc::get_mut(&mut fixture.service.inner).unwrap().mode_audit = audit.clone();
    let _schedule = fixture.schedules(true).await;
    assert!(matches!(
        fixture.switch(&id, "audit").await,
        Err(ConversationError::Audit)
    ));
    assert!(matches!(
        fixture.service.resolve(&id, &caller("other")).await,
        Err(ConversationError::RequestConflict)
    ));
    let db = Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
    assert_eq!(
        db.execute(
            "UPDATE message SET due_at_ms = ?1 WHERE execution_id = ?2",
            nessa_data::local::rusqlite::params![
                i64::try_from(TestClock.unix_milliseconds()).unwrap(),
                row.execution_id
            ]
        )
        .unwrap(),
        1
    );
    fixture.service.deliver_due_scheduled().await;
    assert_eq!(fixture.codex.open_calls.load(Ordering::SeqCst), 0);
    assert!(fixture
        .metadata
        .pending_agent_switch(&id)
        .await
        .unwrap()
        .is_some());
    *audit.refuse_switch_phase.lock().unwrap() = None;
    assert!(fixture.switch(&id, "audit").await.unwrap());
    assert_eq!(fixture.codex.open_calls.load(Ordering::SeqCst), 1);
    assert_eq!(fixture.invalidations("audit"), ["agent"]);
    let phases: Vec<_> = audit
        .switches
        .lock()
        .unwrap()
        .iter()
        .map(|(_, phase, _)| *phase)
        .collect();
    let stopped = phases
        .iter()
        .position(|p| *p == SwitchAuditPhase::PriorStopped)
        .unwrap();
    let opened = phases
        .iter()
        .position(|p| *p == SwitchAuditPhase::Opened)
        .unwrap();
    assert!(stopped < opened);
    fixture.retire().await;
}

#[tokio::test]
async fn spec_model_040_retained_failure_retries_its_diagnostic_before_settlement() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;
    fixture.interrupt_switch(&id).await;
    let raw = Connection::open(fixture._directory.path().join("gateway/metadata.sqlite3")).unwrap();
    raw.execute_batch("CREATE TRIGGER block_code BEFORE UPDATE OF failure_code ON agent_switches BEGIN SELECT RAISE(ABORT,'fail'); END;").unwrap();
    let slot = Arc::new(Slot::new(1));
    slot.started.store(true, Ordering::SeqCst);
    slot.acquisition
        .complete(true, fixture.service.inner.deletion_budgets.stop)
        .await;
    assert!(slot
        .value
        .set(Err(OpeningFailure {
            pending_diagnostic: Some(Box::new(
                fixture
                    .metadata
                    .pending_agent_switch(&id)
                    .await
                    .unwrap()
                    .unwrap()
            )),
            cause: ConversationError::ApprovalModeUncertain,
            holds: true,
        }))
        .is_ok());
    fixture
        .service
        .inner
        .conversations
        .lock()
        .await
        .insert(id.clone(), slot.clone());
    for expected in [None, Some(SessionErrorCode::ApprovalModeUncertain)] {
        if expected.is_some() {
            raw.execute_batch("DROP TRIGGER block_code").unwrap();
        }
        assert!(matches!(
            fixture.switch(&id, "interrupted").await,
            Err(ConversationError::Unavailable)
        ));
        assert_eq!(
            fixture
                .metadata
                .pending_agent_switch(&id)
                .await
                .unwrap()
                .unwrap()
                .failure_code,
            expected
        );
        assert!(Arc::ptr_eq(
            &slot,
            &fixture.service.inner.conversations.lock().await[&id]
        ));
    }
    fixture.service.release_slot(&id, &slot).await;
    for _ in 0..2 {
        assert!(matches!(
            fixture.switch(&id, "interrupted").await,
            Err(ConversationError::SelectionNotApplied {
                code: SessionErrorCode::ApprovalModeUncertain
            })
        ));
    }
    assert_eq!(fixture.codex.open_calls.load(Ordering::SeqCst), 0);
    fixture.retire().await;
}

#[tokio::test]
async fn spec_model_040_applied_replay_ignores_the_new_selections_broken_schedule() {
    let fixture = Fixture::new().with_models();
    let id = fixture.create().await;
    let _schedule = fixture.schedules(true).await;
    fixture.turn(&id, "first").await;
    let select = |request: &str, model: &str| {
        fixture.service.set_model(
            id.clone(),
            caller(request),
            Some(AgentId::CLAUDE),
            ConversationModelId::new(model).unwrap(),
        )
    };
    let original = select("r1", "second-model").await.unwrap();
    select("r2", "test").await.unwrap();
    let db = Connection::open(fixture._directory.path().join("gateway/scheduled.sqlite3")).unwrap();
    db.execute_batch(
        "ALTER TABLE preference RENAME TO unavailable; ALTER TABLE message RENAME TO offline;",
    )
    .unwrap();
    let replay = select("r1", "second-model").await.unwrap();
    assert_eq!(replay, original);
    assert_eq!(fixture.record(&id).await.model().as_str(), "test");
    assert_eq!(fixture.claude.model_updates.lock().unwrap().len(), 2);
    assert_eq!(fixture.invalidations("r1"), ["model"]);
    assert_eq!(fixture.invalidations("r2"), ["model"]);
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_model_060_retry_stops_retained_prior_before_audit() {
    use crate::application::SwitchAuditPhase;
    use crate::conversation_test_support::RecordingModeAudit;
    let audit = Arc::new(RecordingModeAudit::default());
    *audit.refuse_switch_phase.lock().unwrap() = Some(SwitchAuditPhase::Requested);
    let mut fixture = Fixture::new();
    Arc::get_mut(&mut fixture.service.inner).unwrap().mode_audit = audit.clone();
    let id = fixture.create().await;
    fixture.turn(&id, "first").await;
    let prior = fixture.service.inner.conversations.lock().await[&id].clone();
    let raw = Connection::open(fixture._directory.path().join("gateway/metadata.sqlite3")).unwrap();
    raw.execute_batch("CREATE TRIGGER block_code BEFORE UPDATE OF failure_code ON agent_switches BEGIN SELECT RAISE(ABORT,'fail'); END;").unwrap();
    assert!(matches!(
        fixture.switch(&id, "audit").await,
        Err(ConversationError::Unavailable)
    ));
    assert_eq!(fixture.claude.close_calls.load(Ordering::SeqCst), 0);
    raw.execute_batch("DROP TRIGGER block_code").unwrap();
    *audit.refuse_switch_phase.lock().unwrap() = None;
    let (resume, gate) = tokio::sync::oneshot::channel();
    *fixture.claude.close_gate.lock().unwrap() = Some(gate);
    {
        let retry = fixture.switch(&id, "audit");
        tokio::pin!(retry);
        tokio::select! {
            _=async {while fixture.claude.close_calls.load(Ordering::SeqCst)==0 {tokio::task::yield_now().await;}} => (),
            result=&mut retry => panic!("answered before prior release {result:?}"),
        }
        assert!(Arc::ptr_eq(
            &prior,
            &fixture.service.inner.conversations.lock().await[&id]
        ));
        assert_eq!(fixture.codex.open_calls.load(Ordering::SeqCst), 0);
        assert!(!audit
            .switches
            .lock()
            .unwrap()
            .iter()
            .any(|(_, phase, _)| *phase == SwitchAuditPhase::PriorStopped));
        drop(prior);
        resume.send(()).unwrap();
        assert!(retry.await.unwrap());
    }
    assert!(audit
        .switches
        .lock()
        .unwrap()
        .iter()
        .any(|(_, phase, _)| *phase == SwitchAuditPhase::PriorStopped));
    assert_eq!(fixture.codex.open_calls.load(Ordering::SeqCst), 1);
    fixture.retire().await;
}

#[tokio::test]
async fn a_changed_prior_identity_prevents_a_new_handoff() {
    let fixture = Fixture::new();
    let id = fixture.create().await;
    fixture.interrupt_switch(&id).await;
    let before = fixture.snapshot(&id).await;
    let db = Connection::open(fixture._directory.path().join("gateway/metadata.sqlite3")).unwrap();
    db.execute(
        "UPDATE agent_switches SET prior_context='other' WHERE request_id='interrupted'",
        [],
    )
    .unwrap();
    assert!(matches!(
        fixture.switch(&id, "interrupted").await,
        Err(ConversationError::Storage(StorageError::IdentityMismatch))
    ));
    assert_eq!(fixture.codex.open_calls.load(Ordering::SeqCst), 0);
    assert_eq!(fixture.record(&id).await.agent(), Some(AgentId::CLAUDE));
    assert_eq!(fixture.snapshot(&id).await, before);
    assert!(fixture
        .metadata
        .pending_agent_switch(&id)
        .await
        .unwrap()
        .is_some());
    fixture.retire().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn transcript_pages_keep_the_root_and_parent_of_a_nested_fork() {
    let fixture = Fixture::new();
    let source = fixture.create().await;
    let service = &fixture.service;
    let read = caller("read");
    let original = service
        .read_transcript(&source, &read, None, None, false, None)
        .await
        .unwrap();
    assert_eq!(original.root_session_id, source.to_string());
    assert!(original.parent_session_id.is_none());
    assert!(original.items.is_empty());
    fixture.turn(&source, "first").await;
    let store = service.commands().unwrap();
    let parent = new_id();
    let child = new_id();
    service
        .fork(
            store.clone(),
            parent.clone(),
            caller("first-fork"),
            source.clone(),
            None,
            false,
        )
        .await
        .unwrap();
    fixture.turn(&parent, "second").await;
    service
        .fork(
            store,
            child.clone(),
            caller("next-fork"),
            parent.clone(),
            None,
            false,
        )
        .await
        .unwrap();
    fixture.turn(&parent, "private").await;
    fixture.turn(&child, "third").await;
    service
        .delete(source.clone(), caller("delete-source"))
        .await
        .unwrap();
    let fixture = fixture.restart().await;
    let service = &fixture.service;
    assert!(service
        .read_transcript(&source, &read, None, None, false, None)
        .await
        .is_err());
    assert!(service
        .committed_history(&source)
        .await
        .unwrap()
        .is_none_or(|history| history
            .snapshot()
            .is_none_or(|snapshot| snapshot.invocations.is_empty())));
    let latest = service
        .read_transcript(&child, &read, None, Some(1), false, None)
        .await
        .unwrap();
    assert_eq!(latest.parent_session_id, Some(parent.to_string()));
    assert_eq!(latest.root_session_id, source.to_string());
    assert_eq!(latest.items[0].said, "said third");
    assert!(latest.items[0].tools.is_none());
    assert_eq!(latest.next, Some(2));
    fixture.turn(&child, "fourth").await;
    let earlier = service
        .read_transcript(&child, &read, latest.next, None, true, None)
        .await
        .unwrap();
    assert_eq!(
        earlier
            .items
            .iter()
            .map(|t| t.said.as_str())
            .collect::<Vec<_>>(),
        ["said second", "said first"]
    );
    assert_eq!(earlier.next, None);
    let hits = service
        .read_transcript(&child, &read, None, None, false, Some("SaId THI"))
        .await
        .unwrap();
    assert_eq!(hits.items.len(), 1);
    assert!(hits.items[0].tools.is_some());
    assert!(service
        .read_transcript(&child, &read, None, None, true, Some("private"))
        .await
        .unwrap()
        .items
        .is_empty());
    for (before, limit, q) in [
        (Some(20), None, None),
        (None, Some(0), None),
        (None, Some(51), None),
        (None, None, Some(" ")),
    ] {
        assert!(matches!(
            service
                .read_transcript(&child, &read, before, limit, false, q)
                .await,
            Err(ConversationError::InvalidInput)
        ));
    }
    let stranger = ConversationCaller {
        principal_id: PrincipalId::new("stranger").unwrap(),
        ..caller("read")
    };
    assert!(service
        .read_transcript(&child, &stranger, None, None, true, None)
        .await
        .is_err());
}
