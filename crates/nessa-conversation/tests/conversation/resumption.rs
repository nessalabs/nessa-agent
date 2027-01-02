use super::*;
use crate::application::{
    ConversationFuture, FailureBackoff, PendingReport, ScheduledMessageStore, SubmittedMessage,
    ThreadReport, ThreadReportStore, UnfinishedMark, UnfinishedTurns,
};
use crate::conversation_test_support::{
    access_policy, claude_erasers, only, AcceptingCreationAudit, AcceptingDeletionAudit,
    MemoryListing, MemoryRepository, MemorySummaries, Provider, ProviderFactory,
    RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock, DELETION_BUDGETS,
};
use crate::infrastructure::{LocalScheduledMessages, LocalThreadReports};
use nessa_agent_domain::agent_execution::executions::ExecutionOutcome;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::providers::CloseOutcome;
use nessa_agent_ports::agent_execution::providers::{
    CleanupReport, ExecutionReport, ObservationFailure, ObservationFailureCause,
    ProviderExecutionReply, ProviderSessionState,
};
use nessa_agent_ports::agent_execution::sessions::{
    CommittedSession, InvocationRecord, SessionLoad, SessionSaveGeneration, SessionSaveReceipt,
    SessionSaveUnit, SessionStorage, SessionStorageLease, StorageError, StorageFuture,
};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_session_store::InMemoryStorage;
use nessa_session_view::view::ConversationMessageStatus;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex as StdMutex;
use std::time::Duration;
use tempfile::TempDir;
use tokio::sync::oneshot;
use uuid::Uuid;

#[path = "resumption/finished_turns.rs"]
mod finished_turns;
#[path = "resumption/held_reports.rs"]
mod held_reports;
#[path = "resumption/turn_standing.rs"]
mod turn_standing;

const BOUND: Duration = Duration::from_secs(5);

#[derive(Default)]
struct MemoryMarks(
    StdMutex<HashMap<ConversationId, (u32, Option<u64>)>>,
    AtomicBool,
    StdMutex<Option<ConversationId>>,
);
impl UnfinishedTurns for MemoryMarks {
    fn mark(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        if self.1.load(Ordering::SeqCst) {
            return Box::pin(async { Err(ConversationError::Metadata) });
        }
        self.0.lock().unwrap().entry(id.clone()).or_default();
        Box::pin(async { Ok(()) })
    }
    fn clear(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        let crash = self.2.lock().unwrap().take_if(|at| at == id).is_some();
        assert!(!crash, "clearing the mark crashed");
        self.0.lock().unwrap().remove(id);
        Box::pin(async { Ok(()) })
    }
    fn defer(
        &self,
        id: &ConversationId,
        failures: u32,
        retry_at_ms: u64,
    ) -> ConversationFuture<'_, ()> {
        self.0
            .lock()
            .unwrap()
            .insert(id.clone(), (failures, Some(retry_at_ms)));
        Box::pin(async { Ok(()) })
    }
    fn marked(&self) -> ConversationFuture<'_, Vec<UnfinishedMark>> {
        let marked = self
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|(id, (failures, retry_at_ms))| UnfinishedMark {
                conversation_id: id.clone(),
                failures: *failures,
                retry_at_ms: *retry_at_ms,
            })
            .collect();
        Box::pin(async move { Ok(marked) })
    }
}
impl MemoryMarks {
    fn holds(&self, id: &ConversationId) -> bool {
        self.0.lock().unwrap().contains_key(id)
    }
    fn failures(&self, id: &ConversationId) -> Option<u32> {
        self.0
            .lock()
            .unwrap()
            .get(id)
            .map(|(failures, _)| *failures)
    }
}

struct Durable {
    provider: Arc<ProviderFactory>,
    repository: Arc<MemoryRepository>,
    storage: Arc<InMemoryStorage>,
    marks: Arc<MemoryMarks>,
}
impl Durable {
    fn new() -> Self {
        Self {
            provider: Arc::new(ProviderFactory::default()),
            repository: Arc::new(MemoryRepository::default()),
            storage: Arc::new(InMemoryStorage::new()),
            marks: Arc::default(),
        }
    }
    fn start(&self) -> ConversationService {
        self.start_with(FailureBackoff {
            first: Duration::ZERO,
            most: Duration::ZERO,
            attempts: 8,
        })
    }
    fn start_with(&self, backoff: FailureBackoff) -> ConversationService {
        self.start_on(self.storage.clone(), backoff)
    }
    fn start_with_wiring(
        &self,
        wiring: crate::application::ConversationWiring,
    ) -> ConversationService {
        self.start_on_wired(self.storage.clone(), FailureBackoff::default(), wiring)
    }
    fn start_on(
        &self,
        storage: Arc<dyn SessionStorage>,
        backoff: FailureBackoff,
    ) -> ConversationService {
        self.start_on_wired(
            storage,
            backoff,
            crate::application::ConversationWiring::default(),
        )
    }
    fn start_on_wired(
        &self,
        storage: Arc<dyn SessionStorage>,
        backoff: FailureBackoff,
        wiring: crate::application::ConversationWiring,
    ) -> ConversationService {
        self.start_at_wired(storage, backoff, Arc::new(TestClock), wiring)
    }
    fn start_at_wired(
        &self,
        storage: Arc<dyn SessionStorage>,
        backoff: FailureBackoff,
        clock: Arc<dyn nessa_auth_ports::application::ports::Clock>,
        mut wiring: crate::application::ConversationWiring,
    ) -> ConversationService {
        let summaries = Arc::new(MemorySummaries::default());
        wiring.unfinished_turns = Some(crate::application::UnfinishedTurnsWiring {
            marks: self.marks.clone(),
            backoff,
        });
        ConversationService::with_wiring(
            ConversationDependencies {
                input_files: None,
                access_policy: access_policy(),
                agents: only(Arc::new(Provider::new(self.provider.clone()))),
                storage,
                metadata: self.repository.clone(),
                mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),
                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                attachments: None,
                summaries: summaries.clone(),
                listing: Arc::new(MemoryListing {
                    repository: self.repository.clone(),
                    summaries,
                }),
                deletion_audit: Arc::new(AcceptingDeletionAudit),
                provider_sessions: claude_erasers(),
                deletion_budgets: DELETION_BUDGETS,
                message_commit_clock: Arc::new(
                    nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
                ),
                clock,
                environment: crate::infrastructure::in_process_environment().into(),
            },
            ConversationLimits::default(),
            None,
            wiring,
        )
        .unwrap()
    }
    fn texts(&self) -> Vec<String> {
        self.provider
            .messages
            .lock()
            .unwrap()
            .iter()
            .map(|message| message.text_str().to_owned())
            .collect()
    }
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

