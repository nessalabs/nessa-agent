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
use tokio::{runtime::Handle, sync::Mutex as AsyncMutex};

type Opened = event_stream::Runtime<RecordStore>;

const CLOSE_WAIT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub(super) struct RecordRuntime {
    shared: Arc<Shared>,
}

struct Shared {
    location: RecordLocation,
    saves: Arc<SaveCommits>,
    config: RuntimeConfig,
    executor: Handle,
    state: Mutex<State>,
    reopening: AsyncMutex<()>,
}

struct State {
    runtime: Opened,
    opened: u64,
    refused: u64,
    refusal: Option<Error>,
    shut: bool,
}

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
        let runtime = open_store(&location, &saves, &config).await?;
        Ok(Self {
            shared: Arc::new(Shared {
                location,
                saves,
                config,
                executor: Handle::current(),
                state: Mutex::new(State {
                    runtime,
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
        self.run(|runtime| async move { runtime.change_lifecycle(request.clone()).await })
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
            Err(Error::RuntimeFaulted(_) | Error::OwnershipLost | Error::Closed) => {
                operation(self.reopen(seen).await?).await
            }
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

    async fn reopen(&self, seen: Seen) -> Result<Opened> {
        let _one = self.reopening.lock().await;
        let stopped = {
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
            state.runtime.clone()
        };
        let _ = stopped.shutdown(CLOSE_WAIT).await;
        let opened = match self.location.still_there() {
            Ok(()) => open_store(&self.location, &self.saves, &self.config).await,
            Err(error) => Err(error),
        };
        let mut state = self.state();
        match opened {
            Ok(runtime) => {
                tracing::warn!("the chat record store stopped after a fault and was opened again");
                state.runtime = runtime.clone();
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
        let runtime = self.shared.state().runtime.clone();
        runtime.shutdown(deadline).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use event_stream::{infrastructure::SqliteOptions, EventId, Payload, SchemaId, SchemaRef};

    async fn store(directory: &std::path::Path) -> RecordRuntime {
        let options = SqliteOptions::new(directory.join("records.sqlite3"));
        RecordRuntime::open(
            RecordLocation::Sqlite(Box::new(options)),
            Arc::new(SaveCommits::new()),
            RuntimeConfig::default(),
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
}
