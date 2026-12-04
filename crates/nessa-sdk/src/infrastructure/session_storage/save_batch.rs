//! One save's physical events share one store transaction.
//!
//! `SaveCommits` is the only owner of that grouping. The record runtime still
//! admits each event through `Runtime::append`. The first append of an armed
//! attempt is the one that calls the store's `append_batch`. Later events in
//! the committed chunk return the receipts from that call. A chunk the store
//! rolls back is not retried as a group: the rest of the attempt appends one
//! event at a time, so a refused later row leaves the earlier rows durable.

use crate::infrastructure::session_storage::MAX_STORED_RECORD_BYTES;
use async_trait::async_trait;
#[cfg(feature = "postgres")]
use event_stream::infrastructure::{PostgresOptions, PostgresStore};
use event_stream::{
    infrastructure::{SqliteOptions, SqliteStore},
    AppendBatch, AppendBatchLimits, AppendReceipt, AppendRequest, CleanupLimits, CleanupProgress,
    Error, EventStore, FenceEpoch, LifecycleReceipt, LifecycleRequest, LifecycleStore, NewEvent,
    Page, PageLimits, Result, StoreCapabilities, StreamCatalog, StreamId, StreamKey, StreamPage,
    MAX_APPEND_BATCH_RECORDS,
};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex,
};

pub(super) type RecordRuntime = event_stream::Runtime<RecordStore>;

/// Where the records live: a SQLite file on this machine, or the deployment's
/// shared Postgres store (ADR 1705). Either way the store is opened with the
/// leader's epoch, which raises its fence before anything is read.
#[derive(Clone, Debug)]
pub(super) enum RecordLocation {
    Sqlite(Box<SqliteOptions>),
    #[cfg(feature = "postgres")]
    Postgres(Box<PostgresOptions>),
}

impl RecordLocation {
    pub(super) fn fenced(self, epoch: FenceEpoch) -> Self {
        match self {
            Self::Sqlite(mut options) => {
                options.fence = epoch;
                Self::Sqlite(options)
            }
            #[cfg(feature = "postgres")]
            Self::Postgres(mut options) => {
                options.fence = epoch;
                Self::Postgres(options)
            }
        }
    }

    /// Whether saves may group their events into one append. A store set to
    /// fail at a chosen point (tests only) appends one event at a time.
    pub(super) fn groups_saves(&self) -> bool {
        match self {
            Self::Sqlite(options) => options.failure_injection.is_none(),
            #[cfg(feature = "postgres")]
            Self::Postgres(_) => true,
        }
    }
}

pub(super) struct RecordStoreOptions {
    pub(super) location: RecordLocation,
    pub(super) saves: Arc<SaveCommits>,
}

pub(super) struct RecordStore {
    backend: Backend,
    saves: Arc<SaveCommits>,
}

enum Backend {
    Sqlite(Box<SqliteStore>),
    #[cfg(feature = "postgres")]
    Postgres(Box<PostgresStore>),
}

/// Call the same method on whichever store this is.
macro_rules! on_backend {
    ($backend:expr, $store:ident => $call:expr) => {
        match $backend {
            Backend::Sqlite($store) => $call,
            #[cfg(feature = "postgres")]
            Backend::Postgres($store) => $call,
        }
    };
}

/// Groups the physical events of one save attempt.
pub(super) struct SaveCommits {
    inner: Mutex<Vec<Attempt>>,
    next_id: AtomicU64,
}

struct Attempt {
    id: u64,
    stream: StreamKey,
    events: Arc<[NewEvent]>,
    /// Next event index that has not been committed by a chunk.
    cursor: usize,
    opened: bool,
    mode: Mode,
}

enum Mode {
    Group,
    /// `from` is an index into `events`. `receipts` aligns with that suffix.
    Ready {
        from: usize,
        receipts: Vec<AppendReceipt>,
    },
    /// Committed prefix, then one append per remaining event. A later isolated
    /// refusal must not open a new group that can roll that prefix's neighbors back.
    Prefix {
        from: usize,
        receipts: Vec<AppendReceipt>,
    },
    /// A chunk is inside `append_batch`. A second append must not start another.
    Running,
    /// The rest of this attempt is one durable append per event.
    Single,
}

