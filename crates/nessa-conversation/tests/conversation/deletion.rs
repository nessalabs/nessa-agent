use super::super::*;
use crate::application::provider_sessions::ProviderSessionHandler;
use crate::application::AttachmentRelease;
use crate::application::ConversationDeletionAuditRecord;
use crate::application::ConversationOwnershipState;
use crate::application::SubmittedMessage;
use crate::application::{
    ConversationAgentSwitch, ConversationModelApplication, ConversationModelRequest,
    ConversationModelRequestState, SelectionRecord, SettledChoice,
};
use crate::application::{DeletionFailures, StopCause, StopFailure};
use crate::conversation_test_support::{
    claude_erasers, only, AcceptingCreationAudit, MemoryAttachments, MemoryListing,
    MemoryRepository, MemorySummaries, ObservedPolicy, Provider, ProviderFactory,
    RecordingDeletionAudit, RecordingFileLinkAudit, RecordingTurnOriginAudit, TestClock, Unlisted,
    DELETION_BUDGETS,
};
use crate::domain::Creation;
use crate::domain::ProviderSessionErasure;
use crate::domain::ProviderSessionLink;
use crate::domain::{
    Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes, ChannelParts,
    ChannelPath, ChannelResources,
};
use crate::{
    application::{
        AttachmentReleaseCause, ConversationAccessPolicyEvaluator, ConversationCreation,
        ConversationCreationAuditRecord, ConversationCreationCause, ConversationDeletionBudgets,
        ConversationDeletionCause, ConversationFuture, ProviderSessionEraser, SubmittedFile,
        UnfinishedDeletions,
    },
    infrastructure::{
        DurableConversationCreationAudit, DurableConversationDeletionAudit,
        DurableConversationFileLinkAudit, DurableExecutionAudit, LocalChannelFolders,
        LocalChannelStore, LocalConversationStore,
    },
};
use async_trait::async_trait;
use nessa_agent_domain::agent_execution::prompts::PromptText;
use nessa_agent_domain::agent_execution::prompts::UserMessage;
use nessa_agent_domain::agent_execution::sessions::ExecutionSessionId;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_engine::handles::{CloseError, StartFault};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::permissions::PermissionCaller;
use nessa_agent_ports::agent_execution::sessions::SessionStorageLease;
use nessa_agent_ports::agent_execution::sessions::StorageError;
use nessa_agent_ports::agent_execution::sessions::StorageFuture;
use nessa_agent_ports::agent_execution::sessions::{
    SessionLoad, SessionLoadState, SessionSaveGeneration, SessionSaveReceipt, SessionSaveUnit,
};
use nessa_auth_ports::application::owner_moves::OwnerMoving;
use nessa_product_values::shapes::SessionErrorCode;
use nessa_session_store::{InMemoryStorage, RecordStorage};
use nessa_session_view::domain::ConversationSummary;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_session_view::fence_capture::{FenceCapture, FenceCaptureError};
use nessa_session_view::view::ConversationMessageStatus;
use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    pin::Pin,
    sync::{
        atomic::{AtomicBool, AtomicUsize},
        Arc, Mutex as StdMutex,
    },
};
use tokio::sync::oneshot;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Asked {
    session: ExecutionSessionId,
    closes: usize,
    records: usize,
    summarized: bool,
}
type Watched = (
    Arc<ProviderFactory>,
    Arc<RecordingDeletionAudit>,
    Arc<MemorySummaries>,
);
#[derive(Default)]
struct AgentStore {
    answers: StdMutex<VecDeque<Result<ProviderSessionErasure, ConversationError>>>,
    asked: StdMutex<Vec<Asked>>,
    watching: StdMutex<Option<Watched>>,
}
impl AgentStore {
    fn answer(&self, answer: Result<ProviderSessionErasure, ConversationError>) {
        self.answers.lock().unwrap().push_back(answer);
    }
    fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }
}
impl ProviderSessionEraser for AgentStore {
    fn erase(&self, session: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure> {
        let (closes, records, summarized) = match &*self.watching.lock().unwrap() {
            Some((provider, audit, summaries)) => (
                provider.close_calls.load(Ordering::SeqCst),
                audit.records.lock().unwrap().len(),
                !summaries.summaries.lock().unwrap().is_empty(),
            ),
            None => (0, 0, false),
        };
        self.asked.lock().unwrap().push(Asked {
            session,
            closes,
            records,
            summarized,
        });
        let answer = self
            .answers
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ok(ProviderSessionErasure::Deleted));
        Box::pin(async move { answer })
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

const NOW: u64 = 1_700_000_000_123;

struct Deleting {
    service: ConversationService,
    provider: Arc<ProviderFactory>,
    repository: Arc<MemoryRepository>,
    storage: Arc<InMemoryStorage>,
    summaries: Arc<MemorySummaries>,
    audit: Arc<RecordingDeletionAudit>,
    attachments: Arc<MemoryAttachments>,
    store: Arc<AgentStore>,
    handled: bool,
    policy: Arc<ObservedPolicy>,
}
impl Deleting {
    fn restarted(&self) -> ConversationService {
        service_admitted_by(
            self.provider.clone(),
            self.repository.clone(),
            self.storage.clone(),
            self.summaries.clone(),
            self.audit.clone(),
            self.attachments.clone(),
            self.handled
                .then(|| self.store.clone() as Arc<dyn ProviderSessionEraser>),
            self.policy.clone(),
        )
    }
}
fn service_over(
    provider: Arc<ProviderFactory>,
    repository: Arc<MemoryRepository>,
    storage: Arc<InMemoryStorage>,
    summaries: Arc<MemorySummaries>,
    audit: Arc<RecordingDeletionAudit>,
    attachments: Arc<MemoryAttachments>,
    store: Option<Arc<dyn ProviderSessionEraser>>,
) -> ConversationService {
    service_admitted_by(
        provider,
        repository,
        storage,
        summaries,
        audit,
        attachments,
        store,
        crate::conversation_test_support::access_policy(),
    )
}
#[allow(clippy::too_many_arguments)]
fn service_admitted_by(
    provider: Arc<ProviderFactory>,
    repository: Arc<MemoryRepository>,
    storage: Arc<InMemoryStorage>,
    summaries: Arc<MemorySummaries>,
    audit: Arc<RecordingDeletionAudit>,
    attachments: Arc<MemoryAttachments>,
    store: Option<Arc<dyn ProviderSessionEraser>>,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
) -> ConversationService {
    service_admitted_by_with_wiring(
        provider,
        repository,
        storage,
        summaries,
        audit,
        attachments,
        store,
        policy,
        crate::application::ConversationWiring::default(),
    )
}
#[allow(clippy::too_many_arguments)]
fn service_admitted_by_with_wiring(
    provider: Arc<ProviderFactory>,
    repository: Arc<MemoryRepository>,
    storage: Arc<InMemoryStorage>,
    summaries: Arc<MemorySummaries>,
    audit: Arc<RecordingDeletionAudit>,
    attachments: Arc<MemoryAttachments>,
    store: Option<Arc<dyn ProviderSessionEraser>>,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    wiring: crate::application::ConversationWiring,
) -> ConversationService {
    let mut provider_sessions = ProviderSessionErasers::default();
    if let Some(store) = store {
        provider_sessions.register(AgentId::CLAUDE, store);
    }
    ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: policy,
            agents: only(Arc::new(Provider::new(provider))),
            storage,
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: audit,
            attachments: Some(attachments),
            summaries: summaries.clone(),
            listing: Arc::new(MemoryListing {
                repository,
                summaries,
            }),
            provider_sessions,
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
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
    .unwrap()
}
fn deleting() -> Deleting {
    deleting_with(true)
}
fn deleting_with(handled: bool) -> Deleting {
    deleting_with_wiring(handled, crate::application::ConversationWiring::default())
}
fn deleting_with_wiring(handled: bool, wiring: crate::application::ConversationWiring) -> Deleting {
    let provider = Arc::new(ProviderFactory::default());
    let repository = Arc::new(MemoryRepository::default());
    let storage = Arc::new(InMemoryStorage::new());
    let summaries = Arc::new(MemorySummaries::default());
    let audit = Arc::new(RecordingDeletionAudit::default());
    let attachments = Arc::new(MemoryAttachments::default());
    let store = Arc::new(AgentStore::default());
    *store.watching.lock().unwrap() = Some((provider.clone(), audit.clone(), summaries.clone()));
    let policy = Arc::new(ObservedPolicy::default());
    let service = service_admitted_by_with_wiring(
        provider.clone(),
        repository.clone(),
        storage.clone(),
        summaries.clone(),
        audit.clone(),
        attachments.clone(),
        handled.then(|| store.clone() as Arc<dyn ProviderSessionEraser>),
        policy.clone(),
        wiring,
    );
    Deleting {
        service,
        provider,
        repository,
        storage,
        summaries,
        audit,
        attachments,
        store,
        handled,
        policy,
    }
}
fn new_id() -> ConversationId {
    ConversationId::new(&Uuid::new_v4().to_string()).unwrap()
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
fn stranger(action: &str) -> ConversationCaller {
    ConversationCaller {
        principal_id: PrincipalId::new("stranger").unwrap(),
        ..caller(action)
    }
}
fn text(value: &str) -> SubmittedMessage {
    SubmittedMessage {
        uploads: Vec::new(),
        text: value.into(),
        ..SubmittedMessage::default()
    }
}
fn session(id: &ConversationId) -> SessionId {
    crate::application::conversation_session(id)
}
async fn talked_in(fixture: &Deleting) -> ConversationId {
    talked_in_as(fixture, new_id()).await
}

async fn talked_in_as(fixture: &Deleting, id: ConversationId) -> ConversationId {
    fixture
        .service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    fixture
        .service
        .submit(
            id.clone(),
            caller("send-1"),
            "turn-1".into(),
            text("hello"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let view = fixture
                .service
                .read(id.clone(), caller("read"))
                .await
                .unwrap();
            let replied = fixture
                .summaries
                .summaries
                .lock()
                .unwrap()
                .get(&id)
                .and_then(|summary| {
                    summary
                        .preview()
                        .map(|p| p.as_str().starts_with("Response"))
                })
                .unwrap_or(false);
            if replied
                && view
                    .messages
                    .iter()
                    .any(|message| message.status == ConversationMessageStatus::Completed)
            {
                return;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the turn completes and its reply is summarized");
    id
}
async fn history(storage: &InMemoryStorage, id: &ConversationId) -> Option<SessionSnapshot> {
    let lease = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            match storage.open(session(id)).await {
                Ok(lease) => return lease,
                Err(StorageError::Busy) => tokio::task::yield_now().await,
                Err(error) => panic!("storage failed: {error:?}"),
            }
        }
    })
    .await
    .expect("the history's lease is let go");
    SessionSnapshot::load_saved(lease.as_ref(), &session(id))
        .await
        .unwrap()
}
fn summary(fixture: &Deleting, id: &ConversationId) -> Option<ConversationSummary> {
    fixture.summaries.summaries.lock().unwrap().get(id).cloned()
}
fn incomplete(result: Result<bool, ConversationError>) -> DeletionFailures {
    match result {
        Err(ConversationError::DeletionIncomplete(failures)) => *failures,
        other => panic!("expected an incomplete deletion, got {other:?}"),
    }
}
fn deleted<T: std::fmt::Debug>(result: Result<T, ConversationError>) {
    assert!(
        matches!(result, Err(ConversationError::Deleted)),
        "expected a deleted conversation, got {result:?}"
    );
}
fn not_found<T: std::fmt::Debug>(result: Result<T, ConversationError>) {
    assert!(
        matches!(result, Err(ConversationError::NotFound)),
        "expected not found, got {result:?}"
    );
}

#[tokio::test]
async fn a_deleted_conversation_refuses_every_command_on_it() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let service = &fixture.service;
    assert!(service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());

    deleted(
        service
            .create(
                id.clone(),
                caller("create"),
                crate::application::RequestedConversation::default(),
            )
            .await,
    );
    deleted(
        service
            .create(
                id.clone(),
                caller("create-again"),
                crate::application::RequestedConversation::default(),
            )
            .await,
    );
    deleted(service.read(id.clone(), caller("read")).await);
    for mode in [SubmissionMode::Queue, SubmissionMode::Steer] {
        deleted(
            service
                .submit(
                    id.clone(),
                    caller("send-2"),
                    "turn-2".into(),
                    text("again"),
                    mode,
                )
                .await,
        );
    }
    deleted(
        service
            .reorder(id.clone(), caller("reorder"), vec!["turn-1".into()])
            .await,
    );
    deleted(
        service
            .remove(id.clone(), caller("remove"), "turn-1".into())
            .await,
    );
    deleted(
        service
            .answer(
                id.clone(),
                caller("answer"),
                "turn-1".into(),
                "permission".into(),
                "0".repeat(32),
                "allow".into(),
                PermissionCaller::Owner,
            )
            .await,
    );
    deleted(
        service
            .cancel_permission(
                id.clone(),
                caller("cancel"),
                "turn-1".into(),
                "permission".into(),
                "0".repeat(32),
                "no".into(),
            )
            .await,
    );
    deleted(service.close(id.clone(), caller("close")).await);
    deleted(service.archive(id.clone(), caller("archive"), true).await);
    deleted(
        service
            .archive(id.clone(), caller("unarchive"), false)
            .await,
    );
    for archived in [false, true] {
        assert!(service
            .list(caller("list"), archived)
            .await
            .unwrap()
            .conversations
            .is_empty());
    }
    not_found(
        service
            .create(
                id.clone(),
                stranger("create"),
                crate::application::RequestedConversation::default(),
            )
            .await,
    );
    not_found(service.read(id.clone(), stranger("read")).await);
    not_found(service.close(id.clone(), stranger("close")).await);
    not_found(service.archive(id.clone(), stranger("archive"), true).await);
    not_found(service.delete(id.clone(), stranger("delete")).await);
    assert_eq!(fixture.provider.open_calls.load(Ordering::SeqCst), 1);
    assert!(history(&fixture.storage, &id).await.is_none());
    assert_eq!(summary(&fixture, &id), None);

    assert!(service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert!(!service
        .delete(id.clone(), caller("delete-2"))
        .await
        .unwrap());
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].correlation_id, "delete-1");
    assert_eq!(fixture.store.asked().len(), 1);
    assert!(fixture.repository.records.lock().unwrap()[&id]
        .deletion()
        .unwrap()
        .erased());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_delete_the_policy_cannot_decide_is_refused_before_its_fence() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture.policy.undecide();
    let result = fixture.service.delete(id.clone(), caller("delete")).await;
    assert!(
        matches!(result, Err(ConversationError::Metadata)),
        "expected storage trouble, got {result:?}"
    );
    assert!(fixture.repository.records.lock().unwrap()[&id]
        .deletion()
        .is_none());
    assert!(fixture.audit.records.lock().unwrap().is_empty());
    assert!(summary(&fixture, &id).is_some());
}

#[tokio::test]
async fn the_deletion_record_names_the_conversation_who_deleted_it_and_the_provider_session() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture
        .service
        .close(id.clone(), caller("close"))
        .await
        .unwrap();
    let named = history(&fixture.storage, &id)
        .await
        .unwrap()
        .provider_context
        .recorded()
        .cloned()
        .expect("an attached agent named its provider session");
    let mut phone = caller("delete-7");
    phone.surface_id = "phone".into();
    assert!(fixture.service.delete(id.clone(), phone).await.unwrap());

    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(
        records,
        [ConversationDeletionAuditRecord {
            conversation_id: id.clone(),
            owner: nessa_auth_ports::domain::Owner::person(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("person").unwrap()
            ),
            before: ConversationOwnershipState::Owned,
            after: ConversationOwnershipState::Deleted,
            cause: ConversationDeletionCause::CallerRequested,
            initiator_principal_id: PrincipalId::new("person").unwrap(),
            initiator_surface_id: "phone".into(),
            correlation_id: "delete-7".into(),
            provider_session_id: Some(named.clone()),
            provider_erasure: ProviderSessionErasure::Deleted,
            requested_at_ms: NOW,
        }]
    );
    let asked: Vec<_> = fixture
        .store
        .asked()
        .into_iter()
        .map(|asked| asked.session)
        .collect();
    assert_eq!(asked, std::slice::from_ref(&named));
    let tombstone = fixture.repository.records.lock().unwrap()[&id]
        .deletion()
        .cloned()
        .unwrap();
    assert_eq!(tombstone.request(), "delete-7");
    assert_eq!(
        tombstone.provider_session(),
        &ProviderSessionLink::Recorded(named)
    );
    let releases = fixture.attachments.releases.lock().unwrap().clone();
    assert_eq!(
        releases[1..],
        [AttachmentRelease {
            organization_id: OrganizationId::new("org").unwrap(),
            conversation_id: id,
            cause: AttachmentReleaseCause::ConversationDeleted,
            initiator_principal_id: PrincipalId::new("person").unwrap(),
            initiator_surface_id: "phone".into(),
            correlation_id: "delete-7".into(),
        }]
    );
}

