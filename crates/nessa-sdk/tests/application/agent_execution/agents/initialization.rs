//! Prepared construction and attachment ownership use separate observable phases.
use super::*;
use nessa_sdk::application::agent_execution::providers::HarnessHostIdentity;
use nessa_sdk::application::agent_execution::providers::NativeExecutionHandoff;
use nessa_sdk::application::agent_execution::{
    hooks::{AfterInvocation, AfterInvocationEvent},
    sessions::{
        SessionLoad, SessionLoadState, SessionSaveGeneration, SessionSaveReceipt, SessionSaveUnit,
    },
};
use nessa_sdk::infrastructure::session_storage::{
    InMemoryStorage, RecordStorage, RuntimeMessageCommitClock,
};
use std::{
    future::Future,
    pin::Pin,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    task::{Context, Poll},
    time::Instant,
};
use tempfile::tempdir;
use tokio::sync::Notify;

#[derive(Default)]
struct AttachmentAuditProbe {
    records: Mutex<Vec<AttachmentAuditRecord>>,
    reject: AtomicBool,
    reject_after: Mutex<Option<AttachmentAuditStage>>,
    reject_error: Mutex<Option<AgentError>>,
    entered: Notify,
    completed: Notify,
    gate_after: Mutex<Option<AttachmentAuditStage>>,
    release: Mutex<Option<oneshot::Receiver<()>>>,
}
impl ExecutionAudit for AttachmentAuditProbe {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async move {
            let attachment_after = match &record {
                ExecutionAuditRecord::Attachment(record) => Some(record.after()),
                _ => None,
            };
            if let ExecutionAuditRecord::Attachment(record) = &record {
                let gated = self
                    .gate_after
                    .lock()
                    .unwrap()
                    .is_none_or(|stage| stage == record.after());
                self.records.lock().unwrap().push(record.clone());
                if gated {
                    self.entered.notify_one();
                    let release = { self.release.lock().unwrap().take() };
                    if let Some(release) = release {
                        let _ = release.await;
                    }
                }
            }
            let reject = self.reject.load(Ordering::SeqCst)
                && match attachment_after {
                    Some(after) => self
                        .reject_after
                        .lock()
                        .unwrap()
                        .is_none_or(|stage| stage == after),
                    _ => self.reject_after.lock().unwrap().is_none(),
                };
            let result = if reject {
                Err(self
                    .reject_error
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or(AgentError::AuditFailure))
            } else {
                Ok(())
            };
            self.completed.notify_one();
            result
        })
    }
}

#[derive(Clone, Copy)]
enum AuditPanic {
    Construct,
    Poll,
    Drop,
}
struct PanickingAudit(AuditPanic);
struct QueuePanickingAudit(AuditPanic);
struct QueueSettlementRejectingAudit;
struct AutomaticCloseAudit {
    starting_entered: Notify,
    starting_release: Mutex<Option<oneshot::Receiver<()>>>,
    closed_entered: Notify,
    closed_release: Mutex<Option<oneshot::Receiver<()>>>,
}
struct PanickingAuditFuture(AuditPanic);
impl ExecutionAudit for PanickingAudit {
    fn record(&self, _record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        if matches!(self.0, AuditPanic::Construct) {
            panic!("audit construction panic");
        }
        Box::pin(PanickingAuditFuture(self.0))
    }
}
impl ExecutionAudit for QueuePanickingAudit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        if !matches!(record, ExecutionAuditRecord::QueueAdmitted(_)) {
            return Box::pin(async { Ok(()) });
        }
        if matches!(self.0, AuditPanic::Construct) {
            panic!("queue audit construction panic");
        }
        Box::pin(PanickingAuditFuture(self.0))
    }
}
impl ExecutionAudit for QueueSettlementRejectingAudit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async move {
            if matches!(record, ExecutionAuditRecord::QueueSettled(_)) {
                Err(AgentError::AuditFailure)
            } else {
                Ok(())
            }
        })
    }
}
impl ExecutionAudit for AutomaticCloseAudit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async move {
            match record {
                ExecutionAuditRecord::Attachment(record)
                    if record.after() == AttachmentAuditStage::Starting =>
                {
                    self.starting_entered.notify_one();
                    let release = self.starting_release.lock().unwrap().take();
                    if let Some(release) = release {
                        let _ = release.await;
                    }
                    Ok(())
                }
                ExecutionAuditRecord::Attachment(record)
                    if record.cause() == AttachmentAuditCause::Closed =>
                {
                    self.closed_entered.notify_one();
                    let release = self.closed_release.lock().unwrap().take();
                    if let Some(release) = release {
                        let _ = release.await;
                    }
                    Err(AgentError::AuditFailure)
                }
                ExecutionAuditRecord::QueueAdmitted(_) => Err(AgentError::AuditFailure),
                _ => Ok(()),
            }
        })
    }
}

#[derive(Clone, Copy)]
enum OpenPanic {
    Construct,
    Poll,
    Drop,
}
struct PanickingProvider(OpenPanic);
struct NoResourcesProvider;
struct RejectingOpenProvider(AgentError);
struct GatedFailedOpenProvider {
    cleanup: Arc<GatedFailedOpenCleanup>,
}
struct GatedFailedOpenCleanup {
    entered: Notify,
    release: Mutex<Option<oneshot::Receiver<()>>>,
}
struct GatedOpenProvider {
    inner: Arc<TestProvider>,
    entered: Notify,
    release: Mutex<Option<oneshot::Receiver<()>>>,
}
struct PanickingOpen(OpenPanic);
#[derive(Clone, Copy)]
enum CleanupPanic {
    Construct,
    Poll,
    Drop,
    DropAfterCompletionFailure,
    DropAfterEqualCompletionFailure,
}
#[derive(Clone, Copy)]
enum SavePanic {
    Construct,
    Poll,
    Drop,
}
#[derive(Clone)]
struct PanickingStorage {
    backing: MemoryStorage,
    failure: Arc<Mutex<Option<SavePanic>>>,
}
struct PanickingStorageLease {
    backing: Box<dyn SessionStorageLease>,
    failure: Arc<Mutex<Option<SavePanic>>>,
}
struct PanickingSaveFuture<'a> {
    backing: StorageFuture<'a, SessionSaveReceipt>,
    failure: SavePanic,
}
struct PanickingCleanupProvider {
    failure: CleanupPanic,
}
struct PanickingCleanupBackend(Mutex<Option<CleanupPanic>>);
struct PanickingCleanupFuture(CleanupPanic);
impl AgentProvider for PanickingProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("panic-open", "fixture", "test").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        capabilities_ref()
    }
    fn open(&self, _request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        if matches!(self.0, OpenPanic::Construct) {
            panic!("open construction panic");
        }
        Box::pin(PanickingOpen(self.0))
    }
}
impl AgentProvider for NoResourcesProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("no-resources", "fixture", "test").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        capabilities_ref()
    }
    fn open(&self, _request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async { Err(ProviderOpenError::no_resources(AgentError::Closed)) })
    }
}
impl AgentProvider for RejectingOpenProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("rejected-open", "fixture", "test").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        capabilities_ref()
    }
    fn open(&self, _request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async { Err(ProviderOpenError::no_resources(self.0.clone())) })
    }
}
impl ProviderCleanup for GatedFailedOpenCleanup {
    fn retry_cleanup(&self) -> CleanupFuture<'_> {
        Box::pin(async move {
            self.entered.notify_one();
            let release = self.release.lock().unwrap().take();
            if let Some(release) = release {
                let _ = release.await;
            }
            CleanupReport::confirmed(CloseOutcome { forced: false })
        })
    }
}
impl AgentProvider for GatedFailedOpenProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("gated-failed-open", "fixture", "test").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        capabilities_ref()
    }
    fn open(&self, _request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async move {
            Err(ProviderOpenError::with_cleanup(
                AgentError::Closed,
                self.cleanup.clone(),
            ))
        })
    }
}
impl AgentProvider for GatedOpenProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        self.inner.harness_host_identity()
    }
    fn identity(&self) -> ProviderIdentity {
        self.inner.identity()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        self.inner.capabilities()
    }
    fn open(&self, request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        let release = self.release.lock().unwrap().take();
        Box::pin(async move {
            self.entered.notify_one();
            if let Some(release) = release {
                let _ = release.await;
            }
            self.inner.open(request).await
        })
    }
}
impl Future for PanickingOpen {
    type Output = Result<OpenedProviderSession, ProviderOpenError>;
    fn poll(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<Self::Output> {
        if matches!(self.0, OpenPanic::Poll) {
            panic!("open poll panic");
        }
        Poll::Ready(Err(ProviderOpenError::no_resources(AgentError::Closed)))
    }
}
impl Drop for PanickingOpen {
    fn drop(&mut self) {
        if matches!(self.0, OpenPanic::Drop) {
            panic!("open drop panic");
        }
    }
}
impl AgentProvider for PanickingCleanupProvider {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("panic-cleanup", "fixture", "test").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        capabilities_ref()
    }
    fn open(&self, _request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async move {
            let (_, events) = mpsc::unbounded_channel();
            Ok(OpenedProviderSession {
                session: ProviderSession::new(
                    ExecutionSessionId::new("panic-cleanup-context").unwrap(),
                    Arc::new(PanickingCleanupBackend(Mutex::new(Some(self.failure)))),
                    capabilities(),
                ),
                events: Box::new(TestEvents(events)),
            })
        })
    }
}
impl ProviderSessionBackend for PanickingCleanupBackend {
    fn prepare_invocation(&self) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    fn execute(
        &self,
        _input: ProviderInputFuture,
        _handoff: NativeExecutionHandoff,
    ) -> ProviderExecutionFuture<'_> {
        Box::pin(async { ProviderExecutionReply::Rejected(AgentError::Closed) })
    }
    fn answer_question(&self, _: QuestionAnswer) -> ProviderOperationFuture<'_, ()> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::Unsupported("this fixture asks nothing".into()),
                ProviderSessionState::Usable,
            ))
        })
    }
    fn answer_permission(
        &self,
        _answer: PermissionAnswer,
    ) -> ProviderOperationFuture<'_, PermissionResolution> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::Closed,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn cancel_permission(
        &self,
        _input: PermissionCancellationRequest,
    ) -> ProviderOperationFuture<'_, PermissionCancellation> {
        Box::pin(async {
            Err(ProviderOperationFailure::new(
                AgentError::Closed,
                ProviderSessionState::Usable,
            ))
        })
    }
    fn close(&self, _origin: SessionCloseRequest) -> CleanupFuture<'_> {
        let Some(failure) = self.0.lock().unwrap().take() else {
            return Box::pin(async { CleanupReport::confirmed(CloseOutcome { forced: false }) });
        };
        if matches!(failure, CleanupPanic::Construct) {
            panic!("cleanup construction panic");
        }
        Box::pin(PanickingCleanupFuture(failure))
    }
}
impl Future for PanickingCleanupFuture {
    type Output = CleanupReport;
    fn poll(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<Self::Output> {
        if matches!(self.0, CleanupPanic::Poll) {
            panic!("cleanup poll panic");
        }
        let report = CleanupReport::confirmed(CloseOutcome { forced: false });
        Poll::Ready(match self.0 {
            CleanupPanic::DropAfterCompletionFailure => report.with_completion_failure(Some(
                AgentError::Transport("cleanup completion failed".into()),
            )),
            CleanupPanic::DropAfterEqualCompletionFailure => {
                report.with_completion_failure(Some(AgentError::CleanupUncertain))
            }
            _ => report,
        })
    }
}
impl Drop for PanickingCleanupFuture {
    fn drop(&mut self) {
        if matches!(
            self.0,
            CleanupPanic::Drop
                | CleanupPanic::DropAfterCompletionFailure
                | CleanupPanic::DropAfterEqualCompletionFailure
        ) {
            panic!("cleanup drop panic");
        }
    }
}
impl SessionStorage for PanickingStorage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(PanickingStorageLease {
                backing: self.backing.open(id).await?,
                failure: self.failure.clone(),
            }) as Box<dyn SessionStorageLease>)
        })
    }
}
impl SessionStorageLease for PanickingStorageLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        self.backing.load()
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        let Some(failure) = self.failure.lock().unwrap().take() else {
            return self.backing.save_changes(binding, units);
        };
        if matches!(failure, SavePanic::Construct) {
            panic!("save construction panic");
        }
        Box::pin(PanickingSaveFuture {
            backing: self.backing.save_changes(binding, units),
            failure,
        })
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.backing.erase()
    }
}
impl Future for PanickingSaveFuture<'_> {
    type Output = Result<SessionSaveReceipt, StorageError>;
    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        if matches!(self.failure, SavePanic::Poll) {
            panic!("save poll panic");
        }
        self.backing.as_mut().poll(context)
    }
}
impl Drop for PanickingSaveFuture<'_> {
    fn drop(&mut self) {
        if matches!(self.failure, SavePanic::Drop) {
            panic!("save drop panic");
        }
    }
}
impl Future for PanickingAuditFuture {
    type Output = Result<(), AgentError>;
    fn poll(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<Self::Output> {
        if matches!(self.0, AuditPanic::Poll) {
            panic!("audit poll panic");
        }
        Poll::Ready(Ok(()))
    }
}
impl Drop for PanickingAuditFuture {
    fn drop(&mut self) {
        if matches!(self.0, AuditPanic::Drop) {
            panic!("audit drop panic");
        }
    }
}

async fn prepared(
    provider: Arc<dyn AgentProvider>,
    storage: &MemoryStorage,
    audit: Arc<dyn ExecutionAudit>,
) -> Agent {
    Agent::prepare(provider, storage.manager().await, audit)
        .await
        .unwrap()
}

struct ContradictoryRecordLoadStorage {
    backing: Arc<RecordStorage>,
    base: u64,
    generation: u64,
    saves: Arc<AtomicUsize>,
}
struct ContradictoryRecordLoadLease {
    backing: Box<dyn SessionStorageLease>,
    base: u64,
    generation: u64,
    saves: Arc<AtomicUsize>,
}
impl SessionStorage for ContradictoryRecordLoadStorage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(ContradictoryRecordLoadLease {
                backing: self.backing.open(id).await?,
                base: self.base,
                generation: self.generation,
                saves: self.saves.clone(),
            }) as Box<dyn SessionStorageLease>)
        })
    }
}
impl SessionStorageLease for ContradictoryRecordLoadLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        Box::pin(async move {
            let actual = self.backing.load().await?;
            let SessionSaveBackend::Record {
                stream,
                incarnation,
            } = actual.binding().backend()
            else {
                panic!("record binding")
            };
            Ok(SessionLoad::new(
                actual.snapshot().cloned(),
                SessionSaveGeneration::record(
                    stream.clone(),
                    *incarnation,
                    self.base,
                    self.generation,
                ),
                SessionLoadState::Published,
            ))
        })
    }
    fn save_changes(
        &self,
        binding: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        self.saves.fetch_add(1, Ordering::SeqCst);
        self.backing.save_changes(binding, units)
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.backing.erase()
    }
}

