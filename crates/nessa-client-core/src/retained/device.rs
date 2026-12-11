//! Native enrollment composition preserves the existing physical worker and
//! purge-before-end policy. Status effects are collected inside its admission.
#[cfg(feature = "test-support")]
use super::joined_status::JoinedDialFuture;
#[cfg(feature = "joined-record-pilot")]
use super::joined_status::{
    JoinedRecordSelection, JoinedRecordTarget, JoinedStatusDial, JoinedStatusPlan,
};
use super::RetainedOwnerStatus;
use super::{cache_failure, retained_policy, ReadFailure, RetainedCache};
use crate::pairing::{
    owner_recovery, NativeClientError, NativeEnrollmentClient, NativeRetryOutcome,
    OwnerPhonePreparation, OwnerPhoneState, PhoneIntroduction,
};
use crate::read_only_sync::application::device::{CachePurges, PurgeBeforeEnd, PurgeReceipt};
use crate::read_only_sync::infrastructure::cache::ReadOnlyCache;
use nessa_auth::{
    adapters::pairing::{CryptoRng, ManualCode, RngCore},
    application::{pairing::ClientPendingStore, ports::Clock as WallClock},
    domain::{pairing::DisclosedConsent, ResourceId},
};
#[cfg(feature = "joined-record-pilot")]
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::{
    clock::Clock as MonotonicClock,
    pairing::{socket::NativeWakeReport, wire::NativePairingStatus},
};
#[cfg(feature = "joined-record-pilot")]
use nessa_sync::replication::domain::Id;
#[cfg(feature = "test-support")]
use nessa_sync::replication::domain::Page;
#[cfg(feature = "test-support")]
use std::net::SocketAddr;
#[cfg(feature = "test-support")]
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::{net::TcpStream, path::PathBuf, sync::Arc};

/// Original durable receiver purge evidence. Re-reading it does not repeat
/// deletion or establish that credential removal was acknowledged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetainedPurge(PurgeReceipt);
impl RetainedPurge {
    /// The receiver whose retained rows were removed and fenced.
    pub fn receiver(&self) -> &ResourceId {
        &self.0.receiver
    }
    /// Transcript streams removed by the original purge.
    pub fn transcripts(&self) -> u64 {
        self.0.transcripts
    }
    /// Physical records removed by the original purge.
    pub fn records(&self) -> u64 {
        self.0.records
    }
    /// Catalogue entries removed by the original purge.
    pub fn catalogue_entries(&self) -> u64 {
        self.0.catalogue_entries
    }
    /// The original observation time from the injected wall clock, milliseconds.
    pub fn observed_at_ms(&self) -> u64 {
        self.0.observed_at_ms
    }
}

/// One admitted physical status operation's immutable outcome and purge effect.
/// A successful purge and a failed/uncertain credential removal are independent.
/// ```compile_fail
/// use nessa_client_core::{pairing::NativeClientError, retained::RetainedEnrollmentStatus};
/// fn replace(mut status: RetainedEnrollmentStatus) {
///     *status.enrollment() = Err(NativeClientError::NoPending);
/// }
/// ```
/// ```compile_fail
/// use nessa_client_core::retained::RetainedEnrollmentStatus;
/// fn erase(mut status: RetainedEnrollmentStatus) {
///     status.purge = None;
/// }
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RetainedEnrollmentStatus {
    enrollment: Result<NativePairingStatus, NativeClientError>,
    purge: Option<Result<RetainedPurge, ReadFailure>>,
}
impl RetainedEnrollmentStatus {
    /// Pinned enrollment result, including a storage error after a successful purge.
    pub fn enrollment(&self) -> &Result<NativePairingStatus, NativeClientError> {
        &self.enrollment
    }
    /// This operation's purge attempt, captured before its physical permit
    /// releases. `None` reports no attempt in this operation, not historical state.
    pub fn purge(&self) -> Option<&Result<RetainedPurge, ReadFailure>> {
        self.purge.as_ref()
    }
}

