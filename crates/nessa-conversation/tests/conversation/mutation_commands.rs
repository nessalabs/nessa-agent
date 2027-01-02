use super::*;
use crate::app_call_test_support::{ExecutionRecords, Fixture as AppFixture, INSTANCE};
use crate::conversation_test_support::{
    mode_agents, only, AcceptingCreationAudit, AcceptingDeletionAudit, AcceptingModeAudit,
    ObservedPolicy, Provider, ProviderFactory, RecordingFileLinkAudit, RecordingTurnOriginAudit,
    TestClock, DELETION_BUDGETS,
};
use crate::{
    application::{
        AnswerAttempt, ConversationAccessPolicyEvaluator, ConversationDependencies,
        ConversationLimits, ConversationRepository, ProviderSessionErasers, RequestedConversation,
    },
    domain::ConversationDeletion,
    infrastructure::LocalConversationStore,
};
use nessa_agent_domain::agent_execution::executions::{ExecutionId, Initiation, InvocationStage};
use nessa_agent_domain::agent_execution::permissions::{RuleSubject, TurnStanding};
use nessa_agent_engine::handles::{Applied, EvidenceFault, StopError};
use nessa_agent_engine::handles::{HostTurn, NewTurn, SendError};
use nessa_agent_ports::agent_execution::permissions::{
    PermissionRules, RememberError, RememberRequest, SettledRule,
};
use nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock;
use nessa_agent_ports::agent_execution::sessions::SessionStorage;
use nessa_agent_ports::agent_execution::{
    agents::AgentError,
    commands::CreationFailure,
    executions::{AfterSaveCheck, AfterSaveRefusal},
    sessions::{
        CommittedCompleteness, CommittedFreshness, MessageCommitClock, MessageCommitSleep,
        SessionSnapshot, SubmissionEffect,
    },
};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_session_records::UNMARKED_SESSION_BATCH;
use nessa_session_store::RecordStorage;
use nessa_session_view::domain::ConversationSummary;
use nessa_session_view::view::{
    AskUndo, AutoPick, DecisionActor, OwnerDecisionOutcome, RaisedAccess,
};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use std::{future::Future, pin::Pin};
use tokio::sync::oneshot;

fn caller_on(request: &str, surface: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: surface.into(),
        action_id: request.into(),
        person: None,
    }
}
fn caller(request: &str) -> ConversationCaller {
    caller_on(request, "panel")
}
fn id() -> ConversationId {
    ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap()
}
fn message(text: &str) -> SubmittedMessage {
    SubmittedMessage {
        uploads: Vec::new(),
        text: text.into(),
        ..SubmittedMessage::default()
    }
}
fn image_message(media_type: &str, size: u64) -> SubmittedMessage {
    SubmittedMessage {
        uploads: Vec::new(),
        text: "hello".into(),
        images: vec![crate::application::SubmittedImage {
            digest: "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                .into(),
            media_type: media_type.into(),
            size,
        }],
        ..SubmittedMessage::default()
    }
}
fn fixture(
    root: &Path,
    provider: Arc<ProviderFactory>,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_in(
        root,
        provider,
        crate::infrastructure::in_process_environment().into(),
    )
}

fn fixture_in(
    root: &Path,
    provider: Arc<ProviderFactory>,
    environment: crate::application::Environments,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_admitted_by(
        root,
        provider,
        environment,
        crate::conversation_test_support::access_policy(),
    )
}

fn fixture_admitted_by(
    root: &Path,
    provider: Arc<ProviderFactory>,
    environment: crate::application::Environments,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_with_sessions(
        root,
        provider,
        environment,
        policy,
        ProviderSessionErasers::default(),
    )
}

fn fixture_with_sessions(
    root: &Path,
    provider: Arc<ProviderFactory>,
    environment: crate::application::Environments,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    provider_sessions: ProviderSessionErasers,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_saving_through(
        root,
        provider,
        environment,
        policy,
        provider_sessions,
        |storage| storage,
    )
}

fn fixture_with_wiring(
    root: &Path,
    provider: Arc<ProviderFactory>,
    wiring: crate::application::ConversationWiring,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_wired(root, provider, |_, _| wiring)
}

fn fixture_wired(
    root: &Path,
    provider: Arc<ProviderFactory>,
    wiring: impl FnOnce(
        &Arc<RecordStorage>,
        &Arc<LocalConversationStore>,
    ) -> crate::application::ConversationWiring,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_in_wired(
        root,
        provider,
        crate::infrastructure::in_process_environment().into(),
        wiring,
    )
}

fn fixture_in_wired(
    root: &Path,
    provider: Arc<ProviderFactory>,
    environment: crate::application::Environments,
    wiring: impl FnOnce(
        &Arc<RecordStorage>,
        &Arc<LocalConversationStore>,
    ) -> crate::application::ConversationWiring,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_saving_through_wired(
        root,
        provider,
        environment,
        crate::conversation_test_support::access_policy(),
        ProviderSessionErasers::default(),
        |storage| storage,
        wiring,
    )
}

fn fixture_saving_through(
    root: &Path,
    provider: Arc<ProviderFactory>,
    environment: crate::application::Environments,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    provider_sessions: ProviderSessionErasers,
    sessions: impl FnOnce(Arc<RecordStorage>) -> Arc<dyn SessionStorage>,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_saving_through_wired(
        root,
        provider,
        environment,
        policy,
        provider_sessions,
        sessions,
        |_, _| crate::application::ConversationWiring::default(),
    )
}

fn fixture_saving_through_wired(
    root: &Path,
    provider: Arc<ProviderFactory>,
    environment: crate::application::Environments,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    provider_sessions: ProviderSessionErasers,
    sessions: impl FnOnce(Arc<RecordStorage>) -> Arc<dyn SessionStorage>,
    wiring: impl FnOnce(
        &Arc<RecordStorage>,
        &Arc<LocalConversationStore>,
    ) -> crate::application::ConversationWiring,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_with_agents_and_wiring(
        root,
        only(Arc::new(Provider::new(provider))),
        environment,
        policy,
        provider_sessions,
        Arc::new(AcceptingCreationAudit),
        sessions,
        wiring,
    )
}

fn fixture_in_with_agents_and_wiring(
    root: &Path,
    agents: crate::application::ConversationAgents,
    environment: crate::application::Environments,
    wiring: impl FnOnce(
        &Arc<RecordStorage>,
        &Arc<LocalConversationStore>,
    ) -> crate::application::ConversationWiring,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    fixture_with_agents_and_wiring(
        root,
        agents,
        environment,
        crate::conversation_test_support::access_policy(),
        ProviderSessionErasers::default(),
        Arc::new(AcceptingCreationAudit),
        |storage| storage,
        wiring,
    )
}