#[tokio::test]
async fn contradictory_published_record_load_refuses_before_initial_save_or_provider_open() {
    for (base, generation) in [(1, 0), (0, 1), (1, 1)] {
        let directory = tempdir().unwrap();
        let backing = Arc::new(RecordStorage::new(directory.path().join("sessions")).unwrap());
        let saves = Arc::new(AtomicUsize::new(0));
        let storage = Arc::new(ContradictoryRecordLoadStorage {
            backing: backing.clone(),
            base,
            generation,
            saves: saves.clone(),
        });
        let manager = SessionManager::open(
            Some(SessionId::new("contradictory-load").unwrap()),
            storage,
            Arc::new(RuntimeMessageCommitClock::new()),
        )
        .await
        .unwrap();
        let provider = TestProvider::new();
        let result = Agent::prepare(provider.clone(), manager, Arc::new(AcceptingAudit)).await;
        assert!(matches!(
            result.as_ref().map_err(|failure| failure.cause()),
            Err(AgentError::Storage(StorageError::Corrupt(_)))
        ));
        assert_eq!(
            saves.load(Ordering::SeqCst),
            0,
            "refusal must precede the initial save, not rely on later writer rejection"
        );
        assert!(provider.calls.opens.lock().unwrap().is_empty());
        drop(result);
        backing.shutdown().await.unwrap();
    }
}

// Refuses every physical append once the stream holds `rows` records, the way
// a full disk or a SQLite fault refuses the completion after its Unit.
fn refuse_record_appends_from(root: &std::path::Path, rows: i64) {
    rusqlite::Connection::open(root.join("records.sqlite3"))
        .unwrap()
        .execute_batch(&format!(
            "CREATE TRIGGER refuse_append BEFORE INSERT ON event_records \
             WHEN (SELECT COUNT(*) FROM event_records) >= {rows} \
             BEGIN SELECT RAISE(ABORT, 'fixture append refusal'); END;"
        ))
        .unwrap();
}
fn allow_record_appends(root: &std::path::Path) {
    rusqlite::Connection::open(root.join("records.sqlite3"))
        .unwrap()
        .execute_batch("DROP TRIGGER refuse_append;")
        .unwrap();
}
fn record_rows(root: &std::path::Path) -> i64 {
    rusqlite::Connection::open(root.join("records.sqlite3"))
        .unwrap()
        .query_row("SELECT COUNT(*) FROM event_records", [], |row| row.get(0))
        .unwrap()
}
async fn prepare_record_session(
    storage: &Arc<RecordStorage>,
    id: &SessionId,
    provider: Arc<dyn AgentProvider>,
) -> Result<Agent, AgentInitializationError> {
    let manager = SessionManager::open(
        Some(id.clone()),
        storage.clone(),
        Arc::new(RuntimeMessageCommitClock::new()),
    )
    .await
    .unwrap();
    Agent::prepare(provider, manager, Arc::new(AcceptingAudit)).await
}