fn complete_status(
    store: &PurgeBeforeEnd,
    enrollment: Result<NativePairingStatus, NativeClientError>,
) -> RetainedEnrollmentStatus {
    RetainedEnrollmentStatus {
        enrollment,
        purge: store.finish_status().map(|result| {
            result
                .map(RetainedPurge)
                .map_err(|error| cache_failure(&error))
        }),
    }
}

/// One explicitly selected, bounded retained-record operation.
#[cfg(feature = "joined-record-pilot")]
pub struct JoinedRecordRequest {
    /// Numeric route from trusted host composition, never discovered or retried.
    pub endpoint: super::RecordPilotEndpoint,
    /// The configured gateway pin, checked against the issued record before dialing.
    pub pin: [u8; 44],
    /// Exact scope read by the existing retained-cache owner.
    pub held_scope: super::Scope,
    /// Independent caller-selected conversation.
    pub requested: ConversationId,
    /// Stop source for both physical legs and publication.
    pub stop: Arc<super::ReadStop>,
    /// Absolute timeout in the same monotonic clock as this enrollment client.
    pub expires_ms: u64,
}

/// Published progress of one bounded record pull, not a full refresh.
#[cfg(feature = "joined-record-pilot")]
pub struct JoinedRecordProgress {
    /// Last contiguously retained physical record position.
    pub downloaded: u64,
    /// Number of Pages this operation applied (at most one).
    pub pages: usize,
}

/// Original synced status (including purge) and the bounded record outcome.
#[cfg(feature = "joined-record-pilot")]
pub struct JoinedRecordCompletion<T> {
    initial: RetainedEnrollmentStatus,
    record: JoinedRecordDisposition<T>,
}

/// Separate the status-only case from a selection refusal or actual Page outcome.
#[cfg(feature = "joined-record-pilot")]
pub enum JoinedRecordDisposition<T> {
    /// Status did not select a current read. Consult the original status and purge.
    StatusOnly,
    /// Selecting the authorized route or scope failed; no Page result exists.
    SelectionRefused(NativeClientError),
    /// Typed result of the bounded Page operation.
    Page(Result<T, ReadFailure>),
}

#[cfg(feature = "joined-record-pilot")]
impl<T> JoinedRecordCompletion<T> {
    /// Original pinned status and this operation's purge evidence.
    pub fn initial(&self) -> &RetainedEnrollmentStatus {
        &self.initial
    }

    /// The bounded record result; never evidence of a whole catalogue refresh.
    pub fn record(&self) -> &JoinedRecordDisposition<T> {
        &self.record
    }

    fn after_status(
        initial: RetainedEnrollmentStatus,
        read: impl FnOnce(&NativePairingStatus) -> JoinedRecordDisposition<T>,
    ) -> Self {
        let record = match &initial.enrollment {
            Ok(status @ NativePairingStatus::Active { .. }) if initial.purge.is_none() => {
                read(status)
            }
            _ => JoinedRecordDisposition::StatusOnly,
        };
        Self { initial, record }
    }

    // Keep the existing fixture API independent of the Rust opt-in surface.
    #[cfg(feature = "test-support")]
    fn into_fixture_result(self) -> Result<Result<T, ReadFailure>, NativeClientError> {
        match self.record {
            JoinedRecordDisposition::StatusOnly => {
                if self.initial.purge.is_some_and(|result| result.is_err()) {
                    return Err(NativeClientError::Phase);
                }
                Err(self
                    .initial
                    .enrollment
                    .err()
                    .unwrap_or(NativeClientError::Refused))
            }
            JoinedRecordDisposition::SelectionRefused(error) => Err(error),
            JoinedRecordDisposition::Page(result) => Ok(result),
        }
    }
}

/// Owner-held inputs for a disposable joined record persistence fixture.
#[cfg(feature = "test-support")]
#[doc(hidden)]
pub struct JoinedRecordCommitFixture {
    /// Numeric address of the selected disposable relay.
    pub relay: SocketAddr,
    /// The exact enrolled gateway pin.
    pub pin: [u8; 44],
    /// The exact scope previously read by the existing retained cache owner.
    pub scope: super::Scope,
    /// The conversation independently chosen by the caller.
    pub requested: ConversationId,
    /// Counts physical dial invocations through the unchanged relay connector.
    pub dial_attempts: Arc<AtomicUsize>,
    /// Records that this episode observed a pinned Active status without a purge.
    pub observed_active: Arc<AtomicBool>,
    /// The same stop source used by both physical legs and local publication.
    pub stop: Arc<super::ReadStop>,
    /// One absolute deadline in the client's injected monotonic clock.
    pub expires_ms: u64,
}

