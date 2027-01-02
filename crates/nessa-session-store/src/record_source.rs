//! Bounded read access to committed physical conversation records.

#![deny(missing_docs)]

use super::record_runtime::RecordRuntime;
#[cfg(any(test, feature = "test-support"))]
use super::terminal_discovery::DiscoveryHold;
use super::{
    record::RecordStorage,
    terminal_discovery::{CapturedCeiling, DiscoveryQuery, ExactPublication, TerminalCache},
};
use event_stream::{Cursor, Error as StreamError, EventReader, PageLimits, StreamId, StreamKey};
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_agent_ports::agent_execution::sessions::{CommittedSession, StorageError};
use nessa_session_records::{
    frame_payload, incarnation_id, physical_record_schema, RecordReadStatus, RecordStreamIdentity,
    TranscriptError, TranscriptFold,
};
use nessa_sync::replication::{
    application::{RecordSource, SourceError},
    domain::{validate_page_request, Id, Limits, Page, PageRequest, Record, Scope},
    infrastructure::{MAX_PAGE_PAYLOAD, MAX_PAGE_RECORDS},
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::Duration,
};
use tokio::runtime::Handle;

const SOURCE_QUEUE_CAPACITY: usize = 64;
const COMMITTED_VIEW_CACHE_ENTRIES: usize = 64;
const COMMITTED_VIEW_CACHE_BYTES: usize = 256 * 1024 * 1024;
const COMMITTED_READ_FRAMES: usize = 256;
/// Backstop for an unbounded head or page whose stream stays checked out.
/// The wait runs on its own thread, not the runtime's blocking pool: owner
/// commands such as pairing cancel need that pool, and a one-thread pool
/// deadlocks if this wait takes it. Past this bound the scan answers
/// unavailable instead of leaving the thread parked.
const UNBOUNDED_DISCOVERY_WAIT: Duration = Duration::from_secs(30);

#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CommittedReadPoint {
    Lookup,
    Joined,
}

#[cfg(test)]
pub(super) struct CommittedReadGate {
    pub(super) point: CommittedReadPoint,
    pub(super) entered: mpsc::Sender<()>,
    pub(super) release: mpsc::Receiver<()>,
}

#[cfg(test)]
pub(super) enum CommittedPageProbe {
    Observe(mpsc::Sender<(thread::ThreadId, thread::ThreadId, Option<String>)>),
    PanicOnce,
}

pub(super) struct CachedCommittedRead {
    scope: Scope,
    stream: StreamKey,
    receiver: Mutex<CommittedReceiver>,
    retained_bytes: AtomicUsize,
    lifetime: CacheLifetime,
}
impl CachedCommittedRead {
    fn publish_retained_bytes(&self, receiver: &CommittedReceiver) {
        self.retained_bytes.store(
            receiver_retained_bytes(&receiver.fold, &self.scope),
            Ordering::Release,
        );
    }
}
struct CommittedReceiver {
    fold: TranscriptFold,
    through: Option<u64>,
}