async fn running_turn(
    service: &ConversationService,
    durable: &Durable,
) -> (ConversationId, oneshot::Sender<()>) {
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (release, gate) = oneshot::channel();
    *durable.provider.execution_gate.lock().unwrap() = Some(gate);
    *durable.provider.execution_updates.lock().unwrap() =
        vec![ExecutionUpdate::Finished(ExecutionOutcome::Cancelled)];
    *durable.provider.execution_reply.lock().unwrap() = Some(ProviderExecutionReply::Finished(
        ExecutionReport::cancelled_locally(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    ));
    service
        .submit(
            id.clone(),
            caller("work"),
            "work".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "Refactor the parser".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(BOUND, durable.provider.execution_started.notified())
        .await
        .expect("the turn reaches the provider");
    (id, release)
}

async fn detaching(service: &ConversationService, id: &ConversationId) {
    let live = match service.inner.conversations.lock().await.get(id) {
        Some(slot) => match slot.value.get() {
            Some(Ok(live)) => live.clone(),
            _ => panic!("the conversation is open"),
        },
        None => panic!("the conversation is open"),
    };
    until(|| live.agent.state().phase() != Phase::Ready).await;
}

async fn until(mut done: impl FnMut() -> bool) {
    tokio::time::timeout(BOUND, async {
        while !done() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("reached in time");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_turn_running_at_shutdown_is_resumed_at_the_next_start() {
    let durable = Durable::new();
    let first = durable.start();
    let (id, release) = running_turn(&first, &durable).await;
    assert!(
        durable.marks.holds(&id),
        "marked before the agent was asked"
    );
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
    assert!(durable.marks.holds(&id), "a shutdown leaves the work owed");

    let second = durable.start();
    assert_eq!(second.resume_unfinished().await.unwrap(), 1);
    until(|| durable.texts().len() == 2).await;
    let resumed = &durable.texts()[1];
    assert!(
        resumed.starts_with("[Nessa restarted while you were working"),
        "{resumed}"
    );
    assert!(resumed.ends_with("Refactor the parser"), "{resumed}");
    until(|| !durable.marks.holds(&id)).await;
    second.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_ttoken_012_a_turn_refused_for_budget_before_a_restart_is_not_resumed() {
    use nessa_agent_ports::agent_execution::sessions::HostTurnOutcome;
    let durable = Durable::new();
    let first = durable.start();
    let (id, release) = running_turn(&first, &durable).await;
    let live = match first.inner.conversations.lock().await.get(&id) {
        Some(slot) => match slot.value.get() {
            Some(Ok(live)) => live.clone(),
            _ => panic!("the conversation is open"),
        },
        None => panic!("the conversation is open"),
    };
    let turn = live
        .agent
        .state()
        .running()
        .cloned()
        .expect("the turn runs");
    live.agent
        .session()
        .record_turn_outcome(
            turn,
            HostTurnOutcome::new(b"budget refused".to_vec()).unwrap(),
        )
        .await
        .unwrap();
    drop(live);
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
    assert!(durable.marks.holds(&id), "a shutdown leaves the work owed");

    let second = durable.start();
    second.resume_unfinished().await.unwrap();
    until(|| !durable.marks.holds(&id)).await;
    assert_eq!(
        durable.texts().len(),
        1,
        "the refused turn is not asked again"
    );
    second.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_turn_a_person_stopped_is_not_resumed() {
    let durable = Durable::new();
    let first = durable.start();
    let (id, release) = running_turn(&first, &durable).await;
    let closing = {
        let first = first.clone();
        let id = id.clone();
        tokio::spawn(async move { first.close(id, caller("stop")).await })
    };
    detaching(&first, &id).await;
    release.send(()).unwrap();
    tokio::time::timeout(BOUND, closing)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    until(|| !durable.marks.holds(&id)).await;
    first.shutdown().await.unwrap();

    let second = durable.start();
    assert_eq!(second.resume_unfinished().await.unwrap(), 0);
    assert_eq!(durable.texts().len(), 1);
    second.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_finished_turn_clears_its_mark() {
    let durable = Durable::new();
    let service = durable.start();
    let (id, release) = running_turn(&service, &durable).await;
    *durable.provider.execution_reply.lock().unwrap() = None;
    durable.provider.execution_updates.lock().unwrap().clear();
    release.send(()).unwrap();
    until(|| !durable.marks.holds(&id)).await;
    service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_turn_that_cannot_be_marked_is_never_given_to_the_agent() {
    let durable = Durable::new();
    let service = durable.start();
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    durable.marks.1.store(true, Ordering::SeqCst);
    let refused = service
        .submit(
            id.clone(),
            caller("work"),
            "work".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "Refactor the parser".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await;
    assert!(
        matches!(refused, Err(ConversationError::Metadata)),
        "{refused:?}"
    );
    assert!(durable.texts().is_empty(), "the agent was never asked");
    service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_mark_for_a_conversation_with_no_record_is_cleared_at_start() {
    let durable = Durable::new();
    let gone = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    durable
        .marks
        .0
        .lock()
        .unwrap()
        .insert(gone.clone(), (0, None));
    let service = durable.start();
    assert_eq!(service.resume_unfinished().await.unwrap(), 1);
    assert!(!durable.marks.holds(&gone));
    assert_eq!(durable.provider.open_calls.load(Ordering::SeqCst), 0);
    service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_turn_owed_behind_a_pending_mode_change_is_resumed_once_it_settles() {
    let durable = Durable::new();
    let first = durable.start();
    let (id, release) = running_turn(&first, &durable).await;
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
    let prior = durable
        .repository
        .load(&id)
        .await
        .unwrap()
        .unwrap()
        .approval_mode();
    durable
        .repository
        .begin_mode_change(crate::application::ConversationModeRequest {
            conversation_id: id.clone(),
            organization_id: OrganizationId::new("org").unwrap(),
            request_id: "unsettled-mode".into(),
            initiator_principal_id: PrincipalId::new("person").unwrap(),
            initiator_surface_id: "panel".into(),
            prior,
            requested: ConversationApprovalMode::Full,
            state: crate::application::ConversationModeRequestState::Pending,
            application: None,
            requested_at_ms: 1_700_000_000_124,
        })
        .await
        .unwrap();

    let second = durable.start();
    assert_eq!(second.resume_unfinished().await.unwrap(), 1);
    assert_eq!(
        durable.texts().len(),
        1,
        "nothing runs under an unsettled mode"
    );
    assert!(durable.marks.holds(&id));
    second.read(id.clone(), caller("read")).await.unwrap();
    until(|| durable.texts().len() == 2).await;
    assert!(durable.texts()[1].ends_with("Refactor the parser"));
    until(|| !durable.marks.holds(&id)).await;
    second.shutdown().await.unwrap();
}

async fn failed_turn(
    service: &ConversationService,
    durable: &Durable,
    error: AgentError,
    state: ProviderSessionState,
) -> ConversationId {
    failed_turn_as(service, durable, error, state, &caller).await
}

async fn failed_turn_as(
    service: &ConversationService,
    durable: &Durable,
    error: AgentError,
    state: ProviderSessionState,
    who: &dyn Fn(&str) -> ConversationCaller,
) -> ConversationId {
    let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(
            id.clone(),
            who("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    arm_failure(durable, &error, state);
    service
        .submit(
            id.clone(),
            who("work"),
            "work".into(),
            SubmittedMessage {
                uploads: Vec::new(),
                text: "Refactor the parser".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_turn_the_provider_failed_is_sent_again_after_its_backoff() {
    for state in [
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
        ProviderSessionState::CleanupRequired,
    ] {
        let durable = Durable::new();
        let service = durable.start();
        let retries = {
            let service = service.clone();
            tokio::spawn(async move { service.run_failure_retries().await })
        };
        let id = failed_turn(
            &service,
            &durable,
            AgentError::Transport("pipe closed".into()),
            state.clone(),
        )
        .await;
        until(|| durable.texts().len() == 2).await;
        let resumed = &durable.texts()[1];
        assert!(
            resumed.starts_with("[Your last turn on this request ended early"),
            "{state:?}: {resumed}"
        );
        assert!(resumed.ends_with("Refactor the parser"), "{resumed}");
        until(|| !durable.marks.holds(&id)).await;
        let view = service.read(id.clone(), caller("read")).await.unwrap();
        let shown: Vec<_> = view
            .messages
            .iter()
            .map(|message| (message.user_text.as_str(), message.retried))
            .collect();
        assert_eq!(
            shown,
            [
                ("Refactor the parser", None),
                ("Refactor the parser", Some(true))
            ],
            "{state:?}"
        );
        service.shutdown().await.unwrap();
        tokio::time::timeout(BOUND, retries).await.unwrap().unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_failed_turn_waits_for_a_retry_only_while_the_loop_will_send_one() {
    let durable = Durable::new();
    let service = durable.start_with(FailureBackoff {
        first: Duration::from_secs(3_600),
        most: Duration::from_secs(3_600),
        attempts: 8,
    });
    let id = failed_turn(
        &service,
        &durable,
        AgentError::Transport("pipe closed".into()),
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    )
    .await;
    until(|| {
        service
            .failure_retry(&id)
            .is_some_and(|retry| retry.at_ms.is_some())
    })
    .await;
    service.shutdown().await.unwrap();

    let durable = Durable::new();
    let service = durable.start_with(FailureBackoff {
        first: Duration::ZERO,
        most: Duration::ZERO,
        attempts: 1,
    });
    let (release, gate) = tokio::sync::oneshot::channel();
    *durable.provider.execution_gate.lock().unwrap() = Some(gate);
    let id = failed_turn(
        &service,
        &durable,
        AgentError::Transport("pipe closed".into()),
        ProviderSessionState::CleanupRequired,
    )
    .await;
    release.send(()).unwrap();
    until(|| {
        service
            .failure_retry(&id)
            .is_some_and(|retry| retry.at_ms.is_some())
    })
    .await;
    service.inner.records.with(&id, |kept| {
        if let Some(retry) = kept.unfinished.as_mut() {
            retry.leave();
        }
    });
    assert_eq!(service.failure_retry(&id), None);
    service.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_failure_a_retry_cannot_fix_is_not_retried() {
    let durable = Durable::new();
    let service = durable.start();
    let retries = {
        let service = service.clone();
        tokio::spawn(async move { service.run_failure_retries().await })
    };
    let id = failed_turn(
        &service,
        &durable,
        AgentError::AuthenticationRequired { diagnostic: None },
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    )
    .await;
    until(|| !durable.marks.holds(&id)).await;
    assert_eq!(durable.texts().len(), 1, "nothing was sent again");
    service.shutdown().await.unwrap();
    tokio::time::timeout(BOUND, retries).await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_keptjob_005_a_crash_on_one_chat_keeps_every_retry() {
    let durable = Durable::new();
    let ids: Vec<_> = (0..3)
        .map(|_| ConversationId::new(&Uuid::new_v4().to_string()).unwrap())
        .collect();
    for id in &ids {
        durable
            .marks
            .0
            .lock()
            .unwrap()
            .insert(id.clone(), (0, None));
    }
    *durable.marks.2.lock().unwrap() = Some(ids[0].clone());
    let service = durable.start();
    assert_eq!(service.resume_unfinished().await.unwrap(), 3);
    assert!(durable.marks.holds(&ids[0]));
    assert!(!durable.marks.holds(&ids[1]));
    assert!(!durable.marks.holds(&ids[2]));
    let retries = {
        let service = service.clone();
        tokio::spawn(async move { service.run_failure_retries().await })
    };
    until(|| !durable.marks.holds(&ids[0])).await;
    service.shutdown().await.unwrap();
    tokio::time::timeout(BOUND, retries).await.unwrap().unwrap();
}

fn arm_failure(durable: &Durable, error: &AgentError, state: ProviderSessionState) {
    *durable.provider.execution_reply.lock().unwrap() = Some(ProviderExecutionReply::Finished(
        ExecutionReport::new(Some(Err(error.clone())), None, state),
    ));
    *durable
        .provider
        .execution_observation_failure
        .lock()
        .unwrap() = Some(ObservationFailure::new(
        error.clone(),
        ObservationFailureCause::ExecutionFailed,
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_failure_that_outlasts_its_retries_stays_failed_once_the_host_stops_resuming() {
    let durable = Durable::new();
    let service = durable.start();
    let retries = {
        let service = service.clone();
        tokio::spawn(async move { service.run_failure_retries().await })
    };
    let error = AgentError::Transport("pipe closed".into());
    let hold = || {
        let (release, held) = tokio::sync::oneshot::channel();
        *durable.provider.after_updates_gate.lock().unwrap() = Some(held);
        release
    };
    let mut release = hold();
    let state = ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
        forced: false,
    }));
    let id = failed_turn(&service, &durable, error.clone(), state.clone()).await;
    let tries = 4;
    for sent in 1..=tries {
        until(|| {
            durable.texts().len() == sent
                && durable
                    .provider
                    .after_updates_gate
                    .lock()
                    .unwrap()
                    .is_none()
        })
        .await;
        arm_failure(&durable, &error, state.clone());
        let next = if sent < tries { Some(hold()) } else { None };
        release.send(()).unwrap();
        let Some(next) = next else { break };
        release = next;
    }
    until(|| !durable.marks.holds(&id)).await;
    let view = service.read(id.clone(), caller("read")).await.unwrap();
    let shown: Vec<_> = view
        .messages
        .iter()
        .map(|message| (message.status, message.retry_owed))
        .collect();
    assert_eq!(
        shown,
        vec![(ConversationMessageStatus::Failed, None); tries]
    );
    assert_eq!(durable.texts().len(), tries);
    service.shutdown().await.unwrap();
    tokio::time::timeout(BOUND, retries).await.unwrap().unwrap();
}

struct AdmitApps;
impl crate::application::PrincipalAdmission for AdmitApps {
    fn governs(&self, principal: &PrincipalId) -> bool {
        principal.as_str().starts_with("app:")
    }
    fn admit<'a>(
        &'a self,
        _: &'a ConversationCaller,
        _: crate::application::PrincipalUsage,
    ) -> nessa_auth_ports::application::ports::PortFuture<'a, bool, ()> {
        Box::pin(async { Ok(true) })
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_apps_turn_owed_a_retry_is_still_at_work_and_its_stop_ends_it() {
    for state in [
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
        ProviderSessionState::CleanupRequired,
    ] {
        let durable = Durable::new();
        let service = durable.start_with_wiring(crate::application::ConversationWiring {
            principal_admission: Some(Arc::new(AdmitApps)),
            ..Default::default()
        });
        let app = |action: &str| ConversationCaller {
            principal_id: PrincipalId::new("app:notes").unwrap(),
            ..caller(action)
        };
        let id = failed_turn_as(
            &service,
            &durable,
            AgentError::Deadline,
            state.clone(),
            &app,
        )
        .await;
        until(|| durable.marks.failures(&id) == Some(1)).await;
        assert_eq!(
            service.principal_activity(&app("activity")).await.unwrap(),
            PrincipalActivity { kept: 1, busy: 1 },
            "{state:?}"
        );
        assert_eq!(service.stop_principal(&app("stop")).await.unwrap(), 1);
        until(|| !durable.marks.holds(&id)).await;
        let retries = {
            let service = service.clone();
            tokio::spawn(async move { service.run_failure_retries().await })
        };
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(
            durable.texts().len(),
            1,
            "{state:?}: nothing was sent again"
        );
        assert_eq!(
            service
                .principal_activity(&app("activity"))
                .await
                .unwrap()
                .busy,
            0
        );
        service.shutdown().await.unwrap();
        tokio::time::timeout(BOUND, retries).await.unwrap().unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn after_a_start_an_apps_owed_turn_is_at_work_before_resumption_reads_the_marks() {
    let durable = Durable::new();
    let first = durable.start();
    let app = |action: &str| ConversationCaller {
        principal_id: PrincipalId::new("app:notes").unwrap(),
        ..caller(action)
    };
    let id = failed_turn_as(
        &first,
        &durable,
        AgentError::Deadline,
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
        &app,
    )
    .await;
    until(|| durable.marks.failures(&id) == Some(1)).await;
    first.shutdown().await.unwrap();

    let second = durable.start_with_wiring(crate::application::ConversationWiring {
        principal_admission: Some(Arc::new(AdmitApps)),
        ..Default::default()
    });
    assert_eq!(
        second.principal_activity(&app("activity")).await.unwrap(),
        PrincipalActivity { kept: 1, busy: 1 }
    );
    assert_eq!(second.resume_unfinished().await.unwrap(), 1);
    second.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_retry_still_waiting_at_shutdown_runs_after_the_next_start() {
    let durable = Durable::new();
    let first = durable.start();
    let id = failed_turn(
        &first,
        &durable,
        AgentError::Deadline,
        ProviderSessionState::CleanupReported(CleanupReport::confirmed(CloseOutcome {
            forced: false,
        })),
    )
    .await;
    until(|| durable.marks.failures(&id) == Some(1)).await;
    first.shutdown().await.unwrap();
    assert!(durable.marks.holds(&id));

    let second = durable.start();
    assert_eq!(second.resume_unfinished().await.unwrap(), 1);
    until(|| durable.texts().len() == 2).await;
    assert!(durable.texts()[1].starts_with("[Your last turn on this request ended early"));
    until(|| !durable.marks.holds(&id)).await;
    second.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_retry_whose_agent_cannot_attach_yet_is_tried_again() {
    let durable = Durable::new();
    let service = durable.start();
    let retries = {
        let service = service.clone();
        tokio::spawn(async move { service.run_failure_retries().await })
    };
    let (release, gate) = tokio::sync::oneshot::channel();
    *durable.provider.execution_gate.lock().unwrap() = Some(gate);
    let id = failed_turn(
        &service,
        &durable,
        AgentError::Transport("pipe closed".into()),
        ProviderSessionState::CleanupRequired,
    )
    .await;
    *durable.provider.open_failure.lock().unwrap() =
        Some(AgentError::Transport("still down".into()));
    release.send(()).unwrap();
    until(|| durable.texts().len() == 2).await;
    assert!(
        durable.provider.open_failure.lock().unwrap().is_none(),
        "the retry met the failed attachment"
    );
    assert_eq!(
        durable.texts()[1],
        "[Your last turn on this request ended early because the agent failed, so it is \
         sent again now. Some of it may already be done: check the current state before \
         repeating any step, then carry on. If the work is already finished, say so and \
         stop.]\n\nThe request was:\n\nRefactor the parser"
    );
    until(|| !durable.marks.holds(&id)).await;
    service.shutdown().await.unwrap();
    tokio::time::timeout(BOUND, retries).await.unwrap().unwrap();
}

#[path = "resumption/model_controls.rs"]
mod model_controls;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_close_while_a_resumed_agent_opens_lets_its_history_go() {
    let durable = Durable::new();
    let first = durable.start();
    let (id, release) = running_turn(&first, &durable).await;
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
    drop(first);

    let second = durable.start();
    let (open, gate) = oneshot::channel();
    *durable.provider.open_gate.lock().unwrap() = Some(gate);
    let opened = durable.provider.open_calls.load(Ordering::SeqCst);
    let resuming = {
        let second = second.clone();
        tokio::spawn(async move { second.resume_unfinished().await })
    };
    until(|| durable.provider.open_calls.load(Ordering::SeqCst) > opened).await;
    let closing = {
        let second = second.clone();
        let id = id.clone();
        tokio::spawn(async move { second.close(id, caller("close")).await })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    open.send(()).unwrap();
    let closed = tokio::time::timeout(BOUND, closing).await.unwrap().unwrap();
    let _ = tokio::time::timeout(BOUND, resuming)
        .await
        .unwrap()
        .unwrap();
    assert!(closed.is_ok(), "{closed:?}");
    let read = tokio::time::timeout(BOUND, second.read(id.clone(), caller("read")))
        .await
        .expect("the read answers");
    assert!(read.is_ok(), "{read:?}");
    second.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_read_behind_a_close_of_an_opening_agent_opens_it_again() {
    let durable = Durable::new();
    let first = durable.start();
    let (id, release) = running_turn(&first, &durable).await;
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
    drop(first);

    let second = durable.start();
    let (open, gate) = oneshot::channel();
    *durable.provider.open_gate.lock().unwrap() = Some(gate);
    let opened = durable.provider.open_calls.load(Ordering::SeqCst);
    let resuming = {
        let second = second.clone();
        tokio::spawn(async move { second.resume_unfinished().await })
    };
    until(|| durable.provider.open_calls.load(Ordering::SeqCst) > opened).await;
    let closing = {
        let second = second.clone();
        let id = id.clone();
        tokio::spawn(async move { second.close(id, caller("close")).await })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    let reading = {
        let second = second.clone();
        let id = id.clone();
        tokio::spawn(async move { second.read(id, caller("read")).await })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    open.send(()).unwrap();
    let closed = tokio::time::timeout(BOUND, closing).await.unwrap().unwrap();
    assert!(closed.is_ok(), "{closed:?}");
    let read = tokio::time::timeout(BOUND, reading).await.unwrap().unwrap();
    assert!(read.is_ok(), "{read:?}");
    let _ = tokio::time::timeout(BOUND, resuming)
        .await
        .unwrap()
        .unwrap();
    second.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_close_ends_the_turns_a_restart_cut_off() {
    let durable = Durable::new();
    let first = durable.start();
    let (id, release) = running_turn(&first, &durable).await;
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
    drop(first);

    let second = durable.start();
    let before = second.read(id.clone(), caller("read")).await.unwrap();
    let closed = tokio::time::timeout(BOUND, second.close(id.clone(), caller("close")))
        .await
        .unwrap();
    assert!(closed.is_ok(), "{closed:?}");
    second.shutdown().await.unwrap();
    drop(second);

    durable.marks.mark(&id).await.unwrap();
    let third = durable.start();
    tokio::time::timeout(BOUND, third.resume_unfinished())
        .await
        .unwrap()
        .unwrap();
    let after = third.read(id.clone(), caller("read")).await.unwrap();
    assert_eq!(
        after.messages.len(),
        before.messages.len(),
        "{:?}",
        after.messages
    );
    assert!(
        after.messages.iter().all(|message| !matches!(
            message.status,
            ConversationMessageStatus::Unresolved | ConversationMessageStatus::Running
        )),
        "{:?}",
        after.messages
    );
    third.shutdown().await.unwrap();
}

type LastSave = fn(&InvocationRecord) -> bool;
struct DiesAfter {
    last_save: LastSave,
    died: Arc<AtomicBool>,
    inner: Arc<dyn SessionStorage>,
}
impl SessionStorage for DiesAfter {
    fn read_committed(&self, id: SessionId) -> StorageFuture<'_, Option<CommittedSession>> {
        self.inner.read_committed(id)
    }
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(DyingLease {
                last_save: self.last_save,
                died: self.died.clone(),
                store: self.inner.clone(),
                inner: self.inner.open(id.clone()).await?,
                id,
            }) as Box<dyn SessionStorageLease>)
        })
    }
}
struct DyingLease {
    last_save: LastSave,
    died: Arc<AtomicBool>,
    store: Arc<dyn SessionStorage>,
    inner: Box<dyn SessionStorageLease>,
    id: SessionId,
}
impl SessionStorageLease for DyingLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.inner.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        Box::pin(async move {
            if self.died.load(Ordering::SeqCst) {
                return Err(StorageError::Io("the process died".into()));
            }
            let saved = self.inner.save_changes(binding, units).await;
            let committed = self.store.read_committed(self.id.clone()).await?;
            let ended = committed.as_ref().and_then(CommittedSession::snapshot);
            let ended =
                ended.is_some_and(|saved| saved.invocations.first().is_some_and(self.last_save));
            self.died.fetch_or(ended, Ordering::SeqCst);
            saved
        })
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.inner.erase()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_turn_a_shutdown_cut_goes_on_though_the_process_died_right_after_its_result() {
    let durable = Durable::new();
    let died = Arc::new(AtomicBool::new(false));
    let first = durable.start_on(
        Arc::new(DiesAfter {
            last_save: |turn| turn.result.is_some(),
            died: died.clone(),
            inner: durable.storage.clone(),
        }),
        FailureBackoff::default(),
    );
    let (id, release) = running_turn(&first, &durable).await;
    let stopping = {
        let first = first.clone();
        tokio::spawn(async move { first.shutdown().await })
    };
    detaching(&first, &id).await;
    release.send(()).unwrap();
    let _ = tokio::time::timeout(BOUND, stopping).await.unwrap();
    assert!(died.load(Ordering::SeqCst));
    drop(first);
    durable.marks.clear(&id).await.unwrap();
    durable.marks.mark(&id).await.unwrap();

    let second = durable.start();
    assert_eq!(second.resume_unfinished().await.unwrap(), 1);
    let _ = tokio::time::timeout(BOUND, async {
        while durable.texts().len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    let view = second.read(id.clone(), caller("read")).await.unwrap();
    let shown: Vec<_> = view
        .messages
        .iter()
        .map(|message| (message.status, message.retry_owed))
        .collect();
    let marked = durable.marks.holds(&id);
    second.shutdown().await.unwrap();
    assert_eq!(
        durable.texts().len(),
        2,
        "the agent is not asked to go on; the chat shows {shown:?}; still marked: {marked}"
    );
}

async fn finished_as_the_process_died(durable: &Durable) -> ConversationId {
    let died = Arc::new(AtomicBool::new(false));
    let first = durable.start_on(
        Arc::new(DiesAfter {
            last_save: |turn| turn.provider_report.is_some(),
            died: died.clone(),
            inner: durable.storage.clone(),
        }),
        FailureBackoff::default(),
    );
    let (id, release) = running_turn(&first, durable).await;
    *durable.provider.execution_reply.lock().unwrap() = None;
    durable.provider.execution_updates.lock().unwrap().clear();
    release.send(()).unwrap();
    tokio::time::timeout(BOUND, async {
        while !died.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    let _ = tokio::time::timeout(BOUND, first.shutdown()).await.unwrap();
    drop(first);
    id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_close_before_recovery_leaves_a_finished_turn_completed() {
    let durable = Durable::new();
    let id = finished_as_the_process_died(&durable).await;

    let second = durable.start();
    second.read(id.clone(), caller("read")).await.unwrap();
    tokio::time::timeout(BOUND, second.close(id.clone(), caller("close")))
        .await
        .unwrap()
        .unwrap();
    second.shutdown().await.unwrap();
    drop(second);

    durable.marks.mark(&id).await.unwrap();
    let third = durable.start();
    third.resume_unfinished().await.unwrap();
    let view = third.read(id.clone(), caller("read")).await.unwrap();
    let shown: Vec<_> = view.messages.iter().map(|message| message.status).collect();
    assert_eq!(shown, [ConversationMessageStatus::Completed]);
    assert_eq!(durable.texts().len(), 1);
    third.shutdown().await.unwrap();
}

fn scheduled_messages(directory: &Path) -> Arc<dyn ScheduledMessageStore> {
    Arc::new(LocalScheduledMessages::open(&directory.join("scheduled.sqlite3")).unwrap())
}

fn thread_reports(directory: &Path) -> Arc<dyn ThreadReportStore> {
    Arc::new(LocalThreadReports::open(&directory.join("reports.sqlite3")).unwrap())
}

async fn waited_on_by_a_parent(
    service: &ConversationService,
    reports: &Arc<dyn ThreadReportStore>,
    child: &ConversationId,
) {
    let parent = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
    service
        .create(
            parent.clone(),
            caller("parent"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    reports
        .save(&PendingReport {
            child: child.clone(),
            execution: "work".into(),
            report: ThreadReport {
                parent,
                caller: caller("report"),
                execution: "work-report".into(),
            },
        })
        .await
        .unwrap();
    service.resume_thread_reports().await.unwrap();
}

fn temp_thread_reports() -> (TempDir, Arc<dyn ThreadReportStore>) {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("reports");
    nessa_local_storage::create_directory(&private).unwrap();
    let reports = thread_reports(&private);
    (directory, reports)
}

async fn reported(durable: &Durable, outcome: &str) {
    until(|| durable.texts().len() > 1).await;
    let report = durable.texts().pop().unwrap();
    assert!(report.contains(outcome), "{report}");
}

async fn not_reported_yet(durable: &Durable) {
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(durable.texts().len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_parent_hears_how_a_thread_ended_though_the_process_died_first() {
    let durable = Durable::new();
    let child = finished_as_the_process_died(&durable).await;

    let (_reports_dir, reports) = temp_thread_reports();
    let second = durable.start_with_wiring(crate::application::ConversationWiring {
        thread_reports: Some(reports.clone()),
        ..Default::default()
    });
    waited_on_by_a_parent(&second, &reports, &child).await;
    not_reported_yet(&durable).await;

    second.read(child, caller("read")).await.unwrap();
    reported(&durable, ": completed.").await;
    second.shutdown().await.unwrap();
}

async fn closed_as_the_process_died(opened: bool) {
    let durable = Durable::new();
    let died = Arc::new(AtomicBool::new(false));
    let first = durable.start_on(
        Arc::new(DiesAfter {
            last_save: |turn| turn.local_cancellation.is_some() && turn.result.is_none(),
            died: died.clone(),
            inner: durable.storage.clone(),
        }),
        FailureBackoff::default(),
    );
    let (child, release) = running_turn(&first, &durable).await;
    let closing = {
        let (first, child) = (first.clone(), child.clone());
        tokio::spawn(async move { first.close(child, caller("close")).await })
    };
    detaching(&first, &child).await;
    release.send(()).unwrap();
    let _ = tokio::time::timeout(BOUND, closing).await.unwrap();
    assert!(died.load(Ordering::SeqCst));
    let _ = tokio::time::timeout(BOUND, first.shutdown()).await.unwrap();
    drop(first);
    durable.marks.clear(&child).await.unwrap();
    durable.marks.mark(&child).await.unwrap();

    let (_reports_dir, reports) = temp_thread_reports();
    let second = durable.start_with_wiring(crate::application::ConversationWiring {
        thread_reports: Some(reports.clone()),
        ..Default::default()
    });
    waited_on_by_a_parent(&second, &reports, &child).await;
    not_reported_yet(&durable).await;

    if opened {
        second.read(child, caller("read")).await.unwrap();
    } else {
        second.resume_unfinished().await.unwrap();
    }
    reported(&durable, ": cancelled.").await;
    second.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_parent_hears_that_a_closed_thread_ended_once_it_is_opened() {
    closed_as_the_process_died(true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_parent_hears_that_a_closed_thread_ended_once_a_start_ends_it() {
    closed_as_the_process_died(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_parent_hears_that_a_thread_ended_when_its_agent_is_stopped_for_good() {
    let durable = Durable::new();
    let first = durable.start();
    let (child, release) = running_turn(&first, &durable).await;
    let stopping = {
        let first = first.clone();
        tokio::spawn(async move { first.shutdown().await })
    };
    detaching(&first, &child).await;
    release.send(()).unwrap();
    let _ = tokio::time::timeout(BOUND, stopping).await.unwrap();
    drop(first);

    let (_reports_dir, reports) = temp_thread_reports();
    let second = durable.start_with_wiring(crate::application::ConversationWiring {
        thread_reports: Some(reports.clone()),
        ..Default::default()
    });
    second.read(child.clone(), caller("read")).await.unwrap();
    waited_on_by_a_parent(&second, &reports, &child).await;
    not_reported_yet(&durable).await;

    let slot = second.inner.conversations.lock().await[&child].clone();
    let actor = ActionContext::new("gateway", "stop", "stop").unwrap();
    second
        .stopping(
            &child,
            slot,
            None,
            StopBy {
                actor: &actor,
                ended_by: &McpAppInitiator::System,
                cause: LeaseEndCause::Stopped,
                end: AgentEnd::Close,
            },
            ConfirmedClose::ReleaseSlot,
        )
        .await
        .unwrap();
    reported(&durable, ": cancelled.").await;
    second.shutdown().await.unwrap();
}

mod turn_snapshot_clones {
    use super::*;
    use crate::application::{
        AgentSignInReports, ConversationLimits, RequestedConversation, SubmittedMessage, TurnSignIn,
    };
    use crate::conversation_test_support::fixture_with_wiring;
    use nessa_agent_domain::agent_execution::executions::{Initiation, Initiator, MessageChunk};
    use nessa_agent_engine::handles::{HostTurn, NewTurn};
    use nessa_agent_ports::agent_execution::executions::ExecutionUpdate;
    use nessa_agent_ports::agent_execution::sessions::{NoteDelivery, NoteState};
    use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
    use nessa_session_view::view::ConversationDisposition;
    use nessa_types::agents::AgentId;
    use std::sync::{Arc, Mutex};
    use tokio::sync::oneshot;
    use uuid::Uuid;

    #[derive(Default)]
    struct RecordingSignIn {
        reports: Mutex<Vec<(AgentId, u64, TurnSignIn)>>,
        notified: tokio::sync::Notify,
    }

    impl AgentSignInReports for RecordingSignIn {
        fn turn_settled(&self, agent: AgentId, settled_at_ms: u64, outcome: TurnSignIn) {
            self.reports
                .lock()
                .unwrap()
                .push((agent, settled_at_ms, outcome));
            self.notified.notify_waiters();
        }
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

    fn text_message(text: &str) -> SubmittedMessage {
        SubmittedMessage {
            text: text.into(),
            ..SubmittedMessage::default()
        }
    }

    async fn wait_for_sign_in_count(reports: &RecordingSignIn, expected: usize) {
        loop {
            let notified = reports.notified.notified();
            if reports.reports.lock().unwrap().len() >= expected {
                return;
            }
            notified.await;
        }
    }

    #[tokio::test]
    async fn queued_turn_without_notes_clones_no_snapshot_on_delayed_and_immediate_settlement() {
        let sign_in = Arc::new(RecordingSignIn::default());
        let (service, provider, _, _) = fixture_with_wiring(
            ConversationLimits::default(),
            crate::application::ConversationWiring {
                sign_in_reports: Some(sign_in.clone()),
                ..Default::default()
            },
        );

        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(
                id.clone(),
                caller("create"),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let live = service.resolve(&id, &caller("resolve")).await.unwrap();
        live.agent.session().reset_snapshot_clones();

        *provider.execution_updates.lock().unwrap() =
            vec![ExecutionUpdate::Message(MessageChunk::text("reply text"))];
        let (release_tx, release_rx) = oneshot::channel();
        *provider.execution_gate.lock().unwrap() = Some(release_rx);

        let receipt = service
            .submit(
                id.clone(),
                caller("submit-1"),
                "exec-delayed".into(),
                text_message("hello delayed"),
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        assert_eq!(receipt.disposition, ConversationDisposition::Queued);
        assert_eq!(live.agent.session().snapshot_clones(), 0);

        let _ = release_tx.send(());
        wait_for_sign_in_count(&sign_in, 1).await;
        while !live.watched.lock().await.is_empty() {
            tokio::task::yield_now().await;
        }
        assert_eq!(live.agent.session().snapshot_clones(), 0);
        assert_eq!(sign_in.reports.lock().unwrap()[0].2, TurnSignIn::Worked);

        let actor = caller("immediate").actor().unwrap();
        let (_, message) = ConversationService::canonical_user_message(
            service.inner.limits.max_input_bytes,
            "exec-immediate",
            text_message("hello immediate"),
        )
        .unwrap();
        let turn = live
            .agent
            .acting_as(actor.into())
            .send(
                NewTurn::built(message)
                    .id("exec-immediate")
                    .host(HostTurn::new(Initiation::owner())),
            )
            .await
            .unwrap();
        let _ = turn.result().await;
        live.agent.session().reset_snapshot_clones();

        let settled = service.watch_turn(&id, live.clone(), turn, true).await;
        assert!(settled);
        assert_eq!(live.agent.session().snapshot_clones(), 0);
        assert_eq!(sign_in.reports.lock().unwrap().len(), 2);
        assert_eq!(sign_in.reports.lock().unwrap()[1].2, TurnSignIn::Worked);
    }

    #[test]
    fn spec_turn_021_what_a_message_carries_counts_with_its_text() {
        use nessa_product_values::limits::{MAX_MCP_MESSAGE_BYTES, MAX_MESSAGE_JSON_BYTES};
        let quotes = MAX_MESSAGE_JSON_BYTES - 2 - MAX_MCP_MESSAGE_BYTES;
        let text = "\"".repeat(quotes) + &"x".repeat(MAX_MCP_MESSAGE_BYTES - quotes);
        let taken = |message| {
            ConversationService::canonical_user_message(MAX_MCP_MESSAGE_BYTES, "turn", message)
                .is_ok()
        };
        assert!(taken(text_message(&text)));
        let asking = |text: &str| crate::application::SubmittedMessage {
            artifact: Some(crate::application::SubmittedArtifact {
                artifact: "a".repeat(32),
                version: 1,
                quote: Some("\\".repeat(2048)),
                comment: None,
            }),
            ..text_message(text)
        };
        assert!(!taken(asking(&text)));
        assert!(taken(asking(&text[quotes..])));
        let passing_on = |fill: char| crate::application::SubmittedMessage {
            person_words: (0..4)
                .map(|at| crate::application::SubmittedPersonWords {
                    turn: format!("{at}{}", String::from(fill).repeat(255)),
                    text: "x".repeat(10_000),
                })
                .collect(),
            ..text_message(&"x".repeat(14_000))
        };
        assert!(taken(passing_on('a')));
        assert!(!taken(passing_on('\u{1}')));
    }

    #[tokio::test]
    async fn queued_turn_with_pending_notes_and_leave_note_clones_no_snapshot() {
        let sign_in = Arc::new(RecordingSignIn::default());
        let (service, provider, _, _) = fixture_with_wiring(
            ConversationLimits::default(),
            crate::application::ConversationWiring {
                sign_in_reports: Some(sign_in.clone()),
                ..Default::default()
            },
        );

        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(
                id.clone(),
                caller("create"),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let live = service.resolve(&id, &caller("resolve")).await.unwrap();
        live.agent.session().reset_snapshot_clones();

        let (note, state) = service
            .leave_note(
                id.clone(),
                caller("note-1"),
                Initiator::Owner,
                "remember this".into(),
                NoteDelivery::NextTurn,
            )
            .await
            .unwrap();
        assert_eq!(state, NoteState::Pending);
        assert_eq!(live.agent.session().snapshot_clones(), 0);

        *provider.execution_updates.lock().unwrap() =
            vec![ExecutionUpdate::Message(MessageChunk::text("noted"))];
        service
            .submit(
                id.clone(),
                caller("submit-note"),
                "exec-with-note".into(),
                text_message("use the note"),
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        wait_for_sign_in_count(&sign_in, 1).await;
        while !live.watched.lock().await.is_empty() {
            tokio::task::yield_now().await;
        }

        let final_state = live
            .agent
            .session()
            .read_snapshot(|snapshot| snapshot.note_state(&note))
            .await
            .unwrap();
        assert!(matches!(final_state, NoteState::Assigned(_)));
        assert_eq!(live.agent.session().snapshot_clones(), 0);
    }

    #[tokio::test]
    async fn duplicate_submission_clones_no_snapshot_and_reuses_original() {
        let sign_in = Arc::new(RecordingSignIn::default());
        let (service, provider, _, _) = fixture_with_wiring(
            ConversationLimits::default(),
            crate::application::ConversationWiring {
                sign_in_reports: Some(sign_in.clone()),
                ..Default::default()
            },
        );

        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(
                id.clone(),
                caller("create"),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let live = service.resolve(&id, &caller("resolve")).await.unwrap();
        live.agent.session().reset_snapshot_clones();

        *provider.execution_updates.lock().unwrap() =
            vec![ExecutionUpdate::Message(MessageChunk::text("done"))];
        service
            .submit(
                id.clone(),
                caller("submit-first"),
                "exec-dup".into(),
                text_message("same prompt"),
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        wait_for_sign_in_count(&sign_in, 1).await;
        while !live.watched.lock().await.is_empty() {
            tokio::task::yield_now().await;
        }
        assert_eq!(live.agent.session().snapshot_clones(), 0);

        let duplicate = service
            .submit(
                id.clone(),
                caller("submit-first"),
                "exec-dup".into(),
                text_message("same prompt"),
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        assert_eq!(duplicate.disposition, ConversationDisposition::Settled);
        assert_eq!(live.agent.session().snapshot_clones(), 0);
        assert_eq!(sign_in.reports.lock().unwrap().len(), 1);

        let conflict = service
            .submit(
                id.clone(),
                caller("submit-second"),
                "exec-dup".into(),
                text_message("same prompt"),
                SubmissionMode::Queue,
            )
            .await;
        assert!(matches!(conflict, Err(ConversationError::IdTaken)));
        assert_eq!(live.agent.session().snapshot_clones(), 0);
    }

    #[tokio::test]
    async fn queued_turn_with_unsaved_observations_clones_no_snapshot_and_reads_committed_state() {
        let sign_in = Arc::new(RecordingSignIn::default());
        let (service, provider, _, _) = fixture_with_wiring(
            ConversationLimits::default(),
            crate::application::ConversationWiring {
                sign_in_reports: Some(sign_in.clone()),
                ..Default::default()
            },
        );

        let id = ConversationId::new(&Uuid::new_v4().to_string()).unwrap();
        service
            .create(
                id.clone(),
                caller("create"),
                RequestedConversation::default(),
            )
            .await
            .unwrap();
        let live = service.resolve(&id, &caller("resolve")).await.unwrap();
        live.agent.session().reset_snapshot_clones();

        *provider.execution_updates.lock().unwrap() = vec![ExecutionUpdate::Message(
            MessageChunk::text("unsaved stream"),
        )];
        let (after_tx, after_rx) = oneshot::channel();
        *provider.after_updates_gate.lock().unwrap() = Some(after_rx);

        let updates_sent = provider.updates_sent.notified();
        let first = service
            .submit(
                id.clone(),
                caller("submit-1"),
                "exec-streaming".into(),
                text_message("first turn"),
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        assert_eq!(first.disposition, ConversationDisposition::Queued);
        updates_sent.await;

        let committed_events = live
            .agent
            .session()
            .read_snapshot(|snapshot| {
                snapshot
                    .invocations
                    .iter()
                    .find(|record| record.request.execution_id.as_str() == "exec-streaming")
                    .map(|record| record.events.len())
            })
            .await
            .flatten();
        assert_eq!(committed_events, Some(0));
        assert_eq!(live.agent.session().snapshot_clones(), 0);

        let second = service
            .submit(
                id.clone(),
                caller("submit-2"),
                "exec-queued-behind".into(),
                text_message("second turn"),
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        assert_eq!(second.disposition, ConversationDisposition::Queued);
        assert_eq!(live.agent.session().snapshot_clones(), 0);

        let _ = after_tx.send(());
        wait_for_sign_in_count(&sign_in, 2).await;
        while !live.watched.lock().await.is_empty() {
            tokio::task::yield_now().await;
        }
        assert_eq!(live.agent.session().snapshot_clones(), 0);
    }
}