#[cfg(feature = "test-support")]
struct CountedJoinedDial(Arc<AtomicUsize>);

#[cfg(feature = "test-support")]
impl JoinedStatusDial for CountedJoinedDial {
    fn dial(&self, address: SocketAddr) -> JoinedDialFuture {
        self.0.fetch_add(1, Ordering::SeqCst);
        super::TokioJoinedDial.dial(address)
    }
}

/// One long-lived device enrollment worker over one private store/cache scope.
/// Caller composition owns sockets and must drain this owner before replacing
/// its scope: retain the client and await `shutdown()` before replacement.
/// Canceling an `enroll`, `status` or `retry` future, or dropping the final
/// client handle, leaves admitted physical work running with its private store
/// and admission permit until completion. The
/// `canceled_caller_and_shutdown_waiter_keep_physical_work_and_capture` and
/// `last_handle_drop_keeps_private_state_owned_until_physical_completion` tests
/// exercise that ownership. These operations require a Tokio runtime.
/// Private stores retain immutable issued bindings per intent and
/// atomic compare-and-remove; out-of-band store replacement is not supported.
pub struct RetainedEnrollmentClient {
    client: NativeEnrollmentClient,
    store: Arc<PurgeBeforeEnd>,
    original: Option<Arc<dyn OwnerPhoneState>>,
    #[cfg(feature = "joined-record-pilot")]
    open_retained: Arc<dyn Fn() -> Result<RetainedCache, ReadFailure> + Send + Sync>,
}
impl RetainedEnrollmentClient {
    /// Compose without opening a socket or cache. `path` names this scope's
    /// private cache in an existing private directory. The injected wall clock
    /// timestamps purges; the monotonic clock owns enrollment deadlines.
    /// Cache opening and purge run in the existing physical worker.
    pub fn new(
        state: Arc<dyn ClientPendingStore>,
        path: PathBuf,
        wall: Arc<dyn WallClock>,
        clock: Arc<dyn MonotonicClock>,
    ) -> Result<Self, ReadFailure> {
        let policy = retained_policy().map_err(|error| cache_failure(&error))?;
        #[cfg(feature = "joined-record-pilot")]
        let open_retained = {
            let path = path.clone();
            let wall = wall.clone();
            let clock = clock.clone();
            Arc::new(move || RetainedCache::open_current(&path, wall.clone(), clock.clone()))
        };
        let store = Arc::new(PurgeBeforeEnd::new(
            state,
            Box::new(move || {
                ReadOnlyCache::open(&path, policy, wall.clone())
                    .map(|cache| Box::new(cache) as Box<dyn CachePurges + Send>)
            }),
        ));
        Ok(Self {
            client: NativeEnrollmentClient::new(store.clone(), clock),
            store,
            original: None,
            #[cfg(feature = "joined-record-pilot")]
            open_retained,
        })
    }

    /// Compose original recovery and current read-only reads with one combined private owner.
    /// No separate enrollment/original state can be injected into this scope.
    pub fn owner_phone(
        state: Arc<dyn OwnerPhoneState>,
        path: PathBuf,
        wall: Arc<dyn WallClock>,
        clock: Arc<dyn MonotonicClock>,
    ) -> Result<Self, ReadFailure> {
        let mut value = Self::new(state.clone(), path, wall, clock)?;
        value.original = Some(state);
        Ok(value)
    }

    /// Read only the exact original over its fresh pinned key channel.
    /// This performs no adoption, purge, removal or remote mutation.
    pub async fn recover_owner_phone(
        &self,
        stream: TcpStream,
        expected: Arc<OwnerPhonePreparation>,
        received: Option<DisclosedConsent>,
    ) -> Result<RetainedOwnerStatus, NativeClientError> {
        let state = self.original.clone().ok_or(NativeClientError::NoPending)?;
        self.client
            .owner_recovery_completed(
                stream,
                state,
                expected,
                received,
                || {},
                |result, _, _| match result {
                    Ok(value) => RetainedOwnerStatus::recovered(value, None, None),
                    Err(error) => RetainedOwnerStatus::recovery_failed(error),
                },
            )
            .await
    }