#[derive(Default)]
struct CacheLifetime(AtomicU8);
impl CacheLifetime {
    #[allow(deprecated, reason = "Rust 1.89 MSRV; try_update requires Rust 1.95")]
    fn pin(&self, pinned: bool) -> Result<(), StorageError> {
        self.0
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |current| {
                (current != 2).then_some(u8::from(pinned))
            })
            .map(|_| ())
            .map_err(|_| StorageError::IdentityMismatch)
    }
    fn retire(&self) {
        self.0.store(2, Ordering::Release);
    }
    fn is_pinned(&self) -> bool {
        self.0.load(Ordering::Acquire) == 1
    }
    fn is_obsolete(&self) -> bool {
        self.0.load(Ordering::Acquire) == 2
    }
}
type CommittedCache = HashMap<Scope, Arc<CachedCommittedRead>>;
fn scope_text_bytes(scope: &Scope) -> usize {
    [
        scope.receiver(),
        scope.origin(),
        scope.stream(),
        scope.incarnation(),
        scope.schema(),
        scope.access_epoch(),
    ]
    .iter()
    .map(|id| id.as_str().len())
    .sum()
}
fn cache_retained_bytes(cache: &CommittedCache) -> usize {
    cache
        .capacity()
        .saturating_mul(std::mem::size_of::<(Scope, Arc<CachedCommittedRead>)>() + 16)
        .saturating_add(
            cache
                .iter()
                .map(|(key, entry)| {
                    scope_text_bytes(key)
                        .saturating_add(entry.retained_bytes.load(Ordering::Acquire))
                })
                .fold(0usize, usize::saturating_add),
        )
}
fn invalid_stream(error: &StreamError) -> bool {
    matches!(
        error,
        StreamError::StaleIncarnation { .. }
            | StreamError::StreamUnavailable { .. }
            | StreamError::StreamNotFound
    )
}
fn retire_receiver(
    cache: &Mutex<CommittedCache>,
    entry: &CachedCommittedRead,
) -> Result<(), StorageError> {
    let _cache = cache
        .lock()
        .map_err(|_| StorageError::Io("committed view lock poisoned".into()))?;
    entry.lifetime.retire();
    Ok(())
}
fn retire_invalid_receivers(
    cache: &Mutex<CommittedCache>,
    runtime: &RecordRuntime,
    handle: &Handle,
) -> Result<(), StorageError> {
    let entries: Vec<_> = cache
        .lock()
        .map_err(|_| StorageError::Io("committed view lock poisoned".into()))?
        .values()
        .cloned()
        .collect();
    for entry in entries {
        if handle
            .block_on(runtime.bounds(&entry.stream))
            .as_ref()
            .is_err_and(invalid_stream)
        {
            retire_receiver(cache, &entry)?;
        }
    }
    Ok(())
}
fn cached_receiver(
    cache: &Mutex<CommittedCache>,
    scope: Scope,
    stream: StreamKey,
) -> Result<Arc<CachedCommittedRead>, StorageError> {
    let mut cache = cache
        .lock()
        .map_err(|_| StorageError::Io("committed view lock poisoned".into()))?;
    if let Some(entry) = cache.get(&scope) {
        return if entry.lifetime.is_obsolete() {
            Err(StorageError::IdentityMismatch)
        } else {
            Ok(entry.clone())
        };
    }
    while cache.len() >= COMMITTED_VIEW_CACHE_ENTRIES
        || cache_retained_bytes(&cache) >= COMMITTED_VIEW_CACHE_BYTES
    {
        let Some(evict) = cache
            .iter()
            .find(|(_, entry)| !entry.lifetime.is_pinned() && Arc::strong_count(entry) == 1)
            .map(|(key, _)| key.clone())
        else {
            return Err(StorageError::ReadCapacity);
        };
        cache.remove(&evict);
    }
    let fold = TranscriptFold::new(scope.clone()).map_err(committed_fold_error)?;
    let bytes = receiver_retained_bytes(&fold, &scope);
    let entry = Arc::new(CachedCommittedRead {
        scope: scope.clone(),
        stream,
        receiver: Mutex::new(CommittedReceiver {
            fold,
            through: None,
        }),
        retained_bytes: AtomicUsize::new(bytes),
        lifetime: CacheLifetime::default(),
    });
    cache.insert(scope, entry.clone());
    Ok(entry)
}
fn publish_owned_read(
    cache: &Mutex<CommittedCache>,
    receiver: &mut CommittedReceiver,
    entry: &CachedCommittedRead,
    result: Result<Option<CommittedSession>, StorageError>,
) -> Result<Option<CommittedSession>, StorageError> {
    let _cache = cache
        .lock()
        .map_err(|_| StorageError::Io("committed view lock poisoned".into()))?;
    if entry.lifetime.is_obsolete() {
        abandon_pass(receiver, entry);
        Err(StorageError::IdentityMismatch)
    } else {
        result
    }
}

fn finish_owned_read(
    receiver: &mut CommittedReceiver,
    entry: &CachedCommittedRead,
    result: Result<(), StorageError>,
    joined: Result<(), StorageError>,
) -> Result<(), StorageError> {
    if result.is_err() || joined.is_err() {
        abandon_pass(receiver, entry);
    }
    match (result, joined) {
        (result, Ok(())) => result,
        (_, Err(error)) => Err(error),
    }
}

fn abandon_pass(receiver: &mut CommittedReceiver, entry: &CachedCommittedRead) {
    receiver.through = None;
    receiver.fold.mark_unknown();
    let _ = entry.lifetime.pin(false);
}

fn receiver_retained_bytes(fold: &TranscriptFold, scope: &Scope) -> usize {
    fold.retained_bytes()
        .saturating_add(
            std::mem::size_of::<CachedCommittedRead>() + 2 * std::mem::size_of::<usize>(),
        )
        .saturating_add(
            [
                scope.receiver(),
                scope.origin(),
                scope.stream(),
                scope.incarnation(),
                scope.schema(),
                scope.access_epoch(),
            ]
            .iter()
            .map(|id| id.as_str().len())
            .sum::<usize>(),
        )
        .saturating_add(scope.stream().as_str().len())
}

struct CommittedPhysicalPage {
    target: u64,
    observed_head: u64,
    records: Vec<Record>,
}

enum Command {
    Head(Scope, mpsc::Sender<Result<u64, SourceError>>),
    Page(PageRequest, mpsc::Sender<Result<Page, SourceError>>),
    BoundedHead(
        Scope,
        mpsc::Sender<Result<RecordReadStatus<u64>, SourceError>>,
    ),
    BoundedPage(
        PageRequest,
        mpsc::Sender<Result<RecordReadStatus<Page>, SourceError>>,
    ),
    Shutdown,
}

/// A synchronous sync-engine source over the shared SDK record runtime.
/// Construct it with [`RecordStorage::record_source`] inside the application's
/// Tokio runtime, then call its sync methods from a blocking thread. The source
/// owns one worker shared by its clones and does not acquire a conversation writer
/// lease. Dropping the last clone stops that worker after its current read.
#[derive(Clone)]
pub struct NessaRecordSource {
    worker: Arc<SourceWorker>,
    identity: RecordStreamIdentity,
}

struct SourceWorker {
    sender: Option<mpsc::SyncSender<Command>>,
    thread: Mutex<Option<thread::JoinHandle<()>>>,
}