#[allow(clippy::too_many_arguments)]
fn fixture_with_agents_and_wiring(
    root: &Path,
    agents: crate::application::ConversationAgents,
    environment: crate::application::Environments,
    policy: Arc<dyn ConversationAccessPolicyEvaluator>,
    provider_sessions: ProviderSessionErasers,
    creation_audit: Arc<dyn crate::application::ConversationCreationAudit>,
    sessions: impl FnOnce(Arc<RecordStorage>) -> Arc<dyn SessionStorage>,
    wiring: impl FnOnce(
        &Arc<RecordStorage>,
        &Arc<LocalConversationStore>,
    ) -> crate::application::ConversationWiring,
) -> (
    ConversationService,
    Arc<RecordStorage>,
    Arc<LocalConversationStore>,
) {
    nessa_local_storage::create_directory(root).unwrap();
    let storage = Arc::new(RecordStorage::new(root.join("records")).unwrap());
    let metadata = Arc::new(
        LocalConversationStore::open(&root.join("metadata.sqlite3"))
            .unwrap()
            .with_access_policy(crate::conversation_test_support::access_policy()),
    );
    let mut wiring = wiring(&storage, &metadata);
    if wiring.commands.is_none() {
        wiring.commands = Some(storage.clone());
    }
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: policy,
            agents,
            storage: sessions(storage.clone()),
            metadata: metadata.clone(),
            mode_audit: Arc::new(AcceptingModeAudit),
            creation_audit,
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: metadata.clone(),
            listing: metadata.clone(),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions,
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
            clock: Arc::new(TestClock),
            environment,
        },
        ConversationLimits::default(),
        None,
        {
            if wiring.chat_parts.is_none() {
                wiring.chat_parts = Some(crate::application::ChatPartsWiring::disabled());
            }
            wiring
        },
    )
    .unwrap();
    (service, storage, metadata)
}
async fn retire(
    service: ConversationService,
    storage: Arc<RecordStorage>,
    metadata: Arc<LocalConversationStore>,
) {
    service.shutdown().await.unwrap();
    drop(service);
    storage.shutdown().await.unwrap();
    drop(storage);
    drop(metadata);
}
fn command_rows(root: &Path) -> i64 {
    let path = root.join("records/records.sqlite3");
    if !path.exists() {
        return 0;
    }
    let db = nessa_data::local::rusqlite::Connection::open(path).unwrap();
    db.busy_timeout(Duration::from_secs(5)).unwrap();
    db.query_row(
        "SELECT COUNT(*) FROM event_records WHERE schema_id = 'nessa.command'",
        [],
        |row| row.get(0),
    )
    .unwrap()
}
async fn opened(
    service: &ConversationService,
    provider: &ProviderFactory,
    target: &ConversationId,
) {
    service
        .create(
            target.clone(),
            caller("create"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if provider.open_calls.load(Ordering::SeqCst) >= 1 {
                let live = service.resolve(target, &caller("create")).await.unwrap();
                if live.agent.state().phase() == Phase::Ready {
                    break;
                }
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}
async fn finish_turn(
    service: &ConversationService,
    provider: &ProviderFactory,
    target: &ConversationId,
    execution: &str,
) {
    send(service, target, execution, "finished").await;
    let turn =
        nessa_agent_domain::agent_execution::executions::ExecutionId::new(execution).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let started = provider
                .executions
                .lock()
                .unwrap()
                .iter()
                .any(|id| id == execution);
            if started {
                let live = service.resolve(target, &caller("create")).await.unwrap();
                let settled = live
                    .agent
                    .session()
                    .snapshot()
                    .await
                    .and_then(|snapshot| {
                        snapshot
                            .invocations
                            .into_iter()
                            .find(|record| record.request.execution_id == turn)
                    })
                    .is_some_and(|record| {
                        matches!(
                            record.scheduling.last().map(|event| event.stage),
                            Some(InvocationStage::Settled | InvocationStage::Cancelled)
                        )
                    });
                if settled {
                    break;
                }
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the turn's scheduling did not settle");
}
async fn send(service: &ConversationService, target: &ConversationId, execution: &str, text: &str) {
    service
        .submit(
            target.clone(),
            caller(execution),
            execution.into(),
            message(text),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
}
const TURN_HOLD_HANG: Duration = Duration::from_secs(60);
async fn hold_turn(
    service: &ConversationService,
    provider: &ProviderFactory,
    target: &ConversationId,
    execution: &str,
) -> oneshot::Sender<()> {
    hold_message(service, provider, target, execution, message("active")).await
}
async fn hold_message(
    service: &ConversationService,
    provider: &ProviderFactory,
    target: &ConversationId,
    execution: &str,
    message: SubmittedMessage,
) -> oneshot::Sender<()> {
    let (release, gate) = oneshot::channel();
    *provider.execution_gate.lock().unwrap() = Some(gate);
    let started = provider.execution_started.notified();
    let pending = {
        let service = service.clone();
        let target = target.clone();
        let execution = execution.to_owned();
        tokio::spawn(async move {
            let by = caller(&execution);
            let queued = SubmissionMode::Queue;
            let sent = service.submit(target, by, execution, message, queued);
            sent.await.unwrap();
        })
    };
    if tokio::time::timeout(TURN_HOLD_HANG, started).await.is_err() {
        panic!(
            "held turn had not started after {TURN_HOLD_HANG:?}; submit finished={} executions={:?}",
            pending.is_finished(),
            provider.executions.lock().unwrap()
        );
    }
    match tokio::time::timeout(TURN_HOLD_HANG, pending).await {
        Ok(joined) => joined.expect("held turn submit panicked"),
        Err(_) => panic!(
            "held turn submit had not finished after {TURN_HOLD_HANG:?}; executions={:?}",
            provider.executions.lock().unwrap()
        ),
    }
    release
}
async fn tombstone(metadata: &LocalConversationStore, target: &ConversationId) {
    metadata
        .record_deletion(
            target,
            ConversationDeletion::new(
                OrganizationId::new("org").unwrap(),
                PrincipalId::new("person").unwrap(),
                "panel".into(),
                "delete".into(),
                1_700_000_000_200,
            )
            .unwrap(),
        )
        .await
        .unwrap();
}

struct DeletedAsItIsTaken {
    metadata: Arc<LocalConversationStore>,
    target: ConversationId,
}

impl nessa_agent_ports::agent_execution::executions::AdmissionNotice for DeletedAsItIsTaken {
    fn admitted(&self) {
        std::thread::scope(|scope| {
            scope.spawn(|| {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap()
                    .block_on(tombstone(&self.metadata, &self.target))
            });
        });
    }
}

#[tokio::test]
async fn spec_sessarea_016_a_send_whose_chat_is_deleted_as_it_is_taken_may_have_happened() {
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&directory.path().join("data"), provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let sent = service
        .submit_command_for(
            storage.clone(),
            target.clone(),
            caller("send"),
            caller("send"),
            Initiation::owner(),
            false,
            "turn".into(),
            message("hello"),
            SubmissionMode::Queue,
            Some(Arc::new(DeletedAsItIsTaken { metadata, target })),
        )
        .await;
    assert!(matches!(
        sent.err().expect("the chat is gone"),
        MutationFailure::Target(ConversationError::AfterItBegan(cause))
            if matches!(*cause, ConversationError::Deleted)
    ));
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_sessarea_016_a_repeat_refused_by_a_deleted_chat_speaks_of_itself_only() {
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&directory.path().join("data"), provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let finish = hold_turn(&service, &provider, &target, "running").await;
    let send = |request: &'static str| {
        service.submit_command_for(
            storage.clone(),
            target.clone(),
            caller(request),
            caller(request),
            Initiation::owner(),
            false,
            request.into(),
            message("hello"),
            SubmissionMode::Queue,
            None,
        )
    };
    let stop = |request: &'static str| {
        service.stop_command(
            storage.clone(),
            target.clone(),
            caller(request),
            "sent".into(),
        )
    };
    send("sent").await.unwrap();
    stop("stopped").await.unwrap();
    tombstone(&metadata, &target).await;
    for command in ["sent", "never-sent"] {
        assert!(matches!(
            send(command).await,
            Err(MutationFailure::Target(ConversationError::Deleted))
        ));
    }
    for command in ["stopped", "never-stopped"] {
        assert!(matches!(
            stop(command).await,
            Err(MutationFailure::Target(ConversationError::Deleted))
        ));
    }
    let _ = finish.send(());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_sessarea_016_a_steer_that_fails_after_it_was_saved_may_have_happened() {
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    provider.native_steering.store(true, Ordering::SeqCst);
    provider.steers_find_no_agent.store(true, Ordering::SeqCst);
    let (service, storage, _metadata) = fixture(&directory.path().join("data"), provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let finish = hold_turn(&service, &provider, &target, "running").await;
    let steered = service
        .submit_command_for(
            storage.clone(),
            target.clone(),
            caller("steer"),
            caller("steer"),
            Initiation::owner(),
            false,
            "steer".into(),
            message("hello"),
            SubmissionMode::Steer,
            None,
        )
        .await;
    match steered.err().expect("the agent is gone") {
        MutationFailure::Target(error) => {
            assert!(matches!(&error, ConversationError::Send(send)
                if send.applied() == Applied::Unknown));
        }
        other => panic!("{other:?}"),
    }
    let _ = finish.send(());
    service.shutdown().await.unwrap();
}

#[tokio::test]
async fn two_peers_keep_separate_sends_and_stops_under_one_request_id() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let access = caller("same");
    let mut first = access.clone();
    first.principal_id = PrincipalId::new("gateway:one").unwrap();
    let mut second = access.clone();
    second.principal_id = PrincipalId::new("gateway:two").unwrap();
    service
        .submit_command_for(
            storage.clone(),
            target.clone(),
            access.clone(),
            first.clone(),
            Initiation::owner(),
            false,
            "turn-one".into(),
            message("from one"),
            SubmissionMode::Queue,
            None,
        )
        .await
        .unwrap();
    service
        .submit_command_for(
            storage.clone(),
            target.clone(),
            access.clone(),
            second.clone(),
            Initiation::owner(),
            false,
            "turn-two".into(),
            message("from two"),
            SubmissionMode::Queue,
            None,
        )
        .await
        .unwrap();
    let mut stop_one = caller("stop-same");
    stop_one.principal_id = first.principal_id.clone();
    let mut stop_two = caller("stop-same");
    stop_two.principal_id = second.principal_id;
    let stop_access = caller("stop-same");
    service
        .stop_command_as(
            storage.clone(),
            target.clone(),
            stop_access.clone(),
            stop_one,
            "turn-one".into(),
        )
        .await
        .unwrap();
    service
        .stop_command_as(
            storage.clone(),
            target,
            stop_access.clone(),
            stop_two,
            "turn-two".into(),
        )
        .await
        .unwrap();
    use nessa_agent_ports::agent_execution::commands::MutationOperation;
    let found = service.ordered_mutations(&stop_access).await.unwrap();
    let principals: Vec<_> = found
        .iter()
        .filter(|receipt| receipt.binding().operation() == MutationOperation::Stop)
        .map(|receipt| receipt.binding().actor().principal_id().to_owned())
        .collect();
    assert!(principals
        .iter()
        .any(|principal| principal == "gateway:one"));
    assert!(principals
        .iter()
        .any(|principal| principal == "gateway:two"));
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn submit_commits_the_attempt_before_enqueue() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let mode = service.inner.records.mode_changes().lock(&target).await;
    let task = {
        let service = service.clone();
        let storage = storage.clone();
        let target = target.clone();
        tokio::spawn(async move {
            service
                .submit_command(
                    storage,
                    target,
                    caller("submit"),
                    Initiation::owner(),
                    true,
                    "turn".into(),
                    message("hello"),
                    SubmissionMode::Queue,
                )
                .await
        })
    };
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if command_rows(&root) == 2 {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(provider.executions.lock().unwrap().is_empty());
    drop(mode);
    let receipt = task.await.unwrap().unwrap();
    assert_eq!(receipt.progress.stage(), MutationStage::Settled);
    assert_eq!(
        receipt.progress.outcome(),
        Some(MutationOutcome::Dispatched)
    );
    tokio::time::timeout(
        Duration::from_secs(5),
        provider.execution_started.notified(),
    )
    .await
    .unwrap();
    assert_eq!(provider.executions.lock().unwrap().as_slice(), ["turn"]);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    retire(service, storage, metadata).await;
}

struct HoldFirstOpen {
    storage: Arc<RecordStorage>,
    held: AtomicBool,
    opening: Arc<tokio::sync::Notify>,
    release: Arc<tokio::sync::Notify>,
}
impl nessa_agent_ports::agent_execution::commands::CreationStorage for HoldFirstOpen {
    fn open_creation(
        &self,
        principal: String,
        request: String,
        create: bool,
    ) -> nessa_agent_ports::agent_execution::commands::CreationFuture<
        '_,
        Option<Arc<dyn nessa_agent_ports::agent_execution::commands::CreationStorageLease>>,
    > {
        Box::pin(async move {
            if !self.held.swap(true, Ordering::SeqCst) {
                self.opening.notify_one();
                self.release.notified().await;
            }
            self.storage.open_creation(principal, request, create).await
        })
    }
}

#[tokio::test]
async fn a_submit_admitted_before_retirement_does_not_hold_it_back() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let opening = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let held = Arc::new(HoldFirstOpen {
        storage: storage.clone(),
        held: AtomicBool::new(false),
        opening: opening.clone(),
        release: release.clone(),
    });
    let task = {
        let service = service.clone();
        let target = target.clone();
        tokio::spawn(async move {
            service
                .submit_command(
                    held,
                    target,
                    caller("submit"),
                    Initiation::owner(),
                    true,
                    "turn".into(),
                    message("hello"),
                    SubmissionMode::Queue,
                )
                .await
        })
    };
    tokio::time::timeout(Duration::from_secs(5), opening.notified())
        .await
        .unwrap();
    let shutdown = {
        let service = service.clone();
        tokio::spawn(async move { service.shutdown().await })
    };
    tokio::time::timeout(Duration::from_secs(5), async {
        while service.inner.retirement.get().is_none() || service.inner.admission.try_read().is_ok()
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    release.notify_one();
    tokio::time::timeout(Duration::from_secs(5), shutdown)
        .await
        .expect("retirement is not held back by a submit it already admitted")
        .unwrap()
        .unwrap();
    match task.await.unwrap() {
        Err(MutationFailure::Target(ConversationError::Unavailable)) => {}
        Err(other) => panic!("refused with {other:?}"),
        Ok(submitted) => panic!("dispatched: {:?}", submitted.progress.outcome()),
    }
    drop(service);
    storage.shutdown().await.unwrap();
    drop(storage);
    drop(metadata);
}

#[tokio::test]
async fn a_settled_submit_reopens_without_enqueueing_again() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let original = service
        .submit_command(
            storage.clone(),
            target.clone(),
            caller("submit"),
            Initiation::owner(),
            true,
            "turn".into(),
            message("hello"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(
        original.progress.outcome(),
        Some(MutationOutcome::Dispatched)
    );
    let rows = command_rows(&root);
    retire(service, storage, metadata).await;
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let retry = service
        .submit_command(
            storage.clone(),
            target.clone(),
            caller("submit"),
            Initiation::owner(),
            true,
            "turn".into(),
            message("hello"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(retry.progress, original.progress);
    assert!(provider.executions.lock().unwrap().is_empty());
    assert_eq!(command_rows(&root), rows);
    let looked = service
        .lookup_command(
            storage.clone(),
            target.clone(),
            caller("submit"),
            submit_lookup_binding(
                &target,
                &caller("submit"),
                "turn",
                &message("hello"),
                SubmissionMode::Queue,
            )
            .unwrap(),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(looked, original.progress);
    assert_eq!(command_rows(&root), rows);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn a_submit_identity_conflicts_with_changed_bytes_or_a_creation_request() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    service
        .create_command(
            storage.clone(),
            target.clone(),
            caller("shared"),
            RequestedConversation::default(),
        )
        .await
        .unwrap();
    assert!(matches!(
        service
            .submit_command(
                storage.clone(),
                target.clone(),
                caller("shared"),
                Initiation::owner(),
                true,
                "turn".into(),
                message("hello"),
                SubmissionMode::Queue,
            )
            .await,
        Err(MutationFailure::Conflict)
    ));
    assert!(provider.executions.lock().unwrap().is_empty());
    let other = id();
    opened(&service, &provider, &other).await;
    service
        .submit_command(
            storage.clone(),
            other.clone(),
            caller("submit"),
            Initiation::owner(),
            true,
            "turn".into(),
            message("hello"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    tokio::time::timeout(
        Duration::from_secs(5),
        provider.execution_started.notified(),
    )
    .await
    .unwrap();
    let queued = provider.executions.lock().unwrap().len();
    assert!(matches!(
        service
            .submit_command(
                storage.clone(),
                other.clone(),
                caller("submit"),
                Initiation::owner(),
                true,
                "turn".into(),
                message("different"),
                SubmissionMode::Queue,
            )
            .await,
        Err(MutationFailure::Conflict)
    ));
    let asking = |artifact: &str| SubmittedMessage {
        artifact: Some(crate::application::SubmittedArtifact {
            artifact: artifact.into(),
            version: 1,
            quote: None,
            comment: None,
        }),
        ..message("hello")
    };
    for asked in [asking(&"a".repeat(32)), asking(&"b".repeat(32))] {
        assert!(matches!(
            service
                .submit_command(
                    storage.clone(),
                    other.clone(),
                    caller("submit"),
                    Initiation::owner(),
                    true,
                    "turn".into(),
                    asked,
                    SubmissionMode::Queue,
                )
                .await,
            Err(MutationFailure::Conflict)
        ));
    }
    assert!(matches!(
        service
            .submit_command(
                storage.clone(),
                id(),
                caller("submit"),
                Initiation::owner(),
                true,
                "other-turn".into(),
                message("hello"),
                SubmissionMode::Queue,
            )
            .await,
        Err(MutationFailure::Conflict)
    ));
    assert!(matches!(
        service
            .submit_command(
                storage.clone(),
                other.clone(),
                caller_on("submit", "phone"),
                Initiation::owner(),
                true,
                "turn".into(),
                message("hello"),
                SubmissionMode::Queue,
            )
            .await,
        Err(MutationFailure::Conflict)
    ));
    assert!(matches!(
        service
            .create_command(
                storage.clone(),
                other,
                caller("submit"),
                RequestedConversation::default(),
            )
            .await,
        Err(CreationFailure::Conflict)
    ));
    assert_eq!(provider.executions.lock().unwrap().len(), queued);
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 2);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn a_changed_image_type_or_size_conflicts_with_the_saved_submit() {
    let directory = tempfile::tempdir().unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&directory.path().join("data"), provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let _ = service
        .submit_command(
            storage.clone(),
            target.clone(),
            caller("picture"),
            Initiation::owner(),
            true,
            "turn".into(),
            image_message("image/png", 4),
            SubmissionMode::Queue,
        )
        .await;
    for changed in [
        image_message("image/jpeg", 4),
        image_message("image/png", 5),
    ] {
        match service
            .submit_command(
                storage.clone(),
                target.clone(),
                caller("picture"),
                Initiation::owner(),
                true,
                "turn".into(),
                changed,
                SubmissionMode::Queue,
            )
            .await
        {
            Err(MutationFailure::Conflict) => {}
            Err(MutationFailure::Interrupted(_)) => panic!("changed image bytes were interrupted"),
            Err(MutationFailure::Target(error)) => panic!("changed image bytes target {error}"),
            Err(MutationFailure::Storage(_)) => panic!("changed image bytes storage"),
            Err(MutationFailure::TaskFault(_)) => panic!("changed image bytes fault"),
            Ok(_) => panic!("changed image bytes enqueued"),
        }
    }
    retire(service, storage, metadata).await;
}

#[test]
#[ignore = "invoked only by the submit crash parent"]
fn submit_crash_child() {
    let root = PathBuf::from(std::env::var_os("NESSA_MUTATION_ROOT").unwrap());
    let target = std::env::var("NESSA_MUTATION_TARGET").unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let provider = Arc::new(ProviderFactory::default());
        let (service, storage, _metadata) = fixture(&root, provider.clone());
        let target = ConversationId::new(&target).unwrap();
        opened(&service, &provider, &target).await;
        let _mode = service.inner.records.mode_changes().lock(&target).await;
        let storage_for_submit = storage.clone();
        let service_for_submit = service.clone();
        let target_for_submit = target.clone();
        tokio::spawn(async move {
            let _ = service_for_submit
                .submit_command(
                    storage_for_submit,
                    target_for_submit,
                    caller("submit"),
                    Initiation::owner(),
                    true,
                    "turn".into(),
                    message("hello"),
                    SubmissionMode::Queue,
                )
                .await;
        });
        tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if command_rows(&root) == 2 {
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        assert!(provider.executions.lock().unwrap().is_empty());
        let marker = root.join("submit-attempted.pending");
        std::fs::write(&marker, b"1").unwrap();
        std::fs::rename(marker, root.join("submit-attempted")).unwrap();
        std::future::pending::<()>().await;
    });
}

#[tokio::test]
async fn an_interrupted_submit_does_not_enqueue_again() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let target = id();
    let log = directory.path().join("submit-crash.log");
    let output = std::fs::File::create(&log).unwrap();
    let mut child = ChildOwner(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "application::service::sending::mutation::tests::submit_crash_child",
                "--ignored",
                "--nocapture",
            ])
            .env("NESSA_MUTATION_ROOT", &root)
            .env("NESSA_MUTATION_TARGET", target.to_string())
            .stdout(Stdio::from(output.try_clone().unwrap()))
            .stderr(Stdio::from(output))
            .spawn()
            .unwrap(),
    );
    wait_marker(&root, "submit-attempted", &mut child, &log).await;
    child.0.kill().unwrap();
    assert!(!child.0.wait().unwrap().success());
    drop(child);
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let saved = storage
        .open_existing(conversation_session(&target))
        .await
        .unwrap()
        .unwrap();
    let snapshot = SessionSnapshot::load_saved(saved.as_ref(), &conversation_session(&target))
        .await
        .unwrap()
        .unwrap();
    assert!(snapshot
        .invocations
        .iter()
        .all(|record| record.request.execution_id.as_str() != "turn"));
    drop(saved);
    assert!(matches!(
        service
            .submit_command(
                storage.clone(),
                target.clone(),
                caller("submit"),
                Initiation::owner(),
                true,
                "turn".into(),
                message("hello"),
                SubmissionMode::Queue,
            )
            .await,
        Err(MutationFailure::Interrupted(_))
    ));
    assert!(provider.executions.lock().unwrap().is_empty());
    assert_eq!(command_rows(&root), 2);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn deletion_refuses_submit_lookup_after_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    service
        .submit_command(
            storage.clone(),
            target.clone(),
            caller("submit"),
            Initiation::owner(),
            true,
            "turn".into(),
            message("hello"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    let rows = command_rows(&root);
    tombstone(&metadata, &target).await;
    retire(service, storage, metadata).await;
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let binding = submit_lookup_binding(
        &target,
        &caller("submit"),
        "turn",
        &message("hello"),
        SubmissionMode::Queue,
    )
    .unwrap();
    assert!(matches!(
        service
            .lookup_command(storage.clone(), target.clone(), caller("submit"), binding)
            .await,
        Err(MutationFailure::Target(ConversationError::Deleted))
    ));
    assert!(matches!(
        service
            .submit_command(
                storage.clone(),
                target,
                caller("submit"),
                Initiation::owner(),
                true,
                "turn".into(),
                message("hello"),
                SubmissionMode::Queue,
            )
            .await,
        Err(MutationFailure::Target(ConversationError::Deleted))
    ));
    assert!(provider.executions.lock().unwrap().is_empty());
    assert_eq!(command_rows(&root), rows);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn a_command_the_policy_cannot_decide_is_refused_before_any_stage() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let policy = Arc::new(ObservedPolicy::default());
    let (service, storage, metadata) = fixture_admitted_by(
        &root,
        provider.clone(),
        crate::infrastructure::in_process_environment().into(),
        policy.clone(),
    );
    let target = id();
    opened(&service, &provider, &target).await;
    let rows = command_rows(&root);
    policy.undecide();
    assert!(matches!(
        service
            .submit_command(
                storage.clone(),
                target.clone(),
                caller("submit"),
                Initiation::owner(),
                true,
                "turn".into(),
                message("hello"),
                SubmissionMode::Queue,
            )
            .await,
        Err(MutationFailure::Target(ConversationError::Metadata))
    ));
    assert!(matches!(
        service
            .stop_command(storage.clone(), target, caller("stop"), "turn".into())
            .await,
        Err(MutationFailure::Target(ConversationError::Metadata))
    ));
    assert!(provider.executions.lock().unwrap().is_empty());
    assert_eq!(command_rows(&root), rows);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn stop_withdraws_only_the_named_queued_turn() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let release = hold_turn(&service, &provider, &target, "active").await;
    send(&service, &target, "queued", "later").await;
    let live = service.resolve(&target, &caller("create")).await.unwrap();
    assert!(live
        .agent
        .queue()
        .list()
        .await
        .iter()
        .any(|queued| queued.as_str() == "queued"));
    let receipt = service
        .stop_command(
            storage.clone(),
            target.clone(),
            caller("stop"),
            "queued".into(),
        )
        .await
        .unwrap();
    assert_eq!(receipt.outcome(), Some(MutationOutcome::Withdrawn));
    assert!(live
        .agent
        .queue()
        .list()
        .await
        .iter()
        .all(|queued| queued.as_str() != "queued"));
    assert_eq!(
        live.agent.state().running().map(|id| id.as_str()),
        Some("active")
    );
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    drop(release);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn stop_cancels_the_active_turn_without_closing_the_attachment() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let release_execution = hold_turn(&service, &provider, &target, "active").await;
    let (release_cancel, gate) = oneshot::channel();
    *provider.cancel_gate.lock().unwrap() = Some(gate);
    let task = {
        let service = service.clone();
        let storage = storage.clone();
        let target = target.clone();
        tokio::spawn(async move {
            service
                .stop_command(storage, target, caller("stop"), "active".into())
                .await
        })
    };
    tokio::time::timeout(Duration::from_secs(5), provider.cancel_started.notified())
        .await
        .unwrap();
    assert_eq!(command_rows(&root), 2);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.cancel_turns.lock().unwrap().as_slice(), ["active"]);
    release_cancel.send(()).unwrap();
    let receipt = task.await.unwrap().unwrap();
    assert_eq!(receipt.stage(), MutationStage::Settled);
    assert_eq!(receipt.outcome(), Some(MutationOutcome::Cancelled));
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 1);
    drop(release_execution);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn a_settled_stop_reopens_without_cancelling_again() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let release = hold_turn(&service, &provider, &target, "active").await;
    let original = service
        .stop_command(
            storage.clone(),
            target.clone(),
            caller("stop"),
            "active".into(),
        )
        .await
        .unwrap();
    assert_eq!(original.outcome(), Some(MutationOutcome::Cancelled));
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 1);
    let rows = command_rows(&root);
    drop(release);
    retire(service, storage, metadata).await;
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let retry = service
        .stop_command(
            storage.clone(),
            target.clone(),
            caller("stop"),
            "active".into(),
        )
        .await
        .unwrap();
    assert_eq!(retry, original);
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    assert_eq!(command_rows(&root), rows);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn a_stop_identity_conflicts_before_any_effect() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let release = hold_turn(&service, &provider, &target, "active").await;
    send(&service, &target, "queued", "later").await;
    service
        .stop_command(
            storage.clone(),
            target.clone(),
            caller("stop"),
            "queued".into(),
        )
        .await
        .unwrap();
    assert!(matches!(
        service
            .stop_command(
                storage.clone(),
                target.clone(),
                caller("stop"),
                "active".into(),
            )
            .await,
        Err(MutationFailure::Conflict)
    ));
    assert!(matches!(
        service
            .stop_command(storage.clone(), id(), caller("stop"), "queued".into(),)
            .await,
        Err(MutationFailure::Conflict)
    ));
    assert!(matches!(
        service
            .stop_command(
                storage.clone(),
                target.clone(),
                caller_on("stop", "phone"),
                "queued".into(),
            )
            .await,
        Err(MutationFailure::Conflict)
    ));
    assert!(matches!(
        service
            .create_command(
                storage.clone(),
                target,
                caller("stop"),
                RequestedConversation::default(),
            )
            .await,
        Err(CreationFailure::Conflict)
    ));
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    drop(release);
    retire(service, storage, metadata).await;
}

#[test]
#[ignore = "invoked only by the stop crash parent"]
fn stop_crash_child() {
    let root = PathBuf::from(std::env::var_os("NESSA_MUTATION_ROOT").unwrap());
    let target = std::env::var("NESSA_MUTATION_TARGET").unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let provider = Arc::new(ProviderFactory::default());
        provider.turn_cancel.store(true, Ordering::SeqCst);
        let (release_cancel, gate) = oneshot::channel();
        *provider.cancel_gate.lock().unwrap() = Some(gate);
        let (service, storage, _metadata) = fixture(&root, provider.clone());
        let target = ConversationId::new(&target).unwrap();
        opened(&service, &provider, &target).await;
        let _release_execution = hold_turn(&service, &provider, &target, "active").await;
        tokio::spawn({
            let service = service.clone();
            let storage = storage.clone();
            let target = target.clone();
            async move {
                let _ = service
                    .stop_command(storage, target, caller("stop"), "active".into())
                    .await;
            }
        });
        tokio::time::timeout(Duration::from_secs(5), provider.cancel_started.notified())
            .await
            .unwrap();
        assert_eq!(command_rows(&root), 2);
        let marker = root.join("stop-attempted.pending");
        std::fs::write(&marker, b"1").unwrap();
        std::fs::rename(marker, root.join("stop-attempted")).unwrap();
        let _held_cancel = release_cancel;
        std::future::pending::<()>().await;
    });
}

#[tokio::test]
async fn an_interrupted_stop_does_not_cancel_again() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let target = id();
    let log = directory.path().join("stop-crash.log");
    let output = std::fs::File::create(&log).unwrap();
    let mut child = ChildOwner(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "application::service::sending::mutation::tests::stop_crash_child",
                "--ignored",
                "--nocapture",
            ])
            .env("NESSA_MUTATION_ROOT", &root)
            .env("NESSA_MUTATION_TARGET", target.to_string())
            .stdout(Stdio::from(output.try_clone().unwrap()))
            .stderr(Stdio::from(output))
            .spawn()
            .unwrap(),
    );
    wait_marker(&root, "stop-attempted", &mut child, &log).await;
    child.0.kill().unwrap();
    assert!(!child.0.wait().unwrap().success());
    drop(child);
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    assert!(matches!(
        service
            .stop_command(storage.clone(), target, caller("stop"), "active".into())
            .await,
        Err(MutationFailure::Interrupted(_))
    ));
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    assert_eq!(command_rows(&root), 2);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn stop_of_a_finished_turn_sends_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    finish_turn(&service, &provider, &target, "done").await;
    let receipt = service
        .stop_command(storage.clone(), target, caller("stop"), "done".into())
        .await
        .unwrap();
    assert_eq!(receipt.stage(), MutationStage::Settled);
    assert_eq!(receipt.outcome(), Some(MutationOutcome::AlreadyFinal));
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    assert_eq!(command_rows(&root), 2);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn stop_refuses_an_unsupported_active_turn_before_attempting() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let release = hold_turn(&service, &provider, &target, "active").await;
    assert!(matches!(
        service
            .stop_command(
                storage.clone(),
                target.clone(),
                caller("stop"),
                "active".into(),
            )
            .await,
        Err(MutationFailure::Target(ConversationError::Stop(
            StopError::Unsupported
        )))
    ));
    assert_eq!(command_rows(&root), 1);
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let receipt = service
        .stop_command(storage.clone(), target, caller("stop"), "active".into())
        .await
        .unwrap();
    assert_eq!(receipt.outcome(), Some(MutationOutcome::Cancelled));
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 1);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    drop(release);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn deletion_refuses_stop_lookup_and_retry_after_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    finish_turn(&service, &provider, &target, "done").await;
    let original = service
        .stop_command(
            storage.clone(),
            target.clone(),
            caller("stop"),
            "done".into(),
        )
        .await
        .unwrap();
    assert_eq!(original.outcome(), Some(MutationOutcome::AlreadyFinal));
    let rows = command_rows(&root);
    tombstone(&metadata, &target).await;
    retire(service, storage, metadata).await;
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let binding = stop_lookup_binding(&target, &caller("stop"), "done").unwrap();
    assert!(matches!(
        service
            .lookup_command(storage.clone(), target.clone(), caller("stop"), binding)
            .await,
        Err(MutationFailure::Target(ConversationError::Deleted))
    ));
    assert!(matches!(
        service
            .stop_command(storage.clone(), target, caller("stop"), "done".into())
            .await,
        Err(MutationFailure::Target(ConversationError::Deleted))
    ));
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    assert_eq!(command_rows(&root), rows);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn read_only_stop_lookup_writes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    let binding = stop_lookup_binding(&target, &caller("stop"), "done").unwrap();
    assert!(matches!(
        service
            .lookup_command(
                storage.clone(),
                target.clone(),
                caller("stop"),
                binding.clone(),
            )
            .await,
        Err(MutationFailure::Target(ConversationError::NotFound))
    ));
    assert_eq!(command_rows(&root), 0);
    opened(&service, &provider, &target).await;
    assert!(service
        .lookup_command(
            storage.clone(),
            target.clone(),
            caller("stop"),
            binding.clone(),
        )
        .await
        .unwrap()
        .is_none());
    assert_eq!(command_rows(&root), 0);
    finish_turn(&service, &provider, &target, "done").await;
    let receipt = service
        .stop_command(
            storage.clone(),
            target.clone(),
            caller("stop"),
            "done".into(),
        )
        .await
        .unwrap();
    let rows = command_rows(&root);
    let looked = service
        .lookup_command(storage.clone(), target, caller("stop"), binding)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(looked, receipt);
    assert_eq!(command_rows(&root), rows);
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 0);
    assert_eq!(provider.close_calls.load(Ordering::SeqCst), 0);
    retire(service, storage, metadata).await;
}

struct ChildOwner(Child);
impl Drop for ChildOwner {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
async fn wait_marker(root: &Path, name: &str, child: &mut ChildOwner, log: &Path) {
    tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            match std::fs::read(root.join(name)) {
                Ok(bytes) => {
                    assert_eq!(bytes, b"1");
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => panic!("cannot observe {name}: {error}"),
            }
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "crash fixture exited before {name}: {}",
                std::fs::read_to_string(log).unwrap_or_default()
            );
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_conversation_placed_elsewhere_by_an_earlier_build_is_refused_never_run_here() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    nessa_local_storage::create_directory(&root).unwrap();
    let places = || {
        crate::application::Environments::new(
            crate::infrastructure::in_process_environment(),
            Arc::new(crate::infrastructure::FilePlaces::new(&root)),
        )
    };
    let source = id();
    {
        let provider = Arc::new(ProviderFactory::default());
        let (service, storage, metadata) = fixture_in(&root, provider.clone(), places());
        opened(&service, &provider, &source).await;
        retire(service, storage, metadata).await;
    }
    {
        use std::io::Write;
        let folder = root.join("places");
        nessa_local_storage::create_directory(&folder).unwrap();
        let mut record = nessa_local_storage::PrivateTempFile::new_in(&folder).unwrap();
        record
            .as_file_mut()
            .write_all(br#"{"schemaVersion":1,"placed":"devbox"}"#)
            .unwrap();
        record
            .persist(&folder.join(format!("{source}.json")))
            .unwrap();
    }
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture_in(&root, provider.clone(), places());
    assert!(service.read(source.clone(), caller("read")).await.is_ok());
    let sent = service
        .submit_command(
            storage.clone(),
            source.clone(),
            caller("submit"),
            Initiation::owner(),
            true,
            "turn".into(),
            message("hello"),
            SubmissionMode::Queue,
        )
        .await;
    assert!(
        matches!(
            sent,
            Err(MutationFailure::Target(
                ConversationError::EnvironmentNotConfigured
            ))
        ),
        "a message to it is refused"
    );
    let forked = service
        .fork(
            storage.clone() as Arc<dyn CreationStorage>,
            id(),
            caller("fork"),
            source.clone(),
            None,
            false,
        )
        .await;
    assert!(
        format!("{forked:?}").contains("EnvironmentNotConfigured"),
        "{forked:?}"
    );
    let terminal = service
        .terminal_place(
            &caller("terminal"),
            &crate::application::TerminalOrigin::Conversation(source.clone()),
        )
        .await;
    assert!(
        matches!(terminal, Err(ConversationError::EnvironmentNotConfigured)),
        "{terminal:?}"
    );
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), 0);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn an_owner_turn_offers_remember_only_when_the_membership_may() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let rules = Arc::new(RecordingRules::default());
    let (service, storage, metadata) = fixture_with_wiring(
        &root,
        provider.clone(),
        crate::application::ConversationWiring {
            permission_rules: Some(rules.clone()),
            ..Default::default()
        },
    );
    let target = id();
    let conversation = target.to_string();
    opened(&service, &provider, &target).await;
    service
        .submit_command(
            storage.clone(),
            target.clone(),
            caller("submit"),
            Initiation::owner(),
            false,
            "hidden".into(),
            message("hello"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert!(!rules.offers_remember(&conversation, &ExecutionId::new("hidden").unwrap()));
    service
        .submit_command(
            storage.clone(),
            target,
            caller("again"),
            Initiation::owner(),
            true,
            "offered".into(),
            message("again"),
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert!(rules.offers_remember(&conversation, &ExecutionId::new("offered").unwrap()));
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn spec_owncall_003_only_a_message_the_owner_sent_starts_an_attended_turn() {
    use crate::application::service::{sending::submit::turn_standing, Writer};
    use nessa_agent_domain::agent_execution::{
        executions::{AgentSource, GrantInitiator, SharedInitiator},
        prompts::McpAppSource,
        tools::{McpTool, ToolCallId},
    };
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let rules = Arc::new(RecordingRules::default());
    let (service, storage, metadata) = fixture_with_wiring(
        &root,
        provider.clone(),
        crate::application::ConversationWiring {
            permission_rules: Some(rules.clone()),
            ..Default::default()
        },
    );
    let target = id();
    let conversation = target.to_string();
    opened(&service, &provider, &target).await;
    let from = |surface: &str| crate::application::ConversationCaller {
        surface_id: surface.to_owned(),
        ..caller("send")
    };
    let desk = caller("send").surface_id;
    let cases = [
        (
            "person",
            desk.as_str(),
            Initiation::owner(),
            true,
            TurnStanding::OwnerPresent,
        ),
        (
            "no-rules",
            desk.as_str(),
            Initiation::owner(),
            false,
            TurnStanding::Other,
        ),
        (
            "schedule",
            "workflow:w1",
            Initiation::owner(),
            true,
            TurnStanding::OwnerAway,
        ),
        (
            "event",
            "event:mail",
            Initiation::owner(),
            true,
            TurnStanding::OwnerAway,
        ),
        (
            "helper",
            "decision-helper",
            Initiation::owner(),
            true,
            TurnStanding::OwnerAway,
        ),
        (
            "pick",
            "auto-pick",
            Initiation::owner(),
            true,
            TurnStanding::OwnerAway,
        ),
        (
            "issues",
            "nessa-issues",
            Initiation::owner(),
            true,
            TurnStanding::OwnerAway,
        ),
    ];
    for (turn, surface, initiation, offers, standing) in cases {
        service
            .submit_as(
                target.clone(),
                from(surface),
                turn.into(),
                message(turn),
                SubmissionMode::Queue,
                Writer::Person(initiation, offers),
            )
            .await
            .map_err(|error| error.into_error())
            .unwrap();
        assert_eq!(
            rules.standing(&conversation, turn),
            Some(standing),
            "{turn}"
        );
    }
    let app = Writer::App {
        sender: McpAppSource::new(
            ExecutionId::new("person").unwrap(),
            ToolCallId::new("tool").unwrap(),
            McpTool::new("notes", "open").unwrap(),
        )
        .unwrap(),
        apps: service.apps_of(&target),
        epoch: 0,
        mount: crate::application::McpAppRef {
            execution_id: "person".into(),
            tool_id: "tool".into(),
            instance_id: "instance".into(),
        },
    };
    let source = AgentSource::new(conversation.clone(), ExecutionId::new("person").unwrap());
    let agent = Writer::Agent(source.unwrap());
    let grant = Initiation::grant(GrantInitiator::new("phone", 1).unwrap());
    let shared = Initiation::shared(SharedInitiator::new("kai").unwrap());
    let others = [
        ("app", app, Initiation::owner(), TurnStanding::OwnerAway),
        (
            "pressed",
            Writer::Pressed(Initiation::owner(), true),
            Initiation::owner(),
            TurnStanding::OwnerPresent,
        ),
        (
            "pressed-no-rules",
            Writer::Pressed(Initiation::owner(), false),
            Initiation::owner(),
            TurnStanding::Other,
        ),
        (
            "pressed-grant",
            Writer::Pressed(grant.clone(), true),
            grant.clone(),
            TurnStanding::Other,
        ),
        ("agent", agent, Initiation::owner(), TurnStanding::Other),
        (
            "grant",
            Writer::Person(grant.clone(), true),
            grant,
            TurnStanding::Other,
        ),
        (
            "shared",
            Writer::Person(shared.clone(), true),
            shared,
            TurnStanding::Other,
        ),
    ];
    for (turn, writer, initiation, standing) in others {
        let origin = service
            .submission_origin(
                &target,
                turn,
                &writer.sender(),
                &desk,
                initiation.initiator(),
            )
            .await
            .unwrap();
        assert_eq!(
            turn_standing(&writer, &initiation, Some(&origin)),
            standing,
            "{turn}"
        );
    }
    let live = service.live(&target).await.unwrap();
    let kai = Initiation::shared(SharedInitiator::new("kai").unwrap());
    let _shared = live
        .agent
        .acting_as(from(&desk).actor().unwrap().into())
        .send(
            NewTurn::new("kai-turn")
                .id("kai-turn")
                .host(HostTurn::new(kai)),
        )
        .await
        .unwrap();
    for (turn, standing) in [
        ("schedule", TurnStanding::OwnerAway),
        ("kai-turn", TurnStanding::Other),
    ] {
        let armed = rules.armed.lock().unwrap().len();
        let resent = service
            .submit_as(
                target.clone(),
                from(&desk),
                turn.into(),
                message(turn),
                SubmissionMode::Queue,
                Writer::Person(Initiation::owner(), true),
            )
            .await
            .map_err(|error| error.into_error());
        assert!(
            matches!(resent, Err(ConversationError::IdTaken)),
            "{resent:?}"
        );
        assert!(rules.armed.lock().unwrap().len() > armed);
        assert_eq!(
            rules.standing(&conversation, turn),
            Some(standing),
            "sending a saved message again keeps who first sent it"
        );
    }
    retire(service, storage, metadata).await;
}

#[derive(Default)]
struct RecordingRules {
    armed: std::sync::Mutex<Vec<(String, String, TurnStanding)>>,
}

impl RecordingRules {
    fn standing(&self, conversation: &str, execution: &str) -> Option<TurnStanding> {
        self.armed
            .lock()
            .unwrap()
            .iter()
            .rfind(|(armed, id, _)| armed == conversation && id == execution)
            .map(|(_, _, standing)| *standing)
    }
}

impl PermissionRules for RecordingRules {
    fn settle(
        &self,
        _: nessa_agent_ports::agent_execution::permissions::PermissionCaller,
        _: &str,
        _: &str,
        _: RuleSubject<'_>,
    ) -> Option<SettledRule> {
        None
    }
    fn offers_remember(&self, conversation_id: &str, execution: &ExecutionId) -> bool {
        self.armed
            .lock()
            .unwrap()
            .iter()
            .find(|(conversation, id, _)| {
                conversation == conversation_id && id == execution.as_str()
            })
            .is_some_and(|(_, _, standing)| standing.is_owner())
    }
    fn arm(&self, conversation_id: &str, execution: &ExecutionId, standing: TurnStanding) {
        self.armed.lock().unwrap().push((
            conversation_id.to_owned(),
            execution.as_str().to_owned(),
            standing,
        ));
    }
    fn remember(&self, _: RememberRequest<'_>) -> Result<SettledRule, RememberError> {
        Err(RememberError::Refused)
    }
}

#[path = "screen_use.rs"]
mod screen_use;
#[path = "stopped_source_report.rs"]
mod stopped_source_report_tests;
#[path = "window_control.rs"]
mod window_control;
#[tokio::test]
async fn active_execution_ignores_truncated_display_and_opens_no_provider() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("conversations");
    nessa_local_storage::create_directory(&root).unwrap();
    let provider = Arc::new(ProviderFactory::default());
    let (service, _, _) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    assert_eq!(
        service
            .active_execution(target.clone(), caller("peek"))
            .await
            .unwrap(),
        None
    );
    let release = hold_turn(&service, &provider, &target, "running-parent").await;
    let live = service.resolve(&target, &caller("read")).await.unwrap();
    {
        let mut projection = live.projection.lock().await;
        for index in 0..30 {
            projection.injected(&format!("steering-{index}"), "running-parent");
        }
        assert!(projection.view().earlier);
        assert!(!projection
            .view()
            .messages
            .iter()
            .any(|message| message.execution_id == "running-parent"));
    }
    let opens = provider.open_calls.load(Ordering::SeqCst);
    assert_eq!(
        service
            .active_execution(target.clone(), caller("peek"))
            .await
            .unwrap(),
        Some("running-parent".into())
    );
    assert_eq!(provider.open_calls.load(Ordering::SeqCst), opens);
    let mut foreign = caller("foreign");
    foreign.principal_id = PrincipalId::new("other").unwrap();
    assert!(service.active_execution(target, foreign).await.is_err());
    let _ = release.send(());
    service.shutdown().await.unwrap();
}

#[path = "parent_stop.rs"]
mod parent_stop;
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_that_meets_a_turn_leaving_the_queue_stops_it() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let began = Arc::new(tokio::sync::Notify::new());
    let (prepare, prepare_gate) = oneshot::channel();
    *provider.prepare_gate.lock().unwrap() = Some((began.clone(), prepare_gate));
    let (release, execution_gate) = oneshot::channel::<()>();
    *provider.execution_gate.lock().unwrap() = Some(execution_gate);
    let preparing = began.notified();
    send(&service, &target, "moving", "now").await;
    tokio::time::timeout(Duration::from_secs(5), preparing)
        .await
        .expect("the turn is being prepared");
    let live = service.resolve(&target, &caller("create")).await.unwrap();
    assert!(live
        .agent
        .queue()
        .list()
        .await
        .iter()
        .all(|queued| queued.as_str() != "moving"));
    let stopping = {
        let service = service.clone();
        let storage = storage.clone();
        let target = target.clone();
        tokio::spawn(async move {
            service
                .stop_command(storage, target, caller("stop"), "moving".into())
                .await
        })
    };
    tokio::time::sleep(Duration::from_millis(100)).await;
    prepare.send(()).unwrap();
    let receipt = tokio::time::timeout(Duration::from_secs(5), stopping)
        .await
        .unwrap()
        .unwrap();
    let outcome = receipt.as_ref().ok().and_then(|receipt| receipt.outcome());
    assert!(
        matches!(
            outcome,
            Some(MutationOutcome::Cancelled | MutationOutcome::AlreadyFinal)
        ),
        "{:?}",
        receipt.map(|receipt| receipt.outcome())
    );
    drop(release);
    drop(live);
    retire(service, storage, metadata).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_whose_cancel_meets_the_agent_ending_is_answered_by_the_turns_end() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let (release, execution_gate) = oneshot::channel::<()>();
    *provider.execution_gate.lock().unwrap() = Some(execution_gate);
    *provider.cancel_failure.lock().unwrap() = Some(AgentError::AttachmentAuthorizationStale);
    provider.cancel_failure_ends.store(true, Ordering::SeqCst);
    let started = provider.execution_started.notified();
    send(&service, &target, "ending", "now").await;
    tokio::time::timeout(Duration::from_secs(5), started)
        .await
        .expect("the turn runs");
    let cancelling = provider.cancel_started.notified();
    let stopping = {
        let service = service.clone();
        let storage = storage.clone();
        let target = target.clone();
        tokio::spawn(async move {
            service
                .stop_command(storage, target, caller("stop"), "ending".into())
                .await
        })
    };
    tokio::time::timeout(Duration::from_secs(5), cancelling)
        .await
        .expect("the cancel reaches the agent");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!stopping.is_finished(), "the stop waits for the turn's end");
    release.send(()).unwrap();
    let receipt = tokio::time::timeout(Duration::from_secs(5), stopping)
        .await
        .unwrap()
        .unwrap();
    let outcome = receipt.as_ref().ok().and_then(|receipt| receipt.outcome());
    assert!(
        matches!(outcome, Some(MutationOutcome::AlreadyFinal)),
        "{:?}",
        receipt.map(|receipt| receipt.outcome())
    );
    retire(service, storage, metadata).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_whose_cancel_meets_the_turn_not_yet_in_the_provider_stops_it() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let (release, execution_gate) = oneshot::channel::<()>();
    *provider.execution_gate.lock().unwrap() = Some(execution_gate);
    *provider.cancel_failure.lock().unwrap() =
        Some(AgentError::Unsupported("turn is not active".into()));
    let started = provider.execution_started.notified();
    send(&service, &target, "early", "now").await;
    tokio::time::timeout(Duration::from_secs(5), started)
        .await
        .expect("the turn runs");
    let receipt = tokio::time::timeout(
        Duration::from_secs(5),
        service.stop_command(
            storage.clone(),
            target.clone(),
            caller("stop"),
            "early".into(),
        ),
    )
    .await
    .unwrap();
    let outcome = receipt.as_ref().ok().and_then(|receipt| receipt.outcome());
    assert!(
        matches!(outcome, Some(MutationOutcome::Cancelled)),
        "{:?}",
        receipt.map(|receipt| receipt.outcome())
    );
    assert_eq!(provider.cancel_calls.load(Ordering::SeqCst), 2);
    drop(release);
    retire(service, storage, metadata).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_that_meets_a_close_is_answered_by_the_turns_end() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let release = hold_turn(&service, &provider, &target, "closing").await;
    let live = service.resolve(&target, &caller("create")).await.unwrap();
    let closing = {
        let service = service.clone();
        let target = target.clone();
        tokio::spawn(async move { service.close(target, caller("close")).await })
    };
    tokio::time::timeout(Duration::from_secs(5), async {
        while live.agent.state().phase() == Phase::Ready || live.agent.state().running().is_none() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await
    .expect("the close takes the attachment while the turn is listed running");
    let stopping = {
        let service = service.clone();
        let storage = storage.clone();
        let target = target.clone();
        tokio::spawn(async move {
            service
                .stop_command(storage, target, caller("stop"), "closing".into())
                .await
        })
    };
    tokio::time::sleep(Duration::from_millis(20)).await;
    drop(release);
    let receipt = tokio::time::timeout(Duration::from_secs(5), stopping)
        .await
        .unwrap()
        .unwrap();
    let outcome = receipt.as_ref().ok().and_then(|receipt| receipt.outcome());
    assert!(
        matches!(
            outcome,
            Some(MutationOutcome::Cancelled | MutationOutcome::AlreadyFinal)
        ) || matches!(
            receipt,
            Err(MutationFailure::Target(ConversationError::Closed))
        ),
        "{:?}",
        receipt.map(|receipt| receipt.outcome())
    );
    let _ = tokio::time::timeout(Duration::from_secs(5), closing).await;
    drop(live);
    retire(service, storage, metadata).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_stop_whose_cancel_meets_the_turn_ending_is_answered_by_its_end() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.turn_cancel.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let (release, execution_gate) = oneshot::channel::<()>();
    *provider.execution_gate.lock().unwrap() = Some(execution_gate);
    let (let_cancel, cancel_gate) = oneshot::channel::<()>();
    *provider.cancel_gate.lock().unwrap() = Some(cancel_gate);
    *provider.cancel_failure.lock().unwrap() = Some(AgentError::Closed);
    let started = provider.execution_started.notified();
    send(&service, &target, "ending", "now").await;
    tokio::time::timeout(Duration::from_secs(5), started)
        .await
        .expect("the turn runs");
    let cancelling = provider.cancel_started.notified();
    let stopping = {
        let service = service.clone();
        let storage = storage.clone();
        let target = target.clone();
        tokio::spawn(async move {
            service
                .stop_command(storage, target, caller("stop"), "ending".into())
                .await
        })
    };
    tokio::time::timeout(Duration::from_secs(5), cancelling)
        .await
        .expect("the cancel reaches the agent");
    release.send(()).unwrap();
    let live = service.resolve(&target, &caller("create")).await.unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while live.agent.state().running().is_some() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the turn ends");
    let_cancel.send(()).unwrap();
    let receipt = tokio::time::timeout(Duration::from_secs(5), stopping)
        .await
        .unwrap()
        .unwrap();
    let outcome = receipt.as_ref().ok().and_then(|receipt| receipt.outcome());
    assert!(
        matches!(
            outcome,
            Some(MutationOutcome::Cancelled | MutationOutcome::AlreadyFinal)
        ),
        "{:?}",
        receipt.map(|receipt| receipt.outcome())
    );
    drop(live);
    retire(service, storage, metadata).await;
}

#[path = "background_tasks.rs"]
mod background_tasks;

#[path = "chat_services.rs"]
mod chat_services;

#[tokio::test]
async fn a_replacement_during_preparation_refuses_the_answer() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let mut app = AppFixture::new().await;
    let rules = Arc::new(RecordingRules::default());
    let old_storage = app.service.inner.storage.clone();
    let old_tool_uis = app.service.inner.tool_uis.clone();
    app.service.shutdown().await.unwrap();
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: crate::conversation_test_support::access_policy(),
            agents: crate::application::ConversationAgents::new(
                std::collections::HashMap::from([(
                    nessa_types::agents::AgentId::CLAUDE,
                    crate::application::ConversationAgent {
                        workspace: None,
                        provider: Arc::new(Provider::new(app.provider.clone())),
                        execution_audit: app.execution_audit.clone(),
                        reserved_output_tokens: 4096,
                        readiness: None,
                        sandbox:
                            nessa_agent_domain::agent_execution::leases::SandboxProfiles::HARNESS_DEFAULT,
                    },
                )]),
                nessa_types::agents::AgentId::CLAUDE,
            )
            .unwrap(),
            storage: old_storage,
            metadata: app.repository.clone(),
            mode_audit: Arc::new(crate::conversation_test_support::RecordingModeAudit::default()),
            creation_audit: Arc::new(AcceptingCreationAudit),
            file_link_audit: Arc::new(RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(RecordingTurnOriginAudit::default()),
            attachments: None,
            summaries: app.summaries.clone(),
            listing: Arc::new(crate::conversation_test_support::Unlisted),
            deletion_audit: Arc::new(AcceptingDeletionAudit),
            provider_sessions: ProviderSessionErasers::default(),
            deletion_budgets: DELETION_BUDGETS,
            message_commit_clock: Arc::new(RuntimeMessageCommitClock::new()),
            clock: Arc::new(TestClock),
            environment: crate::infrastructure::in_process_environment().into(),
        },
        ConversationLimits::default(),
        None,
        crate::application::ConversationWiring {
            tool_uis: Some(old_tool_uis),
            mcp_apps: Some(crate::application::McpAppPorts {
                apps: app.apps.clone(),
                audit: app.audit.clone(),
                tickets: app.tickets.clone(),
                dropped: app.drops.clone(),
                policy: Arc::new(
                    crate::infrastructure::CedarAppCallPolicyEvaluator::new()
                        .expect("the checked-in bundle validates"),
                ),
                trusted: app.trusted.clone(),
            }),
            permission_rules: Some(rules.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    app.service = service.clone();
    app.update_context(INSTANCE, Some("April"), None)
        .await
        .unwrap();
    let target = app.id.clone();
    nessa_local_storage::create_directory(&root).unwrap();
    let storage = Arc::new(RecordStorage::new(root.join("records")).unwrap());
    let owner = caller("answer");
    let ask = |key: &str| RaisedAccess::Auto.ask(key.repeat(32), "Run the tests.".into());
    service
        .ask_owner(&target, &owner.principal_id, ask("a"))
        .await
        .unwrap();
    let answer = |request: &str, key: &str| {
        service.submit_command(
            storage.clone(),
            target.clone(),
            caller(request),
            Initiation::owner(),
            true,
            request.into(),
            SubmittedMessage {
                expected_ask_id: Some(key.repeat(32)),
                ..message("Wait")
            },
            SubmissionMode::Queue,
        )
    };
    let opening = service.inner.conversations.lock().await;
    let (reading, read) = oneshot::channel();
    let (resume, wait) = oneshot::channel();
    *app.summaries.load_gate.lock().unwrap() = Some((reading, wait));
    let first = answer("answer", "a");
    tokio::pin!(first);
    tokio::select! {
        _ = &mut first => panic!("submission settled before classification"),
        result = tokio::time::timeout(Duration::from_secs(5), read) => result.unwrap().unwrap(),
    }
    resume.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while command_rows(&root) != 2 {
            tokio::select! {
                _ = &mut first => panic!("submission settled before opening"),
                _ = tokio::task::yield_now() => {}
            }
        }
    })
    .await
    .unwrap();
    service
        .ask_owner(&target, &owner.principal_id, ask("b"))
        .await
        .unwrap();
    let original = service.committed_history(&target).await.unwrap().unwrap();
    let record = &original.snapshot().unwrap().invocations[0];
    let pending = AnswerAttempt {
        execution: record.request.execution_id.clone(),
        actor: record.actor.clone(),
        settlement: nessa_session_view::view::Settlement::decided(DecisionActor::Chat),
    };
    service
        .inner
        .summaries
        .bind_answer(&target, &"b".repeat(32), pending.clone())
        .await
        .unwrap();
    app.summaries
        .fail_next_decision
        .store(true, Ordering::SeqCst);
    drop(opening);
    assert!(matches!(
        first.await,
        Err(MutationFailure::Target(ConversationError::AskChanged))
    ));
    assert_eq!(command_rows(&root), 3);
    assert!(matches!(
        answer("answer", "a").await,
        Err(MutationFailure::Target(ConversationError::AskChanged))
    ));
    assert_eq!(command_rows(&root), 3);
    assert!(app
        .summaries
        .fail_next_decision
        .swap(false, Ordering::SeqCst));
    assert_eq!(
        service
            .inner
            .summaries
            .answer_attempt(&target, &"b".repeat(32))
            .await
            .unwrap(),
        Some(pending)
    );
    assert_eq!(
        service
            .inner
            .summaries
            .load(&target)
            .await
            .unwrap()
            .unwrap()
            .ask()
            .unwrap()
            .ask_id,
        "b".repeat(32)
    );
    service
        .ask_owner(
            &target,
            &PrincipalId::new("someone-else").unwrap(),
            ask("c"),
        )
        .await
        .unwrap();
    assert!(matches!(
        answer("wrong-person", "c").await,
        Err(MutationFailure::Target(ConversationError::AskChanged))
    ));
    assert_eq!(app.drops.reported(), 0);
    assert!(rules.armed.lock().unwrap().is_empty());
    service
        .ask_owner(&target, &owner.principal_id, ask("d"))
        .await
        .unwrap();
    answer("next", "d").await.unwrap();
    let given = app.given("next").await;
    assert_eq!(given.app_model_context().len(), 1);
    assert_eq!(given.app_model_context()[0].text(), Some("April"));
    assert_eq!(app.drops.reported(), 0);
    service.shutdown().await.unwrap();
    storage.shutdown().await.unwrap();
}

async fn answer_a(
    service: &ConversationService,
    storage: &Arc<RecordStorage>,
    target: &ConversationId,
    request: &str,
    mode: SubmissionMode,
) -> Result<SubmittedCommand, MutationFailure<ConversationError>> {
    service
        .submit_command(
            storage.clone(),
            target.clone(),
            caller(request),
            Initiation::owner(),
            true,
            request.into(),
            SubmittedMessage {
                expected_ask_id: Some("a".repeat(32)),
                ..message("Wait")
            },
            mode,
        )
        .await
}

async fn ask(service: &ConversationService, target: &ConversationId, key: &str) {
    service
        .ask_owner(
            target,
            &caller("owner").principal_id,
            RaisedAccess::Auto.ask(key.repeat(32), "Run the tests.".into()),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_dset_003_a_failed_decision_write_recovers_the_admitted_answer() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let app = AppFixture::new().await;
    let service = &app.service;
    let target = &app.id;
    ask(service, target, "a").await;
    app.summaries
        .fail_next_decision
        .store(true, Ordering::SeqCst);
    let send =
        |request: &'static str| answer_a(service, &storage, target, request, SubmissionMode::Queue);
    let first = send("original").await.unwrap();
    assert!(!app.summaries.fail_next_decision.load(Ordering::SeqCst));
    assert_eq!(first.progress.outcome(), Some(MutationOutcome::Dispatched));
    assert!(first.delivery.is_some());
    let replay = tokio::time::timeout(Duration::from_secs(5), send("original"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(replay.progress, first.progress);
    assert!(replay.delivery.is_none());
    let decisions = service
        .decisions(target.clone(), caller("read"))
        .await
        .unwrap()
        .decisions;
    assert!(
        matches!(&decisions[0].outcome, Some(OwnerDecisionOutcome::Decided {text, settled_by: DecisionActor::Pill, ..}) if text == "Wait")
    );
    assert!(matches!(
        send("fresh").await,
        Err(MutationFailure::Target(ConversationError::AskChanged))
    ));
    let answered = app.given("original").await.answered().cloned().unwrap();
    assert_eq!(
        (answered.ask(), answered.picked()),
        ("a".repeat(32).as_str(), None)
    );
    assert_eq!(
        app.provider.executions.lock().unwrap().as_slice(),
        ["send", "original"]
    );
    service.shutdown().await.unwrap();
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_dset_007_a_return_whose_write_failed_is_repaired_as_returned() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let app = AppFixture::new().await;
    let service = &app.service;
    let target = &app.id;
    ask(service, target, "a").await;
    app.summaries
        .fail_next_decision
        .store(true, Ordering::SeqCst);
    let send = |request: &'static str, returns_ask: bool| {
        service.submit_command(
            storage.clone(),
            target.clone(),
            caller(request),
            Initiation::owner(),
            true,
            request.into(),
            SubmittedMessage {
                expected_ask_id: Some("a".repeat(32)),
                returns_ask,
                ..message("the tests are already running.")
            },
            SubmissionMode::Queue,
        )
    };
    let first = send("original", true).await.unwrap();
    assert_eq!(first.progress.outcome(), Some(MutationOutcome::Dispatched));
    assert!(matches!(
        send("original", false).await,
        Err(MutationFailure::Conflict)
    ));
    let replay = tokio::time::timeout(Duration::from_secs(5), send("original", true))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(replay.progress, first.progress);
    let decisions = service
        .decisions(target.clone(), caller("read"))
        .await
        .unwrap()
        .decisions;
    assert!(
        matches!(&decisions[0].outcome, Some(OwnerDecisionOutcome::Returned { reason, settled_by: DecisionActor::Pill, .. }) if reason == "the tests are already running.")
    );
    assert!(matches!(
        service
            .submit_command(
                storage.clone(),
                target.clone(),
                caller("unaddressed"),
                Initiation::owner(),
                true,
                "unaddressed".into(),
                SubmittedMessage {
                    returns_ask: true,
                    voice_grant_id: None,
                    ..message("Rethink")
                },
                SubmissionMode::Queue,
            )
            .await,
        Err(MutationFailure::Target(ConversationError::InvalidInput))
    ));
    assert!(matches!(
        service
            .submit_command(
                storage.clone(),
                target.clone(),
                caller("wordless"),
                Initiation::owner(),
                true,
                "wordless".into(),
                SubmittedMessage {
                    expected_ask_id: Some("a".repeat(32)),
                    returns_ask: true,
                    voice_grant_id: None,
                    ..message("   ")
                },
                SubmissionMode::Queue,
            )
            .await,
        Err(MutationFailure::Target(ConversationError::InvalidInput))
    ));
    service.shutdown().await.unwrap();
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_dset_003_a_retried_auto_pick_settles_the_answer_it_already_admitted() {
    use crate::application::{ConversationSummaries, WaitingAutoPick};
    use nessa_session_view::view::{AskUndo, AutoPick, OwnerAsk, OwnerAskChoice};
    let app = AppFixture::new().await;
    let service = &app.service;
    let target = &app.id;
    let owner = caller("fixture");
    let choice = |label: &str| OwnerAskChoice {
        label: label.into(),
        consequence: format!("{label} it."),
        undo: Some(AskUndo::Easy),
        effort: None,
        pros: Vec::new(),
        cons: Vec::new(),
        detail: None,
        picks: None,
    };
    let ask = OwnerAsk {
        assumptions: Vec::new(),
        ask_id: "e".repeat(32),
        question: "Rename the branch?".into(),
        choices: vec![choice("Rename"), choice("Keep")],
        recommended: 0,
        reason: "It matches the issue.".into(),
        asked_at_ms: 1_000,
        shown_at_ms: Some(1_000),
        call_pause_ended_at_ms: None,
        access: None,
        summary: None,
        auto_pick: Some(AutoPick::Allowed),
        background: None,
        steps: Vec::new(),
        asked_of: Some(owner.principal_id.as_str().to_owned()),
        kind: nessa_session_view::view::OwnerAskKind::Decision,
        screening_deadline_ms: None,
        stakes: None,
        why_you: None,
    };
    {
        let _writes = service.inner.records.summary_writes().lock(target).await;
        let kept = ConversationSummaries::load(app.summaries.as_ref(), target)
            .await
            .unwrap();
        ConversationSummaries::record(
            app.summaries.as_ref(),
            target,
            ConversationSummary::after_asking(kept.as_ref(), ask.clone()),
            "default",
            None,
        )
        .await
        .unwrap();
    }
    let waiting = WaitingAutoPick {
        conversation: target.clone(),
        organization: owner.organization_id.clone(),
        owner: owner.principal_id.clone(),
        ask: ask.clone(),
    };
    let outcome = || {
        app.summaries.decisions.lock().unwrap()[target]
            .iter()
            .find(|kept| kept.ask.ask_id == ask.ask_id)
            .and_then(|kept| kept.outcome.clone())
    };
    app.summaries
        .fail_next_decision
        .store(true, Ordering::SeqCst);
    let _ = service.auto_pick(&waiting).await;
    assert!(!app.summaries.fail_next_decision.load(Ordering::SeqCst));
    assert_eq!(outcome(), None);
    service.auto_pick(&waiting).await.unwrap();
    assert!(
        matches!(
            outcome(),
            Some(OwnerDecisionOutcome::Decided {
                choice: Some(0),
                settled_by: DecisionActor::AutoPick,
                ..
            })
        ),
        "{:?}",
        outcome()
    );
    let picks = app
        .provider
        .executions
        .lock()
        .unwrap()
        .iter()
        .filter(|execution| execution.starts_with("auto-pick-"))
        .count();
    assert_eq!(picks, 1);
    service.shutdown().await.unwrap();
}

fn assert_settled_answer(metadata: &LocalConversationStore, target: &ConversationId, ask_id: &str) {
    let settled: bool = metadata.hold_mutation().query_row(
        "SELECT outcome IS NOT NULL AND answer_attempt IS NULL FROM owner_decisions WHERE conversation_id = ?1 AND ask_id = ?2",
        [target.to_string(), ask_id.to_owned()], |row| row.get(0)
    ).unwrap();
    assert!(settled);
}

#[tokio::test]
async fn an_unwritten_answer_blocks_another_request_after_reopen() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    ask(&service, &target, "b").await;
    ask(&service, &target, "a").await;
    metadata
        .hold_mutation()
        .execute_batch(
            "CREATE TRIGGER fail_decision BEFORE UPDATE OF outcome ON owner_decisions
         BEGIN SELECT RAISE(ABORT, 'decision unavailable'); END;",
        )
        .unwrap();
    let started = provider.execution_started.notified();
    let first = answer_a(
        &service,
        &storage,
        &target,
        "original",
        SubmissionMode::Queue,
    )
    .await
    .unwrap();
    tokio::time::timeout(TURN_HOLD_HANG, started).await.unwrap();
    assert_eq!(first.progress.outcome(), Some(MutationOutcome::Dispatched));
    assert!(service
        .inner
        .summaries
        .load(&target)
        .await
        .unwrap()
        .unwrap()
        .ask()
        .is_some());
    retire(service, storage, metadata).await;
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let binding = service
        .inner
        .summaries
        .answer_attempt(&target, &"a".repeat(32))
        .await
        .unwrap()
        .unwrap();
    for (request, mode) in [
        ("late-send", SubmissionMode::Queue),
        ("late-steer", SubmissionMode::Steer),
    ] {
        let stale = SubmittedMessage {
            expected_ask_id: Some("b".repeat(32)),
            ..message("Wait")
        };
        let lookup =
            submit_lookup_binding(&target, &caller(request), request, &stale, mode).unwrap();
        for _ in 0..2 {
            assert!(matches!(
                service
                    .submit_command(
                        storage.clone(),
                        target.clone(),
                        caller(request),
                        Initiation::owner(),
                        true,
                        request.into(),
                        stale.clone(),
                        mode
                    )
                    .await,
                Err(MutationFailure::Target(ConversationError::AskChanged))
            ));
        }
        let receipt = service
            .lookup_command(storage.clone(), target.clone(), caller(request), lookup)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(receipt.stage(), MutationStage::Settled);
        assert_eq!(receipt.outcome(), Some(MutationOutcome::AskChanged));
        assert_eq!(
            service
                .inner
                .summaries
                .answer_attempt(&target, &"a".repeat(32))
                .await
                .unwrap()
                .as_ref(),
            Some(&binding)
        );
    }
    let blocked = tokio::time::timeout(
        Duration::from_secs(5),
        answer_a(&service, &storage, &target, "fresh", SubmissionMode::Queue),
    )
    .await
    .unwrap();
    assert!(matches!(
        blocked,
        Err(MutationFailure::Target(ConversationError::Metadata))
    ));
    metadata
        .hold_mutation()
        .execute_batch("DROP TRIGGER fail_decision")
        .unwrap();
    let replay = answer_a(
        &service,
        &storage,
        &target,
        "original",
        SubmissionMode::Queue,
    )
    .await
    .unwrap();
    assert_eq!(replay.progress, first.progress);
    assert!(replay.delivery.is_none());
    assert!(service
        .inner
        .summaries
        .load(&target)
        .await
        .unwrap()
        .unwrap()
        .ask()
        .is_none());
    let committed = service.committed_history(&target).await.unwrap().unwrap();
    let submitted = committed.snapshot().unwrap().invocations[0].scheduling[0]
        .at_ms
        .unwrap();
    let decisions = service
        .decisions(target.clone(), caller("read"))
        .await
        .unwrap()
        .decisions;
    let answered = decisions
        .iter()
        .find(|decision| decision.ask.ask_id == "a".repeat(32))
        .unwrap();
    assert_ne!(submitted, answered.ask.asked_at_ms);
    assert!(
        matches!(&answered.outcome, Some(OwnerDecisionOutcome::Decided { at_ms, text, .. }) if *at_ms == submitted && text == "Wait")
    );
    assert_settled_answer(&metadata, &target, &"a".repeat(32));
    assert_eq!(provider.executions.lock().unwrap().as_slice(), ["original"]);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn a_native_answer_allows_the_provider_to_ask_before_acknowledging() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.native_steering.store(true, Ordering::SeqCst);
    provider.inject_steers.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let finish = hold_turn(&service, &provider, &target, "running").await;
    ask(&service, &target, "a").await;
    let (entered, started) = oneshot::channel();
    let (acknowledge, wait) = oneshot::channel();
    *provider.steer_gate.lock().unwrap() = Some((entered, wait));
    let steer = answer_a(&service, &storage, &target, "steer", SubmissionMode::Steer);
    let replacement = async {
        started.await.unwrap();
        ask(&service, &target, "b").await;
        acknowledge.send(()).unwrap();
    };
    let (answer, ()) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(steer, replacement)
    })
    .await
    .expect("the provider can ask before it acknowledges");
    assert_eq!(
        answer.unwrap().delivery.unwrap().disposition,
        ConversationDisposition::Injected
    );
    assert_eq!(
        service
            .inner
            .summaries
            .load(&target)
            .await
            .unwrap()
            .unwrap()
            .ask()
            .unwrap()
            .ask_id,
        "b".repeat(32)
    );
    finish.send(()).unwrap();
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn a_saved_ordinary_answer_is_recovered_before_another_card_reply() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let app = AppFixture::new().await;
    ask(&app.service, &app.id, "a").await;
    app.summaries
        .fail_next_decision
        .store(true, Ordering::SeqCst);
    app.person_sends("ordinary", "Already answered").await;
    assert!(!app.summaries.fail_next_decision.load(Ordering::SeqCst));
    assert!(matches!(
        answer_a(
            &app.service,
            &storage,
            &app.id,
            "fresh",
            SubmissionMode::Queue
        )
        .await,
        Err(MutationFailure::Target(ConversationError::AskChanged))
    ));
    let decisions = app
        .service
        .decisions(app.id.clone(), caller("read"))
        .await
        .unwrap()
        .decisions;
    assert!(
        matches!(&decisions[0].outcome, Some(OwnerDecisionOutcome::Decided {text, ..}) if text == "Already answered")
    );
    app.given("ordinary").await;
    assert_eq!(
        app.provider.executions.lock().unwrap().as_slice(),
        ["send", "ordinary"]
    );
    app.service.shutdown().await.unwrap();
    storage.shutdown().await.unwrap();
}

struct RefuseBoundAnswer;
impl AfterSaveCheck for RefuseBoundAnswer {
    fn after_save(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<(), AfterSaveRefusal>> + Send + '_>> {
        Box::pin(async { Err(AfterSaveRefusal::Refused) })
    }

    fn provider_operation_started(&self) {}
}

#[tokio::test]
async fn a_cold_history_gap_cannot_clear_a_bound_answer() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    ask(&service, &target, "a").await;
    let ask_id = "a".repeat(32);
    let attempt = AnswerAttempt {
        execution: ExecutionId::new("original").unwrap(),
        actor: caller("original").actor().unwrap(),
        settlement: nessa_session_view::view::Settlement::decided(DecisionActor::Chat),
    };
    service
        .inner
        .summaries
        .bind_answer(&target, &ask_id, attempt.clone())
        .await
        .unwrap();
    service.stop_active_agents().await.unwrap();
    storage
        .append_encoded_batch(conversation_session(&target), UNMARKED_SESSION_BATCH)
        .await
        .unwrap();
    retire(service, storage, metadata).await;

    let (service, storage, metadata) = fixture(&root, provider.clone());
    let history = service.read_committed(&target).await.unwrap().unwrap();
    assert_eq!(
        history.status().completeness(),
        CommittedCompleteness::Complete
    );
    assert_eq!(history.status().freshness(), CommittedFreshness::Current);
    assert_eq!(history.position(), history.observed_head());
    assert_eq!(history.unreadable().len(), 1);
    assert!(history.snapshot().unwrap().invocations.is_empty());
    assert!(matches!(
        service.repair_decision(&target, Some(&ask_id)).await,
        Err(ConversationError::Unavailable)
    ));
    assert!(matches!(
        answer_a(&service, &storage, &target, "fresh", SubmissionMode::Queue).await,
        Err(MutationFailure::Target(ConversationError::Unavailable))
    ));
    assert_eq!(
        service
            .inner
            .summaries
            .answer_attempt(&target, &ask_id)
            .await
            .unwrap(),
        Some(attempt)
    );
    assert_eq!(
        service
            .read_committed(&target)
            .await
            .unwrap()
            .unwrap()
            .observed_head(),
        history.observed_head()
    );
    assert!(provider.executions.lock().unwrap().is_empty());
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn a_bound_answer_requires_matching_saved_evidence() {
    for saved in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("data");
        let provider = Arc::new(ProviderFactory::default());
        provider.native_steering.store(true, Ordering::SeqCst);
        let (service, storage, metadata) = fixture(&root, provider.clone());
        let target = id();
        opened(&service, &provider, &target).await;
        ask(&service, &target, "a").await;
        let attempt = AnswerAttempt {
            execution: ExecutionId::new("refused").unwrap(),
            actor: caller("original").actor().unwrap(),
            settlement: nessa_session_view::view::Settlement::decided(DecisionActor::Chat),
        };
        let ask_id = "a".repeat(32);
        service
            .inner
            .summaries
            .bind_answer(&target, &ask_id, attempt.clone())
            .await
            .unwrap();
        if saved {
            let live = service.resolve(&target, &caller("original")).await.unwrap();
            let steer = live
                .agent
                .acting_as(attempt.actor.clone().into())
                .steer(
                    NewTurn::new("Wait")
                        .id(attempt.execution.as_str())
                        .host(HostTurn {
                            check: Some(Arc::new(RefuseBoundAnswer)),
                            ..HostTurn::new(Initiation::owner())
                        }),
                )
                .await;
            assert!(matches!(steer, Err(SendError::HostRefused)));
        }
        retire(service, storage, metadata).await;
        let (service, storage, metadata) = fixture(&root, provider.clone());
        if saved {
            let wrong = AnswerAttempt {
                actor: caller_on("original", "wrong-surface").actor().unwrap(),
                ..attempt.clone()
            };
            service
                .inner
                .summaries
                .bind_answer(&target, &ask_id, wrong.clone())
                .await
                .unwrap();
            assert!(matches!(
                answer_a(&service, &storage, &target, "bad", SubmissionMode::Queue).await,
                Err(MutationFailure::Target(ConversationError::Metadata))
            ));
            assert_eq!(
                service
                    .inner
                    .summaries
                    .answer_attempt(&target, &ask_id)
                    .await
                    .unwrap(),
                Some(wrong)
            );
            service
                .inner
                .summaries
                .bind_answer(&target, &ask_id, attempt)
                .await
                .unwrap();
        }
        assert!(provider.executions.lock().unwrap().is_empty());
        let started = provider.execution_started.notified();
        answer_a(&service, &storage, &target, "fresh", SubmissionMode::Queue)
            .await
            .unwrap();
        tokio::time::timeout(TURN_HOLD_HANG, started).await.unwrap();
        assert_eq!(provider.executions.lock().unwrap().as_slice(), ["fresh"]);
        assert_settled_answer(&metadata, &target, &ask_id);
        retire(service, storage, metadata).await;
    }
}

struct AnswerClock {
    timer: RuntimeMessageCommitClock,
    at: AtomicU64,
}
impl MessageCommitClock for AnswerClock {
    fn now(&self) -> Duration {
        self.timer.now()
    }
    fn sleep_until(&self, deadline: Duration) -> MessageCommitSleep {
        self.timer.sleep_until(deadline)
    }
    fn unix_milliseconds(&self) -> u64 {
        self.at.load(Ordering::SeqCst)
    }
}

#[tokio::test]
async fn an_injected_answer_recovers_its_record_time_despite_a_failed_audit() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.native_steering.store(true, Ordering::SeqCst);
    provider.inject_steers.store(true, Ordering::SeqCst);
    let (mut service, storage, metadata) = fixture(&root, provider.clone());
    let audit = Arc::new(ExecutionRecords::default());
    let clock = Arc::new(AnswerClock {
        timer: RuntimeMessageCommitClock::new(),
        at: AtomicU64::new(1_700_000_000_300),
    });
    let inner = Arc::get_mut(&mut service.inner).unwrap();
    inner.creating.replace_commit_clock(clock.clone());
    inner.agents = mode_agents(provider.clone(), audit.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let finish = hold_turn(&service, &provider, &target, "running").await;
    ask(&service, &target, "a").await;
    metadata
        .hold_mutation()
        .execute_batch(
            "CREATE TRIGGER fail_decision BEFORE UPDATE OF outcome ON owner_decisions
         BEGIN SELECT RAISE(ABORT, 'decision unavailable'); END;",
        )
        .unwrap();
    let (entered, started) = oneshot::channel();
    let (acknowledge, wait) = oneshot::channel();
    *provider.steer_gate.lock().unwrap() = Some((entered, wait));
    let answer = answer_a(&service, &storage, &target, "steer", SubmissionMode::Steer);
    let respond = async {
        started.await.unwrap();
        let history = service.committed_history(&target).await.unwrap().unwrap();
        let (input, effect) = history
            .snapshot()
            .unwrap()
            .submission_effect(&ExecutionId::new("steer").unwrap())
            .unwrap()
            .unwrap();
        assert_eq!(effect, SubmissionEffect::Unconfirmed);
        assert_eq!(input.scheduling[0].at_ms, Some(1_700_000_000_300));
        clock.at.store(1_700_000_000_500, Ordering::SeqCst);
        audit.failing.store(true, Ordering::SeqCst);
        acknowledge.send(()).unwrap();
    };
    let (result, ()) =
        tokio::time::timeout(TURN_HOLD_HANG, async { tokio::join!(answer, respond) })
            .await
            .unwrap();
    assert!(matches!(
        result,
        Err(MutationFailure::Target(
            ConversationError::AdmissionEvidence(EvidenceFault::Audit)
        ))
    ));
    audit.failing.store(false, Ordering::SeqCst);
    let _ = finish.send(());
    retire(service, storage, metadata).await;
    let (service, storage, metadata) = fixture(&root, provider.clone());
    metadata
        .hold_mutation()
        .execute_batch("DROP TRIGGER fail_decision")
        .unwrap();
    assert!(matches!(
        answer_a(&service, &storage, &target, "steer", SubmissionMode::Steer).await,
        Err(MutationFailure::Interrupted(_))
    ));
    let decisions = service
        .decisions(target.clone(), caller("read"))
        .await
        .unwrap()
        .decisions;
    assert!(
        matches!(&decisions[0].outcome, Some(OwnerDecisionOutcome::Decided { text, at_ms: 1_700_000_000_500, .. }) if text == "Wait")
    );
    assert!(matches!(
        answer_a(&service, &storage, &target, "fresh", SubmissionMode::Queue).await,
        Err(MutationFailure::Target(ConversationError::AskChanged))
    ));
    assert_eq!(provider.executions.lock().unwrap().as_slice(), ["running"]);
    retire(service, storage, metadata).await;
}

#[tokio::test]
async fn an_unconfirmed_steer_blocks_card_replies_and_auto_pick() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("data");
    let provider = Arc::new(ProviderFactory::default());
    provider.native_steering.store(true, Ordering::SeqCst);
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let target = id();
    opened(&service, &provider, &target).await;
    let finish = hold_turn(&service, &provider, &target, "running").await;
    let ask_id = "a".repeat(32);
    let mut question = RaisedAccess::Auto.ask(ask_id.clone(), "Choose a name.".into());
    question.access = None;
    question.auto_pick = Some(AutoPick::Allowed);
    question.asked_of = Some("person".into());
    question.asked_at_ms = 1000;
    question.shown_at_ms = Some(1000);
    for choice in &mut question.choices {
        choice.undo = Some(AskUndo::Easy);
    }
    question.check().unwrap();
    let previous = service.inner.summaries.load(&target).await.unwrap();
    service
        .inner
        .summaries
        .record(
            &target,
            ConversationSummary::after_asking(previous.as_ref(), question),
            "default",
            None,
        )
        .await
        .unwrap();
    assert!(matches!(
        answer_a(
            &service,
            &storage,
            &target,
            "ambiguous",
            SubmissionMode::Steer
        )
        .await,
        Err(MutationFailure::Target(ConversationError::Send(ref error)))
            if error.applied() == Applied::Unknown
    ));
    finish.send(()).unwrap();
    retire(service, storage, metadata).await;
    let (service, storage, metadata) = fixture(&root, provider.clone());
    let binding = service
        .inner
        .summaries
        .answer_attempt(&target, &ask_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(binding.execution.as_str(), "ambiguous");
    assert_eq!(
        service
            .inner
            .summaries
            .auto_picks_waiting()
            .await
            .unwrap()
            .len(),
        1
    );
    service.pick_due().await;
    assert!(matches!(
        answer_a(&service, &storage, &target, "fresh", SubmissionMode::Queue).await,
        Err(MutationFailure::Target(ConversationError::Unavailable))
    ));
    assert_eq!(
        service
            .inner
            .summaries
            .answer_attempt(&target, &ask_id)
            .await
            .unwrap(),
        Some(binding)
    );
    assert_eq!(provider.executions.lock().unwrap().as_slice(), ["running"]);
    retire(service, storage, metadata).await;
}

async fn message_card(
    service: &ConversationService,
    target: &ConversationId,
) -> nessa_agent_domain::agent_execution::prompts::ViewId {
    card(
        service,
        target,
        serde_json::json!({
            "kind": "message",
            "message": {"to": "Mia", "text": "Hi"},
            "actions": [{"id": "send", "label": "Send", "answer": "Send it."}],
            "fallback": "A message to Mia.",
        }),
    )
    .await
}

async fn card(
    service: &ConversationService,
    target: &ConversationId,
    body: serde_json::Value,
) -> nessa_agent_domain::agent_execution::prompts::ViewId {
    let view = nessa_agent_domain::agent_execution::prompts::ViewId::from_bytes([7; 16]);
    let live = service.live(target).await.unwrap();
    let shown_by = live.agent.session().snapshot().await.unwrap().invocations[0]
        .request
        .execution_id
        .clone();
    live.agent
        .session()
        .record_view(
            shown_by,
            nessa_agent_domain::agent_execution::sessions::ViewIntent::Show {
                view,
                body: nessa_agent_domain::agent_execution::sessions::ViewBody::new(
                    body.to_string(),
                )
                .unwrap(),
            },
        )
        .await
        .unwrap();
    view
}

fn pressing(
    view: nessa_agent_domain::agent_execution::prompts::ViewId,
    words: Option<&str>,
) -> SubmittedMessage {
    pressing_at(view, "1.0", words)
}

fn pressing_at(
    view: nessa_agent_domain::agent_execution::prompts::ViewId,
    version: &str,
    words: Option<&str>,
) -> SubmittedMessage {
    use nessa_agent_domain::agent_execution::prompts::{ViewPress, ViewVersion};
    let press = ViewPress::new(view, ViewVersion::read(version).unwrap(), "send").unwrap();
    SubmittedMessage {
        press: Some(press.showing(words).unwrap()),
        ..message("Send it.")
    }
}

#[tokio::test]
async fn spec_chatview_019_a_press_carries_only_words_the_card_may_show() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let app = AppFixture::new().await;
    let (service, target) = (&app.service, &app.id);
    let view = message_card(service, target).await;
    let press = |request: &'static str, words: &str| {
        service.submit_command(
            storage.clone(),
            target.clone(),
            caller(request),
            Initiation::owner(),
            true,
            request.into(),
            pressing(view, Some(words)),
            SubmissionMode::Queue,
        )
    };
    for (request, words) in [
        ("padded", " Hi Mia "),
        ("control", "Hi\u{7}Mia"),
        ("long", &*"a".repeat(4_001)),
    ] {
        assert!(
            matches!(
                press(request, words).await,
                Err(MutationFailure::Target(ConversationError::InvalidInput))
            ),
            "{request}"
        );
    }
    press("changed", "Hi Mia,\nsee you at 5").await.unwrap();
    app.given("changed").await;
    press("changed", "Hi Mia,\nsee you at 5").await.unwrap();
    assert!(matches!(
        press("changed", "Hi Mia,\nsee you at 6").await,
        Err(MutationFailure::Conflict)
    ));
    let live = service.live(target).await.unwrap();
    let saved = live.agent.session().snapshot().await.unwrap();
    assert_eq!(
        saved.view_words().get(&view).copied(),
        Some("Hi Mia,\nsee you at 5")
    );
    service.shutdown().await.unwrap();
    storage.shutdown().await.unwrap();
}