#[tokio::test]
async fn initialization_unit_left_unfinished_is_completed_by_the_next_opening() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("sessions");
    let storage = Arc::new(RecordStorage::new(&root).unwrap());
    storage.initialize().await.unwrap();
    let id = SessionId::new("initial-completion-refused").unwrap();
    let provider = TestProvider::new();
    refuse_record_appends_from(&root, 1);
    let failed = prepare_record_session(&storage, &id, provider.clone()).await;
    assert!(matches!(
        failed.as_ref().map_err(|failure| failure.cause()),
        Err(AgentError::Storage(StorageError::Io(_)))
    ));
    drop(failed);
    assert_eq!(
        record_rows(&root),
        1,
        "the Unit is durable, its completion is not"
    );
    assert!(matches!(
        storage.open(id.clone()).await,
        Err(StorageError::Io(_))
    ));
    assert_eq!(record_rows(&root), 1);

    allow_record_appends(&root);
    let agent = prepare_record_session(&storage, &id, provider.clone())
        .await
        .unwrap();
    assert_eq!(
        record_rows(&root),
        2,
        "the next opening completes the sealed unit"
    );
    let expected = SessionSnapshot {
        model_change: None,
        current_configuration: None,
        id: id.clone(),
        provider: provider.identity(),
        provider_context: ProviderContext::Absent,
        invocations: Vec::new(),
        queue_history: Vec::new(),
        lease: None,
        artifacts: Vec::new(),
        handoffs: Vec::new(),
        plan: None,
        earlier_plans: Vec::new(),
        turn_outcomes: Vec::new(),
        unreleased: Vec::new(),
        comments_owed: Vec::new(),
        receipts: Vec::new(),
        notes: Vec::new(),
    };
    assert_eq!(
        agent.session_manager().snapshot().await,
        Some(expected.clone())
    );
    assert!(provider.calls.opens.lock().unwrap().is_empty());
    drop(agent);

    let lease = storage.open(id.clone()).await.unwrap();
    let loaded = lease.load().await.unwrap();
    assert_eq!(loaded.state(), SessionLoadState::Published);
    assert_eq!(loaded.snapshot(), Some(&expected));
    drop(lease);
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn restoration_unit_left_unfinished_is_completed_by_the_next_prepare() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("sessions");
    let storage = Arc::new(RecordStorage::new(&root).unwrap());
    storage.initialize().await.unwrap();
    let id = SessionId::new("restoration-completion-refused").unwrap();
    let provider = TestProvider::new();
    let agent = prepare_record_session(&storage, &id, provider.clone())
        .await
        .unwrap();
    let queued = agent
        .enqueue(request("queued-across-restart"), Submitter::owner(actor()))
        .await
        .unwrap();
    drop(queued);
    drop(agent);
    let lease = storage.open(id.clone()).await.unwrap();
    let saved = lease.load().await.unwrap().snapshot().unwrap().clone();
    drop(lease);

    let rows = record_rows(&root);
    refuse_record_appends_from(&root, rows + 1);
    let failed = prepare_record_session(&storage, &id, provider.clone()).await;
    assert!(matches!(
        failed.as_ref().map_err(|failure| failure.cause()),
        Err(AgentError::Storage(StorageError::Io(_)))
    ));
    drop(failed);
    assert_eq!(
        record_rows(&root),
        rows + 1,
        "the restoration Unit is durable"
    );

    allow_record_appends(&root);
    let agent = prepare_record_session(&storage, &id, provider.clone())
        .await
        .unwrap();
    assert_eq!(
        record_rows(&root),
        rows + 2,
        "only the completion is appended"
    );
    let restored = agent.session_manager().snapshot().await.unwrap();
    assert_eq!(restored.invocations, saved.invocations);
    assert_eq!(restored.queue_history.len(), saved.queue_history.len() + 1);
    assert_eq!(
        restored.queue_history.last().unwrap().mutation,
        QueueMutation::Restored
    );
    assert!(provider.calls.opens.lock().unwrap().is_empty());
    drop(agent);
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn prepare_reads_a_save_left_open_as_its_sealed_units() {
    let directory = tempdir().unwrap();
    let root = directory.path().join("sessions");
    let storage = Arc::new(RecordStorage::new(&root).unwrap());
    storage.initialize().await.unwrap();
    let provider = TestProvider::new();

    // Another provider's opening: the same kind of plan, different decisions.
    let foreign = SessionId::new("foreign-opening").unwrap();
    let other = ProviderIdentity::new("other", "fixture", "workspace").unwrap();
    let lease = storage.open(foreign.clone()).await.unwrap();
    let binding = lease.load().await.unwrap().binding().clone();
    refuse_record_appends_from(&root, 1);
    assert!(matches!(
        lease
            .save_changes(
                binding,
                vec![SessionSaveUnit::new(vec![SessionChange::Opened {
                    id: foreign.clone(),
                    provider: other,
                    context: ProviderContext::Absent,
                }])
                .unwrap()],
            )
            .await,
        Err(StorageError::Io(_))
    ));
    allow_record_appends(&root);
    drop(lease);
    let rows = record_rows(&root);
    let refused = prepare_record_session(&storage, &foreign, provider.clone()).await;
    assert!(matches!(
        refused.as_ref().map_err(|failure| failure.cause()),
        Err(AgentError::Storage(StorageError::IdentityMismatch))
    ));
    drop(refused);
    assert_eq!(
        record_rows(&root),
        rows + 1,
        "the opening completes the other provider's unit, and prepare refuses it"
    );

    // A later save on a published conversation: initialization plans nothing.
    let later = SessionId::new("unfinished-later-save").unwrap();
    drop(
        prepare_record_session(&storage, &later, provider.clone())
            .await
            .unwrap(),
    );
    let lease = storage.open(later.clone()).await.unwrap();
    let loaded = lease.load().await.unwrap();
    let context = ProviderContext::recorded_after(ExecutionSessionId::new("remote").unwrap(), 0);
    refuse_record_appends_from(&root, record_rows(&root) + 1);
    assert!(matches!(
        lease
            .save_changes(
                loaded.binding().clone(),
                vec![SessionSaveUnit::new(vec![SessionChange::ProviderContext {
                    before: ProviderContext::Absent,
                    after: context,
                }])
                .unwrap()],
            )
            .await,
        Err(StorageError::Io(_))
    ));
    allow_record_appends(&root);
    drop(lease);
    let rows = record_rows(&root);
    let prepared = prepare_record_session(&storage, &later, provider.clone()).await;
    let agent = prepared.unwrap();
    assert_eq!(record_rows(&root), rows + 1);
    assert_eq!(
        agent
            .session_manager()
            .snapshot()
            .await
            .unwrap()
            .provider_context,
        ProviderContext::recorded_after(ExecutionSessionId::new("remote").unwrap(), 0)
    );
    drop(agent);
    assert!(provider.calls.opens.lock().unwrap().is_empty());
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn prepare_is_durable_without_opening_provider() {
    let storage = MemoryStorage::default();
    let provider = TestProvider::new();
    let agent = prepared(provider.clone(), &storage, Arc::new(AcceptingAudit)).await;
    assert!(provider.calls.opens.lock().unwrap().is_empty());
    assert_eq!(agent.attachment_status().phase(), AttachmentPhase::Absent);
    assert!(matches!(
        storage.snapshot().provider_context,
        ProviderContext::Absent
    ));
}

#[tokio::test]
async fn cancelled_prepare_wait_reopens_without_provider_work() {
    let storage = MemoryStorage::default();
    let provider = TestProvider::new();
    let (saving, release) = storage.pause_next_save();
    let manager = storage.manager().await;
    let preparing = tokio::spawn({
        let provider = provider.clone();
        async move { Agent::prepare(provider, manager, Arc::new(AcceptingAudit)).await }
    });
    saving.await.unwrap();
    preparing.abort();
    assert!(matches!(preparing.await, Err(error) if error.is_cancelled()));
    assert!(provider.calls.opens.lock().unwrap().is_empty());
    assert!(release.send(()).is_err());
    let reopened = tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            match SessionManager::open(
                Some(SessionId::new("conversation").unwrap()),
                Arc::new(storage.clone()),
                std::sync::Arc::new(
                    nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
                ),
            )
            .await
            {
                Ok(manager) => break manager,
                Err(StorageError::Busy) => tokio::task::yield_now().await,
                Err(error) => panic!("unexpected reopen error: {error:?}"),
            }
        }
    })
    .await
    .expect("cancelled preparation releases its lease");
    let agent = Agent::prepare(provider.clone(), reopened, Arc::new(AcceptingAudit))
        .await
        .unwrap();
    assert!(provider.calls.opens.lock().unwrap().is_empty());
    assert!(matches!(
        storage.snapshot().provider_context,
        ProviderContext::Absent
    ));
    drop(agent);
}

#[tokio::test]
async fn queued_work_admitted_before_attachment_binds_to_the_published_provider() {
    let storage = MemoryStorage::default();
    let provider = TestProvider::new();
    let agent = prepared(provider.clone(), &storage, Arc::new(AcceptingAudit)).await;
    let queued = agent
        .enqueue(request("queued-before-attach"), Submitter::owner(actor()))
        .await
        .unwrap();
    assert!(provider.calls.opens.lock().unwrap().is_empty());

    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    agent
        .start_attachment(authorization)
        .unwrap()
        .wait()
        .await
        .unwrap();

    assert_eq!(queued.wait().await, Ok(ExecutionOutcome::Completed));
    assert_eq!(provider.calls.opens.lock().unwrap().len(), 1);
    agent.close(close_action()).await.unwrap();
}

struct AuthenticationRefusingStartup;
impl AgentProvider for AuthenticationRefusingStartup {
    fn harness_host_identity(&self) -> HarnessHostIdentity<'_> {
        HarnessHostIdentity::local()
    }
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity::new("codex", "fixture", "unsigned").unwrap()
    }
    fn capabilities(&self) -> &EffectiveCapabilities {
        capabilities_ref()
    }
    fn open(&self, _request: ProviderOpenRequest) -> ProviderOpenFuture<'_> {
        Box::pin(async {
            Err(ProviderOpenError::no_resources(
                AgentError::AuthenticationRequired { diagnostic: None },
            ))
        })
    }
}

#[tokio::test]
async fn startup_authentication_queue_settlement_retains_primary_cause_without_provider_report() {
    for rejected_audit in [false, true] {
        let storage = MemoryStorage::default();
        let audit: Arc<dyn ExecutionAudit> = if rejected_audit {
            Arc::new(QueueSettlementRejectingAudit)
        } else {
            Arc::new(AcceptingAudit)
        };
        let agent = prepared(Arc::new(AuthenticationRefusingStartup), &storage, audit).await;
        let queued = agent
            .enqueue(request("startup-auth"), Submitter::owner(actor()))
            .await
            .unwrap();
        let authority = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
            .unwrap();
        assert!(agent
            .start_attachment(authority)
            .unwrap()
            .wait()
            .await
            .is_err());
        let expected = if rejected_audit {
            AgentError::MultipleOperationFailures {
                first_error: Box::new(AgentError::AuthenticationRequired { diagnostic: None }),
                subsequent_error: Box::new(AgentError::AuditFailure),
            }
        } else {
            AgentError::AuthenticationRequired { diagnostic: None }
        };
        assert_eq!(queued.wait().await, Err(expected.clone()));
        let snapshot = storage.snapshot();
        assert_eq!(snapshot.invocations[0].provider_report, None);
        assert_eq!(snapshot.invocations[0].result, Some(Err(expected.clone())));
        drop(agent);
        let restored = Agent::prepare(
            Arc::new(AuthenticationRefusingStartup),
            storage.manager().await,
            Arc::new(AcceptingAudit),
        )
        .await
        .unwrap();
        assert_eq!(
            restored
                .enqueue(request("startup-auth"), Submitter::owner(actor()))
                .await
                .unwrap()
                .wait()
                .await,
            Err(expected)
        );
    }
}