    #[cfg(feature = "joined-record-pilot")]
    #[doc(hidden)]
    pub async fn catch_up_issued_owner_at(
        &self,
        request: JoinedRecordRequest,
        expected: Arc<OwnerPhonePreparation>,
        received: Option<DisclosedConsent>,
    ) -> Result<
        (
            RetainedOwnerStatus,
            JoinedRecordDisposition<JoinedRecordProgress>,
        ),
        NativeClientError,
    > {
        self.read_issued_owner_at(request, expected, received, None)
            .await
    }

    #[cfg(feature = "joined-record-pilot")]
    #[doc(hidden)]
    pub async fn read_issued_owner_at(
        &self,
        request: JoinedRecordRequest,
        expected: Arc<OwnerPhonePreparation>,
        received: Option<DisclosedConsent>,
        live_pages: Option<std::num::NonZeroU8>,
    ) -> Result<
        (
            RetainedOwnerStatus,
            JoinedRecordDisposition<JoinedRecordProgress>,
        ),
        NativeClientError,
    > {
        let JoinedRecordRequest {
            endpoint,
            pin,
            held_scope,
            requested,
            stop,
            expires_ms,
        } = request;
        let state = self.original.clone().ok_or(NativeClientError::NoPending)?;
        let requested_stream =
            Id::new(requested.to_string()).map_err(|_| NativeClientError::Refused)?;
        let status_route = super::joined_status::JoinedStatusRoute::for_endpoint(
            endpoint,
            pin,
            Arc::new(super::TokioJoinedDial),
        )
        .map_err(|error| NativeClientError::Io(error.kind()))?;
        let selected_route = status_route.clone();
        let wake = nessa_protocol::pairing::socket::WakeEndpoint::new(selected_route.address());
        let open = self.open_retained.clone();
        let store = self.store.clone();
        self.client
            .recover_joined_issued_owner(
                JoinedStatusPlan {
                    route: status_route,
                    stop,
                    expires_ms,
                    continuation: Some(wake.clone()),
                },
                state,
                expected,
                received,
                move |result, episode, reactor, ending, owner| {
                    let result = match result {
                        Ok(value) => value,
                        Err(error) => {
                            return (
                                RetainedOwnerStatus::recovery_failed(error),
                                JoinedRecordDisposition::StatusOnly,
                            )
                        }
                    };
                    if matches!(
                        result.recovered.status(),
                        NativePairingStatus::Terminal { .. }
                    ) {
                        store.begin_status();
                        let settlement = owner_recovery::settle(&result.recovered, owner, ending);
                        let purge = store.finish_status().map(|result| {
                            result
                                .map(RetainedPurge)
                                .map_err(|error| cache_failure(&error))
                        });
                        return (
                            RetainedOwnerStatus::recovered(
                                result.recovered,
                                Some(settlement),
                                purge,
                            ),
                            JoinedRecordDisposition::StatusOnly,
                        );
                    }
                    let record = match result.issued {
                        None => JoinedRecordDisposition::StatusOnly,
                        Some(issued) => match super::RetainedDeviceReader::from_issued(
                            result.recovered.status(),
                            issued,
                        )
                        .and_then(|reader| reader.ok_or(NativeClientError::Refused))
                        .and_then(|reader| {
                            super::joined_status::join_with_reader(
                                reader,
                                JoinedRecordTarget {
                                    held_scope: &held_scope,
                                    route: selected_route,
                                    episode,
                                    wake,
                                },
                                &requested_stream,
                                reactor,
                            )
                        }) {
                            Ok(selection) => JoinedRecordDisposition::Page(
                                match live_pages {
                                    Some(pages) => super::joined_status::retain_joined_live_pages(
                                        selection,
                                        pages,
                                        || open(),
                                    ),
                                    None => super::joined_status::retain_joined_record_page(
                                        selection,
                                        || open(),
                                        |_| {},
                                    ),
                                }
                                .map(|(downloaded, pages)| {
                                    JoinedRecordProgress { downloaded, pages }
                                }),
                            ),
                            Err(error) => JoinedRecordDisposition::SelectionRefused(error),
                        },
                    };
                    (
                        RetainedOwnerStatus::recovered(result.recovered, None, None),
                        record,
                    )
                },
            )
            .await
    }