struct OnCards(Mutex<(String, crate::application::CardText)>);

impl crate::application::CardTexts for OnCards {
    fn forget<'a>(
        &'a self,
        _: &'a ConversationId,
    ) -> crate::application::ConversationFuture<'a, ()> {
        Box::pin(std::future::ready(Ok(())))
    }

    fn stood<'a>(
        &'a self,
        text: &'a crate::application::TextOnCard,
    ) -> crate::application::ConversationFuture<'a, crate::application::CardText> {
        use crate::application::CardText;
        assert_eq!(text.address, "+16045550142");
        let (went, stood) = self.0.lock().unwrap().clone();
        let stood = match stood {
            CardText::Out { .. } => CardText::Out {
                these_words: went == text.words,
            },
            stood => stood,
        };
        Box::pin(std::future::ready(Ok(stood)))
    }
}

fn pressing_button(
    view: nessa_agent_domain::agent_execution::prompts::ViewId,
    action: &str,
    answer: &str,
    words: Option<&str>,
) -> SubmittedMessage {
    use nessa_agent_domain::agent_execution::prompts::{ViewPress, ViewVersion};
    let press = ViewPress::new(view, ViewVersion::read("1.0").unwrap(), action).unwrap();
    SubmittedMessage {
        press: Some(press.showing(words).unwrap()),
        ..message(answer)
    }
}

