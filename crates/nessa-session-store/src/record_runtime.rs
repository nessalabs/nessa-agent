//! The one event-stream runtime of a record store, opened again after it stops.

use super::save_batch::{RecordLocation, RecordStore, RecordStoreOptions, SaveCommits};
use async_trait::async_trait;
use event_stream::{
    AppendReceipt, Bounds, CleanupProgress, Cursor, Error, EventReader, EventRuntime, EventSink,
    LifecycleReceipt, LifecycleRequest, NewEvent, Page, PageLimits, Result, RuntimeConfig,
    ShutdownReport, StreamId, StreamKey, StreamPage, SubscriptionOptions,
};
use std::{
    future::Future,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use tokio::{
    runtime::Handle,
    sync::{watch, Mutex as AsyncMutex},
};

type Opened = event_stream::Runtime<RecordStore>;

const CLOSE_WAIT: Duration = Duration::from_secs(10);
const RELEASE_WAIT: Duration = Duration::from_secs(1);
const RELEASE_CHECK: Duration = Duration::from_millis(5);
const UNTIL_CLOSED: Duration = Duration::from_secs(365 * 24 * 60 * 60);

#[derive(Clone)]
pub(super) struct RecordRuntime {
    shared: Arc<Shared>,
}

struct Shared {
    location: RecordLocation,
    saves: Arc<SaveCommits>,
    config: RuntimeConfig,
    close_wait: Duration,
    executor: Handle,
    state: Mutex<State>,
    reopening: AsyncMutex<()>,
}

struct State {
    runtime: Opened,
    ending: Option<Ending>,
    opened: u64,
    refused: u64,
    refusal: Option<Error>,
    shut: bool,
}

type Ending = watch::Receiver<Option<Result<ShutdownReport>>>;

struct Seen {
    opened: u64,
    refused: u64,
}

impl RecordRuntime {
    pub(super) async fn open(
        location: RecordLocation,
        saves: Arc<SaveCommits>,
        config: RuntimeConfig,
    ) -> Result<Self> {
        Self::open_closing_within(location, saves, config, CLOSE_WAIT).await
    }

    async fn open_closing_within(
        location: RecordLocation,
        saves: Arc<SaveCommits>,
        config: RuntimeConfig,
        close_wait: Duration,
    ) -> Result<Self> {
        let runtime = open_store(&location, &saves, &config).await?;
        Ok(Self {
            shared: Arc::new(Shared {
                location,
                saves,
                config,
                close_wait,
                executor: Handle::current(),
                state: Mutex::new(State {
                    runtime,
                    ending: None,
                    opened: 0,
                    refused: 0,
                    refusal: None,
                    shut: false,
                }),
                reopening: AsyncMutex::new(()),
            }),
        })
    }

    pub(super) async fn streams(
        &self,
        prefix: &str,
        after: u64,
        limit: usize,
    ) -> Result<StreamPage> {
        self.run(|runtime| async move { runtime.streams(prefix, after, limit).await })
            .await
    }

    pub(super) async fn change_lifecycle(
        &self,
        request: LifecycleRequest,
    ) -> Result<LifecycleReceipt> {
        let request = &request;
        self.run(|runtime| async move {
            match runtime.change_lifecycle(request.clone()).await {
                Err(Error::LifecycleCommitUnknown { .. }) => {
                    runtime.change_lifecycle(request.clone()).await
                }
                answer => answer,
            }
        })
        .await
    }

    pub(super) async fn cleanup_retired(&self) -> Result<CleanupProgress> {
        self.run(|runtime| async move { runtime.cleanup_retired().await })
            .await
    }

    #[cfg(test)]
    pub(super) fn opened(&self) -> Opened {
        self.shared.state().runtime.clone()
    }

    /// Every operation here may run twice: appends and lifecycle changes carry
    /// their own ids, so the store answers a repeated one with its first receipt.
    async fn run<T, F>(&self, operation: impl Fn(Opened) -> F) -> Result<T>
    where
        F: Future<Output = Result<T>>,
    {
        let (runtime, seen) = {
            let state = self.shared.state();
            (
                state.runtime.clone(),
                Seen {
                    opened: state.opened,
                    refused: state.refused,
                },
            )
        };
        match operation(runtime).await {
            Err(
                Error::RuntimeFaulted(_)
                | Error::OwnershipLost
                | Error::Closed
                | Error::CommitUnknown { .. }
                | Error::LifecycleCommitUnknown { .. },
            ) => operation(self.reopen(seen).await?).await,
            answer => answer,
        }
    }

    /// The reopening outlives its caller, so a dropped wait cannot leave the
    /// file with neither runtime.
    async fn reopen(&self, seen: Seen) -> Result<Opened> {
        let shared = self.shared.clone();
        self.shared
            .executor
            .spawn(async move { shared.reopen(seen).await })
            .await
            .unwrap_or_else(|stopped| Err(Error::RuntimeFaulted(stopped.to_string())))
    }
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A runtime that faulted while it closed never answers a second
    /// `shutdown`, so each one is asked once and every caller waits for that.
    async fn end(&self, wait: Duration) -> Result<ShutdownReport> {
        let mut ending = {
            let mut state = self.state();
            let runtime = state.runtime.clone();
            state
                .ending
                .get_or_insert_with(|| {
                    let (answered, ending) = watch::channel(None);
                    self.executor.spawn(async move {
                        let answer = runtime.shutdown(UNTIL_CLOSED).await;
                        answered.send_replace(Some(answer));
                    });
                    ending
                })
                .clone()
        };
        let answer = nessa_timer::clock::timeout(wait, ending.wait_for(Option::is_some)).await;
        match answer {
            Ok(Ok(answer)) => answer
                .clone()
                .unwrap_or_else(|| Err(Error::RuntimeFaulted("the store gave no answer".into()))),
            Ok(Err(_)) => Err(Error::RuntimeFaulted("closing the store crashed".into())),
            Err(_) => Ok(ShutdownReport {
                closed: false,
                unresolved: Vec::new(),
                unresolved_lifecycle: Vec::new(),
                unfinished_cleanup: 0,
            }),
        }
    }

    /// A runtime that faulted while it closed answers before it lets go of the
    /// file, so a file still in use is tried again until `RELEASE_WAIT` ends.
    async fn open_again(&self) -> Result<Opened> {
        let held = || Error::RuntimeFaulted("the stopped record store still holds its file".into());
        if matches!(self.end(self.close_wait).await, Ok(report) if !report.closed) {
            return Err(held());
        }
        self.location.still_there()?;
        let release_by = nessa_timer::clock::now() + RELEASE_WAIT;
        loop {
            match open_store(&self.location, &self.saves, &self.config).await {
                Err(Error::StoreInUse) if nessa_timer::clock::now() < release_by => {
                    nessa_timer::clock::sleep(RELEASE_CHECK).await;
                }
                Err(Error::StoreInUse) => return Err(held()),
                answer => return answer,
            }
        }
    }

    async fn reopen(&self, seen: Seen) -> Result<Opened> {
        let _one = self.reopening.lock().await;
        {
            let state = self.state();
            if state.shut {
                return Err(Error::Closed);
            }
            if state.opened != seen.opened {
                return Ok(state.runtime.clone());
            }
            if let Some(refusal) = state
                .refusal
                .as_ref()
                .filter(|_| state.refused != seen.refused)
            {
                return Err(refusal.clone());
            }
        }
        let opened = self.open_again().await;
        let mut state = self.state();
        match opened {
            Ok(runtime) => {
                tracing::warn!("the chat record store stopped after a fault and was opened again");
                state.runtime = runtime.clone();
                state.ending = None;
                state.opened += 1;
                state.refusal = None;
                Ok(runtime)
            }
            Err(error) => {
                if state.refusal.is_none() {
                    tracing::error!(%error, "the chat record store stopped after a fault and could not be opened again");
                }
                state.refused += 1;
                state.refusal = Some(error.clone());
                Err(error)
            }
        }
    }
}

async fn open_store(
    location: &RecordLocation,
    saves: &Arc<SaveCommits>,
    config: &RuntimeConfig,
) -> Result<Opened> {
    Opened::open(
        RecordStoreOptions {
            location: location.clone(),
            saves: saves.clone(),
        },
        config.clone(),
    )
    .await
}

#[async_trait]
impl EventSink for RecordRuntime {
    async fn append(&self, stream: &StreamKey, event: NewEvent) -> Result<AppendReceipt> {
        let event = &event;
        self.run(|runtime| async move { runtime.append(stream, event.clone()).await })
            .await
    }
}

#[async_trait]
impl EventReader for RecordRuntime {
    async fn create_stream(&self, id: &StreamId) -> Result<StreamKey> {
        self.run(|runtime| async move { runtime.create_stream(id).await })
            .await
    }

    async fn find_stream(&self, id: &StreamId) -> Result<Option<StreamKey>> {
        self.run(|runtime| async move { runtime.find_stream(id).await })
            .await
    }

    async fn bounds(&self, stream: &StreamKey) -> Result<Bounds> {
        self.run(|runtime| async move { runtime.bounds(stream).await })
            .await
    }

    async fn read_after(
        &self,
        after: &Cursor,
        limits: PageLimits,
        through: Option<&Cursor>,
    ) -> Result<Page> {
        self.run(|runtime| async move { runtime.read_after(after, limits, through).await })
            .await
    }
}

#[async_trait]
impl EventRuntime for RecordRuntime {
    type Subscription = <Opened as EventRuntime>::Subscription;

    async fn try_append(&self, stream: &StreamKey, event: NewEvent) -> Result<AppendReceipt> {
        let event = &event;
        self.run(|runtime| async move { runtime.try_append(stream, event.clone()).await })
            .await
    }

    async fn subscribe(
        &self,
        stream: &StreamKey,
        options: SubscriptionOptions,
    ) -> Result<Self::Subscription> {
        let options = &options;
        self.run(|runtime| async move { runtime.subscribe(stream, options.clone()).await })
            .await
    }

    async fn shutdown(&self, deadline: Duration) -> Result<ShutdownReport> {
        self.shared.state().shut = true;
        let _one = self.shared.reopening.lock().await;
        self.shared.end(deadline).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use event_stream::{
        infrastructure::SqliteOptions, EventId, FenceEpoch, LifecycleAction, LifecycleOperationId,
        Payload, SchemaId, SchemaRef,
    };

    async fn store(directory: &std::path::Path) -> RecordRuntime {
        open(SqliteOptions::new(directory.join("records.sqlite3"))).await
    }

    async fn open(options: SqliteOptions) -> RecordRuntime {
        open_closing_within(options, CLOSE_WAIT).await
    }

    async fn open_closing_within(options: SqliteOptions, wait: Duration) -> RecordRuntime {
        RecordRuntime::open_closing_within(
            RecordLocation::Sqlite(Box::new(options)),
            Arc::new(SaveCommits::new()),
            RuntimeConfig::default(),
            wait,
        )
        .await
        .unwrap()
    }

    fn event(id: &str) -> NewEvent {
        NewEvent {
            id: EventId::new(id).unwrap(),
            schema: SchemaRef {
                id: SchemaId::new("test").unwrap(),
                version: 1,
            },
            payload: Payload::copy_from_slice(id.as_bytes()),
        }
    }

    fn damaged(file: &std::path::Path) -> (Vec<u8>, Vec<u8>) {
        let good = std::fs::read(file).unwrap();
        let mut bad = good.clone();
        bad[27] = bad[27].wrapping_add(1);
        bad[4096..].fill(0xff);
        std::fs::write(file, &bad).unwrap();
        (good, bad)
    }

    async fn stop(runtime: &RecordRuntime) {
        runtime.opened().shutdown(CLOSE_WAIT).await.unwrap();
    }

    #[tokio::test]
    async fn spec_storerec_004_a_write_that_landed_is_not_repeated_and_one_try_serves_all() {
        let directory = tempfile::tempdir().unwrap();
        let runtime = store(directory.path()).await;
        let stream = runtime
            .create_stream(&StreamId::new("chat").unwrap())
            .await
            .unwrap();
        let first = runtime.append(&stream, event("first")).await.unwrap();

        stop(&runtime).await;
        let calls = (0..16).map(|_| {
            let (runtime, stream) = (runtime.clone(), stream.clone());
            tokio::spawn(async move { runtime.append(&stream, event("first")).await })
        });
        for call in calls.collect::<Vec<_>>() {
            let again = call.await.unwrap().unwrap();
            assert_eq!(again.record.cursor, first.record.cursor);
        }
        assert_eq!(runtime.shared.state().opened, 1);
        assert_eq!(runtime.bounds(&stream).await.unwrap().tail.offset, 1);
    }

    #[tokio::test]
    async fn spec_storerec_004_a_dropped_wait_or_a_shutdown_leaves_one_owner_of_the_file() {
        let directory = tempfile::tempdir().unwrap();
        let runtime = store(directory.path()).await;
        let id = StreamId::new("chat").unwrap();
        runtime.create_stream(&id).await.unwrap();

        stop(&runtime).await;
        let waiting = {
            let (runtime, id) = (runtime.clone(), id.clone());
            tokio::spawn(async move { runtime.find_stream(&id).await })
        };
        while runtime.shared.reopening.try_lock().is_ok() {
            tokio::task::yield_now().await;
        }
        waiting.abort();
        assert!(runtime.shutdown(CLOSE_WAIT).await.unwrap().closed);
        assert!(matches!(runtime.find_stream(&id).await, Err(Error::Closed)));
        let after = store(directory.path()).await;
        assert!(after.find_stream(&id).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn spec_storerec_004_a_file_that_stays_bad_is_refused_at_once_each_time() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("records.sqlite3");
        let runtime = store(directory.path()).await;
        let stream = runtime
            .create_stream(&StreamId::new("chat").unwrap())
            .await
            .unwrap();
        runtime.append(&stream, event("first")).await.unwrap();
        let damage = || damaged(&file);
        let (good, bad) = damage();

        assert!(runtime.append(&stream, event("second")).await.is_err());
        let prompt = CLOSE_WAIT / 2;
        for _ in 0..3 {
            let refused = tokio::time::timeout(prompt, runtime.append(&stream, event("second")));
            assert!(refused.await.expect("no wait for a closed store").is_err());
        }
        assert_eq!(std::fs::read(&file).unwrap(), bad);
        std::fs::write(&file, &good).unwrap();
        let works = tokio::time::timeout(prompt, runtime.append(&stream, event("second")));
        assert_eq!(works.await.unwrap().unwrap().record.cursor.offset, 2);

        damage();
        assert!(runtime.append(&stream, event("third")).await.is_err());
        assert!(runtime.append(&stream, event("third")).await.is_err());
        let _ = tokio::time::timeout(prompt, runtime.shutdown(CLOSE_WAIT))
            .await
            .expect("no wait for a closed store");
    }

    #[tokio::test]
    async fn spec_storerec_004_a_reset_whose_end_is_not_known_does_not_keep_its_chat_shut() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("records.sqlite3");
        let mut options = SqliteOptions::new(&file);
        options.busy_timeout = Duration::from_millis(50);
        let runtime = open(options).await;
        let id = StreamId::new("chat").unwrap();
        let stream = runtime.create_stream(&id).await.unwrap();
        let reset = LifecycleRequest {
            operation_id: LifecycleOperationId::new("reset").unwrap(),
            expected: stream.clone(),
            action: LifecycleAction::Reset,
        };

        let reader = rusqlite::Connection::open(&file).unwrap();
        reader
            .execute_batch("BEGIN; SELECT count(*) FROM sqlite_schema;")
            .unwrap();
        assert!(runtime.change_lifecycle(reset.clone()).await.is_err());
        drop(reader);

        assert_eq!(
            runtime.find_stream(&id).await.unwrap(),
            Some(stream.clone())
        );
        let replaced = runtime.change_lifecycle(reset.clone()).await.unwrap();
        assert_eq!(runtime.change_lifecycle(reset).await.unwrap(), replaced);
        assert_ne!(replaced.replacement, Some(stream));
    }

    #[tokio::test]
    async fn spec_storerec_004_a_replaced_gateway_does_not_open_the_store_again() {
        let directory = tempfile::tempdir().unwrap();
        let at = |epoch| {
            let mut options = SqliteOptions::new(directory.path().join("records.sqlite3"));
            options.fence = FenceEpoch(epoch);
            options
        };
        let replaced = open(at(1)).await;
        let id = StreamId::new("chat").unwrap();
        replaced.create_stream(&id).await.unwrap();

        stop(&replaced).await;
        let newer = open(at(2)).await;
        assert!(matches!(
            replaced.find_stream(&id).await,
            Err(Error::RuntimeFaulted(_))
        ));
        newer.shutdown(CLOSE_WAIT).await.unwrap();
        for _ in 0..2 {
            assert!(matches!(
                replaced.find_stream(&id).await,
                Err(Error::Deposed {
                    fence: FenceEpoch(2)
                })
            ));
        }
    }

    #[tokio::test]
    async fn spec_storerec_004_a_store_that_closes_late_and_broken_is_opened_again() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("records.sqlite3");
        let mut options = SqliteOptions::new(&file);
        options.busy_timeout = Duration::from_secs(5);
        let runtime = open_closing_within(options, Duration::from_millis(50)).await;
        let id = StreamId::new("chat").unwrap();
        let stream = runtime.create_stream(&id).await.unwrap();

        let (good, _) = damaged(&file);
        let holder = rusqlite::Connection::open(&file).unwrap();
        holder.execute_batch("BEGIN EXCLUSIVE;").unwrap();
        let stuck = {
            let (first, stream) = (runtime.opened(), stream.clone());
            tokio::spawn(async move { first.append(&stream, event("first")).await })
        };
        tokio::time::sleep(Duration::from_millis(50)).await;
        for _ in 0..2 {
            let seen = Seen {
                opened: 0,
                refused: runtime.shared.state().refused,
            };
            assert!(runtime.reopen(seen).await.is_err());
        }
        drop(holder);
        assert!(stuck.await.unwrap().is_err());
        assert!(runtime.shared.end(CLOSE_WAIT / 2).await.is_err());

        std::fs::write(&file, &good).unwrap();
        runtime.append(&stream, event("first")).await.unwrap();
    }
}