impl SourceWorker {
    fn enqueue(&self, command: Command) -> Result<(), SourceError> {
        self.sender
            .as_ref()
            .ok_or(SourceError::Unavailable)?
            .try_send(command)
            .map_err(|_| SourceError::Unavailable)
    }
}

impl Drop for SourceWorker {
    fn drop(&mut self) {
        if let Some(sender) = self.sender.take() {
            let _ = sender.try_send(Command::Shutdown);
            drop(sender);
        }
        if let Some(worker) = self.thread.get_mut().unwrap().take() {
            if Handle::try_current().is_err() {
                let _ = worker.join();
            }
        }
    }
}

impl NessaRecordSource {
    fn start(
        runtime: RecordRuntime,
        stream: StreamKey,
        origin: Id,
        handle: Handle,
        terminal_cache: Arc<TerminalCache>,
    ) -> Result<Self, StorageError> {
        let identity = RecordStreamIdentity::observed(stream.clone(), origin.clone());
        let (sender, receiver) = mpsc::sync_channel(SOURCE_QUEUE_CAPACITY);
        let worker_origin = origin.clone();
        let worker = thread::Builder::new()
            .name("nessa-record-source".into())
            .spawn(move || {
                let mut state = ReaderState {
                    runtime,
                    stream,
                    origin: worker_origin,
                    head: 0,
                    terminal_cache,
                };
                while let Ok(command) = receiver.recv() {
                    match command {
                        Command::Head(scope, reply) => {
                            let _ = reply.send(handle.block_on(state.head(&scope)));
                        }
                        Command::Page(request, reply) => {
                            let _ = reply.send(handle.block_on(state.page(&request)));
                        }
                        Command::BoundedHead(scope, reply) => {
                            let _ = reply.send(handle.block_on(state.bounded_head(&scope)));
                        }
                        Command::BoundedPage(request, reply) => {
                            let _ = reply.send(handle.block_on(state.bounded_page(&request)));
                        }
                        Command::Shutdown => break,
                    }
                }
            })
            .map_err(|error| StorageError::Io(error.to_string()))?;
        Ok(Self {
            worker: Arc::new(SourceWorker {
                sender: Some(sender),
                thread: Mutex::new(Some(worker)),
            }),
            identity,
        })
    }

    /// Validate at most sixteen returned physical frames / one MiB of accounted
    /// record bytes. The store can decode one lookahead record before its byte
    /// limit check: total decoded accounted bytes are at most twice
    /// [`super::MAX_STORED_RECORD_BYTES`]. These are not physical disk I/O bytes.
    /// Validation runs against a captured ceiling, then returns the actual
    /// committed head. The shared cache owner reads current physical bounds
    /// after checkout. `Preparing` resumes shared SDK progress on a later call.
    /// Historical queries retain a separate bounded pass and completion proofs;
    /// cache eviction or restart may repeat work.
    /// No idle worker is retained by the cache; dropping the final source joins
    /// this worker when done outside Tokio, as for ordinary source reads.
    ///
    /// These methods are synchronous: a host dropping an asynchronous waiter
    /// retains the physical source and its capacity token until this method and
    /// final source drop finish. They offer no interruptible storage I/O.
    ///
    /// ```no_run
    /// use nessa_agent_domain::agent_execution::sessions::SessionId;
    /// use nessa_session_records::RecordReadStatus;
    /// use nessa_session_store::RecordStorage;
    /// use nessa_sync::replication::domain::Id;
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// // Requires Tokio's rt-multi-thread feature so I/O keeps progressing.
    /// let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    /// let storage = RecordStorage::new("private-records")?;
    /// let session = SessionId::new("conversation")?;
    /// if let Some(identity) = runtime.block_on(storage.record_identity(&session, Id::new("origin").expect("fixed valid origin")))? {
    ///     // The host checks the identity scope against its authorized receiver.
    ///     let mut source = runtime.block_on(storage.record_source_expected(&session, &identity))?;
    ///     let scope = source.scope(Id::new("receiver").expect("fixed valid receiver"), Id::new("epoch-3").expect("fixed valid epoch"));
    ///     // Outside Tokio: final drop joins the source worker.
    ///     match source.bounded_head(&scope).map_err(|error| std::io::Error::other(format!("{error:?}")))? {
    ///         RecordReadStatus::Preparing => { /* reauthorize before retrying */ }
    ///         RecordReadStatus::Occupied => { /* wait for the cache owner, then retry; this was not a step */ }
    ///         RecordReadStatus::Ready(head) => { /* begin a fixed pass at head */ }
    ///     }
    /// }
    /// # Ok(()) }
    /// ```
    ///
    /// # Errors
    /// Reports reset, pruning, invalid scope, storage, or framing failures using
    /// sync-engine's source errors. Cancellation abandons interest in the reply;
    /// physical work continues and its validated progress remains reusable.
    pub fn bounded_head(&mut self, scope: &Scope) -> Result<RecordReadStatus<u64>, SourceError> {
        let (reply, result) = mpsc::channel();
        self.worker
            .enqueue(Command::BoundedHead(scope.clone(), reply))?;
        result.recv().map_err(|_| SourceError::Unavailable)?
    }