#[tokio::test]
async fn delete_stops_a_live_conversation_before_it_records_or_erases_anything() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let (release, gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(gate);
    let deleting = tokio::spawn({
        let service = fixture.service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    tokio::time::timeout(Duration::from_secs(3), async {
        while fixture.provider.close_calls.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the agent is being closed");
    deleted(fixture.service.read(id.clone(), caller("read")).await);
    assert!(fixture.audit.records.lock().unwrap().is_empty());
    assert!(fixture.attachments.releases.lock().unwrap().is_empty());
    assert!(summary(&fixture, &id).is_some());

    release.send(()).unwrap();
    assert!(deleting.await.unwrap().unwrap());
    assert_eq!(fixture.provider.close_calls.load(Ordering::SeqCst), 1);
    assert_eq!(fixture.audit.records.lock().unwrap().len(), 1);
    assert_eq!(fixture.attachments.releases.lock().unwrap().len(), 1);
    assert!(history(&fixture.storage, &id).await.is_none());
    assert_eq!(summary(&fixture, &id), None);
}

#[tokio::test]
async fn a_delete_whose_caller_goes_away_still_finishes() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let (release, gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(gate);
    let caller_task = tokio::spawn({
        let service = fixture.service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    tokio::time::timeout(Duration::from_secs(3), async {
        while fixture.provider.close_calls.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    caller_task.abort();
    release.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(3), async {
        while summary(&fixture, &id).is_some() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the supervised delete finishes without its caller");
    assert_eq!(fixture.audit.records.lock().unwrap().len(), 1);
    assert!(history(&fixture.storage, &id).await.is_none());
}

#[tokio::test]
async fn an_unconfirmed_stop_erases_nothing_and_a_repeat_finishes() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    *fixture.provider.close_failure.lock().unwrap() = Some(AgentError::CleanupUncertain);
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.stop,
        Some(StopFailure::Failed(ref fault))
            if matches!(fault.first(), StopCause::Close(CloseError::Kept { .. }))
    ));
    assert_eq!(fixture.service.inner.ending.retries.waiting_for(&id), None);
    assert!(failures.history.is_none() && failures.audit.is_none());
    assert!(failures.attachments.is_none() && failures.summary.is_none());
    deleted(
        fixture
            .service
            .create(
                id.clone(),
                caller("create"),
                crate::application::RequestedConversation::default(),
            )
            .await,
    );
    assert!(fixture.audit.records.lock().unwrap().is_empty());
    assert!(fixture.attachments.releases.lock().unwrap().is_empty());
    assert!(summary(&fixture, &id).is_some());

    *fixture.provider.close_failure.lock().unwrap() = None;
    assert!(!fixture
        .service
        .delete(id.clone(), caller("delete-2"))
        .await
        .unwrap());
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].correlation_id, "delete-1");
    assert!(history(&fixture.storage, &id).await.is_none());
    assert_eq!(summary(&fixture, &id), None);
}

#[tokio::test]
async fn an_eraser_answering_capacity_is_a_failure_not_a_slot_wait() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture.store.answer(Err(ConversationError::Capacity));
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.provider,
        Some(ConversationError::Capacity)
    ));
    assert!(!failures.no_agent_slot);
    assert_eq!(fixture.service.inner.ending.retries.waiting_for(&id), None);
}

struct Unfenceable(Arc<MemoryRepository>);
impl ConversationRepository for Unfenceable {
    fn transfer(
        &self,
        id: &ConversationId,
        transfer: &crate::application::OwnerTransfer,
        moving: &OwnerMoving,
    ) -> ConversationFuture<'_, bool> {
        self.0.transfer(id, transfer, moving)
    }
    fn begin_agent_switch(
        &self,
        request: crate::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.0.begin_agent_switch(request)
    }
    fn pending_agent_switch(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationAgentSwitch>> {
        self.0.pending_agent_switch(id)
    }
    fn selection(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<SelectionRecord>> {
        self.0.selection(id, request_id)
    }
    fn bind_switch_target(&self, bound: ConversationAgentSwitch) -> ConversationFuture<'_, ()> {
        self.0.bind_switch_target(bound)
    }
    fn note_switch_failure(
        &self,
        id: &ConversationId,
        request_id: &str,
        code: SessionErrorCode,
    ) -> ConversationFuture<'_, ()> {
        self.0.note_switch_failure(id, request_id, code)
    }
    fn hand_off_model_request(
        &self,
        request: crate::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.0.hand_off_model_request(request)
    }
    fn finish_agent_switch(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::application::ConversationAgentSwitchState,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.0.finish_agent_switch(id, request_id, state)
    }
    fn begin_model_change(
        &self,
        request: ConversationModelRequest,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.0.begin_model_change(request)
    }
    fn pending_model_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationModelRequest>> {
        self.0.pending_model_change(id)
    }

    fn observe_model_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: ConversationModelApplication,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.0
            .observe_model_application(id, request_id, application)
    }
    fn finish_model_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationModelRequestState,
        terminal_failure_code: Option<SessionErrorCode>,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.0
            .finish_model_change(id, request_id, state, terminal_failure_code)
    }

    fn load(&self, id: &ConversationId) -> ConversationFuture<'_, Option<Conversation>> {
        self.0.load(id)
    }
    fn load_admission_snapshot(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationAdmissionSnapshot>> {
        self.0.load_admission_snapshot(id)
    }
    fn unfinished_deletions(&self) -> ConversationFuture<'_, UnfinishedDeletions> {
        self.0.unfinished_deletions()
    }
    fn side_chats(
        &self,
        source: &ConversationId,
    ) -> ConversationFuture<'_, Vec<crate::application::SideChat>> {
        self.0.side_chats(source)
    }
    fn create(&self, conversation: Conversation) -> ConversationFuture<'_, ConversationCreation> {
        self.0.create(conversation)
    }
    fn begin_mode_change(
        &self,
        request: crate::application::ConversationModeRequest,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.0.begin_mode_change(request)
    }
    fn pending_mode_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationModeRequest>> {
        self.0.pending_mode_change(id)
    }
    fn mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationModeRequest>> {
        self.0.mode_change(id, request_id)
    }
    fn requires_mode_verification(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        self.0.requires_mode_verification(id)
    }
    fn settle_choice(
        &self,
        id: &ConversationId,
        choice: SettledChoice,
    ) -> ConversationFuture<'_, Conversation> {
        self.0.settle_choice(id, choice)
    }
    fn close_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        self.0.close_thread(id)
    }
    fn open_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        self.0.open_thread(id)
    }
    fn thread_closed(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        self.0.thread_closed(id)
    }
    fn owned(
        &self,
        owner: &nessa_auth_ports::domain::Owner,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.0.owned(owner)
    }
    fn of_app(
        &self,
        organization: &nessa_auth_ports::domain::OrganizationId,
        app: &nessa_auth_ports::domain::PrincipalId,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.0.of_app(organization, app)
    }
    fn observe_mode_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: crate::application::ConversationModeApplication,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.0.observe_mode_application(id, request_id, application)
    }
    fn finish_mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::application::ConversationModeRequestState,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.0.finish_mode_change(id, request_id, state)
    }
    fn record_deletion(
        &self,
        _: &ConversationId,
        _: ConversationDeletion,
    ) -> ConversationFuture<'_, Conversation> {
        Box::pin(async { Err(ConversationError::Metadata) })
    }
}

#[tokio::test]
async fn a_delete_that_fails_before_its_fence_answers_only_its_own_error() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture.service.shutdown().await.unwrap();
    let service = service_with(
        &fixture,
        Arc::new(Unfenceable(fixture.repository.clone())),
        fixture.storage.clone(),
    );
    assert!(matches!(
        service.delete(id.clone(), caller("delete-1")).await,
        Err(ConversationError::Metadata)
    ));
    assert!(fixture.repository.records.lock().unwrap()[&id]
        .deletion()
        .is_none());
    service.shutdown().await.unwrap();
}

fn service_with(
    fixture: &Deleting,
    metadata: Arc<dyn ConversationRepository>,
    storage: Arc<dyn SessionStorage>,
) -> ConversationService {
    service_with_wiring(
        fixture,
        metadata,
        storage,
        crate::application::ConversationWiring::default(),
    )
}

fn service_with_wiring(
    fixture: &Deleting,
    metadata: Arc<dyn ConversationRepository>,
    storage: Arc<dyn SessionStorage>,
    wiring: crate::application::ConversationWiring,
) -> ConversationService {
    ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(fixture.provider.clone()))),
            storage,
            metadata,
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: fixture.audit.clone(),
            attachments: Some(fixture.attachments.clone()),
            summaries: fixture.summaries.clone(),
            listing: Arc::new(MemoryListing {
                repository: fixture.repository.clone(),
                summaries: fixture.summaries.clone(),
            }),
            provider_sessions: claude_erasers(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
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
    .unwrap()
}

enum Fault {
    Fail(ConversationError),
    Panic,
}
struct Faulty {
    repository: Arc<MemoryRepository>,
    loads: StdMutex<VecDeque<Option<Fault>>>,
    writes: StdMutex<VecDeque<Option<Fault>>>,
}
impl Faulty {
    fn over(repository: Arc<MemoryRepository>) -> Arc<Self> {
        Arc::new(Self {
            repository,
            loads: StdMutex::default(),
            writes: StdMutex::default(),
        })
    }
    fn answer<T: Send + 'static>(fault: Fault) -> ConversationFuture<'static, T> {
        match fault {
            Fault::Fail(error) => Box::pin(async move { Err(error) }),
            Fault::Panic => Box::pin(async { panic!("the repository panics") }),
        }
    }
}
impl ConversationRepository for Faulty {
    fn transfer(
        &self,
        id: &ConversationId,
        transfer: &crate::application::OwnerTransfer,
        moving: &OwnerMoving,
    ) -> ConversationFuture<'_, bool> {
        self.repository.transfer(id, transfer, moving)
    }
    fn begin_agent_switch(
        &self,
        request: crate::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.repository.begin_agent_switch(request)
    }
    fn pending_agent_switch(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationAgentSwitch>> {
        self.repository.pending_agent_switch(id)
    }
    fn selection(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<SelectionRecord>> {
        self.repository.selection(id, request_id)
    }
    fn bind_switch_target(&self, bound: ConversationAgentSwitch) -> ConversationFuture<'_, ()> {
        self.repository.bind_switch_target(bound)
    }
    fn note_switch_failure(
        &self,
        id: &ConversationId,
        request_id: &str,
        code: SessionErrorCode,
    ) -> ConversationFuture<'_, ()> {
        self.repository.note_switch_failure(id, request_id, code)
    }
    fn hand_off_model_request(
        &self,
        request: crate::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.repository.hand_off_model_request(request)
    }
    fn finish_agent_switch(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::application::ConversationAgentSwitchState,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.repository.finish_agent_switch(id, request_id, state)
    }
    fn begin_model_change(
        &self,
        request: ConversationModelRequest,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.repository.begin_model_change(request)
    }
    fn pending_model_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationModelRequest>> {
        self.repository.pending_model_change(id)
    }

    fn observe_model_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: ConversationModelApplication,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.repository
            .observe_model_application(id, request_id, application)
    }
    fn finish_model_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationModelRequestState,
        terminal_failure_code: Option<SessionErrorCode>,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.repository
            .finish_model_change(id, request_id, state, terminal_failure_code)
    }

    fn load(&self, id: &ConversationId) -> ConversationFuture<'_, Option<Conversation>> {
        match self.loads.lock().unwrap().pop_front().flatten() {
            Some(fault) => Self::answer(fault),
            None => self.repository.load(id),
        }
    }
    fn load_admission_snapshot(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationAdmissionSnapshot>> {
        self.repository.load_admission_snapshot(id)
    }
    fn unfinished_deletions(&self) -> ConversationFuture<'_, UnfinishedDeletions> {
        self.repository.unfinished_deletions()
    }
    fn side_chats(
        &self,
        source: &ConversationId,
    ) -> ConversationFuture<'_, Vec<crate::application::SideChat>> {
        self.repository.side_chats(source)
    }
    fn create(&self, conversation: Conversation) -> ConversationFuture<'_, ConversationCreation> {
        self.repository.create(conversation)
    }
    fn begin_mode_change(
        &self,
        request: crate::application::ConversationModeRequest,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.repository.begin_mode_change(request)
    }
    fn pending_mode_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationModeRequest>> {
        self.repository.pending_mode_change(id)
    }
    fn mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationModeRequest>> {
        self.repository.mode_change(id, request_id)
    }
    fn requires_mode_verification(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        self.repository.requires_mode_verification(id)
    }
    fn settle_choice(
        &self,
        id: &ConversationId,
        choice: SettledChoice,
    ) -> ConversationFuture<'_, Conversation> {
        self.repository.settle_choice(id, choice)
    }
    fn close_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        self.repository.close_thread(id)
    }
    fn open_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        self.repository.open_thread(id)
    }
    fn thread_closed(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        self.repository.thread_closed(id)
    }
    fn owned(
        &self,
        owner: &nessa_auth_ports::domain::Owner,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.repository.owned(owner)
    }
    fn of_app(
        &self,
        organization: &nessa_auth_ports::domain::OrganizationId,
        app: &nessa_auth_ports::domain::PrincipalId,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.repository.of_app(organization, app)
    }
    fn observe_mode_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: crate::application::ConversationModeApplication,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.repository
            .observe_mode_application(id, request_id, application)
    }
    fn finish_mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::application::ConversationModeRequestState,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.repository.finish_mode_change(id, request_id, state)
    }
    fn record_deletion(
        &self,
        id: &ConversationId,
        deletion: ConversationDeletion,
    ) -> ConversationFuture<'_, Conversation> {
        match self.writes.lock().unwrap().pop_front().flatten() {
            Some(fault) => Self::answer(fault),
            None => self.repository.record_deletion(id, deletion),
        }
    }
}
async fn created(service: &ConversationService) -> ConversationId {
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    id
}
fn unfenced(fixture: &Deleting, id: &ConversationId) -> bool {
    fixture.repository.records.lock().unwrap()[id]
        .deletion()
        .is_none()
}
async fn delete_behind_another(
    service: &ConversationService,
    repository: &Faulty,
    id: &ConversationId,
) -> Result<bool, ConversationError> {
    let queued = repository.loads.lock().unwrap().len();
    let held = service.inner.records.deletions().lock(id).await;
    let waiting = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-2")).await }
    });
    tokio::time::timeout(Duration::from_secs(3), async {
        while repository.loads.lock().unwrap().len() == queued {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the delete reads the conversation before it waits");
    drop(held);
    waiting.await.unwrap()
}

#[tokio::test]
async fn a_repository_failure_before_the_fence_is_answered_only_as_its_own_error() {
    let fixture = deleting();
    let repository = Faulty::over(fixture.repository.clone());
    let service = service_with(&fixture, repository.clone(), fixture.storage.clone());
    let id = created(&service).await;
    for (faults, given, expected) in [
        (
            &repository.loads,
            ConversationError::Metadata,
            ConversationError::Metadata,
        ),
        (
            &repository.loads,
            ConversationError::AgentUnsupported,
            ConversationError::AgentUnsupported,
        ),
        (
            &repository.loads,
            ConversationError::NotFound,
            ConversationError::Metadata,
        ),
        (
            &repository.writes,
            ConversationError::Metadata,
            ConversationError::Metadata,
        ),
        (
            &repository.writes,
            ConversationError::AgentUnsupported,
            ConversationError::AgentUnsupported,
        ),
        (
            &repository.writes,
            ConversationError::NotFound,
            ConversationError::NotFound,
        ),
        (
            &repository.loads,
            ConversationError::Unavailable,
            ConversationError::Metadata,
        ),
        (
            &repository.loads,
            ConversationError::InvalidInput,
            ConversationError::Metadata,
        ),
        (
            &repository.writes,
            ConversationError::Unavailable,
            ConversationError::Metadata,
        ),
        (
            &repository.writes,
            ConversationError::InvalidInput,
            ConversationError::Metadata,
        ),
    ] {
        faults
            .lock()
            .unwrap()
            .push_back(Some(Fault::Fail(given.clone())));
        let error = service
            .delete(id.clone(), caller("delete-1"))
            .await
            .unwrap_err();
        assert_eq!(
            std::mem::discriminant(&error),
            std::mem::discriminant(&expected),
            "{given:?} was answered {error:?}"
        );
        assert!(unfenced(&fixture, &id));
    }
    for (given, expected) in [
        (ConversationError::NotFound, ConversationError::Metadata),
        (ConversationError::Unavailable, ConversationError::Metadata),
        (ConversationError::InvalidInput, ConversationError::Metadata),
        (
            ConversationError::AgentUnsupported,
            ConversationError::AgentUnsupported,
        ),
    ] {
        repository
            .loads
            .lock()
            .unwrap()
            .extend([None, Some(Fault::Fail(given.clone()))]);
        let error = delete_behind_another(&service, &repository, &id)
            .await
            .unwrap_err();
        assert_eq!(
            std::mem::discriminant(&error),
            std::mem::discriminant(&expected),
            "{given:?} after waiting was answered {error:?}"
        );
        assert!(unfenced(&fixture, &id));
    }
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_repository_that_panics_before_the_fence_is_answered_temporarily_unavailable() {
    let fixture = deleting();
    let repository = Faulty::over(fixture.repository.clone());
    let service = service_with(&fixture, repository.clone(), fixture.storage.clone());
    let id = created(&service).await;
    for panics_on_write in [false, true] {
        let faults = if panics_on_write {
            &repository.writes
        } else {
            &repository.loads
        };
        faults.lock().unwrap().push_back(Some(Fault::Panic));
        assert!(matches!(
            service.delete(id.clone(), caller("delete-1")).await,
            Err(ConversationError::Unavailable)
        ));
        assert!(unfenced(&fixture, &id));
    }
    assert!(service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert!(tombstone(&fixture, &id).erased());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_delete_that_waited_and_cannot_read_what_was_left_answers_only_its_own_error() {
    let fixture = deleting();
    let repository = Faulty::over(fixture.repository.clone());
    let service = service_with(&fixture, repository.clone(), fixture.storage.clone());
    let id = created(&service).await;
    for (fault, unavailable) in [
        (Fault::Fail(ConversationError::Metadata), false),
        (Fault::Panic, true),
    ] {
        repository.loads.lock().unwrap().extend([None, Some(fault)]);
        let answered = delete_behind_another(&service, &repository, &id).await;
        if unavailable {
            assert!(matches!(answered, Err(ConversationError::Unavailable)));
        } else {
            assert!(matches!(answered, Err(ConversationError::Metadata)));
        }
        assert!(unfenced(&fixture, &id));
    }
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_repository_s_error_before_the_fence_is_never_answered_as_a_deletion() {
    let fixture = deleting();
    let repository = Faulty::over(fixture.repository.clone());
    let service = service_with(&fixture, repository.clone(), fixture.storage.clone());
    let id = created(&service).await;
    let promising_a_deletion = || {
        [
            ConversationError::Audit,
            ConversationError::DeletionIncomplete(Box::default()),
            ConversationError::AttachmentCleanup {
                storage_failures: 0,
                audit_failures: 1,
            },
            ConversationError::not_started(&AgentError::AuditFailure),
            ConversationError::AdmissionEvidence(nessa_agent_engine::handles::EvidenceFault::Audit),
            ConversationError::Deleted,
        ]
    };
    for error in promising_a_deletion() {
        repository
            .loads
            .lock()
            .unwrap()
            .push_back(Some(Fault::Fail(error)));
        assert!(matches!(
            service.delete(id.clone(), caller("delete-1")).await,
            Err(ConversationError::Metadata)
        ));
    }
    for error in promising_a_deletion() {
        repository
            .writes
            .lock()
            .unwrap()
            .push_back(Some(Fault::Fail(error)));
        assert!(matches!(
            service.delete(id.clone(), caller("delete-1")).await,
            Err(ConversationError::Metadata)
        ));
    }
    for error in promising_a_deletion() {
        repository
            .loads
            .lock()
            .unwrap()
            .extend([None, Some(Fault::Fail(error))]);
        assert!(matches!(
            delete_behind_another(&service, &repository, &id).await,
            Err(ConversationError::Metadata)
        ));
    }
    assert!(unfenced(&fixture, &id));
    service.shutdown().await.unwrap();
}

async fn left_for_the_background(
    fixture: &Deleting,
) -> (ConversationId, Arc<Faulty>, ConversationService) {
    let id = never_opened(fixture);
    fixture.audit.refuses.store(true, Ordering::SeqCst);
    incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    fixture.audit.refuses.store(false, Ordering::SeqCst);
    let repository = Faulty::over(fixture.repository.clone());
    let service = service_with(fixture, repository.clone(), fixture.storage.clone());
    (id, repository, service)
}

#[tokio::test(start_paused = true)]
async fn a_repository_error_in_a_background_try_is_never_a_reason_to_wait() {
    let fault = |kind: usize| match kind {
        0 => Fault::Fail(ConversationError::DeletionIncomplete(Box::new(
            DeletionFailures {
                no_agent_slot: true,
                ..DeletionFailures::default()
            },
        ))),
        1 => Fault::Fail(ConversationError::DeletionIncomplete(Box::new(
            DeletionFailures {
                history_leased_elsewhere: true,
                ..DeletionFailures::default()
            },
        ))),
        _ => Fault::Panic,
    };
    let panics = |kind: usize| kind == 2;
    let every_retry = DELETION_RETRY_DELAY * 30;

    for kind in 0..3 {
        let fixture = deleting();
        let (id, repository, service) = left_for_the_background(&fixture).await;
        repository
            .loads
            .lock()
            .unwrap()
            .extend((0..DELETION_ATTEMPTS).map(|_| Some(fault(kind))));
        let unfinished = service.finish_deletions().await.unwrap().unfinished;
        assert!(repository.loads.lock().unwrap().is_empty());
        assert_eq!(unfinished.len(), 1);
        assert_eq!(unfinished[0].0, id);
        if panics(kind) {
            assert!(matches!(unfinished[0].1, ConversationError::Unavailable));
        } else {
            assert!(matches!(unfinished[0].1, ConversationError::Metadata));
        }
        assert_eq!(service.inner.ending.retries.waiting_for(&id), None);
        assert!(!tombstone(&fixture, &id).erased());
        service.shutdown().await.unwrap();
    }

    for kind in 0..3 {
        let fixture = deleting();
        let (id, repository, service) = left_for_the_background(&fixture).await;
        repository
            .loads
            .lock()
            .unwrap()
            .push_back(Some(fault(kind)));
        assert!(service.carry_on_if_it_can_finish(
            &id,
            &ConversationError::DeletionIncomplete(Box::new(DeletionFailures {
                no_agent_slot: true,
                ..DeletionFailures::default()
            })),
        ));
        tokio::time::timeout(Duration::from_secs(3), async {
            while !repository.loads.lock().unwrap().is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the worker tries it");
        tokio::time::sleep(every_retry).await;
        assert_eq!(service.inner.ending.retries.waiting_for(&id), None);
        assert!(!tombstone(&fixture, &id).erased());
        service.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn a_repository_error_past_the_fence_is_never_a_reason_to_wait() {
    for faulted in 1..=3 {
        for waiting in [
            DeletionFailures {
                no_agent_slot: true,
                ..DeletionFailures::default()
            },
            DeletionFailures {
                history_leased_elsewhere: true,
                ..DeletionFailures::default()
            },
        ] {
            let fixture = deleting();
            let id = talked_in(&fixture).await;
            fixture.service.shutdown().await.unwrap();
            let repository = Faulty::over(fixture.repository.clone());
            let service = service_with(&fixture, repository.clone(), fixture.storage.clone());
            repository
                .writes
                .lock()
                .unwrap()
                .extend((0..faulted).map(|_| None).chain([Some(Fault::Fail(
                    ConversationError::DeletionIncomplete(Box::new(waiting)),
                ))]));
            let failures = incomplete(service.delete(id.clone(), caller("delete-1")).await);
            assert!(repository.writes.lock().unwrap().is_empty());
            assert!(
                matches!(
                    &failures.tombstone,
                    Some(ConversationError::DeletionIncomplete(_))
                ),
                "write {faulted} past the fence: {failures:?}"
            );
            assert!(!failures.no_agent_slot && !failures.history_leased_elsewhere);
            assert_eq!(service.inner.ending.retries.waiting_for(&id), None);
            assert!(!tombstone(&fixture, &id).erased());
            service.shutdown().await.unwrap();
        }
    }
}

#[tokio::test]
async fn a_delete_whose_predecessor_never_fenced_fences_it_itself() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let held = fixture.service.inner.records.deletions().lock(&id).await;
    let waiting = tokio::spawn({
        let service = fixture.service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(fixture.repository.records.lock().unwrap()[&id]
        .deletion()
        .is_none());
    drop(held);
    assert!(waiting.await.unwrap().unwrap());
    assert!(tombstone(&fixture, &id).erased());
    assert_eq!(tombstone(&fixture, &id).request(), "delete-1");
}

struct Unopenable;
impl SessionStorage for Unopenable {
    fn open(&self, _: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async { Err(StorageError::Io("disk gone".into())) })
    }
    fn open_existing(
        &self,
        _: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        Box::pin(async { Err(StorageError::Io("disk gone".into())) })
    }
}

#[tokio::test]
async fn a_history_that_cannot_be_opened_at_all_is_left_not_carried_on() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture.service.shutdown().await.unwrap();
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(fixture.provider.clone()))),
            storage: Arc::new(Unopenable),
            metadata: fixture.repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: fixture.audit.clone(),
            attachments: Some(fixture.attachments.clone()),
            summaries: fixture.summaries.clone(),
            listing: Arc::new(MemoryListing {
                repository: fixture.repository.clone(),
                summaries: fixture.summaries.clone(),
            }),
            provider_sessions: claude_erasers(),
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
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .unwrap();
    let failures = incomplete(service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.history,
        Some(ConversationError::Storage(StorageError::Io(_)))
    ));
    assert!(fixture.audit.records.lock().unwrap().is_empty());
    assert!(summary(&fixture, &id).is_some());
    assert!(fixture
        .attachments
        .releases
        .lock()
        .unwrap()
        .iter()
        .any(|release| release.cause == AttachmentReleaseCause::ConversationDeleted));
    assert_eq!(service.inner.ending.retries.waiting_for(&id), None);
    service.shutdown().await.unwrap();
}

struct StoreFailsOnce {
    storage: Arc<InMemoryStorage>,
    fail: std::sync::atomic::AtomicBool,
    discarded: AtomicUsize,
}
impl SessionStorage for StoreFailsOnce {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        self.storage.open(id)
    }
    fn open_existing(
        &self,
        id: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        if self.fail.swap(false, Ordering::SeqCst) {
            return Box::pin(async {
                Err(StorageError::Store(
                    "event identity points to a missing record".into(),
                ))
            });
        }
        self.storage.open_existing(id)
    }
    fn discard_unreadable(&self, id: SessionId) -> StorageFuture<'_, ()> {
        self.discarded.fetch_add(1, Ordering::SeqCst);
        self.storage.discard_unreadable(id)
    }
}

#[tokio::test]
async fn a_store_failure_while_opening_history_leaves_the_delete_retryable() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture.service.shutdown().await.unwrap();
    let provider_session = history(&fixture.storage, &id)
        .await
        .expect("the turn saved a history")
        .provider_context
        .recorded()
        .cloned()
        .expect("the history names a provider session");
    let storage = Arc::new(StoreFailsOnce {
        storage: fixture.storage.clone(),
        fail: std::sync::atomic::AtomicBool::new(true),
        discarded: AtomicUsize::new(0),
    });
    let service = service_with(&fixture, fixture.repository.clone(), storage.clone());
    let failures = incomplete(service.delete(id.clone(), caller("delete-1")).await);
    assert!(
        matches!(
            failures.history,
            Some(ConversationError::Storage(StorageError::Store(_)))
        ),
        "{failures:?}"
    );
    assert!(fixture.audit.records.lock().unwrap().is_empty());
    assert_eq!(storage.discarded.load(Ordering::SeqCst), 0);
    assert!(history(&fixture.storage, &id).await.is_some());
    assert_eq!(
        tombstone(&fixture, &id).provider_session(),
        &ProviderSessionLink::Unread
    );
    assert!(service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].provider_session_id.as_ref(),
        Some(&provider_session)
    );
    service.shutdown().await.unwrap();
}

struct BusyUnderLease {
    storage: Arc<InMemoryStorage>,
    load: bool,
    erase: bool,
}
struct BusyLease {
    lease: Box<dyn SessionStorageLease>,
    load: bool,
    erase: bool,
}
impl SessionStorage for BusyUnderLease {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        self.storage.open(id)
    }
    fn open_existing(
        &self,
        id: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        Box::pin(async move {
            Ok(self.storage.open_existing(id).await?.map(|lease| {
                Box::new(BusyLease {
                    lease,
                    load: self.load,
                    erase: self.erase,
                }) as Box<dyn SessionStorageLease>
            }))
        })
    }
}
impl SessionStorageLease for BusyLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        if self.load {
            return Box::pin(async { Err(StorageError::Busy) });
        }
        self.lease.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        self.lease.save_changes(binding, units)
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        if self.erase {
            return Box::pin(async { Err(StorageError::Busy) });
        }
        self.lease.erase()
    }
}