    /// Recover and explicitly reconcile owner enrollment within one physical permit.
    /// Later local failures retain the original remote observation and purge facts.
    pub async fn status_owner_phone(
        &self,
        stream: TcpStream,
        expected: Arc<OwnerPhonePreparation>,
        received: Option<DisclosedConsent>,
    ) -> Result<RetainedOwnerStatus, NativeClientError> {
        let state = self.original.clone().ok_or(NativeClientError::NoPending)?;
        let begin = self.store.clone();
        let finish = self.store.clone();
        self.client
            .owner_recovery_completed(
                stream,
                state,
                expected,
                received,
                move || begin.begin_status(),
                move |result, ending, state| match result {
                    Err(error) => RetainedOwnerStatus::recovery_failed(error),
                    Ok(value) => {
                        let settlement = owner_recovery::settle(&value, state, ending);
                        let purge = finish.finish_status().map(|result| {
                            result
                                .map(RetainedPurge)
                                .map_err(|error| cache_failure(&error))
                        });
                        RetainedOwnerStatus::recovered(value, Some(settlement), purge)
                    }
                },
            )
            .await
    }

    /// Enroll with the caller's socket, code and fallible entropy. The existing
    /// enrollment owner refuses a new attempt when pending or issued state exists.
    pub async fn enroll<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        stream: TcpStream,
        code: ManualCode,
        entropy: R,
    ) -> Result<NativePairingStatus, NativeClientError> {
        self.client.enroll(stream, code, entropy).await
    }

    /// Introduce this device to the gateway whose native key is `native_key`
    /// as a phone signed in to its Nessa Cloud account. The existing
    /// enrollment owner refuses when pending or issued state exists, and
    /// saves the claimed key before returning; `status` follows it from there.
    pub async fn introduce<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        stream: TcpStream,
        native_key: [u8; 32],
        introduction: PhoneIntroduction,
        entropy: R,
    ) -> Result<NativePairingStatus, NativeClientError> {
        self.client
            .introduce(stream, native_key, introduction, entropy)
            .await
    }

    /// Recover pinned status and this operation's purge effect. Begin/finish
    /// collection runs inside the same physical admission as the exchange.
    /// An outer error means no completion was captured (for example Busy or
    /// worker fault); it does not prove cleanup absent. Recover durable purge
    /// evidence through `RetainedCache::purge_receipt` after uncertain delivery.
    pub async fn status(
        &self,
        stream: TcpStream,
        received: Option<DisclosedConsent>,
    ) -> Result<RetainedEnrollmentStatus, NativeClientError> {
        let begin = self.store.clone();
        let finish = self.store.clone();
        self.client
            .status_completed(
                stream,
                received,
                move || begin.begin_status(),
                move |enrollment| complete_status(&finish, enrollment),
            )
            .await
    }

    /// Test-only selected relay; no direct fallback and no status replay.
    /// `expires_ms` belongs to this client's injected monotonic clock.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub async fn status_joined_for_test(
        &self,
        relay: std::net::SocketAddr,
        pin: [u8; 44],
        stop: Arc<super::ReadStop>,
        expires_ms: u64,
        received: Option<DisclosedConsent>,
    ) -> Result<RetainedEnrollmentStatus, NativeClientError> {
        let route = super::joined_status::JoinedStatusRoute::new(
            relay,
            pin,
            Arc::new(super::TokioJoinedDial),
        )
        .map_err(|error| NativeClientError::Io(error.kind()))?;
        let begin = self.store.clone();
        let finish = self.store.clone();
        self.client
            .status_joined_completed(
                route,
                stop,
                expires_ms,
                received,
                move || begin.begin_status(),
                move |enrollment| complete_status(&finish, enrollment),
            )
            .await
    }

    /// Fixture-only: one enrolled Status and one read-only relayed record Page
    /// share the original physical admission and absolute time budget.
    /// Verifies wire bytes without opening or publishing to a record cache.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub async fn joined_record_page_for_test(
        &self,
        relay: std::net::SocketAddr,
        pin: [u8; 44],
        scope: super::Scope,
        stop: Arc<super::ReadStop>,
        expires_ms: u64,
    ) -> Result<Result<Page, ReadFailure>, NativeClientError> {
        let requested =
            ConversationId::new(scope.stream().as_str()).map_err(|_| NativeClientError::Refused)?;
        self.with_joined_record_fixture(
            JoinedRecordCommitFixture {
                relay,
                pin,
                scope,
                requested,
                dial_attempts: Arc::default(),
                observed_active: Arc::default(),
                stop,
                expires_ms,
            },
            super::joined_status::read_joined_record_page_for_test,
        )
        .await?
        .into_fixture_result()
    }

    /// Drive one authorized joined fixture Page into the caller's disposable cache.
    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub async fn retain_joined_record_page_for_test(
        &self,
        inputs: JoinedRecordCommitFixture,
        open_cache: impl FnOnce() -> Result<RetainedCache, ReadFailure> + Send + 'static,
        before_commit: impl FnOnce(super::RecordCommitIntent<'_>) + Send + 'static,
    ) -> Result<Result<(u64, usize), ReadFailure>, NativeClientError> {
        self.with_joined_record_fixture(inputs, move |selection| {
            super::joined_status::retain_joined_record_page(selection, open_cache, before_commit)
        })
        .await?
        .into_fixture_result()
    }

    #[cfg(feature = "test-support")]
    async fn with_joined_record_fixture<T: Send + 'static>(
        &self,
        inputs: JoinedRecordCommitFixture,
        complete: impl FnOnce(JoinedRecordSelection) -> Result<T, ReadFailure> + Send + 'static,
    ) -> Result<JoinedRecordCompletion<T>, NativeClientError> {
        let JoinedRecordCommitFixture {
            relay,
            pin,
            scope,
            requested,
            dial_attempts,
            observed_active,
            stop,
            expires_ms,
        } = inputs;
        self.with_joined_record(
            JoinedRecordRequest {
                endpoint: super::RecordPilotEndpoint::Relay(relay),
                pin,
                held_scope: scope,
                requested,
                stop,
                expires_ms,
            },
            None,
            Arc::new(CountedJoinedDial(dial_attempts)),
            move || observed_active.store(true, Ordering::SeqCst),
            complete,
        )
        .await
    }

    /// Catch up one explicit target under one physical enrollment admission.
    /// The caller must own this profile exclusively and release its existing
    /// SQLite handle before awaiting this operation. The same configured
    /// cache is opened only after the carrier Bind; no alternative route runs.
    #[cfg(feature = "joined-record-pilot")]
    pub async fn catch_up_joined_record(
        &self,
        request: JoinedRecordRequest,
        received: Option<DisclosedConsent>,
    ) -> Result<JoinedRecordCompletion<JoinedRecordProgress>, NativeClientError> {
        let open = self.open_retained.clone();
        self.with_joined_record(
            request,
            received,
            Arc::new(super::TokioJoinedDial),
            || {},
            move |selection| {
                super::joined_status::retain_joined_record_page(selection, || open(), |_| {})
                    .map(|(downloaded, pages)| JoinedRecordProgress { downloaded, pages })
            },
        )
        .await
    }

    #[cfg(feature = "joined-record-pilot")]
    async fn with_joined_record<T: Send + 'static>(
        &self,
        request: JoinedRecordRequest,
        received: Option<DisclosedConsent>,
        dial: Arc<dyn JoinedStatusDial>,
        observe_active: impl FnOnce() + Send + 'static,
        complete: impl FnOnce(JoinedRecordSelection) -> Result<T, ReadFailure> + Send + 'static,
    ) -> Result<JoinedRecordCompletion<T>, NativeClientError> {
        let JoinedRecordRequest {
            endpoint,
            pin,
            held_scope,
            requested,
            stop,
            expires_ms,
        } = request;
        let requested_stream =
            Id::new(requested.to_string()).map_err(|_| NativeClientError::Refused)?;
        let route = || {
            super::joined_status::JoinedStatusRoute::for_endpoint(endpoint, pin, dial.clone())
                .map_err(|error| NativeClientError::Io(error.kind()))
        };
        let status_route = route()?;
        let selected_route = route()?;
        let wake = nessa_protocol::pairing::socket::WakeEndpoint::new(selected_route.address());
        let begin = self.store.clone();
        let finish = self.store.clone();
        self.client
            .status_joined_then(
                JoinedStatusPlan {
                    route: status_route,
                    stop,
                    expires_ms,
                    continuation: Some(wake.clone()),
                },
                received,
                move || begin.begin_status(),
                move |status, state, episode, reactor| {
                    let initial = complete_status(&finish, status);
                    JoinedRecordCompletion::after_status(initial, |status| {
                        observe_active();
                        match super::joined_status::join_after_active(
                            status,
                            state,
                            JoinedRecordTarget {
                                held_scope: &held_scope,
                                route: selected_route,
                                episode,
                                wake,
                            },
                            &requested_stream,
                            reactor,
                        ) {
                            Ok(selection) => JoinedRecordDisposition::Page(complete(selection)),
                            Err(error) => JoinedRecordDisposition::SelectionRefused(error),
                        }
                    })
                },
            )
            .await
    }

    /// Retry through the existing strict-pin owner. Its original Unclaimed
    /// receipt is returned only when the entire retry succeeds; later failures
    /// preserve private recovery state but do not return that earlier receipt.
    /// A retry error does not authorize a receiver purge.
    pub async fn retry<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        original: TcpStream,
        retry: TcpStream,
        code: ManualCode,
        entropy: R,
    ) -> Result<NativeRetryOutcome, NativeClientError> {
        self.client.retry(original, retry, code, entropy).await
    }

    /// First shutdown's wake result, distinct from physical worker completion.
    pub fn wake_report(&self) -> Option<NativeWakeReport> {
        self.client.wake_report()
    }

    /// Close enrollment admission and wake its current sockets. This is a
    /// signal, not physical completion; await `shutdown()` before replacement.
    pub fn request_shutdown(&self) {
        self.client.request_shutdown();
    }

    /// Exclude new work, wake current sockets and await actual worker drain.
    /// Canceling this wait does not reopen admission or terminate the worker.
    pub async fn shutdown(&self) {
        self.client.shutdown().await
    }
}