    #[cfg(test)]
    pub(super) fn abandon_bounded_head_answer(&self, scope: Scope) {
        let (reply, result) = mpsc::channel();
        drop(result);
        self.worker
            .enqueue(Command::BoundedHead(scope, reply))
            .unwrap();
    }

    /// Read one fixed-target page after bounded shared terminal discovery.
    /// An unknown target returns `Preparing` until its immutable prefix has been
    /// validated. Retained completion proofs share reuse across sources; an
    /// evicted proof may need a bounded historical rescan. A different unproven
    /// historical query advances that original scan and returns `Preparing`
    /// until the original query finishes, then may acquire its own scan.
    /// Each physical step retains the count/byte limits of [`Self::bounded_head`].
    /// Physical page
    /// budgets have the same units and bounds as `RecordSource::page`. Both
    /// paths ask core `validate_page_request` before stream metadata I/O; scope,
    /// incarnation, retention and terminal checks use the shared cache owner.
    /// A ready call additionally reads one request-bounded page with a two
    /// runtime-record-cap decoded-byte ceiling, in addition to discovery's
    /// two-cap ceiling. Retained proofs are checked against current physical
    /// bounds before reuse.
    ///
    /// # Errors
    /// Reports invalid page budgets or a nonterminal target, replaced/pruned
    /// history, oversized records, or unavailable storage. Drop/cancellation has
    /// the worker lifetime described by [`Self::bounded_head`].
    pub fn bounded_page(
        &mut self,
        request: &PageRequest,
    ) -> Result<RecordReadStatus<Page>, SourceError> {
        let (reply, result) = mpsc::channel();
        self.worker
            .enqueue(Command::BoundedPage(request.clone(), reply))?;
        result.recv().map_err(|_| SourceError::Unavailable)?
    }

    #[cfg(test)]
    fn finish(self) -> Result<(), StorageError> {
        let mut worker = Arc::try_unwrap(self.worker)
            .map_err(|_| StorageError::Corrupt("owned committed source was cloned".into()))?;
        if let Some(sender) = worker.sender.take() {
            let _ = sender.try_send(Command::Shutdown);
            drop(sender);
        }
        if let Some(thread) = worker
            .thread
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            thread
                .join()
                .map_err(|_| StorageError::ReadWorkerPanicked)?;
        }
        Ok(())
    }

    /// Builds the exact scope for `receiver` and the current `access_epoch`.
    /// The host chooses and verifies those two identities before authorizing
    /// each read. A reset requires a newly constructed source and explicit
    /// receiver checkpoint handling.
    pub fn scope(&self, receiver: Id, access_epoch: Id) -> Scope {
        self.identity.scope(receiver, access_epoch)
    }
}

impl RecordSource for NessaRecordSource {
    fn head(&mut self, scope: &Scope) -> Result<u64, SourceError> {
        let (reply, result) = mpsc::channel();
        self.worker.enqueue(Command::Head(scope.clone(), reply))?;
        result.recv().map_err(|_| SourceError::Unavailable)?
    }

    fn page(&mut self, request: &PageRequest) -> Result<Page, SourceError> {
        let (reply, result) = mpsc::channel();
        self.worker.enqueue(Command::Page(request.clone(), reply))?;
        result.recv().map_err(|_| SourceError::Unavailable)?
    }
}

struct ReaderState {
    runtime: RecordRuntime,
    stream: StreamKey,
    origin: Id,
    head: u64,
    terminal_cache: Arc<TerminalCache>,
}

impl ReaderState {
    async fn committed_page(
        &self,
        scope: &Scope,
        after: u64,
        through: Option<u64>,
    ) -> Result<CommittedPhysicalPage, SourceError> {
        self.check_scope(scope)?;
        let tail = self.check_stream().await?;
        let target = through.unwrap_or(tail.offset);
        if target > tail.offset {
            return Err(SourceError::Unavailable);
        }
        if after >= target {
            return Ok(CommittedPhysicalPage {
                target,
                observed_head: tail.offset,
                records: Vec::new(),
            });
        }
        let through = Cursor::new(
            self.stream.clone(),
            target.min(after.saturating_add(MAX_PAGE_RECORDS as u64)),
        );
        let page = self
            .runtime
            .read_after(
                &Cursor::new(self.stream.clone(), after),
                PageLimits {
                    max_records: MAX_PAGE_RECORDS,
                    max_bytes: 1024 * 1024,
                },
                Some(&through),
            )
            .await
            .map_err(source_error)?;
        let mut records = Vec::with_capacity(page.records.len());
        for physical in page.records {
            let position = after + records.len() as u64 + 1;
            if physical.cursor.stream != self.stream || physical.cursor.offset != position {
                return Err(SourceError::Unavailable);
            }
            records.push(Record {
                position,
                id: Id::new(physical.event.id.as_str()).map_err(|_| SourceError::Unavailable)?,
                scope: scope.clone(),
                payload: frame_payload(&physical)?,
            });
        }
        if records.is_empty() {
            return Err(SourceError::Unavailable);
        }
        Ok(CommittedPhysicalPage {
            target,
            observed_head: tail.offset,
            records,
        })
    }
    fn check_scope(&self, scope: &Scope) -> Result<(), SourceError> {
        let incarnation = incarnation_id(&self.stream);
        if scope.origin() != &self.origin
            || scope.stream().as_str() != self.stream.id.as_str()
            || scope.incarnation() != &incarnation
            || scope.schema() != &physical_record_schema()
        {
            return Err(SourceError::IdentityChanged);
        }
        Ok(())
    }