#[tokio::test]
async fn busy_under_the_deletion_s_own_lease_is_left_not_carried_on() {
    for (load, erase) in [(true, false), (false, true)] {
        let fixture = deleting();
        let id = talked_in(&fixture).await;
        fixture.service.shutdown().await.unwrap();
        let service = service_with(
            &fixture,
            fixture.repository.clone(),
            Arc::new(BusyUnderLease {
                storage: fixture.storage.clone(),
                load,
                erase,
            }),
        );
        let failures = incomplete(service.delete(id.clone(), caller("delete-1")).await);
        assert!(!failures.history_leased_elsewhere);
        assert!(matches!(
            failures.history,
            Some(ConversationError::Storage(StorageError::Busy))
        ));
        assert_eq!(service.inner.ending.retries.waiting_for(&id), None);
        assert_eq!(
            fixture.audit.records.lock().unwrap().len(),
            usize::from(erase)
        );
        assert_eq!(summary(&fixture, &id).is_none(), erase);
        assert!(history(&fixture.storage, &id).await.is_some());
        service.shutdown().await.unwrap();
    }
}

struct CleanupReplyFailsOnce {
    storage: Arc<InMemoryStorage>,
    fail_first: Arc<std::sync::atomic::AtomicBool>,
}

struct CleanupReplyLease {
    lease: Box<dyn SessionStorageLease>,
    fail_first: Arc<std::sync::atomic::AtomicBool>,
}

impl SessionStorage for CleanupReplyFailsOnce {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        self.storage.open(id)
    }

    fn open_existing(
        &self,
        id: SessionId,
    ) -> StorageFuture<'_, Option<Box<dyn SessionStorageLease>>> {
        Box::pin(async move {
            Ok(self.storage.open_existing(id).await?.map(|lease| {
                Box::new(CleanupReplyLease {
                    lease,
                    fail_first: self.fail_first.clone(),
                }) as Box<dyn SessionStorageLease>
            }))
        })
    }
}

impl SessionStorageLease for CleanupReplyLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.lease.load()
    }

    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        self.lease.save_changes(binding, units)
    }

    fn erase(&self) -> StorageFuture<'_, ()> {
        Box::pin(async move {
            self.lease.erase().await?;
            if self.fail_first.swap(false, Ordering::SeqCst) {
                return Err(StorageError::Io(
                    "injected cleanup acknowledgement loss".into(),
                ));
            }
            Ok(())
        })
    }
}

#[tokio::test]
async fn cleanup_failure_keeps_deletion_unfinished_and_retry_keeps_original_evidence() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture.service.shutdown().await.unwrap();
    let deletion_storage = Arc::new(CleanupReplyFailsOnce {
        storage: fixture.storage.clone(),
        fail_first: Arc::new(std::sync::atomic::AtomicBool::new(true)),
    });
    let service = service_with(
        &fixture,
        fixture.repository.clone(),
        deletion_storage.clone(),
    );
    let failures = incomplete(service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.history,
        Some(ConversationError::Storage(StorageError::Io(_)))
    ));
    let unfinished = tombstone(&fixture, &id);
    assert!(!unfinished.erased());
    assert!(unfinished.provider_erasure().is_some());
    let first_audit = fixture.audit.records.lock().unwrap()[0].clone();
    assert_eq!(first_audit.initiator_principal_id.as_str(), "person");
    assert_eq!(first_audit.correlation_id, "delete-1");
    deleted(
        service
            .create(
                id.clone(),
                caller("new-create"),
                crate::application::RequestedConversation::default(),
            )
            .await,
    );
    service.shutdown().await.unwrap();
    let restarted = service_with(&fixture, fixture.repository.clone(), deletion_storage);
    deleted(
        restarted
            .create(
                id.clone(),
                caller("after-restart"),
                crate::application::RequestedConversation::default(),
            )
            .await,
    );

    restarted
        .delete(id.clone(), caller("delete-2"))
        .await
        .unwrap();
    let finished = tombstone(&fixture, &id);
    assert!(finished.erased());
    assert_eq!(finished.initiator(), unfinished.initiator());
    assert_eq!(finished.surface(), unfinished.surface());
    assert_eq!(finished.request(), unfinished.request());
    assert_eq!(finished.provider_erasure(), unfinished.provider_erasure());
    for audit in fixture.audit.records.lock().unwrap().iter() {
        assert_eq!(
            audit.initiator_principal_id,
            first_audit.initiator_principal_id
        );
        assert_eq!(audit.correlation_id, first_audit.correlation_id);
        assert_eq!(audit.provider_erasure, first_audit.provider_erasure);
        assert_eq!(audit.provider_session_id, first_audit.provider_session_id);
    }
    restarted.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_close_that_fails_with_a_deadline_of_its_own_is_not_the_stop_budget() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    *fixture.provider.close_failure.lock().unwrap() = Some(AgentError::Deadline);
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.stop,
        Some(StopFailure::Failed(ref fault))
            if matches!(fault.first(), StopCause::Close(CloseError::Kept { .. }))
    ));
    assert_eq!(fixture.service.inner.ending.retries.waiting_for(&id), None);
}

#[tokio::test]
async fn an_unavailable_deletion_record_keeps_the_history_but_still_lets_uploads_go() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture.audit.refuses.store(true, Ordering::SeqCst);
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(failures.audit, Some(ConversationError::Audit)));
    assert!(failures.stop.is_none() && failures.history.is_none());
    assert!(failures.attachments.is_none() && failures.summary.is_none());
    assert_eq!(fixture.provider.close_calls.load(Ordering::SeqCst), 1);
    assert_eq!(fixture.attachments.releases.lock().unwrap().len(), 1);
    assert!(history(&fixture.storage, &id).await.is_some());
    assert!(summary(&fixture, &id).is_some());
    deleted(fixture.service.read(id.clone(), caller("read")).await);

    fixture.audit.refuses.store(false, Ordering::SeqCst);
    assert!(!fixture
        .service
        .delete(id.clone(), caller("delete-2"))
        .await
        .unwrap());
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].correlation_id, "delete-1");
    assert!(records[0].provider_session_id.is_some());
    assert!(history(&fixture.storage, &id).await.is_none());
    assert_eq!(summary(&fixture, &id), None);
}

#[tokio::test]
async fn an_unavailable_record_and_an_unfinished_release_are_both_reported() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture.audit.refuses.store(true, Ordering::SeqCst);
    fixture
        .attachments
        .release_fails
        .store(true, Ordering::SeqCst);
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(failures.audit, Some(ConversationError::Audit)));
    assert!(matches!(
        failures.attachments,
        Some(ConversationError::Audit)
    ));
    assert!(failures.stop.is_none() && failures.history.is_none());
    assert!(history(&fixture.storage, &id).await.is_some());

    fixture.audit.refuses.store(false, Ordering::SeqCst);
    fixture
        .attachments
        .release_fails
        .store(false, Ordering::SeqCst);
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert!(history(&fixture.storage, &id).await.is_none());
}

#[tokio::test]
async fn a_history_still_leased_elsewhere_is_left_and_a_repeat_finishes() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture
        .service
        .close(id.clone(), caller("close"))
        .await
        .unwrap();
    let held = fixture.storage.open(session(&id)).await.unwrap();
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(failures.history_leased_elsewhere && failures.history.is_none());
    assert!(failures.audit.is_none() && failures.summary.is_none());
    assert!(fixture.audit.records.lock().unwrap().is_empty());
    assert!(held.load().await.unwrap().snapshot().is_some());
    assert!(summary(&fixture, &id).is_some());
    assert_eq!(
        fixture
            .attachments
            .releases
            .lock()
            .unwrap()
            .iter()
            .map(|release| release.cause)
            .collect::<Vec<_>>(),
        [
            AttachmentReleaseCause::ConversationClosed,
            AttachmentReleaseCause::ConversationDeleted
        ]
    );

    drop(held);
    assert!(!fixture
        .service
        .delete(id.clone(), caller("delete-2"))
        .await
        .unwrap());
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].correlation_id, "delete-1");
    assert!(records[0].provider_session_id.is_some());
    assert!(history(&fixture.storage, &id).await.is_none());
    assert_eq!(summary(&fixture, &id), None);
}

#[tokio::test]
async fn a_lease_held_once_the_answer_is_settled_keeps_only_the_history() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture
        .service
        .close(id.clone(), caller("close"))
        .await
        .unwrap();
    fixture.audit.refuses.store(true, Ordering::SeqCst);
    incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    fixture.audit.refuses.store(false, Ordering::SeqCst);
    assert!(tombstone(&fixture, &id).provider_erasure().is_some());
    let held = fixture.storage.open(session(&id)).await.unwrap();
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(failures.history_leased_elsewhere && failures.history.is_none());
    assert_eq!(fixture.audit.records.lock().unwrap().len(), 1);
    assert_eq!(summary(&fixture, &id), None);
    assert!(held.load().await.unwrap().snapshot().is_some());
    assert_eq!(
        fixture.service.inner.ending.retries.waiting_for(&id),
        Some((Waiting::ForRelease, 0))
    );
    drop(held);
    until(
        DELETION_RETRY_DELAY * 3,
        "finished once the lease is let go",
        || tombstone(&fixture, &id).erased(),
    )
    .await;
    assert!(history(&fixture.storage, &id).await.is_none());
    assert_eq!(fixture.store.asked().len(), 1);
}

#[tokio::test]
async fn a_summary_that_cannot_be_erased_is_reported_and_a_repeat_erases_it() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture.summaries.erase_fails.store(true, Ordering::SeqCst);
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.summary,
        Some(ConversationError::Metadata)
    ));
    assert!(failures.audit.is_none() && failures.history.is_none());
    assert!(history(&fixture.storage, &id).await.is_none());
    assert!(fixture
        .service
        .list(caller("list"), false)
        .await
        .unwrap()
        .conversations
        .is_empty());
    fixture.summaries.erase_fails.store(false, Ordering::SeqCst);
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert_eq!(summary(&fixture, &id), None);
}

#[derive(Default)]
struct SentTexts {
    fails: AtomicBool,
    forgotten: StdMutex<Vec<ConversationId>>,
}

impl crate::application::CardTexts for SentTexts {
    fn forget<'a>(&'a self, chat: &'a ConversationId) -> ConversationFuture<'a, ()> {
        Box::pin(async move {
            if self.fails.load(Ordering::SeqCst) {
                return Err(ConversationError::Metadata);
            }
            self.forgotten.lock().unwrap().push(chat.clone());
            Ok(())
        })
    }

    fn stood<'a>(
        &'a self,
        _: &'a crate::application::TextOnCard,
    ) -> ConversationFuture<'a, crate::application::CardText> {
        Box::pin(async { Ok(crate::application::CardText::NotOut) })
    }
}

#[tokio::test]
async fn spec_chatview_044_a_deleted_chats_texts_are_forgotten_or_the_delete_is_repeated() {
    let texts = Arc::new(SentTexts::default());
    let wiring = crate::application::ConversationWiring {
        cards: crate::application::CardsWiring::new(None, Some(texts.clone())),
        ..Default::default()
    };
    let fixture = deleting_with_wiring(true, wiring);
    let id = talked_in(&fixture).await;
    texts.fails.store(true, Ordering::SeqCst);
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.schedule,
        Some(ConversationError::Metadata)
    ));
    assert!(texts.forgotten.lock().unwrap().is_empty());
    texts.fails.store(false, Ordering::SeqCst);
    let again = fixture.service.delete(id.clone(), caller("delete-1"));
    assert!(again.await.unwrap());
    assert_eq!(*texts.forgotten.lock().unwrap(), [id]);
}

#[tokio::test]
async fn a_late_reply_cannot_write_back_a_deleted_summary() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert_eq!(summary(&fixture, &id), None);
    let writes = fixture.summaries.writes.load(Ordering::SeqCst);
    fixture.service.summarize_reply(&id, "a late reply").await;
    fixture
        .service
        .summarize_message(
            &id,
            &UserMessage::text_only(PromptText::new("late").unwrap()),
            None,
            None,
            None,
        )
        .await;
    assert_eq!(summary(&fixture, &id), None);
    assert_eq!(fixture.summaries.writes.load(Ordering::SeqCst), writes);
}

type LoadPause = (usize, oneshot::Sender<()>, oneshot::Receiver<()>);