fn a_card_that_sends(words: &str) -> serde_json::Value {
    serde_json::json!({
        "kind": "message",
        "message": {"to": "Mia", "text": words, "address": "+16045550142"},
        "actions": [
            {"id": "send", "label": "Send", "answer": "Send it.", "sends": true},
            {"id": "drop", "label": "Drop", "answer": "Drop it."},
        ],
        "fallback": "A message to Mia.",
    })
}

#[tokio::test]
async fn spec_chatview_044_one_record_decides_every_press_and_every_change() {
    use crate::application::CardText::{Going, NotOut, Out, Unknown};
    use nessa_agent_domain::agent_execution::leases::LeaseId;
    use nessa_agent_domain::agent_execution::sessions::ViewBody;
    let texts = Arc::new(OnCards(Mutex::new(("Hi".into(), NotOut))));
    let stands = |stood| texts.0.lock().unwrap().1 = stood;
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let kept = texts.clone();
    let app = AppFixture::with_wiring(|wiring| {
        wiring.cards = crate::application::CardsWiring::new(None, Some(kept));
    })
    .await;
    let (service, target) = (&app.service, &app.id);
    let view = card(service, target, a_card_that_sends("Hi")).await;
    let press = |request: &'static str, action: &str, answer: &str, words: Option<&str>| {
        service.submit_command(
            storage.clone(),
            target.clone(),
            caller(request),
            Initiation::owner(),
            true,
            request.into(),
            pressing_button(view, action, answer, words),
            SubmissionMode::Queue,
        )
    };
    let shown_by = {
        let live = service.live(target).await.unwrap();
        let saved = live.agent.session().snapshot().await.unwrap();
        saved.invocations[0].request.execution_id.clone()
    };
    let agent = crate::application::AgentToolSource {
        caller: caller("agent"),
        source: target.clone(),
        execution: shown_by,
        lease: LeaseId::new("lease-1").unwrap(),
        asked_of: caller("agent").principal_id,
        made_for: None,
        owned_by: None,
        owner_initiated: true,
    };
    let change = |call: &'static str| {
        let body = ViewBody::new(a_card_that_sends("Hello").to_string()).unwrap();
        let write = crate::application::ViewWrite::Change {
            view,
            if_revision: 1,
            body,
        };
        let written = service.agent_record_view(&agent, call, write);
        async move { written.await.err().map(|error| error.code()) }
    };
    let refused = |answer: Result<(), MutationFailure<ConversationError>>| match answer {
        Err(MutationFailure::Target(error)) => error,
        _ => panic!("the press was taken"),
    };

    for (request, stood) in [("not-out", NotOut), ("unsure", Unknown)] {
        stands(stood);
        let error = refused(press(request, "send", "Send it.", None).await.map(drop));
        assert!(matches!(error, ConversationError::InvalidInput));
    }
    let send = ("send", "Send it.");
    let other = ("drop", "Drop it.");
    for (request, stood, (action, answer), words) in [
        ("going-send", Going, send, None),
        ("going-drop", Going, other, None),
        ("out-drop", Out { these_words: true }, other, None),
        (
            "out-other-words",
            Out { these_words: true },
            send,
            Some("Other words"),
        ),
    ] {
        stands(stood);
        let error = refused(press(request, action, answer, words).await.map(drop));
        assert!(matches!(error, ConversationError::ViewChanged), "{request}");
        assert_eq!(change(request).await, Some("view_being_sent"));
    }
    press("told", "send", "Send it.", None).await.unwrap();
    app.given("told").await;
    let error = refused(press("again", "send", "Send it.", None).await.map(drop));
    assert!(matches!(error, ConversationError::ViewChanged));
    assert_eq!(change("heard").await, None);
    service.shutdown().await.unwrap();
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_chatview_044_a_card_whose_text_is_not_out_takes_its_other_button() {
    use crate::application::CardText::{NotOut, Unknown};
    for stood in [NotOut, Unknown] {
        let texts = Arc::new(OnCards(Mutex::new(("Hi".into(), stood))));
        let directory = tempfile::tempdir().unwrap();
        let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
        let app = AppFixture::with_wiring(|wiring| {
            wiring.cards = crate::application::CardsWiring::new(None, Some(texts));
        })
        .await;
        let view = card(&app.service, &app.id, a_card_that_sends("Hi")).await;
        app.service
            .submit_command(
                storage.clone(),
                app.id.clone(),
                caller("drop"),
                Initiation::owner(),
                true,
                "drop".into(),
                pressing_button(view, "drop", "Drop it.", None),
                SubmissionMode::Queue,
            )
            .await
            .unwrap();
        app.given("drop").await;
        app.service.shutdown().await.unwrap();
        storage.shutdown().await.unwrap();
    }
}

