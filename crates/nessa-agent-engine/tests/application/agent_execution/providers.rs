mod deletion;
mod opening;
mod stand_in;

use super::support::*;
use nessa_agent_engine::agent_execution::agents::Agent;
use nessa_agent_engine::agent_execution::providers::HarnessHostIdentity;
use nessa_agent_engine::agent_execution::providers::OperationCapabilities;
use nessa_agent_engine::agent_execution::providers::{ProviderOpenFuture, ProviderOpenRequest};
use nessa_agent_engine::agent_execution::sessions::{SessionChange, SessionSaveUnit};
use nessa_agent_ports::agent_execution::sessions::queued_turn;
use nessa_session_store::InMemoryStorage;

#[tokio::test]
async fn capability_admission_is_independent_of_provider_or_transport() {
    let session = Arc::new(RecordingSession {
        prompts: AtomicUsize::new(0),
    });
    let agent = provider_agent(session.clone()).await;
    assert_eq!(
        agent.operation_capabilities(),
        OperationCapabilities::default()
    );
    let input = ExecutionRequest {
        execution_id: ExecutionId::new("execution").unwrap(),
        user_message: UserMessage::text_only(PromptText::new("hello").unwrap()),
        estimated_input_tokens: 900,
        reserved_output_tokens: 100,
    };
    for rejected in [
        ExecutionRequest {
            estimated_input_tokens: 901,
            ..input.clone()
        },
        ExecutionRequest {
            reserved_output_tokens: 0,
            ..input.clone()
        },
    ] {
        assert!(matches!(
            agent
                .invoke(rejected, Submitter::owner(close_action()))
                .await,
            Err(AgentError::InvalidInput(_))
        ));
    }
    assert_eq!(session.prompts.load(Ordering::SeqCst), 0);
    assert_eq!(
        agent
            .invoke(input, Submitter::owner(close_action()))
            .await
            .unwrap(),
        ExecutionOutcome::Completed
    );
    assert_eq!(session.prompts.load(Ordering::SeqCst), 1);
    assert_eq!(
        agent.capabilities().limits(),
        TokenLimits::new(1000, 100).unwrap()
    );
}

#[tokio::test]
async fn adapter_substitution_keeps_instances_and_controls_isolated() {
    let recording = Arc::new(RecordingSession {
        prompts: AtomicUsize::new(0),
    });
    let online = provider_agent(recording.clone()).await;
    let offline = provider_agent(Arc::new(OfflineSession)).await;
    let input = ExecutionRequest {
        execution_id: ExecutionId::new("execution").unwrap(),
        user_message: UserMessage::text_only(PromptText::new("hello").unwrap()),
        estimated_input_tokens: 1,
        reserved_output_tokens: 100,
    };
    assert_eq!(
        offline
            .invoke(input.clone(), Submitter::owner(close_action()))
            .await,
        Err(AgentError::Closed)
    );
    assert_eq!(recording.prompts.load(Ordering::SeqCst), 0);
    assert_eq!(
        online
            .invoke(input, Submitter::owner(close_action()))
            .await
            .unwrap(),
        ExecutionOutcome::Completed
    );
    assert_eq!(
        online
            .answer_permission(PermissionAnswer {
                key: None,
                attribution: attribution(),
                execution_id: ExecutionId::new("write").unwrap(),
                id: PermissionId::new("1").unwrap(),
                option_id: PermissionOptionId::new("approve-one").unwrap()
            })
            .await
            .unwrap_err()
            .error(),
        &AgentError::StalePermission
    );
    assert_eq!(
        offline
            .answer_permission(PermissionAnswer {
                key: None,
                attribution: attribution(),
                execution_id: ExecutionId::new("write").unwrap(),
                id: PermissionId::new("1").unwrap(),
                option_id: PermissionOptionId::new("approve-one").unwrap()
            })
            .await
            .unwrap_err()
            .error(),
        &AgentError::Closed
    );
    assert_eq!(
        online.close(close_action()).await.unwrap(),
        CloseOutcome { forced: false }
    );
    assert_eq!(
        offline.close(close_action()).await,
        Err(AgentError::CleanupUncertain)
    );
}