struct PausingRepository {
    inner: Arc<MemoryRepository>,
    loads: AtomicUsize,
    pause: StdMutex<Option<LoadPause>>,
}
impl ConversationRepository for PausingRepository {
    fn transfer(
        &self,
        id: &ConversationId,
        transfer: &crate::application::OwnerTransfer,
        moving: &OwnerMoving,
    ) -> ConversationFuture<'_, bool> {
        self.inner.transfer(id, transfer, moving)
    }
    fn begin_agent_switch(
        &self,
        request: crate::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.inner.begin_agent_switch(request)
    }
    fn pending_agent_switch(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationAgentSwitch>> {
        self.inner.pending_agent_switch(id)
    }
    fn selection(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<SelectionRecord>> {
        self.inner.selection(id, request_id)
    }
    fn bind_switch_target(&self, bound: ConversationAgentSwitch) -> ConversationFuture<'_, ()> {
        self.inner.bind_switch_target(bound)
    }
    fn note_switch_failure(
        &self,
        id: &ConversationId,
        request_id: &str,
        code: SessionErrorCode,
    ) -> ConversationFuture<'_, ()> {
        self.inner.note_switch_failure(id, request_id, code)
    }
    fn hand_off_model_request(
        &self,
        request: crate::application::ConversationAgentSwitch,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.inner.hand_off_model_request(request)
    }
    fn finish_agent_switch(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::application::ConversationAgentSwitchState,
    ) -> ConversationFuture<'_, crate::application::ConversationAgentSwitch> {
        self.inner.finish_agent_switch(id, request_id, state)
    }
    fn begin_model_change(
        &self,
        request: ConversationModelRequest,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.inner.begin_model_change(request)
    }
    fn pending_model_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<ConversationModelRequest>> {
        self.inner.pending_model_change(id)
    }

    fn observe_model_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: ConversationModelApplication,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.inner
            .observe_model_application(id, request_id, application)
    }
    fn finish_model_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: ConversationModelRequestState,
        terminal_failure_code: Option<SessionErrorCode>,
    ) -> ConversationFuture<'_, ConversationModelRequest> {
        self.inner
            .finish_model_change(id, request_id, state, terminal_failure_code)
    }

    fn load(&self, id: &ConversationId) -> ConversationFuture<'_, Option<Conversation>> {
        let call = self.loads.fetch_add(1, Ordering::SeqCst);
        let pause = {
            let mut pause = self.pause.lock().unwrap();
            match pause.take() {
                Some((at, entered, release)) if at == call => Some((entered, release)),
                other => {
                    *pause = other;
                    None
                }
            }
        };
        let read = self.inner.load(id);
        Box::pin(async move {
            let found = read.await;
            if let Some((entered, release)) = pause {
                let _ = entered.send(());
                let _ = release.await;
            }
            found
        })
    }
    fn load_admission_snapshot(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationAdmissionSnapshot>> {
        self.inner.load_admission_snapshot(id)
    }
    fn unfinished_deletions(&self) -> ConversationFuture<'_, UnfinishedDeletions> {
        self.inner.unfinished_deletions()
    }
    fn side_chats(
        &self,
        source: &ConversationId,
    ) -> ConversationFuture<'_, Vec<crate::application::SideChat>> {
        self.inner.side_chats(source)
    }
    fn create(&self, conversation: Conversation) -> ConversationFuture<'_, ConversationCreation> {
        self.inner.create(conversation)
    }
    fn begin_mode_change(
        &self,
        request: crate::application::ConversationModeRequest,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.inner.begin_mode_change(request)
    }
    fn pending_mode_change(
        &self,
        id: &ConversationId,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationModeRequest>> {
        self.inner.pending_mode_change(id)
    }
    fn mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
    ) -> ConversationFuture<'_, Option<crate::application::ConversationModeRequest>> {
        self.inner.mode_change(id, request_id)
    }
    fn requires_mode_verification(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        self.inner.requires_mode_verification(id)
    }
    fn settle_choice(
        &self,
        id: &ConversationId,
        choice: SettledChoice,
    ) -> ConversationFuture<'_, Conversation> {
        self.inner.settle_choice(id, choice)
    }
    fn close_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        self.inner.close_thread(id)
    }
    fn open_thread(&self, id: &ConversationId) -> ConversationFuture<'_, ()> {
        self.inner.open_thread(id)
    }
    fn thread_closed(&self, id: &ConversationId) -> ConversationFuture<'_, bool> {
        self.inner.thread_closed(id)
    }
    fn owned(
        &self,
        owner: &nessa_auth_ports::domain::Owner,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.inner.owned(owner)
    }
    fn of_app(
        &self,
        organization: &nessa_auth_ports::domain::OrganizationId,
        app: &nessa_auth_ports::domain::PrincipalId,
    ) -> ConversationFuture<'_, Vec<ConversationId>> {
        self.inner.of_app(organization, app)
    }
    fn observe_mode_application(
        &self,
        id: &ConversationId,
        request_id: &str,
        application: crate::application::ConversationModeApplication,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.inner
            .observe_mode_application(id, request_id, application)
    }
    fn finish_mode_change(
        &self,
        id: &ConversationId,
        request_id: &str,
        state: crate::application::ConversationModeRequestState,
    ) -> ConversationFuture<'_, crate::application::ConversationModeRequest> {
        self.inner.finish_mode_change(id, request_id, state)
    }
    fn record_deletion(
        &self,
        id: &ConversationId,
        deletion: ConversationDeletion,
    ) -> ConversationFuture<'_, Conversation> {
        self.inner.record_deletion(id, deletion)
    }
}

#[tokio::test]
async fn a_create_racing_a_delete_cannot_republish_it() {
    let provider = Arc::new(ProviderFactory::default());
    let memory = Arc::new(MemoryRepository::default());
    let repository = Arc::new(PausingRepository {
        inner: memory.clone(),
        loads: AtomicUsize::new(0),
        pause: StdMutex::new(None),
    });
    let storage = Arc::new(InMemoryStorage::new());
    let summaries = Arc::new(MemorySummaries::default());
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider.clone()))),
            storage: storage.clone(),
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: Arc::new(RecordingDeletionAudit::default()),
            attachments: None,
            summaries: summaries.clone(),
            listing: Arc::new(MemoryListing {
                repository: memory.clone(),
                summaries,
            }),
            provider_sessions: claude_erasers(),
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
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .unwrap();
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service.close(id.clone(), caller("close")).await.unwrap();
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);

    let (entered_tx, entered) = oneshot::channel();
    let (release, release_rx) = oneshot::channel();
    let next = repository.loads.load(Ordering::SeqCst);
    *repository.pause.lock().unwrap() = Some((next + 2, entered_tx, release_rx));
    let creating = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move {
            service
                .create(
                    id,
                    caller("create-before-send"),
                    crate::application::RequestedConversation::default(),
                )
                .await
        }
    });
    entered.await.unwrap();

    assert!(service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert!(history(&storage, &id).await.is_none());

    release.send(()).unwrap();
    deleted(creating.await.unwrap());
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 1);
    assert!(history(&storage, &id).await.is_none());
    deleted(
        service
            .create(
                id.clone(),
                caller("create-later"),
                crate::application::RequestedConversation::default(),
            )
            .await,
    );
    assert!(service
        .list(caller("list"), false)
        .await
        .unwrap()
        .conversations
        .is_empty());
    service.shutdown().await.unwrap();
}

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return found;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            found.insert(path.clone(), std::fs::read(&path).unwrap());
        }
    }
    found
}

#[tokio::test]
async fn deleting_on_the_local_stores_erases_what_it_owns_and_leaves_every_audit_record() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    let provider = Arc::new(ProviderFactory::default());
    let clock: Arc<dyn Clock> = Arc::new(TestClock);
    let agents = ConversationAgents::new(
        HashMap::from([(
            AgentId::CLAUDE,
            ConversationAgent {
                workspace: None,
                provider: Arc::new(Provider::new(provider.clone())),
                execution_audit: Arc::new(
                    DurableExecutionAudit::new(root.join("audit"), clock.clone()).unwrap(),
                ),
                reserved_output_tokens: 4096,
                readiness: None,
                sandbox:
                    nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
            },
        )]),
        AgentId::CLAUDE,
    )
    .unwrap();
    nessa_local_storage::create_directory(&root.join("conversations")).unwrap();
    let database = root.join("conversations").join("metadata.sqlite3");
    let metadata = Arc::new(
        LocalConversationStore::open(&database)
            .unwrap()
            .with_access_policy(crate::conversation_test_support::access_policy()),
    );
    let storage = Arc::new(RecordStorage::new(root.join("sessions")).unwrap());
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents,
            storage: storage.clone(),
            metadata: metadata.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(
                DurableConversationCreationAudit::new(root.join("audit").join("creation")).unwrap(),
            ),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            file_link_audit: Arc::new(
                DurableConversationFileLinkAudit::new(root.join("audit").join("file-links"))
                    .unwrap(),
            ),
            deletion_audit: Arc::new(
                DurableConversationDeletionAudit::new(
                    root.join("audit").join("deletion"),
                    clock.clone(),
                )
                .unwrap(),
            ),
            attachments: None,
            summaries: metadata.clone(),
            listing: metadata.clone(),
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
        crate::application::ConversationWiring {
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .unwrap();
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .create(
            id.clone(),
            caller("reopen"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service
        .submit(
            id.clone(),
            caller("send-1"),
            "turn-1".into(),
            SubmittedMessage {
                person_words: Vec::new(),
                returns_ask: false,
                follow_up_of: None,
                expected_ask_id: None,
                expected_selection: None,
                sent_from: None,
                voice_grant_id: None,
                uploads: Vec::new(),
                text: "read this".into(),
                images: Vec::new(),
                files: vec![SubmittedFile {
                    path: "/tmp/notes.txt".into(),
                }],
                artifact: None,
                press: None,
                screen: None,
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(3), async {
        while ConversationSummaries::load(metadata.as_ref(), &id)
            .await
            .unwrap()
            .is_none()
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let evidence = files(&root.join("audit"));
    assert!(evidence.len() >= 4, "{:?}", evidence.keys());

    assert!(service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());

    let after = files(&root.join("audit"));
    for (path, bytes) in &evidence {
        assert_eq!(after.get(path), Some(bytes), "{}", path.display());
    }
    let added: Vec<_> = after
        .keys()
        .filter(|path| !evidence.contains_key(*path))
        .collect();
    assert_eq!(
        added,
        [&root
            .join("audit")
            .join("deletion")
            .join(format!("conversation-deleted-{id}.json"))]
    );
    assert_eq!(
        ConversationSummaries::load(metadata.as_ref(), &id)
            .await
            .unwrap(),
        None
    );
    let lease = storage
        .open_existing(SessionId::new(id.to_string()).unwrap())
        .await
        .unwrap()
        .unwrap();
    assert!(lease.load().await.unwrap().snapshot().is_none());
    let kept = ConversationRepository::load(metadata.as_ref(), &id)
        .await
        .unwrap()
        .unwrap();
    assert!(kept.deletion().is_some_and(|deletion| deletion.erased()));
    deleted(
        service
            .create(
                id.clone(),
                caller("create"),
                crate::application::RequestedConversation::default(),
            )
            .await,
    );
    drop(lease);
    service.shutdown().await.unwrap();
    drop(service);
    drop(storage);
    drop(metadata);

    let database = std::fs::read(&database).unwrap();
    assert!(!database
        .windows("read this".len())
        .any(|window| window == b"read this"));
    let sessions = files(&root.join("sessions"));
    assert_eq!(sessions.len(), 2, "{:?}", sessions.keys());
}

fn tombstone(fixture: &Deleting, id: &ConversationId) -> ConversationDeletion {
    fixture.repository.records.lock().unwrap()[id]
        .deletion()
        .cloned()
        .expect("a tombstone")
}
fn never_opened(fixture: &Deleting) -> ConversationId {
    let id = new_id();
    fixture.repository.records.lock().unwrap().insert(
        id.clone(),
        Conversation::new(
            id.clone(),
            Creation::new(
                nessa_auth_ports::domain::Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("person").unwrap(),
                ),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "create".into(),
                1,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test-model").unwrap(),
            ConversationApprovalMode::Ask,
        ),
    );
    id
}

#[tokio::test]
async fn the_agents_own_record_is_asked_to_go_after_the_stop_and_before_the_history() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    let asked = fixture.store.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].closes, 1);
    assert_eq!(asked[0].records, 0);
    assert!(asked[0].summarized);
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(
        records[0].provider_session_id,
        Some(asked[0].session.clone())
    );
    assert_eq!(records[0].provider_erasure, ProviderSessionErasure::Deleted);
    assert_eq!(
        tombstone(&fixture, &id).provider_erasure(),
        Some(ProviderSessionErasure::Deleted)
    );
}

#[tokio::test]
async fn an_agent_that_keeps_refusing_keeps_our_history_until_its_own_copy_is_gone() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let refusal = || {
        Err(ConversationError::not_started(&AgentError::Provider {
            code: -32603,
            diagnostic: None,
        }))
    };
    for _ in 0..2 + DELETION_ATTEMPTS {
        fixture.store.answer(refusal());
    }
    incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    incomplete(fixture.service.delete(id.clone(), caller("delete-2")).await);
    let left = fixture.service.finish_deletions().await.unwrap().unfinished;
    assert_eq!(left.len(), 1);
    assert_eq!(fixture.store.asked().len(), 2 + DELETION_ATTEMPTS as usize);
    assert!(fixture.audit.records.lock().unwrap().is_empty());
    assert!(history(&fixture.storage, &id).await.is_some());
    assert!(summary(&fixture, &id).is_some());
    assert_eq!(tombstone(&fixture, &id).provider_erasure(), None);
    assert!(!tombstone(&fixture, &id).erased());
    fixture.store.answer(Ok(ProviderSessionErasure::NotListed));
    assert!(!fixture
        .service
        .delete(id.clone(), caller("delete-3"))
        .await
        .unwrap());
    assert!(tombstone(&fixture, &id).erased());
    assert!(history(&fixture.storage, &id).await.is_none());
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].provider_erasure,
        ProviderSessionErasure::NotListed
    );
}

#[tokio::test]
async fn an_agent_that_cannot_be_asked_or_refuses_leaves_the_deletion_unfinished_and_a_repeat_finishes(
) {
    for failure in [
        AgentError::Transport("launch failed".into()),
        AgentError::Provider {
            code: -32603,
            diagnostic: None,
        },
    ] {
        let fixture = deleting();
        let id = talked_in(&fixture).await;
        fixture
            .store
            .answer(Err(ConversationError::not_started(&failure)));
        let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
        assert!(
            matches!(&failures.provider, Some(ConversationError::Start(fault)) if *fault == StartFault::from(&failure)),
            "{failures:?}"
        );
        assert!(failures.stop.is_none() && failures.history.is_none());
        assert!(failures.audit.is_none() && failures.summary.is_none());
        deleted(fixture.service.read(id.clone(), caller("read")).await);
        assert!(fixture.audit.records.lock().unwrap().is_empty());
        assert!(history(&fixture.storage, &id).await.is_some());
        assert!(summary(&fixture, &id).is_some());
        let kept = tombstone(&fixture, &id);
        assert!(matches!(
            kept.provider_session(),
            ProviderSessionLink::Recorded(_)
        ));
        assert_eq!(kept.provider_erasure(), None);

        assert!(!fixture
            .service
            .delete(id.clone(), caller("delete-2"))
            .await
            .unwrap());
        assert_eq!(fixture.store.asked().len(), 2);
        let records = fixture.audit.records.lock().unwrap().clone();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].correlation_id, "delete-1");
        assert_eq!(records[0].provider_erasure, ProviderSessionErasure::Deleted);
        assert!(history(&fixture.storage, &id).await.is_none());
        assert_eq!(summary(&fixture, &id), None);
    }
}

#[tokio::test]
async fn what_the_agent_said_it_did_is_recorded_as_it_said_and_the_delete_finishes() {
    for said in [
        ProviderSessionErasure::NotSupported,
        ProviderSessionErasure::Archived,
        ProviderSessionErasure::Acknowledged,
        ProviderSessionErasure::NotListed,
    ] {
        let fixture = deleting();
        let id = talked_in(&fixture).await;
        fixture.store.answer(Ok(said));
        assert!(fixture
            .service
            .delete(id.clone(), caller("delete-1"))
            .await
            .unwrap());
        let records = fixture.audit.records.lock().unwrap().clone();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].provider_erasure, said);
        assert!(records[0].provider_session_id.is_some());
        assert!(history(&fixture.storage, &id).await.is_none());
        assert_eq!(summary(&fixture, &id), None);
        assert!(tombstone(&fixture, &id).erased());
    }
}

#[tokio::test]
async fn an_agent_not_built_this_run_leaves_the_deletion_unfinished_until_it_is() {
    let fixture = deleting_with(false);
    let id = talked_in(&fixture).await;
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.provider,
        Some(ConversationError::AgentNotConfigured)
    ));
    assert_eq!(tombstone(&fixture, &id).provider_erasure(), None);
    assert!(fixture.audit.records.lock().unwrap().is_empty());
    assert!(history(&fixture.storage, &id).await.is_some());
    fixture.service.shutdown().await.unwrap();

    let started = service_over(
        fixture.provider.clone(),
        fixture.repository.clone(),
        fixture.storage.clone(),
        fixture.summaries.clone(),
        fixture.audit.clone(),
        fixture.attachments.clone(),
        Some(fixture.store.clone()),
    );
    assert!(started
        .finish_deletions()
        .await
        .unwrap()
        .unfinished
        .is_empty());
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records[0].provider_erasure, ProviderSessionErasure::Deleted);
    assert_eq!(fixture.store.asked().len(), 1);
    assert!(tombstone(&fixture, &id).erased());
}

#[tokio::test]
async fn a_conversation_that_never_opened_names_no_provider_session_and_asks_no_agent() {
    let fixture = deleting();
    let id = never_opened(&fixture);
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records[0].provider_session_id, None);
    assert_eq!(
        records[0].provider_erasure,
        ProviderSessionErasure::NoProviderSession
    );
    assert!(fixture.store.asked().is_empty());
    assert!(tombstone(&fixture, &id).erased());
}

struct Fixed(ProviderSessionErasure, AtomicUsize);
impl ProviderSessionEraser for Fixed {
    fn erase(&self, _: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure> {
        self.1.fetch_add(1, Ordering::SeqCst);
        let answer = self.0;
        Box::pin(async move { Ok(answer) })
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

async fn ask(
    erasers: &ProviderSessionErasers,
    agent: Option<AgentId>,
    session: ExecutionSessionId,
) -> Result<ProviderSessionErasure, ConversationError> {
    match erasers.handler(agent)? {
        ProviderSessionHandler::NoHandler => Ok(ProviderSessionErasure::NoHandler),
        ProviderSessionHandler::Ask(eraser) => eraser.erase(session).await,
    }
}

#[tokio::test]
async fn erasure_is_dispatched_by_agent_and_an_agent_with_no_handler_is_answered_no_handler() {
    let claude = Arc::new(Fixed(ProviderSessionErasure::Deleted, AtomicUsize::new(0)));
    let codex = Arc::new(Fixed(ProviderSessionErasure::Archived, AtomicUsize::new(0)));
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CLAUDE, claude.clone());
    erasers.register(AgentId::CODEX, codex.clone());
    let session = ExecutionSessionId::new("provider-session").unwrap();
    assert_eq!(
        ask(&erasers, Some(AgentId::CODEX), session.clone())
            .await
            .unwrap(),
        ProviderSessionErasure::Archived
    );
    assert_eq!(
        ask(&erasers, Some(AgentId::CLAUDE), session.clone())
            .await
            .unwrap(),
        ProviderSessionErasure::Deleted
    );
    assert_eq!(
        (
            claude.1.load(Ordering::SeqCst),
            codex.1.load(Ordering::SeqCst)
        ),
        (1, 1)
    );
    assert!(matches!(
        ask(&erasers, Some(AgentId::OPENCODE), session.clone()).await,
        Err(ConversationError::AgentNotConfigured)
    ));
    assert_eq!(
        ask(&erasers, None, session.clone()).await.unwrap(),
        ProviderSessionErasure::NoHandler
    );
    assert_eq!(
        (
            claude.1.load(Ordering::SeqCst),
            codex.1.load(Ordering::SeqCst)
        ),
        (1, 1)
    );
}

#[tokio::test]
async fn an_unfinished_deletion_is_finished_and_recorded_when_the_gateway_starts() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    *fixture.provider.close_failure.lock().unwrap() = Some(AgentError::CleanupUncertain);
    incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(fixture.audit.records.lock().unwrap().is_empty());
    assert!(fixture
        .service
        .list(caller("list"), false)
        .await
        .unwrap()
        .conversations
        .is_empty());
    let interrupted = never_opened(&fixture);
    fixture
        .repository
        .record_deletion(
            &interrupted,
            ConversationDeletion::new(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("person").unwrap(),
                "phone".into(),
                "delete-9".into(),
                NOW,
            )
            .unwrap(),
        )
        .await
        .unwrap();
    *fixture.provider.close_failure.lock().unwrap() = None;
    fixture.service.shutdown().await.ok();

    let started = fixture.restarted();
    assert!(started
        .finish_deletions()
        .await
        .unwrap()
        .unfinished
        .is_empty());
    let records = fixture.audit.records.lock().unwrap().clone();
    let named = |conversation: &ConversationId| {
        records
            .iter()
            .find(|record| record.conversation_id == *conversation)
            .cloned()
            .expect("a deletion record")
    };
    assert_eq!(named(&id).correlation_id, "delete-1");
    assert_eq!(named(&id).provider_erasure, ProviderSessionErasure::Deleted);
    assert_eq!(named(&interrupted).correlation_id, "delete-9");
    assert_eq!(named(&interrupted).initiator_surface_id, "phone");
    assert!(history(&fixture.storage, &id).await.is_none());
    assert_eq!(summary(&fixture, &id), None);
    assert!(tombstone(&fixture, &id).erased());
    assert!(tombstone(&fixture, &interrupted).erased());
    let asked = fixture.store.asked().len();
    assert!(started
        .finish_deletions()
        .await
        .unwrap()
        .unfinished
        .is_empty());
    assert_eq!(fixture.audit.records.lock().unwrap().len(), records.len());
    assert_eq!(fixture.store.asked().len(), asked);
}

#[tokio::test(start_paused = true)]
async fn a_deletion_that_still_cannot_finish_is_tried_a_bounded_number_of_times_and_reported() {
    let fixture = deleting();
    let id = never_opened(&fixture);
    fixture.audit.refuses.store(true, Ordering::SeqCst);
    incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    let attempts = |fixture: &Deleting| fixture.attachments.releases.lock().unwrap().len();
    let before = attempts(&fixture);

    let unfinished = fixture
        .restarted()
        .finish_deletions()
        .await
        .unwrap()
        .unfinished;
    assert_eq!(unfinished.len(), 1);
    assert_eq!(unfinished[0].0, id);
    assert!(matches!(
        &unfinished[0].1,
        ConversationError::DeletionIncomplete(failures)
            if matches!(failures.audit, Some(ConversationError::Audit))
    ));
    assert_eq!(attempts(&fixture) - before, DELETION_ATTEMPTS as usize);
    assert!(!tombstone(&fixture, &id).erased());
}

#[tokio::test]
async fn concurrent_deletes_of_one_conversation_run_one_after_the_other() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let (release, gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(gate);
    let first = tokio::spawn({
        let service = fixture.service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    tokio::time::timeout(Duration::from_secs(3), async {
        while fixture.provider.close_calls.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the first delete is stopping the agent");
    let second = tokio::spawn({
        let service = fixture.service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-2")).await }
    });
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
    assert!(!second.is_finished());
    release.send(()).unwrap();
    assert!(first.await.unwrap().unwrap());
    assert!(!second.await.unwrap().unwrap());
    assert_eq!(fixture.provider.close_calls.load(Ordering::SeqCst), 1);
    assert_eq!(fixture.audit.records.lock().unwrap().len(), 1);
    assert_eq!(fixture.store.asked().len(), 1);
    assert!(history(&fixture.storage, &id).await.is_none());
}

#[tokio::test]
async fn the_same_request_from_another_surface_is_not_the_deciding_request() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    let mut phone = caller("delete-1");
    phone.surface_id = "phone".into();
    assert!(!fixture.service.delete(id.clone(), phone).await.unwrap());
    assert_eq!(tombstone(&fixture, &id).surface(), "panel");
}

struct Misfiled {
    exclusion: InMemoryStorage,
    snapshot: SessionSnapshot,
}
struct MisfiledLease {
    _exclusive: Box<dyn SessionStorageLease>,
    snapshot: SessionSnapshot,
    erased: Arc<AtomicUsize>,
}
impl SessionStorage for Misfiled {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(MisfiledLease {
                _exclusive: self.exclusion.open(id).await?,
                snapshot: self.snapshot.clone(),
                erased: Arc::new(AtomicUsize::new(0)),
            }) as Box<dyn SessionStorageLease>)
        })
    }
}
impl SessionStorageLease for MisfiledLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        Box::pin(async {
            let evidence = self._exclusive.load().await?;
            Ok(SessionLoad::new(
                Some(self.snapshot.clone()),
                evidence.binding().clone(),
                SessionLoadState::Published,
            ))
        })
    }
    fn save_changes(
        &self,
        _: SessionSaveGeneration,
        _: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        Box::pin(async { Err(StorageError::Io("not written here".into())) })
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.erased.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok(()) })
    }
}

