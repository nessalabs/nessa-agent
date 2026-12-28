use super::*;
use crate::application::session_key::conversation_session;
use crate::application::SubmittedMessage;
use crate::application::{
    ConversationModelRequest, ConversationModelRequestState, ConversationRepository,
};
use crate::conversation_test_support::{
    mode_agents, AcceptingCreationAudit, AcceptingDeletionAudit, MemoryListing, MemoryRepository,
    MemorySummaries, RecordingFileLinkAudit, RecordingModeAudit, RecordingModeExecutionAudit,
    RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS,
};
use crate::infrastructure::LocalConversationStore;
use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
use nessa_agent_ports::agent_execution::providers::CloseOutcome;
use nessa_session_view::domain::ConversationModelId;
use uuid::Uuid;

fn start_model_run(
    metadata: Arc<LocalConversationStore>,
    storage: Arc<InMemoryStorage>,
    marks: Arc<MemoryMarks>,
) -> (ConversationService, Arc<ProviderFactory>) {
    let provider = Arc::new(ProviderFactory::default());
    let execution_audit = Arc::new(RecordingModeExecutionAudit::default());
    let summaries = Arc::new(MemorySummaries::default());
    let repository = Arc::new(MemoryRepository::default());
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: access_policy(),
            agents: mode_agents(provider.clone(), execution_audit),
            storage,
            metadata,
            mode_audit: Arc::new(RecordingModeAudit::default()),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: summaries.clone(),
            listing: Arc::new(MemoryListing {
                repository,
                summaries,
            }),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
        crate::application::ConversationWiring {
            unfinished_turns: Some(crate::application::UnfinishedTurnsWiring {
                marks,
                backoff: FailureBackoff {
                    first: Duration::from_secs(3600),
                    most: Duration::from_secs(3600),
                    attempts: 8,
                },
            }),
            ..Default::default()
        },
    )
    .unwrap();
    (service, provider)
}

async fn startup_model_evidence(reconcile_before_start: bool) {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let metadata = Arc::new(
        LocalConversationStore::open(&private.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(access_policy()),
    );
    let storage = Arc::new(InMemoryStorage::new());
    let marks = Arc::new(MemoryMarks::default());
    let (first, provider) = start_model_run(metadata.clone(), storage.clone(), marks.clone());
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    first
        .create(
            id.clone(),
            caller("create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (release, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    *provider.execution_updates.lock().unwrap() =
        vec![ExecutionUpdate::Finished(ExecutionOutcome::Cancelled)];
    *provider.execution_reply.lock().unwrap() = Some(ProviderExecutionReply::Finished(
        ExecutionReport::cancelled_locally(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    ));
    first
        .submit(
            id.clone(),
            caller("work"),
            "owed-model".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "Finish the admitted A work".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(BOUND, provider.execution_started.notified())
        .await
        .unwrap();
    let live = first
        .live_now(&id, &caller("inspect"))
        .await
        .unwrap()
        .unwrap();
    let record = ConversationRepository::load(metadata.as_ref(), &id)
        .await
        .unwrap()
        .unwrap();
    let configured = first
        .inner
        .agents
        .resolve_model(record.agent().unwrap(), "second-model", &Default::default())
        .await
        .unwrap();
    let target = live.lease.model_provider(configured.provider).unwrap();
    let actor = caller("retained-model-intent");
    let intent = ConversationModelRequest {
        recovery: None,
        terminal_failure_code: None,
        agent: record.agent().unwrap(),
        conversation_id: id.clone(),
        organization_id: actor.organization_id.clone(),
        request_id: actor.action_id.clone(),
        initiator_principal_id: actor.principal_id.clone(),
        initiator_surface_id: actor.surface_id.clone(),
        prior_identity: live.agent.about().agent().clone(),
        requested_identity: target.identity(),
        prior_model: record.model().clone(),
        prior_approval_mode: record.approval_mode(),
        requested_model: ConversationModelId::new("second-model").unwrap(),
        state: ConversationModelRequestState::Pending,
        application: None,
        requested_at_ms: first.inner.clock.unix_milliseconds(),
    };
    let stopping = {
        let first = first.clone();
        tokio::spawn(async move { first.shutdown().await })
    };
    detaching(&first, &id).await;
    release.send(()).unwrap();
    tokio::time::timeout(BOUND, stopping)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    drop(live);
    drop(first);
    assert_eq!(
        metadata.begin_model_change(intent.clone()).await.unwrap(),
        intent
    );
    let session = conversation_session(&id);
    let before = storage
        .read_committed(session.clone())
        .await
        .unwrap()
        .unwrap();
    let original = before.snapshot().unwrap().clone();
    assert_eq!(original.provider, intent.prior_identity);
    assert_eq!(original.invocations.len(), 1);
    assert!(marks.holds(&id));

    let (second, resumed_provider) =
        start_model_run(metadata.clone(), storage.clone(), marks.clone());
    if reconcile_before_start {
        second.read(id.clone(), caller("reconcile")).await.unwrap();
        assert!(metadata.pending_model_change(&id).await.unwrap().is_none());
    }
    assert_eq!(second.resume_unfinished().await.unwrap(), 1);
    until(|| !marks.holds(&id)).await;
    let live = second
        .live_now(&id, &caller("inspect-result"))
        .await
        .unwrap()
        .unwrap();
    tokio::time::timeout(BOUND, async {
        while !live.agent.state().unfinished().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let after = live.agent.session().snapshot().await.unwrap();
    let native = resumed_provider.executions.lock().unwrap().clone();
    let retained = metadata.pending_model_change(&id).await.unwrap();
    drop(live);
    second.shutdown().await.unwrap();
    assert!(resumed_provider.model_updates.lock().unwrap().is_empty());
    assert_eq!(after.provider, intent.prior_identity);
    assert_eq!(after.invocations.len(), 2);
    assert_eq!(native.len(), 1);
    assert!(retained.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn startup_resumption_settles_pending_model_evidence_itself() {
    startup_model_evidence(false).await;
}
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn startup_resumption_runs_after_model_evidence_settles() {
    startup_model_evidence(true).await;
}