#[tokio::test]
async fn spec_chatview_044_no_press_is_decided_while_a_text_begins_on_the_same_card() {
    use nessa_agent_domain::agent_execution::prompts::ViewVersion;
    let texts = Arc::new(OnCards(Mutex::new((
        "Hi".into(),
        crate::application::CardText::NotOut,
    ))));
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let kept = texts.clone();
    let app = AppFixture::with_wiring(|wiring| {
        wiring.cards = crate::application::CardsWiring::new(None, Some(kept));
    })
    .await;
    let view = card(&app.service, &app.id, a_card_that_sends("Hi")).await;
    let (begun, begins) = oneshot::channel();
    let (go_on, goes_on) = oneshot::channel::<()>();
    let shown = (view, ViewVersion::read("1.0").unwrap(), "Hi".to_owned());
    let sending = app
        .service
        .send_from_card(app.id.clone(), caller("send"), shown, |_| async {
            begun.send(()).unwrap();
            goes_on.await.unwrap();
            texts.0.lock().unwrap().1 = crate::application::CardText::Going;
        });
    let dropping = async {
        begins.await.unwrap();
        let press = app.service.submit_command(
            storage.clone(),
            app.id.clone(),
            caller("drop"),
            Initiation::owner(),
            true,
            "drop".into(),
            pressing_button(view, "drop", "Drop it.", None),
            SubmissionMode::Queue,
        );
        let mut press = std::pin::pin!(press);
        let waits = tokio::time::timeout(Duration::from_millis(200), &mut press).await;
        assert!(waits.is_err());
        go_on.send(()).unwrap();
        press.await.map(drop)
    };
    let (sent, dropped) = tokio::join!(sending, dropping);
    sent.unwrap();
    assert!(matches!(
        dropped,
        Err(MutationFailure::Target(ConversationError::ViewChanged))
    ));
    app.service.shutdown().await.unwrap();
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn spec_chatview_044_a_text_begins_with_the_cards_own_number_and_only_as_shown() {
    use nessa_agent_domain::agent_execution::prompts::{ViewId, ViewVersion};
    async fn begin(
        app: &AppFixture,
        view: ViewId,
        version: &str,
        words: &str,
    ) -> Result<crate::application::TextOnCard, ConversationError> {
        let version = ViewVersion::read(version).unwrap();
        let shown = (view, version, words.to_owned());
        let (service, by) = (&app.service, caller("send"));
        service
            .send_from_card(app.id.clone(), by, shown, std::future::ready)
            .await
    }
    let app = AppFixture::new().await;
    let view = card(&app.service, &app.id, a_card_that_sends("Hi")).await;
    let text = begin(&app, view, "1.0", "Hi there").await.unwrap();
    assert_eq!(text.card, format!("{view}:1"));
    assert_eq!((&*text.address, &*text.words), ("+16045550142", "Hi there"));
    assert!(matches!(
        begin(&app, view, "2.0", "Hi").await,
        Err(ConversationError::ViewChanged)
    ));
    app.service.shutdown().await.unwrap();

    let app = AppFixture::new().await;
    let view = message_card(&app.service, &app.id).await;
    assert!(matches!(
        begin(&app, view, "1.0", "Hi").await,
        Err(ConversationError::InvalidInput)
    ));
    app.service.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_press_leaves_a_waiting_question_waiting() {
    let directory = tempfile::tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(directory.path().join("records")).unwrap());
    let app = AppFixture::new().await;
    let service = &app.service;
    let target = &app.id;
    let view = message_card(service, target).await;
    ask(service, target, "a").await;
    let press = |request: &'static str, expected: Option<String>| {
        service.submit_command(
            storage.clone(),
            target.clone(),
            caller(request),
            Initiation::owner(),
            true,
            request.into(),
            SubmittedMessage {
                expected_ask_id: expected,
                ..pressing(view, None)
            },
            SubmissionMode::Queue,
        )
    };
    assert!(matches!(
        press("both", Some("a".repeat(32))).await,
        Err(MutationFailure::Target(ConversationError::InvalidInput))
    ));
    press("pressed", None).await.unwrap();
    app.given("pressed").await;
    let decisions = service
        .decisions(target.clone(), caller("read"))
        .await
        .unwrap()
        .decisions;
    assert!(decisions[0].outcome.is_none());
    service.shutdown().await.unwrap();
    storage.shutdown().await.unwrap();
}