#[tokio::test]
async fn a_history_that_names_another_session_is_refused_and_nothing_is_erased() {
    let donor = deleting();
    let other = talked_in(&donor).await;
    donor
        .service
        .close(other.clone(), caller("close"))
        .await
        .unwrap();
    let snapshot = history(&donor.storage, &other).await.unwrap();

    let provider = Arc::new(ProviderFactory::default());
    let repository = Arc::new(MemoryRepository::default());
    let summaries = Arc::new(MemorySummaries::default());
    let audit = Arc::new(RecordingDeletionAudit::default());
    let store = Arc::new(AgentStore::default());
    let mut provider_sessions = ProviderSessionErasers::default();
    provider_sessions.register(AgentId::CLAUDE, store.clone());
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(provider))),
            storage: Arc::new(Misfiled {
                exclusion: InMemoryStorage::new(),
                snapshot,
            }),
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: audit.clone(),
            attachments: None,
            summaries: summaries.clone(),
            listing: Arc::new(MemoryListing {
                repository: repository.clone(),
                summaries: summaries.clone(),
            }),
            provider_sessions,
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
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .unwrap();
    let id = new_id();
    repository.records.lock().unwrap().insert(
        id.clone(),
        Conversation::new(
            id.clone(),
            Creation::new(
                nessa_auth_ports::domain::Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("person").unwrap(),
                ),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "create".into(),
                1,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test-model").unwrap(),
            ConversationApprovalMode::Ask,
        ),
    );
    summaries.summaries.lock().unwrap().insert(
        id.clone(),
        ConversationSummary::after_message(None, "hello", None, 1),
    );
    let failures = incomplete(service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.history,
        Some(ConversationError::Storage(StorageError::IdentityMismatch))
    ));
    assert_eq!(
        repository.records.lock().unwrap()[&id]
            .deletion()
            .unwrap()
            .provider_session(),
        &ProviderSessionLink::Unread
    );
    assert!(store.asked().is_empty());
    assert!(audit.records.lock().unwrap().is_empty());
    assert!(summaries.summaries.lock().unwrap().contains_key(&id));
}

#[tokio::test]
async fn a_conversation_naming_an_unknown_agent_is_listed_and_deleted_but_not_opened() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture
        .service
        .close(id.clone(), caller("close"))
        .await
        .unwrap();
    let unknown = {
        let records = fixture.repository.records.lock().unwrap();
        let known = &records[&id];
        Conversation::restore(
            known.id().clone(),
            known.owner().clone(),
            known.creation().clone(),
            None,
            ConversationModelId::new("test").unwrap(),
            ConversationApprovalMode::Ask,
        )
        .unwrap()
    };
    fixture
        .repository
        .records
        .lock()
        .unwrap()
        .insert(id.clone(), unknown);
    let opened = fixture.provider.open_calls.load(Ordering::SeqCst);
    assert_eq!(
        fixture
            .service
            .list(caller("list"), false)
            .await
            .unwrap()
            .conversations[0]
            .conversation_id,
        id.to_string()
    );
    assert!(matches!(
        fixture.service.read(id.clone(), caller("read")).await,
        Err(ConversationError::AgentUnsupported)
    ));
    assert_eq!(fixture.provider.open_calls.load(Ordering::SeqCst), opened);
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(
        records[0].provider_erasure,
        ProviderSessionErasure::NoHandler
    );
    assert!(records[0].provider_session_id.is_some());
    assert!(fixture.store.asked().is_empty());
    assert!(history(&fixture.storage, &id).await.is_none());
    assert_eq!(summary(&fixture, &id), None);
}