pub(super) struct AttemptGuard {
    commits: Option<Arc<SaveCommits>>,
    id: u64,
}

enum Prepared {
    Passthrough,
    Cached(AppendReceipt),
    Lead {
        id: u64,
        from: usize,
        batch: AppendBatch,
    },
}

enum Completed {
    Done(AppendReceipt),
    /// The chunk rolled back. Append this event by itself.
    RetryOne,
    Failed(Error),
}

impl SaveCommits {
    pub(super) fn new() -> Self {
        Self {
            inner: Mutex::new(Vec::new()),
            next_id: AtomicU64::new(1),
        }
    }

    pub(super) fn arm(
        self: &Arc<Self>,
        stream: StreamKey,
        events: Arc<[NewEvent]>,
    ) -> AttemptGuard {
        if events.len() < 2 {
            return AttemptGuard {
                commits: None,
                id: 0,
            };
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.lock().push(Attempt {
            id,
            stream,
            events,
            cursor: 0,
            opened: false,
            mode: Mode::Group,
        });
        AttemptGuard {
            commits: Some(Arc::clone(self)),
            id,
        }
    }

    fn prepare(&self, stream: &StreamKey, event_id: &event_stream::EventId) -> Prepared {
        let mut attempts = self.lock();
        let Some(attempt) = attempts.iter_mut().find(|attempt| {
            &attempt.stream == stream && attempt.events.iter().any(|event| event.id == *event_id)
        }) else {
            return Prepared::Passthrough;
        };
        let index = attempt
            .events
            .iter()
            .position(|event| event.id == *event_id)
            .expect("the find above located this event");
        if let Mode::Ready { from, receipts } | Mode::Prefix { from, receipts } = &attempt.mode {
            if index >= *from && index - from < receipts.len() {
                return Prepared::Cached(receipts[index - from].clone());
            }
        }
        if matches!(
            attempt.mode,
            Mode::Single | Mode::Running | Mode::Prefix { .. }
        ) {
            return Prepared::Passthrough;
        }
        if !attempt.opened {
            attempt.opened = true;
            attempt.cursor = index;
        }
        if index != attempt.cursor {
            return Prepared::Passthrough;
        }
        let Some(batch) = pack(&attempt.stream, &attempt.events[index..]) else {
            attempt.mode = Mode::Single;
            return Prepared::Passthrough;
        };
        let id = attempt.id;
        attempt.mode = Mode::Running;
        Prepared::Lead {
            id,
            from: index,
            batch,
        }
    }

    fn complete(&self, id: u64, from: usize, results: Vec<Result<AppendReceipt>>) -> Completed {
        let mut attempts = self.lock();
        let Some(attempt) = attempts.iter_mut().find(|attempt| attempt.id == id) else {
            return Completed::Failed(Error::StoreWriteFailed(
                "save batch attempt ended before its commit".into(),
            ));
        };
        if results.iter().any(|result| {
            matches!(
                result,
                Err(Error::StoreCorrupt(_) | Error::OwnershipLost | Error::RuntimeFaulted(_))
            )
        }) {
            attempt.mode = Mode::Single;
            return Completed::Failed(
                results
                    .into_iter()
                    .find_map(|result| result.err())
                    .unwrap_or(Error::StoreCorrupt(
                        "save batch failed without an error".into(),
                    )),
            );
        }
        let total = results.len();
        let committed = results.iter().take_while(|result| result.is_ok()).count();
        if committed == 0 {
            attempt.mode = Mode::Single;
            return Completed::RetryOne;
        }
        let receipts = results
            .into_iter()
            .take(committed)
            .map(|result| result.expect("counted successes"))
            .collect::<Vec<_>>();
        let lead = receipts[0].clone();
        attempt.cursor = from + committed;
        // A full chunk may be followed by another chunk. A short prefix means a
        // later item in this chunk was refused; do not group past that refusal.
        attempt.mode = if committed == total {
            Mode::Ready { from, receipts }
        } else {
            Mode::Prefix { from, receipts }
        };
        Completed::Done(lead)
    }

    fn remove(&self, id: u64) {
        self.lock().retain(|attempt| attempt.id != id);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Attempt>> {
        self.inner
            .lock()
            .unwrap_or_else(|poison| poison.into_inner())
    }
}

impl Drop for AttemptGuard {
    fn drop(&mut self) {
        if let Some(commits) = self.commits.take() {
            commits.remove(self.id);
        }
    }
}

/// Largest prefix `AppendBatch::new` accepts. That constructor is the only
/// record-count and byte-ceiling owner; a prefix it rejects is not sent.
fn pack(stream: &StreamKey, events: &[NewEvent]) -> Option<AppendBatch> {
    let limits = AppendBatchLimits {
        max_records: MAX_APPEND_BATCH_RECORDS,
        max_bytes: MAX_STORED_RECORD_BYTES,
    };
    let mut low = 2;
    let mut high = events.len().min(MAX_APPEND_BATCH_RECORDS);
    let mut accepted = None;
    while low <= high {
        let mid = low + (high - low) / 2;
        match batch_prefix(stream, &events[..mid], limits) {
            Ok(batch) => {
                accepted = Some(batch);
                low = mid + 1;
            }
            Err(Error::CapacityExceeded) => high = mid - 1,
            Err(_) => return None,
        }
    }
    accepted
}

fn batch_prefix(
    stream: &StreamKey,
    events: &[NewEvent],
    limits: AppendBatchLimits,
) -> Result<AppendBatch> {
    let items = events
        .iter()
        .map(|event| AppendRequest {
            stream: stream.clone(),
            event: event.clone(),
        })
        .collect();
    AppendBatch::new(items, limits)
}

#[async_trait]
impl EventStore for RecordStore {
    type Options = RecordStoreOptions;

    async fn open(options: Self::Options) -> Result<Self> {
        let backend = match options.location {
            RecordLocation::Sqlite(sqlite) => {
                Backend::Sqlite(Box::new(SqliteStore::open(*sqlite).await?))
            }
            #[cfg(feature = "postgres")]
            RecordLocation::Postgres(postgres) => {
                Backend::Postgres(Box::new(PostgresStore::open(*postgres).await?))
            }
        };
        Ok(Self {
            backend,
            saves: options.saves,
        })
    }

    fn capabilities(&self) -> StoreCapabilities {
        on_backend!(&self.backend, store => store.capabilities())
    }

    async fn create_if_absent(&self, id: &StreamId) -> Result<StreamKey> {
        on_backend!(&self.backend, store => store.create_if_absent(id).await)
    }

    async fn find_stream(&self, id: &StreamId) -> Result<Option<StreamKey>> {
        on_backend!(&self.backend, store => store.find_stream(id).await)
    }

    async fn append_atomic(&self, stream: &StreamKey, event: NewEvent) -> Result<AppendReceipt> {
        match self.saves.prepare(stream, &event.id) {
            Prepared::Passthrough => {
                on_backend!(&self.backend, store => store.append_atomic(stream, event).await)
            }
            Prepared::Cached(receipt) => Ok(receipt),
            Prepared::Lead { id, from, batch } => {
                let results = self.append_batch(&batch).await;
                if let Err(error) = batch.validate_results(&results) {
                    self.saves
                        .complete(id, from, vec![Err(error.clone()); results.len()]);
                    return Err(error);
                }
                match self.saves.complete(id, from, results) {
                    Completed::Done(receipt) => Ok(receipt),
                    Completed::RetryOne => {
                        on_backend!(&self.backend, store => store.append_atomic(stream, event).await)
                    }
                    Completed::Failed(error) => Err(error),
                }
            }
        }
    }

    async fn append_batch(&self, batch: &AppendBatch) -> Vec<Result<AppendReceipt>> {
        on_backend!(&self.backend, store => store.append_batch(batch).await)
    }

    async fn lookup_event(
        &self,
        stream: &StreamKey,
        id: &event_stream::EventId,
    ) -> Result<Option<Arc<event_stream::Record>>> {
        on_backend!(&self.backend, store => store.lookup_event(stream, id).await)
    }

    async fn bounds(&self, stream: &StreamKey) -> Result<event_stream::Bounds> {
        on_backend!(&self.backend, store => store.bounds(stream).await)
    }

    async fn read_range(
        &self,
        stream: &StreamKey,
        after: u64,
        through: u64,
        limits: PageLimits,
    ) -> Result<Page> {
        on_backend!(&self.backend, store => store.read_range(stream, after, through, limits).await)
    }

    async fn close(&self) -> Result<()> {
        on_backend!(&self.backend, store => store.close().await)
    }
}

#[async_trait]
impl LifecycleStore for RecordStore {
    async fn change_lifecycle(&self, request: LifecycleRequest) -> Result<LifecycleReceipt> {
        on_backend!(&self.backend, store => store.change_lifecycle(request).await)
    }

    async fn cleanup_retired(&self, limits: CleanupLimits) -> Result<CleanupProgress> {
        on_backend!(&self.backend, store => store.cleanup_retired(limits).await)
    }
}

#[async_trait]
impl StreamCatalog for RecordStore {
    async fn streams(&self, prefix: &str, after: u64, limit: usize) -> Result<StreamPage> {
        on_backend!(&self.backend, store => store.streams(prefix, after, limit).await)
    }
}

// Only so the test-only retention impl below can exist.
#[cfg(test)]
#[async_trait]
impl event_stream::SnapshotStore for RecordStore {
    async fn begin_snapshot(
        &self,
        descriptor: event_stream::SnapshotDescriptor,
    ) -> event_stream::SnapshotResult<event_stream::SnapshotUploadProgress> {
        self.sqlite().begin_snapshot(descriptor).await
    }

    async fn put_snapshot_chunk(
        &self,
        id: event_stream::SnapshotId,
        chunk: event_stream::SnapshotChunk,
    ) -> event_stream::SnapshotResult<event_stream::SnapshotUploadProgress> {
        self.sqlite().put_snapshot_chunk(id, chunk).await
    }

    async fn snapshot_status(
        &self,
        id: event_stream::SnapshotId,
    ) -> event_stream::SnapshotResult<event_stream::SnapshotUploadProgress> {
        self.sqlite().snapshot_status(id).await
    }

    async fn verify_snapshot_step(
        &self,
        id: event_stream::SnapshotId,
        limits: event_stream::VerificationLimits,
    ) -> event_stream::SnapshotResult<event_stream::SnapshotUploadProgress> {
        self.sqlite().verify_snapshot_step(id, limits).await
    }

    async fn publish_snapshot(
        &self,
        id: event_stream::SnapshotId,
    ) -> event_stream::SnapshotResult<event_stream::SnapshotDescriptor> {
        self.sqlite().publish_snapshot(id).await
    }

    async fn abort_snapshot(
        &self,
        id: event_stream::SnapshotId,
    ) -> event_stream::SnapshotResult<event_stream::SnapshotAbortReceipt> {
        self.sqlite().abort_snapshot(id).await
    }

    async fn cleanup_snapshot_staging(
        &self,
        limits: event_stream::SnapshotCleanupLimits,
    ) -> event_stream::SnapshotResult<event_stream::SnapshotCleanupProgress> {
        self.sqlite().cleanup_snapshot_staging(limits).await
    }

    async fn list_snapshot_uploads(
        &self,
        after: Option<event_stream::SnapshotId>,
        limits: PageLimits,
    ) -> event_stream::SnapshotResult<event_stream::SnapshotUploadPage> {
        self.sqlite().list_snapshot_uploads(after, limits).await
    }

    async fn list_snapshots(
        &self,
        stream: &StreamKey,
        after: Option<event_stream::SnapshotContinuation>,
        limits: PageLimits,
    ) -> event_stream::SnapshotResult<event_stream::SnapshotPage> {
        self.sqlite().list_snapshots(stream, after, limits).await
    }

    async fn acquire_recovery(
        &self,
        id: event_stream::SnapshotId,
        lifetime: std::time::Duration,
    ) -> event_stream::SnapshotResult<event_stream::RecoveryPlan> {
        self.sqlite().acquire_recovery(id, lifetime).await
    }

    async fn read_snapshot_chunk(
        &self,
        lease: event_stream::RecoveryLeaseId,
        offset: u64,
        max_bytes: usize,
    ) -> event_stream::SnapshotResult<event_stream::SnapshotBytePage> {
        self.sqlite()
            .read_snapshot_chunk(lease, offset, max_bytes)
            .await
    }

    async fn read_recovery_page(
        &self,
        lease: event_stream::RecoveryLeaseId,
        after: u64,
        limits: PageLimits,
    ) -> event_stream::SnapshotResult<Page> {
        self.sqlite().read_recovery_page(lease, after, limits).await
    }

    async fn release_recovery(
        &self,
        lease: event_stream::RecoveryLeaseId,
    ) -> event_stream::SnapshotResult<event_stream::RecoveryRelease> {
        self.sqlite().release_recovery(lease).await
    }
}

// Retention is not part of the record store's contract; only the terminal
// discovery tests move a stream's floor, and only on SQLite.
#[cfg(test)]
#[async_trait]
impl event_stream::RetentionStore for RecordStore {
    async fn retention_status(
        &self,
        stream: &StreamKey,
    ) -> event_stream::RetentionResult<event_stream::RetentionStatus> {
        self.sqlite().retention_status(stream).await
    }

    async fn enable_retry_policy(
        &self,
        request: event_stream::EnableRetryPolicy,
    ) -> event_stream::RetentionResult<event_stream::EnableRetryPolicyReceipt> {
        self.sqlite().enable_retry_policy(request).await
    }

    async fn advance_retry_generation(
        &self,
        request: event_stream::AdvanceRetryGeneration,
    ) -> event_stream::RetentionResult<event_stream::AdvanceRetryGenerationReceipt> {
        self.sqlite().advance_retry_generation(request).await
    }

    async fn expire_retry_generations(
        &self,
        request: event_stream::ExpireRetryGenerations,
    ) -> event_stream::RetentionResult<event_stream::ExpireRetryGenerationsReceipt> {
        self.sqlite().expire_retry_generations(request).await
    }

    async fn append_generated(
        &self,
        stream: &StreamKey,
        event: event_stream::GeneratedEvent,
    ) -> event_stream::RetentionResult<AppendReceipt> {
        self.sqlite().append_generated(stream, event).await
    }

    async fn lookup_generated(
        &self,
        stream: &StreamKey,
        generation: event_stream::RetryGeneration,
        event_id: &event_stream::EventId,
    ) -> event_stream::RetentionResult<Option<Arc<event_stream::Record>>> {
        self.sqlite()
            .lookup_generated(stream, generation, event_id)
            .await
    }

    async fn advance_retention_floor(
        &self,
        request: event_stream::AdvanceRetentionFloor,
    ) -> event_stream::RetentionResult<event_stream::AdvanceRetentionFloorReceipt> {
        self.sqlite().advance_retention_floor(request).await
    }

    async fn cleanup_retention(
        &self,
        limits: event_stream::RetentionCleanupLimits,
    ) -> event_stream::RetentionResult<event_stream::RetentionCleanupProgress> {
        self.sqlite().cleanup_retention(limits).await
    }
}

#[cfg(test)]
impl RecordStore {
    fn sqlite(&self) -> &SqliteStore {
        match &self.backend {
            Backend::Sqlite(store) => store,
            #[cfg(feature = "postgres")]
            Backend::Postgres(_) => panic!("retention tests run on SQLite"),
        }
    }
}