    async fn check_stream(&self) -> Result<Cursor, SourceError> {
        let current = self
            .runtime
            .find_stream(&self.stream.id)
            .await
            .map_err(source_error)?;
        if current.as_ref() != Some(&self.stream) {
            return Err(SourceError::IdentityChanged);
        }
        let bounds = self
            .runtime
            .bounds(&self.stream)
            .await
            .map_err(source_error)?;
        if bounds.floor.offset != 0 {
            return Err(SourceError::Pruned);
        }
        if bounds.tail.offset < self.head {
            return Err(SourceError::IdentityChanged);
        }
        Ok(bounds.tail)
    }

    async fn head(&mut self, scope: &Scope) -> Result<u64, SourceError> {
        self.check_scope(scope)?;
        let through = self.check_stream().await?;
        self.advance_through(&through).await
    }

    async fn advance_through(&mut self, through: &Cursor) -> Result<u64, SourceError> {
        self.head = loop {
            match self
                .terminal_cache
                .discover(
                    &self.runtime,
                    &self.stream,
                    DiscoveryQuery::CapturedHead(CapturedCeiling(through.offset)),
                )
                .await?
            {
                RecordReadStatus::Ready(terminal) => break terminal,
                RecordReadStatus::Preparing => tokio::task::yield_now().await,
                RecordReadStatus::Occupied => {
                    self.wait_until_this_stream_can_be_checked_out().await?
                }
            }
        };
        Ok(self.head)
    }

    async fn page(&mut self, request: &PageRequest) -> Result<Page, SourceError> {
        validate_page_request(
            request,
            Limits::new(MAX_PAGE_RECORDS, MAX_PAGE_PAYLOAD, MAX_PAGE_PAYLOAD)
                .expect("source capacity limits are nonzero"),
        )
        .map_err(|_| SourceError::InvalidRequest)?;
        self.check_scope(&request.scope)?;
        if !self.is_terminal(request.target).await? {
            return Err(SourceError::InvalidRequest);
        }
        self.read_page(request).await
    }

    async fn read_page(&self, request: &PageRequest) -> Result<Page, SourceError> {
        let after = Cursor::new(self.stream.clone(), request.after);
        let through = Cursor::new(self.stream.clone(), request.target);
        let page = self
            .runtime
            .read_after(
                &after,
                PageLimits {
                    max_records: request.max_records,
                    max_bytes: request
                        .max_payload_bytes
                        .saturating_add(request.max_records * 1024)
                        .max(super::MAX_STORED_RECORD_BYTES),
                },
                Some(&through),
            )
            .await
            .map_err(source_error)?;
        let mut records = Vec::with_capacity(page.records.len());
        let mut bytes = 0usize;
        for physical in page.records {
            let payload = frame_payload(&physical)?;
            if payload.len() > request.max_record_bytes {
                if records.is_empty() {
                    return Err(SourceError::OversizedRecord);
                }
                break;
            }
            let next = bytes
                .checked_add(payload.len())
                .ok_or(SourceError::OversizedRecord)?;
            if next > request.max_payload_bytes {
                if records.is_empty() {
                    return Err(SourceError::OversizedRecord);
                }
                break;
            }
            let expected = request.after + records.len() as u64 + 1;
            if physical.cursor.stream != self.stream || physical.cursor.offset != expected {
                return Err(SourceError::Unavailable);
            }
            bytes = next;
            records.push(Record {
                position: expected,
                id: Id::new(physical.event.id.as_str()).map_err(|_| SourceError::Unavailable)?,
                scope: request.scope.clone(),
                payload,
            });
        }
        if records.is_empty() {
            return Err(SourceError::Unavailable);
        }
        Ok(Page {
            request: request.clone(),
            records,
        })
    }

    async fn bounded_head(&self, scope: &Scope) -> Result<RecordReadStatus<u64>, SourceError> {
        self.check_scope(scope)?;
        self.terminal_cache
            .discover(&self.runtime, &self.stream, DiscoveryQuery::Head)
            .await
    }

    async fn bounded_page(
        &self,
        request: &PageRequest,
    ) -> Result<RecordReadStatus<Page>, SourceError> {
        validate_page_request(
            request,
            Limits::new(MAX_PAGE_RECORDS, MAX_PAGE_PAYLOAD, MAX_PAGE_PAYLOAD)
                .expect("source capacity limits are nonzero"),
        )
        .map_err(|_| SourceError::InvalidRequest)?;
        self.check_scope(&request.scope)?;
        match self
            .terminal_cache
            .discover(
                &self.runtime,
                &self.stream,
                DiscoveryQuery::Publication(ExactPublication(request.target)),
            )
            .await?
        {
            RecordReadStatus::Preparing => return Ok(RecordReadStatus::Preparing),
            RecordReadStatus::Occupied => return Ok(RecordReadStatus::Occupied),
            RecordReadStatus::Ready(terminal) if terminal != request.target => {
                return Err(SourceError::InvalidRequest);
            }
            RecordReadStatus::Ready(_) => {}
        }
        self.read_page(request).await.map(RecordReadStatus::Ready)
    }