impl RetainedCache {
    /// Read original durable purge evidence without dialing or repeating a
    /// purge, even if the enrollment record was already unlinked. This is a
    /// blocking private-cache read; native UI composition runs it off the UI.
    pub fn purge_receipt(&mut self, receiver: &str) -> Result<Option<RetainedPurge>, ReadFailure> {
        let receiver = ResourceId::new(receiver).map_err(|_| ReadFailure::Protocol)?;
        self.cache
            .purge_receipt(&receiver)
            .map(|receipt| receipt.map(RetainedPurge))
            .map_err(|error| cache_failure(&error))
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;

    #[test]
    fn joined_status_failure_keeps_the_independent_purge_result() {
        let purge = RetainedPurge(PurgeReceipt {
            receiver: ResourceId::new("receiver").unwrap(),
            transcripts: 1,
            records: 2,
            catalogue_entries: 1,
            observed_at_ms: 5,
        });
        for (purge, fixture_error) in [
            (Ok(purge), NativeClientError::Refused),
            (Err(ReadFailure::Unreachable), NativeClientError::Phase),
        ] {
            let initial = RetainedEnrollmentStatus {
                enrollment: Err(NativeClientError::Refused),
                purge: Some(purge),
            };
            let completion = JoinedRecordCompletion::<()>::after_status(initial.clone(), |_| {
                panic!("failed status must not enter the joined record path");
            });
            assert_eq!(completion.initial, initial);
            assert!(matches!(
                completion.record,
                JoinedRecordDisposition::StatusOnly
            ));
            assert_eq!(completion.into_fixture_result(), Err(fixture_error));
        }
    }
}