#[tokio::test]
async fn initial_open_failure_settles_every_owned_queue_receipt() {
    let storage = MemoryStorage::default();
    let agent = prepared(
        Arc::new(NoResourcesProvider),
        &storage,
        Arc::new(AcceptingAudit),
    )
    .await;
    let first = agent
        .enqueue(request("first-before-failure"), Submitter::owner(actor()))
        .await
        .unwrap();
    let second = agent
        .enqueue(request("second-before-failure"), Submitter::owner(actor()))
        .await
        .unwrap();
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();

    assert_eq!(
        agent.start_attachment(authorization).unwrap().wait().await,
        Err(AgentError::Closed)
    );
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(1), first.wait())
            .await
            .expect("first receipt settled"),
        Err(AgentError::Closed)
    );
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(1), second.wait())
            .await
            .expect("second receipt settled"),
        Err(AgentError::Closed)
    );
    for result in [
        agent
            .enqueue(
                request("after-failed-attachment"),
                Submitter::owner(actor()),
            )
            .await,
        agent
            .enqueue_steering(
                request("steering-after-failed-attachment"),
                Submitter::owner(actor()),
            )
            .await,
    ] {
        assert!(matches!(
            result,
            Err(AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
                _
            )))
        ));
    }
    let snapshot = storage.snapshot();
    for record in &snapshot.invocations {
        assert_eq!(record.result, Some(Err(AgentError::Closed)));
        assert_eq!(
            record.scheduling.last().unwrap().stage,
            InvocationStage::Settled
        );
    }
    assert!(snapshot.queue_history.iter().any(|record| matches!(
        &record.mutation,
        QueueMutation::Removed { id, .. } if id.as_str() == "first-before-failure"
    )));
    drop(agent);
    let restored = Agent::prepare(
        Arc::new(NoResourcesProvider),
        storage.manager().await,
        Arc::new(AcceptingAudit),
    )
    .await
    .unwrap();
    let retry = restored
        .enqueue(request("first-before-failure"), Submitter::owner(actor()))
        .await
        .unwrap();
    assert_eq!(retry.wait().await, Err(AgentError::Closed));
}

#[tokio::test]
async fn initial_open_failure_settles_all_receipts_despite_audit_and_storage_failures() {
    let storage = MemoryStorage::default();
    let agent = prepared(
        Arc::new(NoResourcesProvider),
        &storage,
        Arc::new(QueueSettlementRejectingAudit),
    )
    .await;
    let first = agent
        .enqueue(request("failed-evidence-first"), Submitter::owner(actor()))
        .await
        .unwrap();
    let second = agent
        .enqueue(request("failed-evidence-second"), Submitter::owner(actor()))
        .await
        .unwrap();
    storage.fail_scheduling("failed-evidence-first", InvocationStage::Settled);
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();

    assert!(agent
        .start_attachment(authorization)
        .unwrap()
        .wait()
        .await
        .is_err());
    for receipt in [first, second] {
        let error = tokio::time::timeout(Duration::from_secs(1), receipt.wait())
            .await
            .expect("every receipt settles")
            .unwrap_err();
        assert!(matches!(
            error,
            AgentError::MultipleOperationFailures { .. } | AgentError::StorageAfterExecution { .. }
        ));
    }
}

#[tokio::test]
async fn failed_attachment_refuses_new_work_while_cleanup_is_still_running() {
    let storage = MemoryStorage::default();
    let (release, waiting) = oneshot::channel();
    let cleanup = Arc::new(GatedFailedOpenCleanup {
        entered: Notify::new(),
        release: Mutex::new(Some(waiting)),
    });
    let agent = prepared(
        Arc::new(GatedFailedOpenProvider {
            cleanup: cleanup.clone(),
        }),
        &storage,
        Arc::new(AcceptingAudit),
    )
    .await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let attachment = agent.start_attachment(authorization).unwrap();
    cleanup.entered.notified().await;

    assert!(matches!(
        agent
            .enqueue(request("during-failed-cleanup"), Submitter::owner(actor()))
            .await,
        Err(AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
            _
        )))
    ));
    assert!(matches!(
        agent
            .enqueue_steering(
                request("steering-during-failed-cleanup"),
                Submitter::owner(actor())
            )
            .await,
        Err(AgentError::AttachmentUnavailable(AttachmentPhase::Failed(
            _
        )))
    ));
    release.send(()).unwrap();
    assert_eq!(attachment.wait().await, Err(AgentError::Closed));
}

#[tokio::test]
async fn provider_publication_preserves_queue_changes_made_while_open_waits() {
    let storage = MemoryStorage::default();
    let inner = TestProvider::new();
    let (release, waiting) = oneshot::channel();
    let provider = Arc::new(GatedOpenProvider {
        inner,
        entered: Notify::new(),
        release: Mutex::new(Some(waiting)),
    });
    let agent = prepared(provider.clone(), &storage, Arc::new(AcceptingAudit)).await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let attachment = agent.start_attachment(authorization).unwrap();
    provider.entered.notified().await;

    let first = agent
        .enqueue(request("open-first"), Submitter::owner(actor()))
        .await
        .unwrap();
    let removed = agent
        .enqueue(request("open-removed"), Submitter::owner(actor()))
        .await
        .unwrap();
    let last = agent
        .enqueue(request("open-last"), Submitter::owner(actor()))
        .await
        .unwrap();
    assert_eq!(
        agent
            .remove_queued(request("open-removed").execution_id, actor())
            .await
            .unwrap(),
        QueueRemoval::Removed
    );
    assert_eq!(
        agent
            .reorder_queued(
                vec![
                    request("open-last").execution_id,
                    request("open-first").execution_id,
                ],
                actor(),
            )
            .await
            .unwrap(),
        QueueReorder::Applied
    );

    release.send(()).unwrap();
    attachment.wait().await.unwrap();
    assert_eq!(removed.wait().await, Err(AgentError::Closed));
    assert_eq!(last.wait().await, Ok(ExecutionOutcome::Completed));
    assert_eq!(first.wait().await, Ok(ExecutionOutcome::Completed));
    let snapshot = storage.snapshot();
    assert!(matches!(
        snapshot.provider_context,
        ProviderContext::Recorded(_)
    ));
    assert!(snapshot.queue_history.iter().any(|record| {
        matches!(
            &record.mutation,
            QueueMutation::Removed { id, .. } if id.as_str() == "open-removed"
        )
    }));
    assert!(snapshot
        .queue_history
        .iter()
        .any(|record| matches!(&record.mutation, QueueMutation::Reordered(_))));
}