    async fn is_terminal(&self, target: u64) -> Result<bool, SourceError> {
        loop {
            match self
                .terminal_cache
                .discover(
                    &self.runtime,
                    &self.stream,
                    DiscoveryQuery::Publication(ExactPublication(target)),
                )
                .await?
            {
                RecordReadStatus::Ready(terminal) => return Ok(terminal == target),
                RecordReadStatus::Preparing => tokio::task::yield_now().await,
                RecordReadStatus::Occupied => {
                    self.wait_until_this_stream_can_be_checked_out().await?
                }
            }
        }
    }

    /// Wait for this stream's discovery entry off both the scheduler and the
    /// runtime's blocking pool.
    ///
    /// The product read waits on its own worker and stops at its work budget.
    /// An unbounded head or page is polled by `Handle::block_on`. A condvar on
    /// that thread holds the scheduler core when the thread has taken it, so
    /// the owner cannot return the entry. `spawn_blocking` is the pool owner
    /// commands use (`pairings.cancel` among them); a pool of one thread
    /// deadlocks if this wait sits on it. This thread is neither of those.
    async fn wait_until_this_stream_can_be_checked_out(&self) -> Result<(), SourceError> {
        let stop = Arc::new(AtomicBool::new(false));
        let cache = Arc::clone(&self.terminal_cache);
        let stream = self.stream.clone();
        let stopped = Arc::clone(&stop);
        let (done, arrived) = tokio::sync::oneshot::channel();
        thread::Builder::new()
            .name("nessa-discovery-wait".into())
            .spawn(move || {
                cache.wait_for_release(&stream, &|| stopped.load(Ordering::SeqCst));
                let _ = done.send(());
            })
            .map_err(|_| SourceError::Unavailable)?;
        tokio::pin!(arrived);
        tokio::select! {
            biased;
            finished = &mut arrived => {
                finished.map_err(|_| SourceError::Unavailable)?;
            }
            () = nessa_timer::clock::sleep(UNBOUNDED_DISCOVERY_WAIT) => {
                stop.store(true, Ordering::SeqCst);
                self.terminal_cache.wake_waiters();
                let _ = arrived.await;
                return Err(SourceError::Unavailable);
            }
        }
        Ok(())
    }
}

pub(super) fn source_error(error: event_stream::Error) -> SourceError {
    match error {
        event_stream::Error::HistoryUnavailable { .. } => SourceError::Pruned,
        event_stream::Error::InvalidCursor(_) | event_stream::Error::CursorAhead { .. } => {
            SourceError::InvalidRequest
        }
        event_stream::Error::StaleIncarnation { .. }
        | event_stream::Error::StreamUnavailable { .. }
        | event_stream::Error::StreamNotFound => SourceError::IdentityChanged,
        _ => SourceError::Unavailable,
    }
}

impl RecordStorage {
    /// Read only the physical stream identity for `id`, using the host's stable
    /// `origin`, without starting a source worker or acquiring a writer lease.
    /// `None` means no such stream exists. The application authorizes the
    /// receiver before calling this method and checks the returned exact scope.
    ///
    /// # Errors
    /// Returns a storage error if runtime initialization or identity lookup
    /// fails. Cancellation of the caller does not authorize a later read.
    pub async fn record_identity(
        &self,
        id: &SessionId,
        origin: Id,
    ) -> Result<Option<RecordStreamIdentity>, StorageError> {
        let runtime = self.runtime().await?;
        let stream_id =
            StreamId::new(id.as_str()).map_err(|error| StorageError::Corrupt(error.to_string()))?;
        Ok(runtime
            .find_stream(&stream_id)
            .await
            .map_err(super::record::store_error)?
            .map(|stream| RecordStreamIdentity::observed(stream, origin)))
    }

    /// Open one source worker for `id` only if the current physical stream
    /// matches `expected`, which the authorized application already checked.
    /// The source takes no conversation writer lease. Call its synchronous
    /// methods and drop its final clone on a thread outside Tokio so the
    /// internal worker is joined before operation completion is published.
    ///
    /// # Errors
    /// Returns [`StorageError::IdentityMismatch`] when the stream was reset,
    /// deleted, or replaced before this constructor's lookup. Runtime, lookup,
    /// or thread-start failures retain their typed storage variants. A reset
    /// after construction is reported by the source's head/page methods.
    pub async fn record_source_expected(
        &self,
        id: &SessionId,
        expected: &RecordStreamIdentity,
    ) -> Result<NessaRecordSource, StorageError> {
        let runtime = self.runtime().await?.clone();
        let stream_id =
            StreamId::new(id.as_str()).map_err(|error| StorageError::Corrupt(error.to_string()))?;
        let current = runtime
            .find_stream(&stream_id)
            .await
            .map_err(super::record::store_error)?;
        if current.as_ref() != Some(expected.stream()) || expected.stream().id != stream_id {
            return Err(StorageError::IdentityMismatch);
        }
        let handle = Handle::try_current().map_err(|error| StorageError::Io(error.to_string()))?;
        NessaRecordSource::start(
            runtime,
            expected.stream().clone(),
            expected.origin().clone(),
            handle,
            self.terminal_cache.clone(),
        )
    }