#[tokio::test]
async fn deleting_a_conversation_that_never_opened_creates_no_history_lock() {
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    nessa_local_storage::create_directory(&root.join("conversations")).unwrap();
    let repository = Arc::new(
        LocalConversationStore::open(&root.join("conversations").join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(crate::conversation_test_support::access_policy()),
    );
    let clock: Arc<dyn Clock> = Arc::new(TestClock);
    let storage = Arc::new(RecordStorage::new(root.join("sessions")).unwrap());
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(
                Arc::new(ProviderFactory::default()),
            ))),
            storage: storage.clone(),
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: Arc::new(
                DurableConversationDeletionAudit::new(root.join("deletion"), clock.clone())
                    .unwrap(),
            ),
            attachments: None,
            summaries: repository.clone(),
            listing: repository.clone(),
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
        crate::application::ConversationWiring {
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .unwrap();
    let id = new_id();
    repository
        .create(Conversation::new(
            id.clone(),
            Creation::new(
                nessa_auth_ports::domain::Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("person").unwrap(),
                ),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "create".into(),
                1,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test-model").unwrap(),
            ConversationApprovalMode::Ask,
        ))
        .await
        .unwrap();
    assert!(service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert!(storage
        .open_existing(SessionId::new(id.to_string()).unwrap())
        .await
        .unwrap()
        .is_none());
    assert!(root
        .join("deletion")
        .join(format!("conversation-deleted-{id}.json"))
        .exists());
}

#[tokio::test]
async fn an_unmarked_chat_cannot_be_read_and_can_be_deleted() {
    use crate::application::error_code::error_code;
    use crate::application::{ShareGrantChange, ShareGrantTransition, ShareGrants};
    use nessa_agent_ports::agent_execution::sessions::{
        ChangeWatchState, CommittedChangeWatch, StorageError,
    };
    use nessa_product_values::shapes::SessionErrorCode;
    use nessa_session_records::UNMARKED_SESSION_BATCH;
    use std::task::{Context, Poll, Waker};

    fn notice(watch: &mut CommittedChangeWatch) -> ChangeWatchState {
        let mut wait = std::pin::pin!(watch.changed());
        match wait.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(state) => state,
            Poll::Pending => panic!("expected a committed record notice"),
        }
    }
    fn quiet(watch: &mut CommittedChangeWatch) {
        let mut wait = std::pin::pin!(watch.changed());
        assert!(matches!(
            wait.as_mut().poll(&mut Context::from_waker(Waker::noop())),
            Poll::Pending
        ));
    }

    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    nessa_local_storage::create_directory(&root.join("conversations")).unwrap();
    let metadata = Arc::new(
        LocalConversationStore::open(&root.join("conversations").join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(crate::conversation_test_support::access_policy()),
    );
    let storage = Arc::new(RecordStorage::new(root.join("sessions")).unwrap());
    storage.initialize().await.unwrap();
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(
                Arc::new(ProviderFactory::default()),
            ))),
            storage: storage.clone(),
            metadata: metadata.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: Arc::new(RecordingDeletionAudit::default()),
            attachments: None,
            summaries: metadata.clone(),
            listing: metadata.clone(),
            provider_sessions: claude_erasers(),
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
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .unwrap();
    let sibling = new_id();
    service
        .create(
            sibling.clone(),
            caller("create-sibling"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let sibling_view = service.read(sibling.clone(), caller("read-sibling")).await;
    assert!(sibling_view.is_ok(), "{sibling_view:?}");

    let id = new_id();
    service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service.stop_active_agents().await.unwrap();
    storage.discard_unreadable(session(&id)).await.unwrap();
    storage
        .append_encoded_batch(session(&id), UNMARKED_SESSION_BATCH)
        .await
        .unwrap();
    let unmarked = storage.read_committed(session(&id)).await.unwrap().unwrap();
    assert!(unmarked.snapshot().is_none());
    assert_eq!(unmarked.unreadable().len(), 1);
    assert!(!unmarked.unreadable_truncated());
    assert!(matches!(
        storage.open_existing(session(&id)).await,
        Err(StorageError::AnotherVersion { found: None })
    ));
    let sibling_history = storage
        .read_committed(session(&sibling))
        .await
        .unwrap()
        .unwrap();
    assert!(
        sibling_history.snapshot().unwrap().lease.is_some(),
        "the sibling's lease survives discarding the other chat"
    );
    let grant = |id: &ConversationId, action: &str| {
        let metadata = metadata.clone();
        let id = id.clone();
        let action = action.to_owned();
        async move {
            assert!(
                metadata
                    .change(ShareGrantChange {
                        transition: ShareGrantTransition::Grant(crate::domain::ShareAccess::read()),
                        conversation_id: id,
                        principal_id: Some(PrincipalId::new("grantee-phone").unwrap()),
                        receiver_id: Some("phone".into()),
                        credential_id: nessa_auth_ports::domain::CredentialId::new(
                            "phone-credential"
                        )
                        .unwrap(),
                        expected_policy_revision: None,
                        initiator: caller(&action),
                        at_ms: 7,
                    })
                    .await
                    .unwrap()
                    .applied
            );
        }
    };
    grant(&sibling, "grant-sibling").await;
    grant(&id, "grant-unmarked").await;
    assert!(metadata.is_granted(&sibling, "phone").await.unwrap());
    assert!(metadata.is_granted(&id, "phone").await.unwrap());

    let read = service.read(id.clone(), caller("read")).await.unwrap_err();
    assert!(
        matches!(
            &read,
            ConversationError::Storage(StorageError::AnotherVersion { found: None })
        ),
        "{read:?}"
    );
    assert_eq!(error_code(&read), SessionErrorCode::SessionUnreadable);
    let attach = service
        .create(
            id.clone(),
            caller("attach"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap_err();
    assert!(
        matches!(
            &attach,
            ConversationError::Storage(StorageError::AnotherVersion { found: None })
        ),
        "{attach:?}"
    );
    assert_eq!(error_code(&attach), SessionErrorCode::SessionUnreadable);
    assert!(service
        .read(sibling.clone(), caller("read-sibling-again"))
        .await
        .is_ok());
    let mut unmarked_watch = storage.watch_committed(&session(&id)).unwrap();
    let mut sibling_watch = storage.watch_committed(&session(&sibling)).unwrap();
    let mut any_watch = storage.watch_any_committed().unwrap();
    quiet(&mut unmarked_watch);
    quiet(&mut sibling_watch);
    quiet(&mut any_watch);

    assert!(service.delete(id.clone(), caller("delete")).await.unwrap());
    assert_eq!(notice(&mut unmarked_watch), ChangeWatchState::Dirty);
    assert_eq!(notice(&mut any_watch), ChangeWatchState::Dirty);
    quiet(&mut sibling_watch);
    assert!(matches!(
        service.read(id.clone(), caller("read-deleted")).await,
        Err(ConversationError::Deleted)
    ));
    assert!(service
        .read(sibling.clone(), caller("read-sibling-after"))
        .await
        .is_ok());
    assert!(metadata.is_granted(&sibling, "phone").await.unwrap());
    assert!(metadata.is_granted(&id, "phone").await.unwrap());
    let sibling_after = storage
        .read_committed(session(&sibling))
        .await
        .unwrap()
        .unwrap();
    assert!(sibling_after.snapshot().unwrap().lease.is_some());
    let lease = storage.open_existing(session(&id)).await.unwrap().unwrap();
    assert!(lease.load().await.unwrap().snapshot().is_none());
    drop(lease);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_turn_saved_with_its_grants_role_closes_only_its_own_chat() {
    use crate::application::error_code::error_code;
    use nessa_agent_ports::agent_execution::sessions::StorageError;
    use nessa_product_values::shapes::SessionErrorCode;
    use nessa_session_records::ROLE_COPYING_SESSION_BATCH;
    use std::path::Path;

    async fn open(root: &Path) -> (Arc<RecordStorage>, ConversationService) {
        let metadata = Arc::new(
            LocalConversationStore::open(&root.join("conversations").join("metadata.sqlite3"))
                .unwrap()
                .with_access_policy(crate::conversation_test_support::access_policy()),
        );
        let storage = Arc::new(RecordStorage::new(root.join("sessions")).unwrap());
        storage.initialize().await.unwrap();
        let service = ConversationService::with_wiring(
            ConversationDependencies {
                input_files: None,
                access_policy: crate::conversation_test_support::access_policy(),
                agents: only(Arc::new(Provider::new(
                    Arc::new(ProviderFactory::default()),
                ))),
                storage: storage.clone(),
                metadata: metadata.clone(),
                mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),
                creation_audit: Arc::new(AcceptingCreationAudit),
                file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
                turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
                deletion_audit: Arc::new(RecordingDeletionAudit::default()),
                attachments: None,
                summaries: metadata.clone(),
                listing: metadata.clone(),
                provider_sessions: claude_erasers(),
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
                chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
                ..Default::default()
            },
        )
        .unwrap();
        (storage, service)
    }
    async fn refused(service: &ConversationService, id: &ConversationId, action: &str) {
        let read = service.read(id.clone(), caller(action)).await.unwrap_err();
        assert!(
            matches!(&read, ConversationError::Storage(StorageError::Corrupt(_))),
            "{read:?}"
        );
        assert_eq!(error_code(&read), SessionErrorCode::SessionUnreadable);
    }

    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    nessa_local_storage::create_directory(&root.join("conversations")).unwrap();
    let (storage, service) = open(root).await;
    let sibling = new_id();
    let id = new_id();
    for (id, action) in [(&sibling, "create-sibling"), (&id, "create")] {
        service
            .create(
                id.clone(),
                caller(action),
                crate::application::RequestedConversation::default(),
            )
            .await
            .unwrap();
    }
    service.stop_active_agents().await.unwrap();
    storage.discard_unreadable(session(&id)).await.unwrap();
    storage
        .append_encoded_batch(session(&id), ROLE_COPYING_SESSION_BATCH)
        .await
        .unwrap();

    refused(&service, &id, "read").await;
    let sibling_view = service.read(sibling.clone(), caller("read-sibling")).await;
    assert!(sibling_view.is_ok(), "{sibling_view:?}");
    service.shutdown().await.unwrap();
    drop(storage);

    let (_storage, restarted) = open(root).await;
    refused(&restarted, &id, "read-after-restart").await;
    let sibling_view = restarted
        .read(sibling.clone(), caller("read-sibling-after-restart"))
        .await;
    assert!(sibling_view.is_ok(), "{sibling_view:?}");
    restarted.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_unreadable_chat_stays_until_its_deletion_is_recorded() {
    use nessa_agent_ports::agent_execution::sessions::StorageError;
    use nessa_session_records::UNMARKED_SESSION_BATCH;
    use std::sync::atomic::Ordering;

    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    nessa_local_storage::create_directory(&root.join("conversations")).unwrap();
    let metadata = Arc::new(
        LocalConversationStore::open(&root.join("conversations").join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(crate::conversation_test_support::access_policy()),
    );
    let storage = Arc::new(RecordStorage::new(root.join("sessions")).unwrap());
    storage.initialize().await.unwrap();
    let audit = Arc::new(RecordingDeletionAudit::default());
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(
                Arc::new(ProviderFactory::default()),
            ))),
            storage: storage.clone(),
            metadata: metadata.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: audit.clone(),
            attachments: None,
            summaries: metadata.clone(),
            listing: metadata.clone(),
            provider_sessions: claude_erasers(),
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
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .unwrap();
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    service.stop_active_agents().await.unwrap();
    storage.discard_unreadable(session(&id)).await.unwrap();
    storage
        .append_encoded_batch(session(&id), UNMARKED_SESSION_BATCH)
        .await
        .unwrap();

    audit.refuses.store(true, Ordering::SeqCst);
    let failures = incomplete(service.delete(id.clone(), caller("delete")).await);
    assert!(matches!(failures.audit, Some(ConversationError::Audit)));
    assert!(failures.history.is_none() && !failures.history_leased_elsewhere);
    let unmarked = storage.read_committed(session(&id)).await.unwrap().unwrap();
    assert!(unmarked.snapshot().is_none());
    assert_eq!(unmarked.unreadable().len(), 1);
    assert!(!unmarked.unreadable_truncated());
    assert!(matches!(
        storage.open_existing(session(&id)).await,
        Err(StorageError::AnotherVersion { found: None })
    ));

    audit.refuses.store(false, Ordering::SeqCst);
    assert!(service
        .delete(id.clone(), caller("delete-again"))
        .await
        .is_ok());
    assert!(matches!(
        service.read(id.clone(), caller("read-deleted")).await,
        Err(ConversationError::Deleted)
    ));
    let lease = storage.open_existing(session(&id)).await.unwrap().unwrap();
    assert!(lease.load().await.unwrap().snapshot().is_none());
    drop(lease);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_reply_waiting_to_be_summarized_does_not_keep_a_deleted_history_leased() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let (finish, gate) = oneshot::channel();
    *fixture.provider.execution_gate.lock().unwrap() = Some(gate);
    fixture
        .service
        .submit(
            id.clone(),
            caller("send-2"),
            "turn-2".into(),
            text("again"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let held = fixture
        .service
        .inner
        .records
        .summary_writes()
        .lock(&id)
        .await;
    finish.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let view = fixture
                .service
                .read(id.clone(), caller("read"))
                .await
                .unwrap();
            if view.messages.iter().any(|message| {
                message.execution_id == "turn-2"
                    && message.status == ConversationMessageStatus::Completed
            }) {
                return;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the second turn completes; its reply now waits for the summary lock");

    let deleting = tokio::spawn({
        let service = fixture.service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    tokio::time::timeout(DELETION_BUDGETS.history_lease / 2, async {
        while fixture.audit.records.lock().unwrap().is_empty() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the history's lease was free for the delete");
    drop(held);
    assert!(deleting.await.unwrap().unwrap());
    assert!(history(&fixture.storage, &id).await.is_none());
    assert_eq!(summary(&fixture, &id), None);
}

#[tokio::test]
async fn summary_writes_of_one_conversation_do_not_wait_for_another() {
    let fixture = deleting();
    let busy = talked_in(&fixture).await;
    let other = talked_in(&fixture).await;
    let held = fixture
        .service
        .inner
        .records
        .summary_writes()
        .lock(&busy)
        .await;
    tokio::time::timeout(
        Duration::from_secs(1),
        fixture.service.summarize_reply(&other, "a reply elsewhere"),
    )
    .await
    .expect("another conversation's summary does not wait");
    assert_eq!(
        summary(&fixture, &other)
            .unwrap()
            .preview()
            .unwrap()
            .as_str(),
        "a reply elsewhere"
    );
    drop(held);
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_conversation_lock_nobody_holds_is_let_go() {
    let records = records::ConversationRecords::default();
    let locks = records.summary_writes();
    let (one, two) = (new_id(), new_id());
    let held = locks.lock(&one).await;
    drop(locks.lock(&two).await);
    assert_eq!(records.in_use(), 1);
    let waiting = locks.lock(&one);
    tokio::pin!(waiting);
    assert!(futures_util::poll!(waiting.as_mut()).is_pending());
    drop(held);
    drop(waiting.await);
    assert_eq!(records.in_use(), 0);
    records.with(&one, |_| ());
    records.with(&two, |_| ());
    assert_eq!(records.kept(), 0);
}

#[derive(Default)]
struct ForgetfulStore {
    gone: StdMutex<Vec<ExecutionSessionId>>,
}
impl ProviderSessionEraser for ForgetfulStore {
    fn erase(&self, session: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure> {
        let mut gone = self.gone.lock().unwrap();
        let answer = if gone.contains(&session) {
            Ok(ProviderSessionErasure::NotListed)
        } else {
            gone.push(session);
            Err(ConversationError::not_started(&AgentError::Transport(
                "connection lost".into(),
            )))
        };
        Box::pin(async move { answer })
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn a_session_the_agent_deleted_before_the_gateway_could_write_it_down_is_finished_as_not_listed(
) {
    let fixture = deleting_with(false);
    let id = talked_in(&fixture).await;
    let store = Arc::new(ForgetfulStore::default());
    let service = service_over(
        fixture.provider.clone(),
        fixture.repository.clone(),
        fixture.storage.clone(),
        fixture.summaries.clone(),
        fixture.audit.clone(),
        fixture.attachments.clone(),
        Some(store.clone()),
    );
    fixture.service.shutdown().await.unwrap();
    incomplete(service.delete(id.clone(), caller("delete-1")).await);
    assert_eq!(store.gone.lock().unwrap().len(), 1);
    assert_eq!(tombstone(&fixture, &id).provider_erasure(), None);
    service.shutdown().await.ok();

    let started = service_over(
        fixture.provider.clone(),
        fixture.repository.clone(),
        fixture.storage.clone(),
        fixture.summaries.clone(),
        fixture.audit.clone(),
        fixture.attachments.clone(),
        Some(store),
    );
    assert!(started
        .finish_deletions()
        .await
        .unwrap()
        .unfinished
        .is_empty());
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].provider_erasure,
        ProviderSessionErasure::NotListed
    );
    assert_eq!(records[0].correlation_id, "delete-1");
    assert!(tombstone(&fixture, &id).erased());
    assert!(history(&fixture.storage, &id).await.is_none());
}

#[derive(Default)]
struct Silent {
    asked: AtomicUsize,
}
impl ProviderSessionEraser for Silent {
    fn erase(&self, _: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Box::pin(std::future::pending())
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

const RETIREMENT_ADMISSION: Duration = Duration::from_secs(10);

#[tokio::test]
async fn a_shutdown_ends_an_agent_that_is_being_asked_and_a_later_start_finishes() {
    let fixture = deleting_with(false);
    let id = talked_in(&fixture).await;
    fixture.service.shutdown().await.unwrap();
    let over = |eraser: Arc<dyn ProviderSessionEraser>| {
        service_over(
            fixture.provider.clone(),
            fixture.repository.clone(),
            fixture.storage.clone(),
            fixture.summaries.clone(),
            fixture.audit.clone(),
            fixture.attachments.clone(),
            Some(eraser),
        )
    };
    let silent = Arc::new(Silent::default());

    let service = over(silent.clone());
    let deleting = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    asked(&silent, 1).await;
    tokio::time::timeout(RETIREMENT_ADMISSION / 2, service.shutdown())
        .await
        .expect("the shutdown is not held by the agent")
        .unwrap();
    let failures = incomplete(deleting.await.unwrap());
    assert!(matches!(
        failures.provider,
        Some(ConversationError::Unavailable)
    ));
    assert!(fixture.audit.records.lock().unwrap().is_empty());

    let service = over(silent.clone());
    let finishing = tokio::spawn({
        let service = service.clone();
        async move { service.finish_deletions().await }
    });
    asked(&silent, 2).await;
    tokio::time::timeout(RETIREMENT_ADMISSION / 2, service.shutdown())
        .await
        .expect("the shutdown is not held by the startup finish")
        .unwrap();
    let left = tokio::time::timeout(DELETION_RETRY_DELAY / 2, finishing)
        .await
        .expect("the startup finish stops once retirement has begun")
        .unwrap()
        .unwrap()
        .unfinished;
    assert_eq!(left.len(), 1);
    assert_eq!(silent.asked.load(Ordering::SeqCst), 2);
    assert!(!tombstone(&fixture, &id).erased());

    let started = over(fixture.store.clone());
    assert!(started
        .finish_deletions()
        .await
        .unwrap()
        .unfinished
        .is_empty());
    assert!(tombstone(&fixture, &id).erased());
    assert_eq!(fixture.audit.records.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn the_agent_is_not_asked_while_the_history_is_leased_elsewhere() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture
        .store
        .answer(Err(ConversationError::not_started(&AgentError::Transport(
            "launch failed".into(),
        ))));
    incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        tombstone(&fixture, &id).provider_session(),
        ProviderSessionLink::Recorded(_)
    ));
    assert_eq!(fixture.store.asked().len(), 1);
    let held = fixture.storage.open(session(&id)).await.unwrap();
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(failures.history_leased_elsewhere && failures.history.is_none());
    assert!(failures.provider.is_none());
    assert_eq!(fixture.store.asked().len(), 1);
    drop(held);
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert_eq!(fixture.store.asked().len(), 2);
}

struct PausingCreationAudit {
    records: StdMutex<Vec<ConversationCreationAuditRecord>>,
    calls: AtomicUsize,
    pause: StdMutex<Option<LoadPause>>,
}
impl ConversationCreationAudit for PausingCreationAudit {
    fn record(&self, record: ConversationCreationAuditRecord) -> ConversationFuture<'_, ()> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst);
        let pause = {
            let mut pause = self.pause.lock().unwrap();
            match pause.take() {
                Some((at, entered, release)) if at == call => Some((entered, release)),
                other => {
                    *pause = other;
                    None
                }
            }
        };
        Box::pin(async move {
            if let Some((entered, release)) = pause {
                let _ = entered.send(());
                let _ = release.await;
            }
            self.records.lock().unwrap().push(record);
            Ok(())
        })
    }
}

#[tokio::test]
async fn a_reopen_racing_a_delete_is_not_recorded_after_the_deletion() {
    let repository = Arc::new(MemoryRepository::default());
    let audit = Arc::new(PausingCreationAudit {
        records: StdMutex::new(Vec::new()),
        calls: AtomicUsize::new(0),
        pause: StdMutex::new(None),
    });
    let deletions = Arc::new(RecordingDeletionAudit::default());
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(
                Arc::new(ProviderFactory::default()),
            ))),
            storage: Arc::new(InMemoryStorage::new()),
            metadata: repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: audit.clone(),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: deletions.clone(),
            attachments: None,
            summaries: Arc::new(MemorySummaries::default()),
            listing: Arc::new(Unlisted),
            provider_sessions: claude_erasers(),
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
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .unwrap();
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (entered_tx, entered) = oneshot::channel();
    let (release, release_rx) = oneshot::channel();
    let next = audit.calls.load(Ordering::SeqCst);
    *audit.pause.lock().unwrap() = Some((next, entered_tx, release_rx));
    let reopening = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move {
            service
                .create(
                    id,
                    caller("create-before-send"),
                    crate::application::RequestedConversation::default(),
                )
                .await
        }
    });
    entered.await.unwrap();
    assert!(service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert_eq!(deletions.records.lock().unwrap().len(), 1);
    release.send(()).unwrap();
    deleted(reopening.await.unwrap());
    assert!(audit
        .records
        .lock()
        .unwrap()
        .iter()
        .all(|record| record.cause != ConversationCreationCause::IdempotentReopen));
    service.shutdown().await.unwrap();
}

async fn asked(silent: &Silent, times: usize) {
    tokio::time::timeout(Duration::from_secs(3), async {
        while silent.asked.load(Ordering::SeqCst) < times {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the agent is being asked");
}

#[tokio::test]
async fn a_delete_queued_behind_another_attempt_answers_from_its_tombstone() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let (release, gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(gate);
    fixture
        .store
        .answer(Err(ConversationError::not_started(&AgentError::Transport(
            "launch failed".into(),
        ))));
    let first = tokio::spawn({
        let service = fixture.service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    tokio::time::timeout(Duration::from_secs(3), async {
        while fixture.provider.close_calls.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the first attempt is stopping the agent");
    let second = tokio::spawn({
        let service = fixture.service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-2")).await }
    });
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
    assert!(!second.is_finished());
    release.send(()).unwrap();
    let first = incomplete(first.await.unwrap());
    assert!(first.provider.is_some());
    let second = incomplete(
        tokio::time::timeout(Duration::from_secs(1), second)
            .await
            .expect("answered once the lock was free")
            .unwrap(),
    );
    assert!(second.another_attempt);
    assert!(second.provider.is_none() && second.stop.is_none());
    assert_eq!(fixture.store.asked().len(), 1);
    assert!(!fixture
        .service
        .delete(id.clone(), caller("delete-3"))
        .await
        .unwrap());
    assert_eq!(fixture.store.asked().len(), 2);
}

#[tokio::test]
async fn a_delete_spends_the_stop_and_lease_budgets_it_is_given() {
    let short = ConversationDeletionBudgets {
        stop: Duration::from_millis(300),
        history_lease: Duration::from_millis(300),
    };
    let fixture = deleting();
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(fixture.provider.clone()))),
            storage: fixture.storage.clone(),
            metadata: fixture.repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: fixture.audit.clone(),
            attachments: Some(fixture.attachments.clone()),
            summaries: fixture.summaries.clone(),
            listing: Arc::new(MemoryListing {
                repository: fixture.repository.clone(),
                summaries: fixture.summaries.clone(),
            }),
            provider_sessions: claude_erasers(),
            deletion_budgets: short,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
        crate::application::ConversationWiring {
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .unwrap();
    fixture.service.shutdown().await.unwrap();
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();

    let (_never, gate) = oneshot::channel::<()>();
    *fixture.provider.close_gate.lock().unwrap() = Some(gate);
    let started = tokio::time::Instant::now();
    let failures = incomplete(service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(failures.stop, Some(StopFailure::OverBudget)));
    let spent = started.elapsed();
    assert!(
        spent >= short.stop && spent < Duration::from_secs(2),
        "{spent:?}"
    );

    let never_opened = never_opened(&fixture);
    let held = fixture.storage.open(session(&never_opened)).await.unwrap();
    let started = tokio::time::Instant::now();
    let failures = incomplete(
        service
            .delete(never_opened.clone(), caller("delete-1"))
            .await,
    );
    assert!(failures.history_leased_elsewhere && failures.history.is_none());
    let spent = started.elapsed();
    assert!(
        spent >= short.history_lease && spent < Duration::from_secs(2),
        "{spent:?}"
    );
    drop(held);
}

fn over_with(
    fixture: &Deleting,
    eraser: Arc<dyn ProviderSessionEraser>,
    budgets: ConversationDeletionBudgets,
) -> ConversationService {
    let mut provider_sessions = ProviderSessionErasers::default();
    provider_sessions.register(AgentId::CLAUDE, eraser);
    ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: only(Arc::new(Provider::new(fixture.provider.clone()))),
            storage: fixture.storage.clone(),
            metadata: fixture.repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::AcceptingModeAudit),

            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            deletion_audit: fixture.audit.clone(),
            attachments: Some(fixture.attachments.clone()),
            summaries: fixture.summaries.clone(),
            listing: Arc::new(MemoryListing {
                repository: fixture.repository.clone(),
                summaries: fixture.summaries.clone(),
            }),
            provider_sessions,
            deletion_budgets: budgets,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
        crate::application::ConversationWiring {
            chat_parts: Some(crate::application::ChatPartsWiring::disabled()),
            ..Default::default()
        },
    )
    .unwrap()
}

#[tokio::test]
async fn agents_asked_at_once_never_exceed_the_bound_and_the_rest_are_left_unfinished() {
    let fixture = deleting_with(false);
    let conversations = [
        talked_in(&fixture).await,
        talked_in(&fixture).await,
        talked_in(&fixture).await,
    ];
    fixture.service.shutdown().await.unwrap();
    let silent = Arc::new(Silent::default());
    let service = over_with(&fixture, silent.clone(), DELETION_BUDGETS);
    let asking: Vec<_> = conversations[..MAX_AGENTS_ASKED_AT_ONCE]
        .iter()
        .map(|id| {
            let service = service.clone();
            let id = id.clone();
            tokio::spawn(async move { service.delete(id, caller("delete-1")).await })
        })
        .collect();
    asked(&silent, MAX_AGENTS_ASKED_AT_ONCE).await;
    let failures = incomplete(
        tokio::time::timeout(
            Duration::from_secs(2),
            service.delete(conversations[2].clone(), caller("delete-1")),
        )
        .await
        .expect("a delete over the bound is answered at once, not held"),
    );
    assert!(failures.no_agent_slot && failures.provider.is_none());
    assert_eq!(
        silent.asked.load(Ordering::SeqCst),
        MAX_AGENTS_ASKED_AT_ONCE
    );
    service.shutdown().await.unwrap();
    for deleting in asking {
        incomplete(deleting.await.unwrap());
    }
}

#[tokio::test]
async fn a_history_moved_aside_is_recorded_as_unknown_and_never_as_no_provider_session() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture
        .service
        .close(id.clone(), caller("close"))
        .await
        .unwrap();
    let lease = fixture.storage.open(session(&id)).await.unwrap();
    lease.erase().await.unwrap();
    drop(lease);
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records[0].provider_session_id, None);
    assert_eq!(
        records[0].provider_erasure,
        ProviderSessionErasure::SessionUnknown
    );
    assert_eq!(
        tombstone(&fixture, &id).provider_session(),
        &ProviderSessionLink::Unknown
    );
    assert!(fixture.store.asked().is_empty());
    assert!(tombstone(&fixture, &id).erased());
}

#[tokio::test]
async fn a_desktop_stop_leaves_a_delete_asking_its_agent_alone() {
    let fixture = deleting_with(false);
    let id = talked_in(&fixture).await;
    fixture.service.shutdown().await.unwrap();
    let silent = Arc::new(Silent::default());
    let service = over_with(&fixture, silent.clone(), DELETION_BUDGETS);
    let deleting = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    asked(&silent, 1).await;
    service.stop_active_agents().await.unwrap();
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
    assert!(!deleting.is_finished());
    service.shutdown().await.unwrap();
    let failures = incomplete(deleting.await.unwrap());
    assert!(matches!(
        failures.provider,
        Some(ConversationError::Unavailable)
    ));
}

#[tokio::test]
async fn a_list_waiting_on_its_listing_does_not_keep_a_deleted_history_leased() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let (entered_tx, entered) = oneshot::channel();
    let (release, release_rx) = oneshot::channel();
    *fixture.summaries.load_gate.lock().unwrap() = Some((entered_tx, release_rx));
    let listing = tokio::spawn({
        let service = fixture.service.clone();
        async move { service.list(caller("list"), false).await }
    });
    entered.await.unwrap();
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert!(history(&fixture.storage, &id).await.is_none());
    release.send(()).unwrap();
    listing.await.unwrap().unwrap();
}

#[tokio::test]
async fn a_repeat_of_the_deciding_request_queued_behind_it_answers_applied() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let (release, gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(gate);
    let first = tokio::spawn({
        let service = fixture.service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    tokio::time::timeout(Duration::from_secs(3), async {
        while fixture.provider.close_calls.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let repeat = tokio::spawn({
        let service = fixture.service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
    release.send(()).unwrap();
    assert!(first.await.unwrap().unwrap());
    assert!(repeat.await.unwrap().unwrap());
    assert_eq!(fixture.store.asked().len(), 1);
}

#[tokio::test]
async fn a_shutdown_ends_a_delete_waiting_to_stop_or_to_lease_and_it_is_left_unfinished() {
    let long = ConversationDeletionBudgets {
        stop: Duration::from_secs(5),
        history_lease: Duration::from_secs(5),
    };
    let fixture = deleting();
    fixture.service.shutdown().await.unwrap();
    let service = over_with(&fixture, fixture.store.clone(), long);
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (release, gate) = oneshot::channel();
    *fixture.provider.close_gate.lock().unwrap() = Some(gate);
    let in_flight = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    tokio::time::timeout(Duration::from_secs(3), async {
        while fixture.provider.close_calls.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let shutting_down = tokio::spawn({
        let service = service.clone();
        async move { service.shutdown().await }
    });
    let answer = tokio::time::timeout(Duration::from_secs(2), in_flight)
        .await
        .expect("the delete gave way to retirement before its stop budget")
        .unwrap();
    assert!(matches!(
        incomplete(answer).stop,
        Some(StopFailure::Failed(ref fault)) if fault.first() == &StopCause::GatewayStopping
    ));
    release.send(()).unwrap();
    shutting_down.await.unwrap().unwrap();
    assert!(!tombstone(&fixture, &id).erased());

    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture.service.shutdown().await.unwrap();
    let held = fixture.storage.open(session(&id)).await.unwrap();
    let service = over_with(&fixture, fixture.store.clone(), long);
    let in_flight = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    tokio::time::timeout(Duration::from_secs(2), service.shutdown())
        .await
        .expect("retirement is not held by the lease wait")
        .unwrap();
    let answer = in_flight.await.unwrap();
    assert!(matches!(
        incomplete(answer).history,
        Some(ConversationError::Unavailable)
    ));
    drop(held);
    assert!(!tombstone(&fixture, &id).erased());
}

#[derive(Default)]
struct Gated {
    gates: StdMutex<VecDeque<oneshot::Receiver<()>>>,
    asked: AtomicUsize,
}
impl ProviderSessionEraser for Gated {
    fn erase(&self, _: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let gate = self.gates.lock().unwrap().pop_front();
        Box::pin(async move {
            if let Some(gate) = gate {
                let _ = gate.await;
            }
            Ok(ProviderSessionErasure::Deleted)
        })
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn a_delete_turned_away_for_want_of_an_agent_slot_is_finished_once_one_frees() {
    let fixture = deleting_with(false);
    let conversations = [
        talked_in(&fixture).await,
        talked_in(&fixture).await,
        talked_in(&fixture).await,
    ];
    fixture.service.shutdown().await.unwrap();
    let gated = Arc::new(Gated::default());
    let (first_gate, first) = oneshot::channel();
    let (second_gate, second) = oneshot::channel();
    gated.gates.lock().unwrap().extend([first, second]);
    let service = over_with(&fixture, gated.clone(), DELETION_BUDGETS);
    let holding: Vec<_> = conversations[..2]
        .iter()
        .map(|id| {
            let service = service.clone();
            let id = id.clone();
            tokio::spawn(async move { service.delete(id, caller("delete-1")).await })
        })
        .collect();
    tokio::time::timeout(Duration::from_secs(3), async {
        while gated.asked.load(Ordering::SeqCst) < 2 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let third = conversations[2].clone();
    let failures = incomplete(service.delete(third.clone(), caller("delete-1")).await);
    assert!(failures.no_agent_slot && failures.provider.is_none());
    assert!(history(&fixture.storage, &third).await.is_some());
    first_gate.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(3), async {
        while !tombstone(&fixture, &third).erased() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the third deletion is finished in-process");
    assert!(fixture
        .audit
        .records
        .lock()
        .unwrap()
        .iter()
        .any(|record| record.conversation_id == third));
    assert!(history(&fixture.storage, &third).await.is_none());
    assert_eq!(summary(&fixture, &third), None);
    second_gate.send(()).unwrap();
    for deleting in holding {
        assert!(deleting.await.unwrap().unwrap());
    }
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn nothing_is_asked_once_retirement_has_begun() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let record = fixture.repository.records.lock().unwrap()[&id].clone();
    let counted = Arc::new(Fixed(ProviderSessionErasure::Deleted, AtomicUsize::new(0)));
    fixture.service.shutdown().await.unwrap();
    let service = over_with(&fixture, counted.clone(), DELETION_BUDGETS);
    service.shutdown().await.unwrap();
    for _ in 0..20 {
        assert!(matches!(
            service
                .erase_provider_session(
                    &record,
                    ExecutionSessionId::new("provider-session").unwrap()
                )
                .await,
            Err(AskFailure::Failed(ConversationError::Unavailable))
        ));
    }
    assert_eq!(counted.1.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn a_conversation_nobody_can_ask_about_takes_no_agent_slot() {
    let fixture = deleting_with(false);
    let busy = [talked_in(&fixture).await, talked_in(&fixture).await];
    let unknown = talked_in(&fixture).await;
    fixture.service.shutdown().await.unwrap();
    let restored = {
        let records = fixture.repository.records.lock().unwrap();
        let known = &records[&unknown];
        Conversation::restore(
            known.id().clone(),
            known.owner().clone(),
            known.creation().clone(),
            None,
            ConversationModelId::new("test").unwrap(),
            ConversationApprovalMode::Ask,
        )
        .unwrap()
    };
    fixture
        .repository
        .records
        .lock()
        .unwrap()
        .insert(unknown.clone(), restored);
    let silent = Arc::new(Silent::default());
    let service = over_with(&fixture, silent.clone(), DELETION_BUDGETS);
    for id in &busy {
        let service = service.clone();
        let id = id.clone();
        drop(tokio::spawn(async move {
            service.delete(id, caller("delete-1")).await
        }));
    }
    asked(&silent, 2).await;
    assert!(service
        .delete(unknown.clone(), caller("delete-1"))
        .await
        .unwrap());
    let records = fixture.audit.records.lock().unwrap().clone();
    let record = records
        .iter()
        .find(|record| record.conversation_id == unknown)
        .unwrap();
    assert_eq!(record.provider_erasure, ProviderSessionErasure::NoHandler);
    service.shutdown().await.unwrap();
}

struct SlowToSettle {
    asked: AtomicUsize,
    settled: tokio::sync::Mutex<Option<oneshot::Receiver<()>>>,
}
impl ProviderSessionEraser for SlowToSettle {
    fn erase(&self, _: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Box::pin(std::future::pending())
    }
    fn settled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            if let Some(gate) = self.settled.lock().await.take() {
                let _ = gate.await;
            }
        })
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn retirement_waits_for_abandoned_agent_deletions_to_settle() {
    let fixture = deleting_with(false);
    let id = talked_in(&fixture).await;
    fixture.service.shutdown().await.unwrap();
    let (settle, gate) = oneshot::channel();
    let eraser = Arc::new(SlowToSettle {
        asked: AtomicUsize::new(0),
        settled: tokio::sync::Mutex::new(Some(gate)),
    });
    let service = over_with(&fixture, eraser.clone(), DELETION_BUDGETS);
    let deleting = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    tokio::time::timeout(Duration::from_secs(3), async {
        while eraser.asked.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let shutting_down = tokio::spawn({
        let service = service.clone();
        async move { service.shutdown().await }
    });
    incomplete(deleting.await.unwrap());
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
    assert!(!shutting_down.is_finished());
    settle.send(()).unwrap();
    shutting_down.await.unwrap().unwrap();
}

fn capacity() -> ConversationError {
    ConversationError::DeletionIncomplete(Box::new(DeletionFailures {
        no_agent_slot: true,
        ..DeletionFailures::default()
    }))
}
async fn until(limit: Duration, what: &str, condition: impl Fn() -> bool) {
    tokio::time::timeout(limit, async {
        while !condition() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{what}"));
}
const SHORT_LEASE: ConversationDeletionBudgets = ConversationDeletionBudgets {
    stop: Duration::from_secs(10),
    history_lease: Duration::from_millis(100),
};

#[tokio::test]
async fn a_person_s_delete_is_never_queued_behind_a_background_try() {
    let fixture = deleting_with(false);
    let id = talked_in(&fixture).await;
    fixture.service.shutdown().await.unwrap();
    let gated = Arc::new(Gated::default());
    let (open, gate) = oneshot::channel();
    gated.gates.lock().unwrap().push_back(gate);
    struct FailsOnce(Arc<Gated>, AtomicBool);
    impl ProviderSessionEraser for FailsOnce {
        fn erase(
            &self,
            session: ExecutionSessionId,
        ) -> ConversationFuture<'_, ProviderSessionErasure> {
            let first = !self.1.swap(true, Ordering::SeqCst);
            let asked = self.0.erase(session);
            Box::pin(async move {
                let answer = asked.await;
                if first {
                    return Err(ConversationError::not_started(&AgentError::Transport(
                        "lost".into(),
                    )));
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
                answer
            })
        }
        fn cleanup_outstanding(&self) -> bool {
            false
        }
    }
    let service = over_with(
        &fixture,
        Arc::new(FailsOnce(gated.clone(), AtomicBool::new(false))),
        DELETION_BUDGETS,
    );
    let first = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    until(Duration::from_secs(3), "the first attempt asks", || {
        gated.asked.load(Ordering::SeqCst) == 1
    })
    .await;
    assert!(service.carry_on_if_it_can_finish(&id, &capacity()));
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
    let repeat = tokio::spawn({
        let service = service.clone();
        let id = id.clone();
        async move { service.delete(id, caller("delete-1")).await }
    });
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
    open.send(()).unwrap();
    incomplete(first.await.unwrap());
    let repeated = incomplete(
        tokio::time::timeout(Duration::from_millis(300), repeat)
            .await
            .expect("answered right after the first attempt, not after another")
            .unwrap(),
    );
    assert!(repeated.another_attempt);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_startup_finish_that_finds_every_slot_taken_is_finished_once_one_frees() {
    let fixture = deleting_with(false);
    let busy = [talked_in(&fixture).await, talked_in(&fixture).await];
    let waiting = talked_in(&fixture).await;
    fixture.service.shutdown().await.unwrap();
    fixture
        .repository
        .record_deletion(
            &waiting,
            ConversationDeletion::new(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "delete-9".into(),
                NOW,
            )
            .unwrap(),
        )
        .await
        .unwrap();
    let gated = Arc::new(Gated::default());
    let (first_gate, first) = oneshot::channel();
    let (second_gate, second) = oneshot::channel();
    gated.gates.lock().unwrap().extend([first, second]);
    let service = over_with(&fixture, gated.clone(), DELETION_BUDGETS);
    let holding: Vec<_> = busy
        .iter()
        .map(|id| {
            let service = service.clone();
            let id = id.clone();
            tokio::spawn(async move { service.delete(id, caller("delete-1")).await })
        })
        .collect();
    until(Duration::from_secs(3), "both slots are taken", || {
        gated.asked.load(Ordering::SeqCst) == 2
    })
    .await;
    let left = service.finish_deletions().await.unwrap().unfinished;
    assert!(left.is_empty(), "{left:?}");
    assert!(!tombstone(&fixture, &waiting).erased());
    first_gate.send(()).unwrap();
    until(Duration::from_secs(3), "finished once a slot frees", || {
        tombstone(&fixture, &waiting).erased()
    })
    .await;
    second_gate.send(()).unwrap();
    for deleting in holding {
        assert!(deleting.await.unwrap().unwrap());
    }
    service.shutdown().await.unwrap();
}

async fn left_for_a_held_lease(
    fixture: &Deleting,
) -> (
    ConversationService,
    ConversationId,
    Box<dyn SessionStorageLease>,
) {
    let id = talked_in(fixture).await;
    fixture.service.shutdown().await.unwrap();
    let held = fixture.storage.open(session(&id)).await.unwrap();
    let service = over_with(fixture, fixture.store.clone(), SHORT_LEASE);
    let failures = incomplete(service.delete(id.clone(), caller("delete-1")).await);
    assert!(failures.history_leased_elsewhere && failures.history.is_none());
    assert_eq!(
        service.inner.ending.retries.waiting_for(&id),
        Some((Waiting::ForRelease, 0))
    );
    (service, id, held)
}

#[tokio::test]
async fn a_deletion_left_for_a_held_lease_is_finished_once_it_is_let_go() {
    let fixture = deleting();
    let (service, id, held) = left_for_a_held_lease(&fixture).await;
    until(Duration::from_secs(3), "the first timed try", || {
        service.inner.ending.retries.waiting_for(&id) == Some((Waiting::ForRelease, 1))
    })
    .await;
    drop(held);
    until(
        Duration::from_secs(4),
        "finished once the lease is let go",
        || tombstone(&fixture, &id).erased(),
    )
    .await;
    assert!(history(&fixture.storage, &id).await.is_none());
    assert_eq!(service.inner.ending.retries.waiting_for(&id), None);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_delete_whose_agent_stops_after_the_stop_budget_is_finished_once_it_has() {
    let fixture = deleting();
    fixture.service.shutdown().await.unwrap();
    let short_stop = ConversationDeletionBudgets {
        stop: Duration::from_millis(200),
        history_lease: Duration::from_millis(100),
    };
    let service = over_with(&fixture, fixture.store.clone(), short_stop);
    let id = new_id();
    service
        .create(
            id.clone(),
            caller("create"),
            crate::application::RequestedConversation::default(),
        )
        .await
        .unwrap();
    let (stopping, gate) = oneshot::channel::<()>();
    *fixture.provider.close_gate.lock().unwrap() = Some(gate);
    let failures = incomplete(service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(failures.stop, Some(StopFailure::OverBudget)));
    assert!(!tombstone(&fixture, &id).erased());
    assert_eq!(
        service.inner.ending.retries.waiting_for(&id),
        Some((Waiting::ForRelease, 0))
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    stopping.send(()).unwrap();
    until(
        Duration::from_secs(4),
        "finished once its agent has stopped",
        || tombstone(&fixture, &id).erased(),
    )
    .await;
    assert_eq!(service.inner.ending.retries.waiting_for(&id), None);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_lease_held_past_every_timed_try_is_left_for_the_next_start() {
    let fixture = deleting();
    let (service, id, held) = left_for_a_held_lease(&fixture).await;
    until(DELETION_RETRY_DELAY * 4, "two timed tries spent", || {
        service.inner.ending.retries.waiting_for(&id) == Some((Waiting::ForRelease, 2))
    })
    .await;
    until(
        DELETION_RETRY_DELAY * (DELETION_ATTEMPTS * (DELETION_ATTEMPTS + 1) / 2 + 2),
        "the worker gives it up",
        || service.inner.ending.retries.waiting_for(&id).is_none(),
    )
    .await;
    assert!(!tombstone(&fixture, &id).erased());
    assert!(fixture.store.asked().is_empty());
    drop(held);
    tokio::time::sleep(DELETION_RETRY_DELAY * 2).await;
    assert!(!tombstone(&fixture, &id).erased());
    service.shutdown().await.unwrap();
    assert!(fixture
        .restarted()
        .finish_deletions()
        .await
        .unwrap()
        .unfinished
        .is_empty());
    assert!(tombstone(&fixture, &id).erased());
}

#[tokio::test]
async fn a_release_wait_found_held_elsewhere_spends_no_try_and_finishes_once_let_go() {
    let fixture = deleting();
    let (service, id, lease) = left_for_a_held_lease(&fixture).await;
    drop(lease);
    let held = service.inner.records.deletions().lock(&id).await;
    tokio::time::sleep(DELETION_RETRY_DELAY * 3 / 2).await;
    assert!(!tombstone(&fixture, &id).erased());
    assert_eq!(
        service.inner.ending.retries.waiting_for(&id),
        Some((Waiting::ForRelease, 0)),
        "a try found held is not spent"
    );
    drop(held);
    until(
        DELETION_RETRY_DELAY * 4,
        "finished once the holder let go",
        || tombstone(&fixture, &id).erased(),
    )
    .await;
    assert_eq!(service.inner.ending.retries.waiting_for(&id), None);
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_lease_wait_is_not_spent_by_slots_freeing() {
    let fixture = deleting();
    let (service, id, held) = left_for_a_held_lease(&fixture).await;
    for _ in 0..5 {
        service.inner.ending.retries.slot_freed();
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        service.inner.ending.retries.waiting_for(&id),
        Some((Waiting::ForRelease, 0))
    );
    drop(held);
    until(Duration::from_secs(3), "finished on its own timer", || {
        tombstone(&fixture, &id).erased()
    })
    .await;
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn the_worker_carrying_deletions_on_ends_with_retirement() {
    let fixture = deleting();
    let id = new_id();
    assert!(fixture.service.carry_on_if_it_can_finish(&id, &capacity()));
    assert!(fixture.service.inner.ending.retries.running());
    until(Duration::from_secs(2), "the worker has gone idle", || {
        fixture
            .service
            .inner
            .ending
            .retries
            .waiting_for(&id)
            .is_none()
    })
    .await;
    fixture.service.shutdown().await.unwrap();
    until(
        Duration::from_secs(2),
        "the worker ends with retirement",
        || !fixture.service.inner.ending.retries.running(),
    )
    .await;
}

#[tokio::test]
async fn a_worker_that_panics_is_replaced_with_every_waiting_deletion_due() {
    let retries = Arc::new(DeletionRetries::default());
    let id = new_id();
    retries.wait(&id, Waiting::ForSlot);
    let claimed = retries.claim_due();
    retries.requeue(&claimed[0], Waiting::ForSlot, 0);
    assert!(retries.claim_due().is_empty());
    assert!(retries.start());
    let (_retire, retired) = watch::channel(false);
    let runs = Arc::new(AtomicUsize::new(0));
    let found_due = Arc::new(AtomicUsize::new(0));
    let started = tokio::time::Instant::now();
    supervise(retries.clone(), retired, || true, {
        let runs = runs.clone();
        let found_due = found_due.clone();
        let retries = retries.clone();
        move || {
            let run = runs.fetch_add(1, Ordering::SeqCst);
            let found_due = found_due.clone();
            let retries = retries.clone();
            async move {
                assert!(run > 0, "the worker fell over");
                found_due.store(retries.claim_due().len(), Ordering::SeqCst);
            }
        }
    })
    .await;
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    assert_eq!(found_due.load(Ordering::SeqCst), 1);
    assert!(started.elapsed() >= DELETION_RETRY_DELAY);
    assert!(!retries.running());

    for (retire, alive) in [(true, true), (false, false)] {
        assert!(retries.start());
        let (_retire, retired) = watch::channel(retire);
        let runs = Arc::new(AtomicUsize::new(0));
        tokio::time::timeout(
            DELETION_RETRY_DELAY * 3,
            supervise(retries.clone(), retired, move || alive, {
                let runs = runs.clone();
                move || {
                    runs.fetch_add(1, Ordering::SeqCst);
                    async { panic!("the worker fell over") }
                }
            }),
        )
        .await
        .expect("no replacement is started");
        assert_eq!(runs.load(Ordering::SeqCst), 1, "{retire} {alive}");
        assert!(!retries.running());
    }
}

#[tokio::test]
async fn nothing_is_carried_on_once_retirement_has_begun() {
    let fixture = deleting();
    fixture.service.shutdown().await.unwrap();
    let id = new_id();
    assert!(!fixture.service.carry_on_if_it_can_finish(&id, &capacity()));
    assert_eq!(fixture.service.inner.ending.retries.waiting_for(&id), None);
    assert!(!fixture.service.inner.ending.retries.running());
}

#[test]
fn the_newest_reason_a_deletion_waits_for_wins() {
    let retries = DeletionRetries::default();
    let id = new_id();
    retries.wait(&id, Waiting::ForRelease);
    let generation = retries.wait(&id, Waiting::ForSlot);
    let claimed = retries.claim_due();
    assert_eq!(claimed.len(), 1);
    assert_eq!(claimed[0].generation, generation);
    let newer = retries.wait(&id, Waiting::ForRelease);
    retries.done(&claimed[0]);
    assert_eq!(retries.waiting_for(&id), Some((Waiting::ForRelease, 0)));
    retries.requeue(&claimed[0], Waiting::ForSlot, 2);
    assert_eq!(retries.waiting_for(&id), Some((Waiting::ForRelease, 0)));
    retries.due_again(&id, newer);
    let current = retries.claim_due();
    retries.requeue(&current[0], Waiting::ForRelease, 2);
    assert_eq!(retries.waiting_for(&id), Some((Waiting::ForRelease, 2)));
    retries.wait(&id, Waiting::ForRelease);
    assert_eq!(retries.waiting_for(&id), Some((Waiting::ForRelease, 0)));
    retries.due_again(&id, newer);
    assert!(retries.claim_due().is_empty());
}

#[derive(Default)]
struct PanicsWhenCutOff {
    gates: StdMutex<VecDeque<oneshot::Receiver<()>>>,
    asked: AtomicUsize,
}
impl ProviderSessionEraser for PanicsWhenCutOff {
    fn erase(&self, _: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let gate = self.gates.lock().unwrap().pop_front();
        Box::pin(async move {
            if let Some(gate) = gate {
                if gate.await.is_err() {
                    panic!("the agent's adapter fell over");
                }
            }
            Ok(ProviderSessionErasure::Deleted)
        })
    }
    fn cleanup_outstanding(&self) -> bool {
        false
    }
}

#[tokio::test]
async fn a_slot_freed_by_an_ask_that_panicked_still_wakes_those_waiting() {
    let fixture = deleting_with(false);
    let conversations = [
        talked_in(&fixture).await,
        talked_in(&fixture).await,
        talked_in(&fixture).await,
    ];
    fixture.service.shutdown().await.unwrap();
    let eraser = Arc::new(PanicsWhenCutOff::default());
    let (cut_off, first) = oneshot::channel::<()>();
    let (release, second) = oneshot::channel();
    eraser.gates.lock().unwrap().extend([first, second]);
    let service = over_with(&fixture, eraser.clone(), DELETION_BUDGETS);
    let holding: Vec<_> = conversations[..2]
        .iter()
        .map(|id| {
            let service = service.clone();
            let id = id.clone();
            tokio::spawn(async move { service.delete(id, caller("delete-1")).await })
        })
        .collect();
    until(Duration::from_secs(3), "both slots are taken", || {
        eraser.asked.load(Ordering::SeqCst) == 2
    })
    .await;
    let third = conversations[2].clone();
    let failures = incomplete(service.delete(third.clone(), caller("delete-1")).await);
    assert!(failures.no_agent_slot && failures.provider.is_none());
    drop(cut_off);
    until(
        Duration::from_secs(3),
        "the waiting deletion is carried on",
        || tombstone(&fixture, &third).erased(),
    )
    .await;
    release.send(()).unwrap();
    let mut holding = holding.into_iter();
    let failures = incomplete(holding.next().unwrap().await.unwrap());
    assert!(matches!(
        failures.provider,
        Some(ConversationError::Unavailable)
    ));
    assert!(!tombstone(&fixture, &conversations[0]).erased());
    assert!(holding.next().unwrap().await.unwrap().unwrap());
    assert!(service
        .delete(conversations[0].clone(), caller("delete-1"))
        .await
        .unwrap());
    assert!(tombstone(&fixture, &conversations[0]).erased());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_finished_tombstone_that_cannot_be_written_is_reported_and_a_repeat_writes_it() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture
        .repository
        .refuse_finishing
        .store(true, Ordering::SeqCst);
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.tombstone,
        Some(ConversationError::Metadata)
    ));
    assert!(failures.provider.is_none() && failures.audit.is_none());
    assert!(history(&fixture.storage, &id).await.is_none());
    assert_eq!(summary(&fixture, &id), None);
    assert!(!tombstone(&fixture, &id).erased());
    assert_eq!(fixture.service.inner.ending.retries.waiting_for(&id), None);
    fixture
        .repository
        .refuse_finishing
        .store(false, Ordering::SeqCst);
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert!(tombstone(&fixture, &id).erased());
    assert_eq!(fixture.store.asked().len(), 1);
    let records = fixture.audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 2);
    assert_eq!(records[0], records[1]);
}

#[tokio::test]
async fn a_port_that_panics_after_the_fence_leaves_the_deletion_unfinished() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture.audit.panics.store(true, Ordering::SeqCst);
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(failures.interrupted, "{failures:?}");
    let kept = tombstone(&fixture, &id);
    assert_eq!(
        kept.provider_erasure(),
        Some(ProviderSessionErasure::Deleted)
    );
    assert!(!kept.erased());
    assert!(history(&fixture.storage, &id).await.is_some());
    assert!(summary(&fixture, &id).is_some());
    assert_eq!(fixture.service.inner.ending.retries.waiting_for(&id), None);
    fixture.audit.panics.store(false, Ordering::SeqCst);
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert!(tombstone(&fixture, &id).erased());
    assert_eq!(fixture.store.asked().len(), 1);
}

#[tokio::test]
async fn a_history_read_that_cannot_be_kept_is_the_tombstone_s_failure() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture
        .repository
        .refuse_keeping_the_read
        .store(true, Ordering::SeqCst);
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.tombstone,
        Some(ConversationError::Metadata)
    ));
    assert!(failures.history.is_none(), "{failures:?}");
    assert_eq!(
        tombstone(&fixture, &id).provider_session(),
        &ProviderSessionLink::Unread
    );
    assert!(fixture.store.asked().is_empty());
    assert!(fixture.audit.records.lock().unwrap().is_empty());
    assert!(history(&fixture.storage, &id).await.is_some());
    assert!(summary(&fixture, &id).is_some());
    assert!(fixture
        .attachments
        .releases
        .lock()
        .unwrap()
        .iter()
        .any(|release| release.cause == AttachmentReleaseCause::ConversationDeleted));
    assert_eq!(fixture.service.inner.ending.retries.waiting_for(&id), None);
    fixture
        .repository
        .refuse_keeping_the_read
        .store(false, Ordering::SeqCst);
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
}

#[tokio::test]
async fn an_answer_that_cannot_be_written_down_is_asked_for_again() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture
        .repository
        .refuse_settling
        .store(true, Ordering::SeqCst);
    let failures = incomplete(fixture.service.delete(id.clone(), caller("delete-1")).await);
    assert!(matches!(
        failures.tombstone,
        Some(ConversationError::Metadata)
    ));
    assert_eq!(tombstone(&fixture, &id).provider_erasure(), None);
    assert!(fixture.audit.records.lock().unwrap().is_empty());
    assert!(history(&fixture.storage, &id).await.is_some());
    assert!(summary(&fixture, &id).is_some());
    assert_eq!(fixture.service.inner.ending.retries.waiting_for(&id), None);
    fixture
        .repository
        .refuse_settling
        .store(false, Ordering::SeqCst);
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert_eq!(fixture.store.asked().len(), 2);
    assert!(tombstone(&fixture, &id).erased());
}

#[tokio::test]
async fn a_delete_after_retirement_has_begun_is_refused_and_fences_nothing() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    let fenced = talked_in(&fixture).await;
    fixture.audit.refuses.store(true, Ordering::SeqCst);
    incomplete(
        fixture
            .service
            .delete(fenced.clone(), caller("delete-1"))
            .await,
    );
    let before = tombstone(&fixture, &fenced);
    fixture.service.shutdown().await.unwrap();
    assert!(matches!(
        fixture
            .service
            .delete(fenced.clone(), caller("delete-1"))
            .await,
        Err(ConversationError::Unavailable)
    ));
    assert_eq!(tombstone(&fixture, &fenced), before);
    assert!(matches!(
        fixture.service.delete(id.clone(), caller("delete-1")).await,
        Err(ConversationError::Unavailable)
    ));
    assert!(fixture.repository.records.lock().unwrap()[&id]
        .deletion()
        .is_none());
    assert!(history(&fixture.storage, &id).await.is_some());
}

#[tokio::test]
async fn a_clock_stepped_back_since_creation_still_deletes() {
    let fixture = deleting();
    let id = new_id();
    let created = NOW + 60_000;
    fixture.repository.records.lock().unwrap().insert(
        id.clone(),
        Conversation::new(
            id.clone(),
            Creation::new(
                nessa_auth_ports::domain::Owner::person(
                    OrganizationId::new("org").unwrap(),
                    PrincipalId::new("person").unwrap(),
                ),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "create".into(),
                created,
            )
            .unwrap(),
            AgentId::CLAUDE,
            ConversationModelId::new("test-model").unwrap(),
            ConversationApprovalMode::Ask,
        ),
    );
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert_eq!(tombstone(&fixture, &id).requested_at_ms(), created);
    assert!(tombstone(&fixture, &id).erased());
    assert_eq!(
        fixture.audit.records.lock().unwrap()[0].requested_at_ms,
        created
    );
}

#[tokio::test]
async fn a_person_s_delete_that_finishes_leaves_nothing_waiting() {
    let fixture = deleting();
    let id = talked_in(&fixture).await;
    fixture
        .service
        .inner
        .ending
        .retries
        .wait(&id, Waiting::ForSlot);
    assert!(fixture
        .service
        .delete(id.clone(), caller("delete-1"))
        .await
        .unwrap());
    assert_eq!(fixture.service.inner.ending.retries.waiting_for(&id), None);
}

#[tokio::test]
async fn a_claim_found_held_is_tried_again_once_its_holder_lets_go() {
    let fixture = deleting();
    let target = talked_in(&fixture).await;
    fixture
        .service
        .close(target.clone(), caller("close"))
        .await
        .unwrap();
    fixture
        .repository
        .record_deletion(
            &target,
            ConversationDeletion::new(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "delete-1".into(),
                NOW,
            )
            .unwrap(),
        )
        .await
        .unwrap();
    let held = fixture
        .service
        .inner
        .records
        .deletions()
        .lock(&target)
        .await;
    let started = tokio::time::Instant::now();
    assert!(fixture
        .service
        .carry_on_if_it_can_finish(&target, &capacity()));
    tokio::time::sleep(Duration::from_millis(200)).await;
    drop(held);
    until(
        Duration::from_secs(3),
        "finished once the holder let go",
        || tombstone(&fixture, &target).erased(),
    )
    .await;
    assert!(
        started.elapsed() >= DELETION_RETRY_DELAY,
        "{:?}",
        started.elapsed()
    );
    assert_eq!(fixture.store.asked().len(), 1);
    assert_eq!(
        fixture.service.inner.ending.retries.waiting_for(&target),
        None
    );
}

#[test]
fn a_slot_freed_during_a_try_is_not_lost_when_it_turns_to_waiting_for_one() {
    let retries = DeletionRetries::default();
    let id = new_id();
    let generation = retries.wait(&id, Waiting::ForRelease);
    retries.due_again(&id, generation);
    let claimed = retries.claim_due();
    assert_eq!(claimed.len(), 1);
    retries.slot_freed();
    retries.requeue(&claimed[0], Waiting::ForSlot, 0);
    assert_eq!(retries.claim_due().len(), 1, "the freed slot was lost");

    let generation = retries.wait(&id, Waiting::ForRelease);
    retries.due_again(&id, generation);
    let claimed = retries.claim_due();
    retries.requeue(&claimed[0], Waiting::ForSlot, 0);
    assert!(retries.claim_due().is_empty());
    retries.slot_freed();
    assert_eq!(retries.claim_due().len(), 1);
}

#[tokio::test]
async fn a_slot_wait_that_turns_to_a_release_wait_spends_no_release_try() {
    let retries = Arc::new(DeletionRetries::default());
    let id = new_id();
    retries.wait(&id, Waiting::ForSlot);
    let claimed = retries.claim_due();
    carried(
        &retries,
        &claimed[0],
        Err(ConversationError::DeletionIncomplete(Box::new(
            DeletionFailures {
                history_leased_elsewhere: true,
                ..DeletionFailures::default()
            },
        ))),
    );
    assert_eq!(retries.waiting_for(&id), Some((Waiting::ForRelease, 0)));
}

#[test]
fn a_try_that_turns_to_waiting_on_the_lease_waits_for_its_own_timer() {
    let retries = DeletionRetries::default();
    let id = new_id();
    let generation = retries.wait(&id, Waiting::ForSlot);
    let claimed = retries.claim_due();
    assert_eq!(claimed.len(), 1);
    retries.slot_freed();
    retries.requeue(&claimed[0], Waiting::ForRelease, 1);
    assert!(
        retries.claim_due().is_empty(),
        "a lease try was taken before its own timer"
    );
    retries.due_again(&id, generation);
    assert_eq!(retries.claim_due().len(), 1);
}

#[tokio::test]
async fn an_outstanding_deletion_counts_as_holding_resources() {
    struct Outstanding(std::sync::atomic::AtomicBool);
    impl ProviderSessionEraser for Outstanding {
        fn erase(
            &self,
            _: nessa_agent_domain::agent_execution::sessions::ExecutionSessionId,
        ) -> ConversationFuture<'_, ProviderSessionErasure> {
            Box::pin(async { Ok(ProviderSessionErasure::NotSupported) })
        }
        fn cleanup_outstanding(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
    }
    let eraser = Arc::new(Outstanding(std::sync::atomic::AtomicBool::new(true)));
    let fixture = deleting();
    let service = service_over(
        fixture.provider.clone(),
        fixture.repository.clone(),
        fixture.storage.clone(),
        fixture.summaries.clone(),
        fixture.audit.clone(),
        fixture.attachments.clone(),
        Some(eraser.clone() as Arc<dyn ProviderSessionEraser>),
    );
    assert!(service.owns_unreleased_resources().await);
    eraser.0.store(false, Ordering::SeqCst);
    assert!(!service.owns_unreleased_resources().await);
}

struct FailingCapture;

#[async_trait]
impl FenceCapture for FailingCapture {
    async fn capture(&self) -> Result<(), FenceCaptureError> {
        Err(FenceCaptureError::NotStored)
    }
}

#[tokio::test]
async fn a_failed_inventory_capture_leaves_the_deletion() {
    let fixture = deleting_with_wiring(
        true,
        crate::application::ConversationWiring {
            fence_capture: Some(Arc::new(FailingCapture)),
            ..Default::default()
        },
    );
    let id = talked_in(&fixture).await;
    assert!(matches!(
        fixture.service.delete(id.clone(), caller("delete")).await,
        Ok(true)
    ));
    assert!(fixture.repository.records.lock().unwrap()[&id]
        .deletion()
        .unwrap()
        .erased());
}

struct RecordingCapture(AtomicBool);

#[async_trait]
impl FenceCapture for RecordingCapture {
    async fn capture(&self) -> Result<(), FenceCaptureError> {
        self.0.store(true, Ordering::SeqCst);
        Ok(())
    }
}

#[tokio::test]
async fn a_deletion_asks_the_inventory_after_the_fence() {
    let asked = Arc::new(RecordingCapture(AtomicBool::new(false)));
    let fixture = deleting_with_wiring(
        true,
        crate::application::ConversationWiring {
            fence_capture: Some(asked.clone()),
            ..Default::default()
        },
    );
    let id = talked_in(&fixture).await;
    assert!(matches!(
        fixture.service.delete(id, caller("delete")).await,
        Ok(true)
    ));
    assert!(asked.0.load(Ordering::SeqCst));
}

fn deletion_channels_wiring(
    store: Arc<LocalChannelStore>,
    root: &Path,
) -> crate::application::ConversationWiring {
    crate::application::ConversationWiring {
        channels: Some(crate::application::ChannelsWiring {
            store,
            folders: Arc::new(LocalChannelFolders::with_system(root, None, vec![]).unwrap()),
        }),
        ..Default::default()
    }
}

async fn coordinator_channel(
    root: &Path,
) -> (Deleting, Arc<LocalChannelStore>, Channel, ConversationId) {
    let private = root.join("conversations");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = Arc::new(LocalChannelStore::open(&private.join("channels.sqlite3")).unwrap());
    let channel = Channel::new(
        ChannelId::from_random([7; 10]),
        nessa_auth_ports::domain::Owner::person(
            caller("channel").organization_id,
            caller("channel").principal_id,
        ),
        ChannelParts {
            name: ChannelName::new("Main deletion").unwrap(),
            folder: ChannelFolder {
                path: ChannelPath::new(root.to_path_buf()).unwrap(),
                made: false,
            },
            defaults: ChannelDefaults {
                agent: AgentId::CLAUDE,
                model: ConversationModelId::new("claude-sonnet-5").unwrap(),
                mode: ConversationApprovalMode::Ask,
            },
            notes: ChannelNotes::new("").unwrap(),
            resources: ChannelResources::new(vec![]).unwrap(),
        },
        "main-deletion".into(),
        NOW,
    )
    .unwrap();
    store.create(channel.clone()).await.unwrap();
    let fixture = deleting_with_wiring(true, deletion_channels_wiring(store.clone(), root));
    let main = talked_in_as(&fixture, channel.coordinator_id()).await;
    store.place(&main, channel.id()).await.unwrap();
    (fixture, store, channel, main)
}

#[tokio::test]
async fn a_failed_coordinator_retirement_keeps_deletion_unfinished_until_channel_commit() {
    let directory = tempfile::tempdir().unwrap();
    let (fixture, store, channel, main) = coordinator_channel(directory.path()).await;
    let database = nessa_data::local::rusqlite::Connection::open(
        directory.path().join("conversations/channels.sqlite3"),
    )
    .unwrap();
    database.execute_batch(
        "CREATE TRIGGER refuse_coordinator_retirement BEFORE INSERT ON channel_coordinator_replacements BEGIN SELECT RAISE(ABORT, 'injected retirement failure'); END;",
    ).unwrap();
    let failures = incomplete(
        fixture
            .service
            .delete(main.clone(), caller("delete-main"))
            .await,
    );
    assert!(matches!(
        failures.summary,
        Some(ConversationError::Metadata)
    ));
    assert!(failures.history.is_none());
    assert!(!tombstone(&fixture, &main).erased());
    assert!(history(&fixture.storage, &main).await.is_none());
    assert_eq!(
        store
            .get(channel.id())
            .await
            .unwrap()
            .unwrap()
            .coordinator_id(),
        main
    );
    assert_eq!(
        store.channel_of(&main).await.unwrap(),
        Some(channel.id().clone())
    );

    database
        .execute_batch("DROP TRIGGER refuse_coordinator_retirement")
        .unwrap();
    fixture
        .service
        .delete(main.clone(), caller("retry-main"))
        .await
        .unwrap();
    let finished = tombstone(&fixture, &main);
    assert!(finished.erased());
    assert_eq!(finished.request(), "delete-main");
    let replacement = store
        .get(channel.id())
        .await
        .unwrap()
        .unwrap()
        .coordinator_id();
    assert_ne!(replacement, main);
    assert_eq!(store.channel_of(&main).await.unwrap(), None);
    fixture
        .service
        .delete(main, caller("repeat-main"))
        .await
        .unwrap();
    assert_eq!(
        store
            .get(channel.id())
            .await
            .unwrap()
            .unwrap()
            .coordinator_id(),
        replacement
    );
    fixture.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_unconfirmed_history_erasure_does_not_retire_its_coordinator() {
    let directory = tempfile::tempdir().unwrap();
    let (fixture, store, channel, main) = coordinator_channel(directory.path()).await;
    fixture.service.shutdown().await.unwrap();
    let storage = Arc::new(CleanupReplyFailsOnce {
        storage: fixture.storage.clone(),
        fail_first: Arc::new(AtomicBool::new(true)),
    });
    let service = service_with_wiring(
        &fixture,
        fixture.repository.clone(),
        storage.clone(),
        deletion_channels_wiring(store.clone(), directory.path()),
    );
    let failures = incomplete(service.delete(main.clone(), caller("delete-main")).await);
    assert!(matches!(
        failures.history,
        Some(ConversationError::Storage(StorageError::Io(_)))
    ));
    assert!(!tombstone(&fixture, &main).erased());
    assert_eq!(
        store
            .get(channel.id())
            .await
            .unwrap()
            .unwrap()
            .coordinator_id(),
        main
    );
    assert_eq!(
        store.channel_of(&main).await.unwrap(),
        Some(channel.id().clone())
    );
    service.shutdown().await.unwrap();

    let restarted = service_with_wiring(
        &fixture,
        fixture.repository.clone(),
        storage,
        deletion_channels_wiring(store.clone(), directory.path()),
    );
    restarted
        .delete(main.clone(), caller("retry-main"))
        .await
        .unwrap();
    let finished = tombstone(&fixture, &main);
    assert!(finished.erased());
    assert_eq!(finished.request(), "delete-main");
    assert_ne!(
        store
            .get(channel.id())
            .await
            .unwrap()
            .unwrap()
            .coordinator_id(),
        main
    );
    assert_eq!(store.channel_of(&main).await.unwrap(), None);
    restarted.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_agent_035_erasure_of_an_unlisted_agent_stays_owed() {
    let claude = Arc::new(Fixed(ProviderSessionErasure::Deleted, AtomicUsize::new(0)));
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CLAUDE, claude.clone());
    let session = ExecutionSessionId::new("provider-session").unwrap();
    for agent in ["retired-agent", "abcdefghijklmnopqrstuvwxyz012345"] {
        assert!(matches!(
            ask(&erasers, AgentId::parse(agent), session.clone()).await,
            Err(ConversationError::AgentNotConfigured)
        ));
    }
    assert_eq!(claude.1.load(Ordering::SeqCst), 0);
    erasers.register(AgentId::parse("retired-agent").unwrap(), claude.clone());
    assert_eq!(
        ask(&erasers, AgentId::parse("retired-agent"), session)
            .await
            .unwrap(),
        ProviderSessionErasure::Deleted
    );
}

struct Owing(AtomicUsize);
impl ProviderSessionEraser for Owing {
    fn erase(&self, _: ExecutionSessionId) -> ConversationFuture<'_, ProviderSessionErasure> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok(ProviderSessionErasure::NotSupported) })
    }
    fn cleanup_outstanding(&self) -> bool {
        true
    }
}

#[tokio::test]
async fn spec_agent_035_a_catalog_agent_is_asked_through_the_one_eraser_made_for_it() {
    let claude = Arc::new(Fixed(ProviderSessionErasure::Deleted, AtomicUsize::new(0)));
    let made = Arc::new(std::sync::Mutex::new(Vec::<AgentId>::new()));
    let owing = Arc::new(Owing(AtomicUsize::new(0)));
    let mut erasers = ProviderSessionErasers::default();
    erasers.register(AgentId::CLAUDE, claude.clone());
    assert!(!erasers.cleanup_outstanding());
    {
        let made = made.clone();
        let owing = owing.clone();
        erasers.register_others(move |agent| {
            made.lock().unwrap().push(agent);
            (agent.name() == "quokka").then(|| owing.clone() as Arc<dyn ProviderSessionEraser>)
        });
    }
    assert!(
        !erasers.cleanup_outstanding(),
        "nothing is made before it is asked"
    );
    let session = ExecutionSessionId::new("provider-session").unwrap();
    assert_eq!(
        ask(&erasers, Some(AgentId::CLAUDE), session.clone())
            .await
            .unwrap(),
        ProviderSessionErasure::Deleted
    );
    let quokka = AgentId::parse("quokka");
    for _ in 0..2 {
        assert_eq!(
            ask(&erasers, quokka, session.clone()).await.unwrap(),
            ProviderSessionErasure::NotSupported
        );
    }
    assert!(matches!(
        ask(&erasers, AgentId::parse("retired-agent"), session.clone()).await,
        Err(ConversationError::AgentNotConfigured)
    ));
    assert!(matches!(
        ask(&erasers, AgentId::parse("retired-agent"), session.clone()).await,
        Err(ConversationError::AgentNotConfigured)
    ));
    let retired = AgentId::parse("retired-agent").unwrap();
    assert_eq!(
        made.lock().unwrap().as_slice(),
        &[quokka.unwrap(), retired, retired],
        "an agent the maker turns down is decided again on its next ask"
    );
    assert_eq!(owing.0.load(Ordering::SeqCst), 2);
    assert_eq!(claude.1.load(Ordering::SeqCst), 1);
    assert!(
        erasers.clone().cleanup_outstanding(),
        "an eraser made for an agent is waited for like a registered one"
    );
    tokio::time::timeout(std::time::Duration::from_secs(1), erasers.settled())
        .await
        .unwrap();
    assert!(matches!(
        ask(&erasers, None, session).await.unwrap(),
        ProviderSessionErasure::NoHandler
    ));
}