#[tokio::test]
async fn records_restore_queue_changes_published_during_gated_open() {
    let root = tempdir().unwrap();
    let storage = Arc::new(RecordStorage::new(root.path().join("private")).unwrap());
    let manager = SessionManager::open(
        Some(SessionId::new("gated-open-journal").unwrap()),
        storage.clone(),
        std::sync::Arc::new(
            nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
        ),
    )
    .await
    .unwrap();
    let inner = TestProvider::new();
    let (release, waiting) = oneshot::channel();
    let provider = Arc::new(GatedOpenProvider {
        inner,
        entered: Notify::new(),
        release: Mutex::new(Some(waiting)),
    });
    let agent = Agent::prepare(provider.clone(), manager, Arc::new(AcceptingAudit))
        .await
        .unwrap();
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let attachment = agent.start_attachment(authorization).unwrap();
    provider.entered.notified().await;
    let first = agent
        .enqueue(request("journal-first"), Submitter::owner(actor()))
        .await
        .unwrap();
    let removed = agent
        .enqueue(request("journal-removed"), Submitter::owner(actor()))
        .await
        .unwrap();
    let last = agent
        .enqueue(request("journal-last"), Submitter::owner(actor()))
        .await
        .unwrap();
    assert_eq!(
        agent
            .remove_queued(request("journal-removed").execution_id, actor())
            .await
            .unwrap(),
        QueueRemoval::Removed
    );
    agent
        .reorder_queued(
            vec![
                request("journal-last").execution_id,
                request("journal-first").execution_id,
            ],
            actor(),
        )
        .await
        .unwrap();
    release.send(()).unwrap();
    attachment.wait().await.unwrap();
    assert!(removed.wait().await.is_err());
    last.wait().await.unwrap();
    first.wait().await.unwrap();
    agent.close(close_action()).await.unwrap();
    drop(agent);

    let executions_before_retry = provider.inner.calls.executions.load(Ordering::SeqCst);
    let restored = Agent::prepare(
        provider.clone(),
        SessionManager::open(
            Some(SessionId::new("gated-open-journal").unwrap()),
            storage,
            std::sync::Arc::new(
                nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap(),
        Arc::new(AcceptingAudit),
    )
    .await
    .unwrap();
    let snapshot = restored.session_manager().snapshot().await.unwrap();
    assert!(snapshot.queue_history.iter().any(|record| {
        matches!(
            &record.mutation,
            QueueMutation::Removed { id, .. } if id.as_str() == "journal-removed"
        )
    }));
    assert!(snapshot
        .queue_history
        .iter()
        .any(|record| matches!(&record.mutation, QueueMutation::Reordered(_))));
    let retry = restored
        .enqueue(request("journal-first"), Submitter::owner(actor()))
        .await
        .unwrap();
    assert_eq!(retry.wait().await, Ok(ExecutionOutcome::Completed));
    assert_eq!(
        provider.inner.calls.executions.load(Ordering::SeqCst),
        executions_before_retry
    );
}

/// Hang bound for the original's completion signal in the restart test.
const ORIGINAL_COMPLETION_HANG_BOUND: Duration = Duration::from_secs(60);
/// Bound on the committed-snapshot read reported after a hang. A save that
/// still owns the evidence lock delays the read behind its own commits.
const DIAGNOSTIC_SNAPSHOT_BOUND: Duration = Duration::from_secs(5);

#[tokio::test]
async fn child_process_recovers_original_receipt_without_dispatching_again() {
    let root = tempdir().unwrap();
    let path = root.path().join("sessions");
    let storage = Arc::new(RecordStorage::new(&path).unwrap());
    storage.initialize().await.unwrap();
    let id = SessionId::new("receipt-restart").unwrap();
    let provider = TestProvider::new();
    let agent = attached_agent(
        provider.clone(),
        SessionManager::open(
            Some(id),
            storage.clone(),
            std::sync::Arc::new(
                nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap(),
    )
    .await
    .unwrap();
    let input = request("original");
    let original_id = input.execution_id.clone();
    let observed_id = original_id.clone();
    let started = Instant::now();
    let (completed, observation) = oneshot::channel();
    let completed = Mutex::new(Some(completed));
    agent.add_hook(AfterInvocation, move |event: &AfterInvocationEvent<'_>| {
        if event.context.request.execution_id != observed_id {
            return Ok(());
        }
        if let Some(completed) = completed.lock().unwrap().take() {
            let _ = completed.send((
                event.context.request.execution_id.clone(),
                event.result.clone(),
                started.elapsed(),
            ));
        }
        Ok(())
    });
    let lost_reply = agent
        .enqueue(input, Submitter::owner(actor()))
        .await
        .unwrap();
    eprintln!("original admission acknowledged at {:?}", started.elapsed());
    drop(lost_reply);
    // Observe the original supervised invocation without submitting again. The
    // after hook follows local settlement persistence; close still joins the
    // queue's final scheduling evidence before the child restores its receipt.
    // The hook is the completion signal and carries the typed result, so a
    // failed or cancelled original reports as soon as it settles. The bound
    // only turns a hang into a failure. It covers about a dozen durable SQLite
    // commits (FULL sync, DELETE journal) that share disk flushes with every
    // other storage test in this binary; a 2s bound expired on Windows CI and
    // under local fsync load while the original was still completing (#406).
    let completion = tokio::time::timeout(ORIGINAL_COMPLETION_HANG_BOUND, async {
        let (id, result, elapsed) = observation.await.unwrap();
        eprintln!("original after hook at {elapsed:?}: {result:?}");
        assert_eq!(id, original_id);
        assert_eq!(result, Ok(ExecutionOutcome::Completed));
        let snapshot = agent.session_manager().snapshot().await.unwrap();
        let original = snapshot
            .invocations
            .iter()
            .find(|record| record.request.execution_id == original_id)
            .expect("original admitted invocation");
        assert_eq!(original.result, Some(Ok(ExecutionOutcome::Completed)));
        eprintln!(
            "original committed result observed at {:?}",
            started.elapsed()
        );
    })
    .await;
    if let Err(timeout) = completion {
        // A stalled save can own the evidence lock, so diagnostics need their
        // own bound too. This does not extend the original completion watchdog.
        let snapshot = tokio::time::timeout(
            DIAGNOSTIC_SNAPSHOT_BOUND,
            agent.session_manager().snapshot(),
        )
        .await;
        panic!(
            "original completion watchdog {timeout:?} at {:?}; attachment: {:?}; \
             provider executions: {}; committed snapshot: {snapshot:?}",
            started.elapsed(),
            agent.attachment_status(),
            provider.calls.executions.load(Ordering::SeqCst),
        );
    }
    assert_eq!(provider.calls.executions.load(Ordering::SeqCst), 1);
    agent.close(close_action()).await.unwrap();
    eprintln!("original agent close joined at {:?}", started.elapsed());
    drop(agent);
    storage.shutdown().await.unwrap();
    eprintln!("original storage shutdown at {:?}", started.elapsed());
    drop(storage);

    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["child_record_receipt_probe", "--ignored"])
        .env("NESSA_RECEIPT_CHILD_ROOT", &path)
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );
}

#[ignore = "child process probe"]
#[tokio::test]
async fn child_record_receipt_probe() {
    let path = std::env::var_os("NESSA_RECEIPT_CHILD_ROOT").expect("parent supplies path");
    let storage = Arc::new(RecordStorage::new(std::path::PathBuf::from(path)).unwrap());
    storage.initialize().await.unwrap();
    let id = SessionId::new("receipt-restart").unwrap();
    let provider = TestProvider::new();
    let agent = attached_agent(
        provider.clone(),
        SessionManager::open(
            Some(id),
            storage.clone(),
            std::sync::Arc::new(
                nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(
        agent
            .enqueue(request("original"), Submitter::owner(actor()))
            .await
            .unwrap()
            .wait()
            .await,
        Ok(ExecutionOutcome::Completed)
    );
    assert_eq!(provider.calls.executions.load(Ordering::SeqCst), 0);
    let mut changed = request("original");
    changed.user_message = UserMessage::text_only(PromptText::new("changed bytes").unwrap());
    assert!(agent
        .enqueue(changed, Submitter::owner(actor()))
        .await
        .is_err());
    assert_eq!(provider.calls.executions.load(Ordering::SeqCst), 0);
    agent.close(close_action()).await.unwrap();
    drop(agent);
    storage.shutdown().await.unwrap();
}

#[tokio::test]
async fn authorization_wait_and_start_publish_one_coherent_status() {
    let storage = MemoryStorage::default();
    let provider = TestProvider::new();
    let audit = Arc::new(AttachmentAuditProbe::default());
    let agent = prepared(provider.clone(), &storage, audit.clone()).await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let status = agent.attachment_status();
    assert_eq!(status.phase(), AttachmentPhase::Waiting);
    assert_eq!(status.failure(), None);
    agent
        .start_attachment(authorization)
        .unwrap()
        .wait()
        .await
        .unwrap();
    let status = agent.attachment_status();
    assert_eq!(status.phase(), AttachmentPhase::Attached);
    assert_eq!(status.failure(), None);
    assert_eq!(provider.calls.opens.lock().unwrap().len(), 1);
    assert!(matches!(
        storage.snapshot().provider_context,
        ProviderContext::Recorded(_)
    ));
    let records = audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 2);
    for record in &records {
        assert_eq!(
            record.session_id(),
            &SessionId::new("conversation").unwrap()
        );
        assert_eq!(record.generation(), 0);
        assert_eq!(record.actor(), Some(&actor()));
    }
    assert_eq!(records[0].before(), AttachmentAuditStage::Waiting);
    assert_eq!(records[0].after(), AttachmentAuditStage::Starting);
    assert_eq!(
        records[0].cause(),
        AttachmentAuditCause::Started(AttachmentCause::Initial)
    );
    assert_eq!(records[1].before(), AttachmentAuditStage::Starting);
    assert_eq!(records[1].after(), AttachmentAuditStage::ContextPublished);
    assert_eq!(records[1].cause(), AttachmentAuditCause::Published);
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn close_before_attachment_task_runs_preserves_close_without_failed_transition() {
    let storage = MemoryStorage::default();
    let provider = TestProvider::new();
    let audit = Arc::new(AttachmentAuditProbe::default());
    *audit.gate_after.lock().unwrap() = Some(AttachmentAuditStage::Starting);
    let (release, waiting) = oneshot::channel();
    *audit.release.lock().unwrap() = Some(waiting);
    let agent = prepared(provider.clone(), &storage, audit.clone()).await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let attachment = agent.start_attachment(authorization).unwrap();
    audit.entered.notified().await;

    let closing = tokio::spawn({
        let agent = agent.clone();
        async move { agent.close(close_action()).await }
    });
    while agent.attachment_status().phase() != AttachmentPhase::Absent {
        tokio::task::yield_now().await;
    }
    assert!(!closing.is_finished());
    release.send(()).unwrap();
    closing.await.unwrap().unwrap();
    assert_eq!(attachment.wait().await, Err(AgentError::Closed));
    assert!(provider.calls.opens.lock().unwrap().is_empty());
    assert!(provider.calls.closes.lock().unwrap().is_empty());
    assert!(audit
        .records
        .lock()
        .unwrap()
        .iter()
        .all(|record| record.after() != AttachmentAuditStage::Failed));
    let records = audit.records.lock().unwrap();
    assert!(records.iter().any(|record| {
        record.cause() == AttachmentAuditCause::Closed
            && record.generation() == 0
            && record.before() == AttachmentAuditStage::Starting
            && record.after() == AttachmentAuditStage::Absent
            && record.actor() == Some(&close_action())
    }));
}

#[tokio::test]
async fn caller_loss_while_started_audit_is_pending_keeps_close_evidence_owned() {
    let storage = MemoryStorage::default();
    let provider = TestProvider::new();
    let audit = Arc::new(AttachmentAuditProbe::default());
    *audit.gate_after.lock().unwrap() = Some(AttachmentAuditStage::Starting);
    let (release, waiting) = oneshot::channel();
    *audit.release.lock().unwrap() = Some(waiting);
    let agent = prepared(provider.clone(), &storage, audit.clone()).await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let attachment = agent.start_attachment(authorization).unwrap();
    audit.entered.notified().await;

    let closing = tokio::spawn({
        let agent = agent.clone();
        async move { agent.close(close_action()).await }
    });
    while agent.attachment_status().phase() != AttachmentPhase::Absent {
        tokio::task::yield_now().await;
    }
    closing.abort();
    let _ = closing.await;
    assert!(agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .is_err());

    release.send(()).unwrap();
    assert_eq!(attachment.wait().await, Err(AgentError::Closed));
    agent.close(close_action()).await.unwrap();
    assert!(provider.calls.opens.lock().unwrap().is_empty());
}

#[tokio::test]
async fn published_context_is_not_dispatchable_before_audit_acknowledgement() {
    let storage = MemoryStorage::default();
    let provider = TestProvider::new();
    let audit = Arc::new(AttachmentAuditProbe::default());
    audit.reject.store(true, Ordering::SeqCst);
    *audit.reject_after.lock().unwrap() = Some(AttachmentAuditStage::ContextPublished);
    *audit.gate_after.lock().unwrap() = Some(AttachmentAuditStage::ContextPublished);
    let (release, waiting) = oneshot::channel();
    *audit.release.lock().unwrap() = Some(waiting);
    let agent = prepared(provider.clone(), &storage, audit.clone()).await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let attachment = agent.start_attachment(authorization).unwrap();
    audit.entered.notified().await;

    let status = agent.attachment_status();
    assert_eq!(status.phase(), AttachmentPhase::Starting);
    assert_eq!(
        agent
            .invoke(request("direct-before-audit"), Submitter::owner(actor()))
            .await,
        Err(AgentError::AttachmentUnavailable(AttachmentPhase::Starting))
    );
    let queued = agent
        .enqueue(request("queued-before-audit"), Submitter::owner(actor()))
        .await
        .unwrap();
    assert_eq!(provider.calls.executions.load(Ordering::SeqCst), 0);

    release.send(()).unwrap();
    assert_eq!(attachment.wait().await, Err(AgentError::AuditFailure));
    assert!(queued.wait().await.is_err());
    assert_eq!(provider.calls.executions.load(Ordering::SeqCst), 0);
    assert_eq!(
        agent
            .attachment_status()
            .evidence_failure()
            .map(AttachmentFailure::code),
        Some(AttachmentFailureCode::Audit)
    );
}

#[tokio::test]
async fn starting_audit_origin_does_not_depend_on_sink_error_variant() {
    check_attachment_audit_origin(AttachmentAuditStage::Starting).await;
}

#[tokio::test]
async fn published_audit_origin_does_not_depend_on_sink_error_variant() {
    check_attachment_audit_origin(AttachmentAuditStage::ContextPublished).await;
}

async fn check_attachment_audit_origin(stage: AttachmentAuditStage) {
    tokio::time::timeout(Duration::from_secs(5), async {
        for diagnostic in [
            AgentError::Protocol("audit transport rejected".into()),
            AgentError::Storage(StorageError::Unresolved),
        ] {
            for close_before_rejection in [false, true] {
                let storage = MemoryStorage::default();
                let provider = TestProvider::new();
                let audit = Arc::new(AttachmentAuditProbe::default());
                audit.reject.store(true, Ordering::SeqCst);
                *audit.reject_after.lock().unwrap() = Some(stage);
                *audit.reject_error.lock().unwrap() = Some(diagnostic.clone());
                *audit.gate_after.lock().unwrap() = Some(stage);
                let (release, waiting) = oneshot::channel();
                *audit.release.lock().unwrap() = Some(waiting);
                let agent = prepared(provider.clone(), &storage, audit.clone()).await;
                let authorization = agent
                    .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
                    .unwrap();
                let attachment = agent.start_attachment(authorization).unwrap();
                audit.entered.notified().await;
                let closing = if close_before_rejection {
                    let closing_agent = agent.clone();
                    let closing = tokio::spawn(async move { closing_agent.close(close_action()).await });
                    while agent.attachment_status().phase() != AttachmentPhase::Absent {
                        tokio::task::yield_now().await;
                    }
                    assert!(!closing.is_finished());
                    Some(closing)
                } else {
                    None
                };
                release.send(()).unwrap();
                assert!(attachment.wait().await.is_err());
                if let Some(closing) = closing {
                    assert!(closing.await.unwrap().is_err());
                }
                let status = agent.attachment_status();
                let records = audit.records.lock().unwrap().clone();
                let failure = status.evidence_failure().unwrap_or_else(|| panic!(
                    "audit origin lost for {stage:?}, {diagnostic:?}, close={close_before_rejection}; records={records:?}"
                ));
                assert_eq!(failure.code(), AttachmentFailureCode::Audit);
                assert_eq!(failure.error(), &diagnostic);
                assert_eq!(
                    records[0].session_id(),
                    &SessionId::new("conversation").unwrap()
                );
                assert_eq!(records[0].actor(), Some(&actor()));
                assert_eq!(failure.generation(), records[0].generation());
                assert!(
                    records
                        .iter()
                        .all(|record| record.after() != AttachmentAuditStage::Failed),
                    "audit rejection is not another provider failure: {records:?}"
                );
                assert_eq!(provider.calls.executions.load(Ordering::SeqCst), 0);
                assert_eq!(
                    provider.calls.closes.lock().unwrap().len(),
                    usize::from(stage == AttachmentAuditStage::ContextPublished)
                );
                assert!(agent.close(close_action()).await.is_err());
                assert_eq!(
                    provider.calls.closes.lock().unwrap().len(),
                    usize::from(stage == AttachmentAuditStage::ContextPublished)
                );
            }
        }
    }).await.expect("attachment audit failure and close settled");
}

#[tokio::test]
async fn spec_agent_031_an_opening_refused_as_not_offered_fails_its_attachment_as_such() {
    let storage = MemoryStorage::default();
    let agent = prepared(
        Arc::new(RejectingOpenProvider(AgentError::AgentUnavailable)),
        &storage,
        Arc::new(AttachmentAuditProbe::default()),
    )
    .await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    assert_eq!(
        agent.start_attachment(authorization).unwrap().wait().await,
        Err(AgentError::AgentUnavailable)
    );
    let status = agent.attachment_status();
    assert_eq!(
        status.phase(),
        AttachmentPhase::Failed(AttachmentFailureCode::AgentUnavailable)
    );
    assert_eq!(
        status.failure().unwrap().error(),
        &AgentError::AgentUnavailable
    );
    assert!(!AgentError::AttachmentUnavailable(status.phase()).leaves_work_owed());
}

#[tokio::test]
async fn provider_protocol_failure_keeps_its_distinct_transition_origin() {
    let diagnostic = AgentError::Protocol("audit transport rejected".into());
    let storage = MemoryStorage::default();
    let audit = Arc::new(AttachmentAuditProbe::default());
    let agent = prepared(
        Arc::new(RejectingOpenProvider(diagnostic.clone())),
        &storage,
        audit.clone(),
    )
    .await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    assert_eq!(
        agent.start_attachment(authorization).unwrap().wait().await,
        Err(diagnostic.clone())
    );
    let status = agent.attachment_status();
    assert_eq!(status.evidence_failure(), None);
    let failure = status.failure().unwrap();
    assert_eq!(failure.code(), AttachmentFailureCode::Provider);
    assert_eq!(failure.error(), &diagnostic);
    let records = audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 2);
    assert_eq!(records[1].before(), AttachmentAuditStage::Starting);
    assert_eq!(records[1].after(), AttachmentAuditStage::Failed);
    assert_eq!(records[1].cause(), AttachmentAuditCause::Failed);
    assert_eq!(records[1].generation(), records[0].generation());
    assert_eq!(records[1].actor(), Some(&actor()));
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn close_joins_context_publication_registered_before_delivery() {
    let storage = MemoryStorage::default();
    let provider = TestProvider::new();
    let audit = Arc::new(AttachmentAuditProbe::default());
    *audit.gate_after.lock().unwrap() = Some(AttachmentAuditStage::ContextPublished);
    let (release, waiting) = oneshot::channel();
    *audit.release.lock().unwrap() = Some(waiting);
    let agent = prepared(provider.clone(), &storage, audit.clone()).await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let attachment = agent.start_attachment(authorization).unwrap();
    audit.entered.notified().await;

    let closing = tokio::spawn({
        let agent = agent.clone();
        async move { agent.close(close_action()).await }
    });
    while agent.attachment_status().phase() != AttachmentPhase::Absent {
        tokio::task::yield_now().await;
    }
    assert!(!closing.is_finished());
    release.send(()).unwrap();
    closing.await.unwrap().unwrap();
    assert_eq!(attachment.wait().await, Err(AgentError::Closed));
    assert_eq!(provider.calls.closes.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn close_joins_failed_transition_registered_before_delivery() {
    let storage = MemoryStorage::default();
    let audit = Arc::new(AttachmentAuditProbe::default());
    *audit.gate_after.lock().unwrap() = Some(AttachmentAuditStage::Failed);
    let (release, waiting) = oneshot::channel();
    *audit.release.lock().unwrap() = Some(waiting);
    let agent = Agent::prepare(
        Arc::new(NoResourcesProvider),
        storage.manager().await,
        audit.clone(),
    )
    .await
    .unwrap();
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let attachment = agent.start_attachment(authorization).unwrap();
    audit.entered.notified().await;

    let closing = tokio::spawn({
        let agent = agent.clone();
        async move { agent.close(close_action()).await }
    });
    while agent.attachment_status().phase()
        != AttachmentPhase::Failed(AttachmentFailureCode::Provider)
    {
        tokio::task::yield_now().await;
    }
    assert!(!closing.is_finished());
    release.send(()).unwrap();
    closing.await.unwrap().unwrap();
    assert_eq!(attachment.wait().await, Err(AgentError::Closed));
    let records = audit.records.lock().unwrap().clone();
    let failed = records
        .iter()
        .find(|record| record.after() == AttachmentAuditStage::Failed)
        .unwrap();
    assert_eq!(
        failed.session_id(),
        &SessionId::new("conversation").unwrap()
    );
    assert_eq!(failed.generation(), records[0].generation());
    assert_eq!(failed.before(), AttachmentAuditStage::Starting);
    assert_eq!(failed.cause(), AttachmentAuditCause::Failed);
    assert_eq!(failed.actor(), Some(&actor()));
}

#[tokio::test]
async fn close_fences_and_wakes_only_its_held_authorization() {
    let first_storage = MemoryStorage::default();
    let second_storage = MemoryStorage::default();
    let first = prepared(
        TestProvider::new(),
        &first_storage,
        Arc::new(AcceptingAudit),
    )
    .await;
    let second = prepared(
        TestProvider::new(),
        &second_storage,
        Arc::new(AcceptingAudit),
    )
    .await;
    let first_authorization = first
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let second_authorization = second
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let first_cancelled = first_authorization.cancellation().wait();
    let second_cancelled = second_authorization.cancellation().wait();
    tokio::pin!(first_cancelled, second_cancelled);
    let closing = tokio::spawn({
        let first = first.clone();
        async move { first.close(close_action()).await }
    });
    tokio::time::timeout(Duration::from_secs(1), &mut first_cancelled)
        .await
        .expect("matching authorization woke");
    tokio::select! {
        biased;
        _ = &mut second_cancelled => panic!("unrelated authorization woke"),
        _ = tokio::task::yield_now() => {}
    }
    assert!(matches!(
        first.start_attachment(first_authorization),
        Err(AgentError::AttachmentAuthorizationStale)
    ));
    closing.await.unwrap().unwrap();
    second
        .start_attachment(second_authorization)
        .unwrap()
        .wait()
        .await
        .unwrap();
}

#[tokio::test]
async fn attachment_authorization_cannot_be_consumed_by_an_identical_other_agent() {
    let first_storage = MemoryStorage::default();
    let second_storage = MemoryStorage::default();
    let first = prepared(
        TestProvider::new(),
        &first_storage,
        Arc::new(AcceptingAudit),
    )
    .await;
    let second_audit = Arc::new(AttachmentAuditProbe::default());
    let (release, waiting) = oneshot::channel();
    *second_audit.release.lock().unwrap() = Some(waiting);
    let second = prepared(TestProvider::new(), &second_storage, second_audit.clone()).await;
    let first_authorization = first
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let second_authorization = second
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();

    assert!(matches!(
        first.start_attachment(second_authorization),
        Err(AgentError::AttachmentAuthorizationStale)
    ));
    second_audit.entered.notified().await;
    assert_eq!(first.attachment_status().phase(), AttachmentPhase::Waiting);
    first
        .start_attachment(first_authorization)
        .unwrap()
        .wait()
        .await
        .unwrap();
    assert!(matches!(
        second.authorize_attachment(AttachmentRequest::CallerRequested(actor())),
        Err(AgentError::AttachmentAuthorizationStale)
    ));
    release.send(()).unwrap();
    second_audit.completed.notified().await;
    let replacement = second
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    drop(replacement);
}

#[tokio::test]
async fn close_of_unopened_authorization_records_generation_and_closer_once() {
    let storage = MemoryStorage::default();
    let audit = Arc::new(AttachmentAuditProbe::default());
    let agent = prepared(TestProvider::new(), &storage, audit.clone()).await;
    let _authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();

    agent.close(close_action()).await.unwrap();
    agent.close(close_action()).await.unwrap();

    let closed = audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter(|record| record.cause() == AttachmentAuditCause::Closed)
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].generation(), 0);
    assert_eq!(closed[0].before(), AttachmentAuditStage::Waiting);
    assert_eq!(closed[0].after(), AttachmentAuditStage::Absent);
    assert_eq!(closed[0].actor(), Some(&close_action()));
}

#[tokio::test]
async fn rejecting_unopened_close_audit_remains_visible_and_blocks_success() {
    let storage = MemoryStorage::default();
    let audit = Arc::new(AttachmentAuditProbe::default());
    audit.reject.store(true, Ordering::SeqCst);
    *audit.reject_after.lock().unwrap() = Some(AttachmentAuditStage::Absent);
    let agent = prepared(TestProvider::new(), &storage, audit).await;
    let _authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();

    assert_eq!(
        agent.close(close_action()).await,
        Err(AgentError::AuditFailure)
    );
    assert_eq!(
        agent
            .attachment_status()
            .evidence_failure()
            .map(AttachmentFailure::code),
        Some(AttachmentFailureCode::Audit)
    );
    assert_eq!(
        agent.close(close_action()).await,
        Err(AgentError::AuditFailure)
    );
}

#[tokio::test]
async fn rejecting_starting_close_audit_blocks_close_and_retains_the_failed_generation() {
    let storage = MemoryStorage::default();
    let audit = Arc::new(AttachmentAuditProbe::default());
    audit.reject.store(true, Ordering::SeqCst);
    *audit.reject_after.lock().unwrap() = Some(AttachmentAuditStage::Absent);
    *audit.gate_after.lock().unwrap() = Some(AttachmentAuditStage::Starting);
    let (release, waiting) = oneshot::channel();
    *audit.release.lock().unwrap() = Some(waiting);
    let agent = prepared(TestProvider::new(), &storage, audit.clone()).await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let attachment = agent.start_attachment(authorization).unwrap();
    audit.entered.notified().await;

    let closing = tokio::spawn({
        let agent = agent.clone();
        async move { agent.close(close_action()).await }
    });
    while agent.attachment_status().phase() != AttachmentPhase::Absent {
        tokio::task::yield_now().await;
    }
    assert!(!closing.is_finished());
    release.send(()).unwrap();
    assert_eq!(closing.await.unwrap(), Err(AgentError::AuditFailure));
    assert_eq!(attachment.wait().await, Err(AgentError::Closed));
    let status = agent.attachment_status();
    let failed = status.evidence_failure().unwrap();
    assert_eq!(failed.generation(), 0);
    assert_eq!(failed.code(), AttachmentFailureCode::Audit);
}

#[tokio::test]
async fn automatic_stop_waits_for_and_retains_rejected_starting_close_audit() {
    let storage = MemoryStorage::default();
    let (start_release, start_waiting) = oneshot::channel();
    let (close_release, close_waiting) = oneshot::channel();
    let audit = Arc::new(AutomaticCloseAudit {
        starting_entered: Notify::new(),
        starting_release: Mutex::new(Some(start_waiting)),
        closed_entered: Notify::new(),
        closed_release: Mutex::new(Some(close_waiting)),
    });
    let agent = prepared(TestProvider::new(), &storage, audit.clone()).await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let attachment = agent.start_attachment(authorization).unwrap();
    audit.starting_entered.notified().await;
    let admission = agent
        .enqueue(request("automatic-close-audit"), Submitter::owner(actor()))
        .await
        .unwrap();
    audit.closed_entered.notified().await;
    assert!(agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .is_err());

    close_release.send(()).unwrap();
    start_release.send(()).unwrap();
    assert!(admission.wait().await.is_err());
    assert_eq!(attachment.wait().await, Err(AgentError::Closed));
    tokio::task::yield_now().await;
    assert!(agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .is_err());
    assert_eq!(
        agent
            .attachment_status()
            .evidence_failure()
            .map(AttachmentFailure::code),
        Some(AttachmentFailureCode::Audit)
    );
}

#[tokio::test]
async fn caller_loss_does_not_abandon_unopened_close_evidence() {
    let storage = MemoryStorage::default();
    let audit = Arc::new(AttachmentAuditProbe::default());
    *audit.gate_after.lock().unwrap() = Some(AttachmentAuditStage::Absent);
    let (release, waiting) = oneshot::channel();
    *audit.release.lock().unwrap() = Some(waiting);
    let agent = prepared(TestProvider::new(), &storage, audit.clone()).await;
    let _authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    let closing = tokio::spawn({
        let agent = agent.clone();
        async move { agent.close(close_action()).await }
    });
    audit.entered.notified().await;
    closing.abort();
    let _ = closing.await;
    release.send(()).unwrap();
    audit.completed.notified().await;

    assert!(audit
        .records
        .lock()
        .unwrap()
        .iter()
        .any(|record| record.cause() == AttachmentAuditCause::Closed));
    agent.close(close_action()).await.unwrap();
}

#[tokio::test]
async fn panicking_unopened_close_audit_is_reported_for_every_future_boundary() {
    for panic in [AuditPanic::Construct, AuditPanic::Poll, AuditPanic::Drop] {
        let storage = MemoryStorage::default();
        let agent = prepared(
            TestProvider::new(),
            &storage,
            Arc::new(PanickingAudit(panic)),
        )
        .await;
        let _authorization = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
            .unwrap();
        assert_eq!(
            agent.close(close_action()).await,
            Err(AgentError::AuditFailure)
        );
    }
}

#[tokio::test]
async fn abandoned_authorization_blocks_replacement_until_audit_settles() {
    let storage = MemoryStorage::default();
    let audit = Arc::new(AttachmentAuditProbe::default());
    let (release, waiting) = oneshot::channel();
    *audit.release.lock().unwrap() = Some(waiting);
    let agent = prepared(TestProvider::new(), &storage, audit.clone()).await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    drop(authorization);
    audit.entered.notified().await;
    assert_eq!(agent.attachment_status().phase(), AttachmentPhase::Waiting);
    assert!(matches!(
        agent.authorize_attachment(AttachmentRequest::CallerRequested(actor())),
        Err(AgentError::AttachmentAuthorizationStale)
    ));
    release.send(()).unwrap();
    audit.completed.notified().await;
    assert_eq!(agent.attachment_status().phase(), AttachmentPhase::Absent);
    let records = audit.records.lock().unwrap().clone();
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].session_id(),
        &SessionId::new("conversation").unwrap()
    );
    assert_eq!(records[0].generation(), 0);
    assert_eq!(records[0].before(), AttachmentAuditStage::Waiting);
    assert_eq!(records[0].after(), AttachmentAuditStage::Absent);
    assert_eq!(
        records[0].cause(),
        AttachmentAuditCause::AuthorizationAbandoned
    );
    assert_eq!(records[0].actor(), Some(&actor()));
}

#[tokio::test]
async fn superseded_abandonment_failure_remains_visible_without_revival() {
    let storage = MemoryStorage::default();
    let audit = Arc::new(AttachmentAuditProbe::default());
    audit.reject.store(true, Ordering::SeqCst);
    let (release, waiting) = oneshot::channel();
    *audit.release.lock().unwrap() = Some(waiting);
    let agent = prepared(TestProvider::new(), &storage, audit.clone()).await;
    let authorization = agent
        .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
        .unwrap();
    drop(authorization);
    audit.entered.notified().await;
    let closing = tokio::spawn({
        let agent = agent.clone();
        async move { agent.close(close_action()).await }
    });
    while agent.attachment_status().phase() == AttachmentPhase::Waiting {
        tokio::task::yield_now().await;
    }
    release.send(()).unwrap();
    assert_eq!(closing.await.unwrap(), Err(AgentError::AuditFailure));
    audit.completed.notified().await;
    let status = agent.attachment_status();
    assert_ne!(status.phase(), AttachmentPhase::Attached);
    assert_eq!(
        status.evidence_failure().map(AttachmentFailure::code),
        Some(AttachmentFailureCode::Audit)
    );
}

#[tokio::test]
async fn attachment_audit_construction_poll_and_drop_panics_settle_failed() {
    for failure in [AuditPanic::Construct, AuditPanic::Poll, AuditPanic::Drop] {
        let storage = MemoryStorage::default();
        let agent = prepared(
            TestProvider::new(),
            &storage,
            Arc::new(PanickingAudit(failure)),
        )
        .await;
        let authorization = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
            .unwrap();
        assert_eq!(
            agent.start_attachment(authorization).unwrap().wait().await,
            Err(AgentError::AuditFailure)
        );
        let status = agent.attachment_status();
        assert_eq!(
            status.phase(),
            AttachmentPhase::Failed(AttachmentFailureCode::Audit)
        );
        assert_eq!(status.failure().unwrap().cause(), AttachmentCause::Initial);
    }
}

#[tokio::test]
async fn provider_open_construction_poll_and_drop_panics_settle_without_unwind() {
    for failure in [OpenPanic::Construct, OpenPanic::Poll, OpenPanic::Drop] {
        let storage = MemoryStorage::default();
        let agent = Agent::prepare(
            Arc::new(PanickingProvider(failure)),
            storage.manager().await,
            Arc::new(AcceptingAudit),
        )
        .await
        .unwrap();
        let authorization = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
            .unwrap();
        assert!(agent
            .start_attachment(authorization)
            .unwrap()
            .wait()
            .await
            .is_err());
        assert!(matches!(
            agent.attachment_status().phase(),
            AttachmentPhase::Failed(_)
        ));
    }
}

#[tokio::test]
async fn cleanup_construction_poll_and_drop_panics_remain_retryable() {
    for failure in [
        CleanupPanic::Construct,
        CleanupPanic::Poll,
        CleanupPanic::Drop,
        CleanupPanic::DropAfterCompletionFailure,
        CleanupPanic::DropAfterEqualCompletionFailure,
    ] {
        let storage = MemoryStorage::default();
        let agent = Agent::prepare(
            Arc::new(PanickingCleanupProvider { failure }),
            storage.manager().await,
            Arc::new(AcceptingAudit),
        )
        .await
        .unwrap();
        let authorization = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
            .unwrap();
        agent
            .start_attachment(authorization)
            .unwrap()
            .wait()
            .await
            .unwrap();

        let expected = match failure {
            CleanupPanic::DropAfterCompletionFailure => AgentError::MultipleOperationFailures {
                first_error: Box::new(AgentError::Transport("cleanup completion failed".into())),
                subsequent_error: Box::new(AgentError::CleanupUncertain),
            },
            CleanupPanic::DropAfterEqualCompletionFailure => {
                AgentError::MultipleOperationFailures {
                    first_error: Box::new(AgentError::CleanupUncertain),
                    subsequent_error: Box::new(AgentError::CleanupUncertain),
                }
            }
            _ => AgentError::CleanupUncertain,
        };
        assert_eq!(agent.close(close_action()).await, Err(expected.clone()));
        assert_eq!(
            agent.close(close_action()).await,
            if matches!(
                failure,
                CleanupPanic::Drop
                    | CleanupPanic::DropAfterCompletionFailure
                    | CleanupPanic::DropAfterEqualCompletionFailure
            ) {
                Err(expected)
            } else {
                Ok(CloseOutcome { forced: false })
            }
        );
        drop(agent);
        drop(storage.manager().await);
    }
}

#[tokio::test]
async fn provider_context_save_panics_fail_durably_and_cleanup_provider() {
    for failure in [SavePanic::Construct, SavePanic::Poll, SavePanic::Drop] {
        let backing = MemoryStorage::default();
        let failures = Arc::new(Mutex::new(None));
        let storage = Arc::new(PanickingStorage {
            backing: backing.clone(),
            failure: failures.clone(),
        });
        let manager = SessionManager::open(
            Some(SessionId::new("panic-save-conversation").unwrap()),
            storage,
            std::sync::Arc::new(
                nessa_sdk::infrastructure::session_storage::RuntimeMessageCommitClock::new(),
            ),
        )
        .await
        .unwrap();
        let provider = TestProvider::new();
        let audit = Arc::new(AttachmentAuditProbe::default());
        let agent = Agent::prepare(provider.clone(), manager, audit.clone())
            .await
            .unwrap();
        *failures.lock().unwrap() = Some(failure);
        let authorization = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
            .unwrap();
        assert!(agent
            .start_attachment(authorization)
            .unwrap()
            .wait()
            .await
            .is_err());
        assert_eq!(provider.calls.opens.lock().unwrap().len(), 1);
        assert_eq!(provider.calls.closes.lock().unwrap().len(), 1);
        assert!(matches!(
            agent.attachment_status().phase(),
            AttachmentPhase::Failed(AttachmentFailureCode::Storage)
        ));
        let retry = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
            .unwrap();
        agent.start_attachment(retry).unwrap().wait().await.unwrap();
        assert_eq!(provider.calls.opens.lock().unwrap().len(), 2);
        assert!(provider.calls.opens.lock().unwrap()[1].is_some());
        let records = audit.records.lock().unwrap().clone();
        let reopen = records
            .iter()
            .find(|record| record.cause() == AttachmentAuditCause::Started(AttachmentCause::Reopen))
            .unwrap();
        assert!(reopen.generation() > records[0].generation());
        assert_eq!(reopen.actor(), Some(&actor()));
        let published = records.last().unwrap();
        assert_eq!(published.generation(), reopen.generation());
        assert_eq!(published.session_id(), reopen.session_id());
        assert_eq!(published.actor(), reopen.actor());
        assert_eq!(published.before(), AttachmentAuditStage::Starting);
        assert_eq!(published.after(), AttachmentAuditStage::ContextPublished);
        assert_eq!(published.cause(), AttachmentAuditCause::Published);
        agent.close(close_action()).await.unwrap();
    }
}

#[tokio::test]
async fn queue_audit_panics_preserve_owned_receipt_and_prevent_dispatch() {
    for failure in [AuditPanic::Construct, AuditPanic::Poll, AuditPanic::Drop] {
        let storage = MemoryStorage::default();
        let provider = TestProvider::new();
        let agent = Agent::prepare(
            provider.clone(),
            storage.manager().await,
            Arc::new(QueuePanickingAudit(failure)),
        )
        .await
        .unwrap();
        let authorization = agent
            .authorize_attachment(AttachmentRequest::CallerRequested(actor()))
            .unwrap();
        agent
            .start_attachment(authorization)
            .unwrap()
            .wait()
            .await
            .unwrap();

        let admission = agent
            .enqueue(request("queue-audit-panic"), Submitter::owner(actor()))
            .await
            .unwrap();
        let original_evidence = admission.evidence().clone();
        assert!(
            matches!(admission.evidence(), AdmissionEvidence::Failed(failure)
            if failure.audit() == Some(&AgentError::AuditFailure))
        );
        assert!(admission.wait().await.is_err());
        assert_eq!(provider.calls.executions.load(Ordering::SeqCst), 0);
        agent.close(close_action()).await.unwrap();
        drop(agent);
        let restored = attached_agent(provider.clone(), storage.manager().await)
            .await
            .unwrap();
        let retry = restored
            .enqueue(request("queue-audit-panic"), Submitter::owner(actor()))
            .await
            .unwrap();
        assert_eq!(retry.evidence(), &original_evidence);
        assert!(retry.wait().await.is_err());
        assert_eq!(provider.calls.executions.load(Ordering::SeqCst), 0);
        restored.close(close_action()).await.unwrap();
    }
}

#[path = "initialization/startup_control.rs"]
mod startup_control;

struct SwappedSnapshotLoadStorage {
    backing: InMemoryStorage,
    foreign: SessionSaveGeneration,
    state: SessionLoadState,
    saves: Arc<AtomicUsize>,
}
struct SwappedSnapshotLoadLease {
    backing: Box<dyn SessionStorageLease>,
    foreign: SessionSaveGeneration,
    state: SessionLoadState,
    saves: Arc<AtomicUsize>,
}
impl SessionStorage for SwappedSnapshotLoadStorage {
    fn open(&self, id: SessionId) -> StorageFuture<'_, Box<dyn SessionStorageLease>> {
        Box::pin(async move {
            Ok(Box::new(SwappedSnapshotLoadLease {
                backing: self.backing.open(id).await?,
                foreign: self.foreign.clone(),
                state: self.state,
                saves: self.saves.clone(),
            }) as Box<dyn SessionStorageLease>)
        })
    }
}
impl SessionStorageLease for SwappedSnapshotLoadLease {
    fn load(&self) -> StorageFuture<'_, SessionLoad> {
        Box::pin(async move {
            let actual = self.backing.load().await?;
            Ok(SessionLoad::new(
                actual.snapshot().cloned(),
                self.foreign.clone(),
                self.state,
            ))
        })
    }
    fn save_changes(
        &self,
        generation: SessionSaveGeneration,
        units: Vec<SessionSaveUnit>,
    ) -> StorageFuture<'_, SessionSaveReceipt> {
        self.saves.fetch_add(1, Ordering::SeqCst);
        self.backing.save_changes(generation, units)
    }
    fn erase(&self) -> StorageFuture<'_, ()> {
        self.backing.erase()
    }
}

#[tokio::test]
async fn foreign_snapshot_load_refuses_before_initial_save_or_provider_open() {
    for state in [SessionLoadState::Published, SessionLoadState::Unfinished] {
        let backing = InMemoryStorage::new();
        let other = backing
            .open(SessionId::new("other-conversation").unwrap())
            .await
            .unwrap();
        let foreign = other.load().await.unwrap().binding().clone();
        let saves = Arc::new(AtomicUsize::new(0));
        let storage = Arc::new(SwappedSnapshotLoadStorage {
            backing,
            foreign,
            state,
            saves: saves.clone(),
        });
        let manager = SessionManager::open(
            Some(SessionId::new("requested-conversation").unwrap()),
            storage,
            Arc::new(RuntimeMessageCommitClock::new()),
        )
        .await
        .unwrap();
        let provider = TestProvider::new();
        let result = Agent::prepare(provider.clone(), manager, Arc::new(AcceptingAudit)).await;
        assert!(matches!(
            result.as_ref().map_err(|failure| failure.cause()),
            Err(AgentError::Storage(StorageError::IdentityMismatch))
        ));
        assert_eq!(saves.load(Ordering::SeqCst), 0);
        assert!(provider.calls.opens.lock().unwrap().is_empty());
    }
}