struct TestProvider(Arc<dyn ProviderSessionBackend>);
struct EmptyEvents;
impl ExecutionEventStream for EmptyEvents {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        Box::pin(async { Ok(None) })
    }
}
impl AgentProvider for TestProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("test", "test", "test").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        capabilities_ref()
    }
    fn open(&self, _request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async {
            Ok(OpenedProviderSession {
                session: ProviderSession::new(
                    ExecutionSessionId::new("fixture").unwrap(),
                    self.0.clone(),
                    capabilities(),
                ),
                events: Box::new(EmptyEvents),
            })
        })
    }
}
pub(super) async fn provider_agent(backend: Arc<dyn ProviderSessionBackend>) -> Agent {
    let manager = SessionManager::open(
        None,
        Arc::new(InMemoryStorage::new()),
        std::sync::Arc::new(
            nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
        ),
    )
    .await
    .unwrap();
    attached_agent(Arc::new(TestProvider(backend)), manager)
        .await
        .unwrap()
}

/// Restore a review that was retained before a prior surface published it.
pub(super) async fn provider_agent_with_review(
    backend: Arc<dyn ProviderSessionBackend>,
    review: ExecutionEvent,
) -> Agent {
    let provider = Arc::new(TestProvider(backend));
    let storage = Arc::new(InMemoryStorage::new());
    let id = SessionId::new("retained-review").unwrap();
    let lease = storage.open(id.clone()).await.unwrap();
    let snapshot = SessionSnapshot {
        model_change: None,
        current_configuration: None,
        queue_history: Vec::new(),
        id: id.clone(),
        provider: provider.identity(),
        provider_context: ProviderContext::recorded_after(
            ExecutionSessionId::new("fixture").unwrap(),
            0,
        ),
        invocations: vec![queued_turn::dispatched(InvocationRecord {
            decline: None,
            cancellation_delivery: None,
            resumed_from: None,
            target_event_offset: None,
            submission: SubmissionMode::Queued,
            request: ExecutionRequest {
                execution_id: review.execution_id().clone(),
                user_message: UserMessage::text_only(PromptText::new("reviewed input").unwrap()),
                estimated_input_tokens: 1,
                reserved_output_tokens: 1,
            },
            actor: close_action(),
            initiation: Initiation::owner(),
            host_facts: None,
            notes: Vec::new(),
            handoff: None,
            acknowledgement: SubmissionAcknowledgement::Pending,
            events: vec![review],
            scheduling: Vec::new(),
            provider_report: None,
            local_cancellation: None,
            stop_asked: None,
            local_outcome: None,
            result: None,
        })],
        lease: None,
        handoffs: Vec::new(),
        plan: None,
        earlier_plans: Vec::new(),
        views: Vec::new(),
        turn_outcomes: Vec::new(),
        posts: None,
        notes: Vec::new(),
    };
    let mut accepted = queued_turn::waiting(snapshot.invocations[0].clone());
    accepted.events.clear();
    let dispatch = queued_turn::dispatch(&accepted);
    let mut changes = vec![
        SessionChange::Opened {
            id: id.clone(),
            provider: snapshot.provider.clone(),
            context: snapshot.provider_context.clone(),
        },
        SessionChange::InputAccepted(Box::new(accepted)),
    ];
    changes.extend(dispatch);
    changes.push(SessionChange::ProviderObservation(
        snapshot.invocations[0].events[0].clone(),
    ));
    let unit = SessionSaveUnit::new(changes).unwrap();
    let original = lease.load().await.unwrap().binding().clone();
    lease.save_changes(original, vec![unit]).await.unwrap();
    drop(lease);
    let manager = SessionManager::open(
        Some(id),
        storage,
        std::sync::Arc::new(
            nessa_agent_engine::agent_execution::sessions::RuntimeMessageCommitClock::new(),
        ),
    )
    .await
    .unwrap();
    attached_agent(provider, manager).await.unwrap()
}