    pub(super) async fn read_committed_source(
        &self,
        id: &SessionId,
    ) -> Result<Option<CommittedSession>, StorageError> {
        let runtime = self.runtime().await?.clone();
        let stream_id =
            StreamId::new(id.as_str()).map_err(|error| StorageError::Corrupt(error.to_string()))?;
        let handle = Handle::try_current().map_err(|error| StorageError::Io(error.to_string()))?;
        let cache = self.committed_views.clone();
        let terminal_cache = self.terminal_cache.clone();
        #[cfg(test)]
        let mut gate = self.committed_read_gate.lock().unwrap().take();
        #[cfg(test)]
        let probe = {
            let mut guard = self.committed_page_probe.lock().unwrap();
            match guard.as_ref() {
                Some(CommittedPageProbe::Observe(sender)) => {
                    Some(CommittedPageProbe::Observe(sender.clone()))
                }
                Some(CommittedPageProbe::PanicOnce) => guard.take(),
                None => None,
            }
        };
        let receipt = self
            .owner
            .read(move || {
                #[cfg(test)]
                let worker_thread = thread::current().id();
                let discovered = handle.block_on(runtime.find_stream(&stream_id));
                #[cfg(test)]
                if gate
                    .as_ref()
                    .is_some_and(|gate| gate.point == CommittedReadPoint::Lookup)
                {
                    let gate = gate.take().unwrap();
                    gate.entered.send(()).unwrap();
                    gate.release.recv().unwrap();
                }
                let stream = match discovered {
                    Ok(Some(stream)) => stream,
                    Ok(None)
                    | Err(StreamError::StreamUnavailable { .. } | StreamError::StreamNotFound) => {
                        retire_invalid_receivers(&cache, &runtime, &handle)?;
                        return Ok(None);
                    }
                    Err(error) => return Err(super::record::store_error(error)),
                };
                let origin = Id::new("gateway-local").expect("fixed origin ID is valid");
                let identity = RecordStreamIdentity::observed(stream.clone(), origin.clone());
                let scope = identity.scope(
                    Id::new("gateway-view").expect("fixed receiver ID is valid"),
                    Id::new("local-access").expect("fixed access epoch is valid"),
                );
                let reader = ReaderState {
                    runtime: runtime.clone(),
                    stream: stream.clone(),
                    origin,
                    head: 0,
                    terminal_cache,
                };
                let entry = match cached_receiver(&cache, scope.clone(), stream.clone()) {
                    Err(StorageError::ReadCapacity) => {
                        retire_invalid_receivers(&cache, &runtime, &handle)?;
                        cached_receiver(&cache, scope.clone(), stream)?
                    }
                    result => result?,
                };
                let mut receiver = entry
                    .receiver
                    .lock()
                    .map_err(|_| StorageError::Io("committed receiver lock poisoned".into()))?;
                let page_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    if entry.lifetime.is_obsolete() {
                        return Err(StorageError::IdentityMismatch);
                    }
                    let mut observed = receiver.fold.downloaded();
                    for _ in 0..COMMITTED_READ_FRAMES.div_ceil(MAX_PAGE_RECORDS) {
                        let CommittedPhysicalPage {
                            target: head,
                            observed_head: tail,
                            records,
                        } = handle
                            .block_on(async {
                                #[cfg(test)]
                                if let Some(probe) = &probe {
                                    match probe {
                                        CommittedPageProbe::Observe(sender) => {
                                            let _ = sender.send((
                                                worker_thread,
                                                thread::current().id(),
                                                thread::current().name().map(str::to_owned),
                                            ));
                                        }
                                        CommittedPageProbe::PanicOnce => {
                                            panic!("injected committed page panic");
                                        }
                                    }
                                }
                                reader
                                    .committed_page(
                                        &scope,
                                        receiver.fold.downloaded(),
                                        receiver.through,
                                    )
                                    .await
                            })
                            .map_err(committed_source_error)?;
                        observed = observed.max(tail);
                        receiver.through.get_or_insert(head);
                        entry.lifetime.pin(receiver.fold.downloaded() < head)?;
                        if records.is_empty() {
                            break;
                        }
                        let applied = receiver.fold.apply(&records).map_err(committed_fold_error);
                        entry.publish_retained_bytes(&receiver);
                        applied?;
                        if receiver.fold.downloaded() >= head {
                            break;
                        }
                    }
                    let target = receiver.through.unwrap_or(receiver.fold.downloaded());
                    receiver
                        .fold
                        .observe_source_head(&scope, observed)
                        .map_err(committed_fold_error)?;
                    if receiver.fold.downloaded() >= target {
                        receiver.through = None;
                        let _ = entry.lifetime.pin(false);
                    }
                    Ok(())
                }));
                let (result, worker) = match page_result {
                    Ok(result) => (result, Ok(())),
                    Err(_) => (Ok(()), Err(StorageError::ReadWorkerPanicked)),
                };
                let result = finish_owned_read(&mut receiver, &entry, result, worker);
                #[cfg(test)]
                if let Some(gate) = gate {
                    assert!(gate.point == CommittedReadPoint::Joined);
                    gate.entered.send(()).unwrap();
                    gate.release.recv().unwrap();
                }
                let result = match handle.block_on(runtime.bounds(&entry.stream)) {
                    Ok(bounds) => result.and_then(|_| {
                        receiver
                            .fold
                            .observe_source_head(&scope, bounds.tail.offset)
                            .map_err(committed_fold_error)?;
                        receiver
                            .fold
                            .committed_session(bounds.tail.offset)
                            .map(Some)
                    }),
                    Err(error) => {
                        if invalid_stream(&error) {
                            retire_receiver(&cache, &entry)?;
                        }
                        abandon_pass(&mut receiver, &entry);
                        Err(super::record::store_error(error))
                    }
                };
                if result.is_err() {
                    abandon_pass(&mut receiver, &entry);
                }
                let result = publish_owned_read(&cache, &mut receiver, &entry, result);
                drop(receiver);
                result
            })
            .await?;
        receipt
            .await
            .map_err(|error| StorageError::Io(error.to_string()))?
    }

    /// Opens a read source for an existing conversation without acquiring its
    /// writer lease. `origin` is the host's authoritative origin ID. The source
    /// stays bound to the current incarnation; deletion or reset makes later
    /// reads return `IdentityChanged`. `None` means no stream exists.
    ///
    /// # Errors
    /// Returns a storage error when runtime initialization or stream lookup fails.
    pub async fn record_source(
        &self,
        id: &SessionId,
        origin: Id,
    ) -> Result<Option<NessaRecordSource>, StorageError> {
        let runtime = self.runtime().await?.clone();
        let stream_id =
            StreamId::new(id.as_str()).map_err(|error| StorageError::Corrupt(error.to_string()))?;
        let Some(stream) = runtime
            .find_stream(&stream_id)
            .await
            .map_err(super::record::store_error)?
        else {
            return Ok(None);
        };
        let handle = Handle::try_current().map_err(|error| StorageError::Io(error.to_string()))?;
        Ok(Some(NessaRecordSource::start(
            runtime,
            stream,
            origin,
            handle,
            self.terminal_cache.clone(),
        )?))
    }

    /// Block until `identity`'s discovery entry can be checked out, or `stopped`.
    ///
    /// An admitted product read calls this when [`RecordReadStatus::Occupied`]
    /// says another owner holds that stream's entry. The wait is not a
    /// discovery step and does not validate. It returns immediately when the
    /// entry can already be checked out. Another stream's checkout does not
    /// hold it. `stopped` is the read's own budget flag; the budget task
    /// also calls [`Self::wake_discovery_waiters`] so this returns when the
    /// budget elapses while this stream's owner is still working.
    pub fn wait_for_discovery_release(
        &self,
        identity: &RecordStreamIdentity,
        stopped: &dyn Fn() -> bool,
    ) {
        self.terminal_cache
            .wait_for_release(identity.stream(), stopped);
    }

    /// Wake reads blocked in [`Self::wait_for_discovery_release`].
    pub fn wake_discovery_waiters(&self) {
        self.terminal_cache.wake_waiters();
    }

    /// Check out this session's discovery entry and hold it until dropped.
    ///
    /// Compiled with the `test-support` feature, and with this crate's own
    /// tests. A product read of the same stream then answers
    /// [`RecordReadStatus::Occupied`] and waits instead of spending discovery
    /// steps. `None` means the session has no stream, or the entry is already
    /// checked out.
    ///
    /// # Errors
    /// A storage error when the runtime or the stream lookup fails.
    #[cfg(any(test, feature = "test-support"))]
    pub async fn hold_discovery_for_test(
        &self,
        id: &SessionId,
    ) -> Result<Option<DiscoveryHold>, StorageError> {
        let runtime = self.runtime().await?.clone();
        let stream_id =
            StreamId::new(id.as_str()).map_err(|error| StorageError::Corrupt(error.to_string()))?;
        let Some(stream) = runtime
            .find_stream(&stream_id)
            .await
            .map_err(super::record::store_error)?
        else {
            return Ok(None);
        };
        Ok(self.terminal_cache.hold(&stream))
    }
}

fn committed_source_error(error: SourceError) -> StorageError {
    StorageError::Io(format!("committed record source: {error:?}"))
}

fn committed_fold_error(error: TranscriptError) -> StorageError {
    match error {
        TranscriptError::Decision(cause) => cause,
        TranscriptError::Frame | TranscriptError::Scope => {
            StorageError::Corrupt(format!("committed transcript: {error:?}"))
        }
        TranscriptError::Position
        | TranscriptError::Checkpoint
        | TranscriptError::CheckpointTooLarge => {
            StorageError::Io(format!("committed transcript: {error:?}"))
        }
    }
}

#[cfg(test)]
#[path = "../tests/session_storage/record_source_parts.rs"]
mod tests;
