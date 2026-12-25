//! Native Rust enrollment/recovery, with one physically retained client KSF worker.
#[cfg(feature = "joined-record-pilot")]
use crate::retained::joined_status::{JoinedEpisode, JoinedStatusPlan};
use nessa_auth::{
    adapters::pairing::{
        spki_of, ClientAttempt, CryptoRng, GatewayTrust, ManualCode, NativeIdentity,
        NativeTransport, PairingCryptoError, RngCore,
    },
    application::pairing::{
        ClientPendingStore, PairingWorkerFault, PendingEnrollment, PrivateStateError,
    },
    domain::{
        pairing::{
            AttemptId, ConsentClass, DeviceKey, DisclosedConsent, IntroductionRefusal, PublicIntent,
        },
        CredentialId,
    },
};
use nessa_cloud_sealing::{introduction_statement, IntroductionStatement};
use nessa_protocol::clock::Clock;
use nessa_protocol::nessa_cloud::device_name::{validate_name, PHONE_PLATFORM};
use nessa_protocol::pairing::{
    socket::{
        begin_enrollment_phase, check_deadline, worker_fault, DeadlineError, DeadlineStream,
        NativeDeadline, NativeSocket, NativeWakeReport, WakeEndpoint, WakeEndpoints,
    },
    wire::{
        self, NativePairingReply, NativePairingRequest, NativePairingStatus, NativeWireError,
        PhoneOnListIntroduction,
    },
    EnrollmentChannel, NativeFrameError,
};
use std::{
    io::{ErrorKind, Read, Write},
    net::TcpStream,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore};

/// Typed native client failure; no peer/library diagnostic or secret is included.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeClientError {
    /// Another physical client operation owns the single worker, or shutdown began.
    Busy,
    /// Recover the existing exact pending operation rather than create another key.
    PendingExists,
    /// This device already holds an issued credential; it does not enroll again.
    Enrolled,
    /// The original canonical receipt is still pending or already claimed.
    OriginalNotRetryable,
    /// Status requires an existing durable pending key/pin/attempt.
    NoPending,
    /// Physical private-state failure, preserved beyond PAKE's redacted callback error.
    Storage(PrivateStateError),
    /// Selected crypto operation failed after the TLS handshake: a wrong
    /// code fails the gateway's PAKE proof (`InvalidProof`).
    Crypto(PairingCryptoError),
    /// The TLS handshake did not complete: what answered is not a native
    /// gateway, closed, or presented another key than the pinned one. Kept
    /// apart from `Crypto` so a failed handshake is never read as a wrong code.
    Handshake(PairingCryptoError),
    /// Actual bounded wire refused the peer representation.
    Wire(NativeWireError),
    /// Peer phase/operation was not the expected canonical enrollment exchange.
    Phase,
    /// The invitation enrolls another kind of party than this client: a peer
    /// gateway's code given to a device, or the reverse. Nothing was saved and
    /// no PAKE attempt was begun.
    OtherEnrollee,
    /// The gateway answered `Refused`: no open invitation, an expired or used
    /// code, no attempts left, or a status request it would not answer. The
    /// reply is redacted, so the reason is not known here.
    Refused,
    /// Actual socket operation failed.
    Io(ErrorKind),
    /// Injected fallible entropy was unavailable before an operation was published.
    Entropy,
    /// Unexpected physical worker fault, retained internally as such.
    WorkerFault(PairingWorkerFault),
    /// The gateway refused an account introduction for this cause. Nothing
    /// was saved.
    IntroductionRefused(IntroductionRefusal),
    /// The direct dial did not connect and the relay answered that the
    /// gateway is not registered with it: asleep, quit or offline, on the
    /// relay's unauthenticated word.
    Away,
}

/// The device key a phone signs an introduction with. The key itself stays
/// with its owner.
pub trait IntroducingKey: Send {
    /// The key's Ed25519 signature over `message`.
    fn sign(&self, message: &[u8]) -> [u8; 64];
}

/// What a phone that is signed in to Nessa Cloud tells a computer of the
/// same account to be paired with it. It holds no token.
pub struct PhoneIntroduction {
    /// The account the phone is signed in to.
    pub account: String,
    /// The phone's device id in that account's list.
    pub device: String,
    /// The phone's sign-in in that list.
    pub sign_in: String,
    /// The phone's name, already accepted by
    /// [`nessa_protocol::nessa_cloud::device_name::validate_name`].
    pub device_name: String,
    /// When the introduction is signed, in Unix milliseconds.
    pub issued_at_ms: u64,
    /// The key the list names for this phone.
    pub key: Box<dyn IntroducingKey>,
}
/// Original canonical NOT-CLAIMED receipt and resulting same-enrollment receipt.
/// Values are borrowed through accessors, so neither retained receipt is mutable.
/// ```compile_fail
/// use nessa_client_core::pairing::NativeRetryOutcome;
/// use nessa_protocol::pairing::wire::NativePairingStatus;
/// fn replace(outcome: &mut NativeRetryOutcome, status: NativePairingStatus) {
///     outcome.original = status;
/// }
/// ```
/// ```compile_fail
/// use nessa_client_core::pairing::NativeRetryOutcome;
/// use nessa_protocol::pairing::wire::NativePairingStatus;
/// fn replace(outcome: &mut NativeRetryOutcome, status: NativePairingStatus) {
///     outcome.retried = status;
/// }
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeRetryOutcome {
    /// The original attempt's outcome as the gateway reported it before the retry.
    original: NativePairingStatus,
    /// New attempt's historical enrollment state, not product authority.
    retried: NativePairingStatus,
}
impl NativeRetryOutcome {
    /// Original attempt outcome reported before retry, borrowed without mutation.
    pub fn original(&self) -> &NativePairingStatus {
        &self.original
    }
    /// Same-enrollment retry receipt, borrowed; it is not product read authority.
    pub fn retried(&self) -> &NativePairingStatus {
        &self.retried
    }
}
/// Enrollment and pinned status. When the gateway reports Active, the issued
/// credential replaces the pending record before the status is returned. The
/// credential identifies the device's key binding; it is not read authority.
pub struct NativeEnrollmentClient {
    pending: Arc<dyn ClientPendingStore>,
    pub(super) clock: Arc<dyn Clock>,
    capacity: Arc<Semaphore>,
    drained: Arc<Notify>,
    wake: Mutex<WakeEndpoints>,
    class: ConsentClass,
}
impl NativeEnrollmentClient {
    /// A device's client. Inject the retained private state owner; no
    /// filesystem path or entropy ambient seam.
    pub fn new(pending: Arc<dyn ClientPendingStore>, clock: Arc<dyn Clock>) -> Self {
        Self::enrolling(ConsentClass::DeviceRead, pending, clock)
    }
    /// A client that enrolls as `class` and refuses an invitation it does not
    /// accept (`ConsentClass::accepts`) before the PAKE begins
    /// (`NativeClientError::OtherEnrollee`).
    pub fn enrolling(
        class: ConsentClass,
        pending: Arc<dyn ClientPendingStore>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            pending,
            clock,
            capacity: Arc::new(Semaphore::new(1)),
            drained: Arc::new(Notify::new()),
            wake: Mutex::new(WakeEndpoints::new()),
            class,
        }
    }
    /// Enroll once using address+code, committing pending seed/pin/context before KE3.
    /// A lost reply remains recoverable through `status` using the exact saved identity.
    /// The key is the store's `enrollment_key` when it names one, else a new one.
    pub async fn enroll<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        stream: TcpStream,
        code: ManualCode,
        entropy: R,
    ) -> Result<NativePairingStatus, NativeClientError> {
        let endpoint = client_endpoint(&stream)?;
        let (stream, deadline) = DeadlineStream::new(stream, self.clock.clone(), endpoint.clone())
            .map_err(physical_error)?;
        let class = self.class;
        self.dispatch_owned(vec![endpoint], move |pending| {
            let mut entropy = entropy;
            let identity = new_enrollment_identity(pending, &mut entropy)?;
            stream.blocking().map_err(physical_error)?;
            let channel =
                NativeTransport::connect(stream, &identity, GatewayTrust::ManualBootstrap)
                    .map_err(NativeClientError::Handshake)?;
            let mut channel = EnrollmentChannel::new(channel);
            begin_enrollment_phase(&deadline).map_err(physical_error)?;
            complete_enrollment(
                &mut channel,
                &deadline,
                pending,
                &identity,
                &code,
                &mut entropy,
                Expected {
                    class,
                    original: None,
                },
            )
        })
        .await
    }
    /// Introduce this device, as a phone signed in to Nessa Cloud, to the
    /// gateway whose native key is `native_key`, over TLS pinned to that key.
    /// A new device key is the claimed key; the gateway answers `Claimed`
    /// for it, and the owner still has to approve it at the gateway. The
    /// pending key, pin and correlation are saved before the status is
    /// returned, so `status` follows the enrollment from there; the
    /// correlation is the gateway's, so nothing can be saved before its
    /// answer. A refusal saves nothing.
    pub async fn introduce<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        stream: TcpStream,
        native_key: [u8; 32],
        introduction: PhoneIntroduction,
        entropy: R,
    ) -> Result<NativePairingStatus, NativeClientError> {
        let endpoint = client_endpoint(&stream)?;
        let (stream, deadline) = DeadlineStream::new(stream, self.clock.clone(), endpoint.clone())
            .map_err(physical_error)?;
        let class = self.class;
        self.dispatch_owned(vec![endpoint], move |pending| {
            let mut entropy = entropy;
            let identity = new_enrollment_identity(pending, &mut entropy)?;
            let pin = spki_of(&DeviceKey::new(native_key));
            stream.blocking().map_err(physical_error)?;
            let channel = NativeTransport::connect(stream, &identity, GatewayTrust::Pinned(pin))
                .map_err(NativeClientError::Handshake)?;
            let mut channel = EnrollmentChannel::new(channel);
            begin_enrollment_phase(&deadline).map_err(physical_error)?;
            let mut attempt = [0; AttemptId::LENGTH];
            entropy
                .try_fill_bytes(&mut attempt)
                .map_err(|_| NativeClientError::Entropy)?;
            validate_name(&introduction.device_name)
                .map_err(|_| NativeClientError::Wire(NativeWireError::Invalid))?;
            let statement = introduction_statement(IntroductionStatement {
                account: &introduction.account,
                device: &introduction.device,
                sign_in: &introduction.sign_in,
                native_key: &native_key,
                pairing_key: &identity.public_key(),
                attempt: &attempt,
                issued_at_ms: introduction.issued_at_ms,
                name: &introduction.device_name,
                platform: PHONE_PLATFORM,
            });
            let signature = introduction.key.sign(&statement);
            send(
                &mut channel,
                NativePairingRequest::IntroduceDevice(PhoneOnListIntroduction {
                    attempt: AttemptId::new(attempt),
                    account: introduction.account,
                    device: introduction.device,
                    sign_in: introduction.sign_in,
                    device_name: introduction.device_name,
                    platform: PHONE_PLATFORM.to_owned(),
                    issued_at_ms: introduction.issued_at_ms,
                    signature,
                }),
            )?;
            let status = match receive(&mut channel)? {
                NativePairingReply::Status(status) => status,
                NativePairingReply::IntroductionRefused(cause) => {
                    return Err(NativeClientError::IntroductionRefused(cause))
                }
                _ => return Err(NativeClientError::Phase),
            };
            let NativePairingStatus::Claimed(consent) = &status else {
                return Err(NativeClientError::Phase);
            };
            let public = consent.public();
            if public.attempt() != AttemptId::new(attempt) {
                return Err(NativeClientError::Phase);
            }
            if !class.accepts(public.class()) {
                return Err(NativeClientError::OtherEnrollee);
            }
            pending
                .save_pending(identity.key_material(), &pin, public, None)
                .map_err(NativeClientError::Storage)?;
            check_deadline(&deadline).map_err(physical_error)?;
            Ok(status)
        })
        .await
    }
    /// Retry only after fresh strict-pin status proves the exact original attempt
    /// terminal and not claimed. No externally supplied outcome flag is accepted.
    pub async fn retry<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        original_stream: TcpStream,
        retry_stream: TcpStream,
        code: ManualCode,
        entropy: R,
    ) -> Result<NativeRetryOutcome, NativeClientError> {
        let original_endpoint = client_endpoint(&original_stream)?;
        let retry_endpoint = client_endpoint(&retry_stream)?;
        let endpoints = vec![original_endpoint.clone(), retry_endpoint.clone()];
        let clock = self.clock.clone();
        let class = self.class;
        self.dispatch_owned(endpoints, move |pending| {
            let saved = pending
                .load_pending()
                .map_err(NativeClientError::Storage)?
                .ok_or(NativeClientError::NoPending)?;
            let (key, pin, public) = saved.into_parts();
            let identity = NativeIdentity::restore(key).map_err(NativeClientError::Crypto)?;
            let (stream, deadline) =
                DeadlineStream::new(original_stream, clock.clone(), original_endpoint)
                    .map_err(physical_error)?;
            stream.blocking().map_err(physical_error)?;
            let channel = NativeTransport::connect(stream, &identity, GatewayTrust::Pinned(pin))
                .map_err(NativeClientError::Handshake)?;
            let mut channel = EnrollmentChannel::new(channel);
            begin_enrollment_phase(&deadline).map_err(physical_error)?;
            send(&mut channel, NativePairingRequest::Status(public))?;
            let original = receive_status(&mut channel, public, None)?;
            check_deadline(&deadline).map_err(physical_error)?;
            if !matches!(original, NativePairingStatus::Unclaimed { .. }) {
                return Err(NativeClientError::OriginalNotRetryable);
            }
            drop(channel);
            // No new attempt is generated until the original terminal receipt is read.
            let (stream, deadline) =
                DeadlineStream::new(retry_stream, clock, retry_endpoint).map_err(physical_error)?;
            stream.blocking().map_err(physical_error)?;
            let channel = NativeTransport::connect(stream, &identity, GatewayTrust::Pinned(pin))
                .map_err(NativeClientError::Handshake)?;
            let mut channel = EnrollmentChannel::new(channel);
            begin_enrollment_phase(&deadline).map_err(physical_error)?;
            let mut entropy = entropy;
            let retried = complete_enrollment(
                &mut channel,
                &deadline,
                pending,
                &identity,
                &code,
                &mut entropy,
                Expected {
                    class,
                    original: Some(public),
                },
            )?;
            Ok(NativeRetryOutcome { original, retried })
        })
        .await
    }
    /// Restore the exact seed/pin, from the pending record or the issued
    /// credential that replaced it, and read status on a fresh strict-key
    /// channel. A prior transient disclosure can be supplied to refuse
    /// conflicting retry scope.
    ///
    /// An Active status is saved before it is returned: the credential replaces
    /// the pending record in one publication (design row A10). If that save
    /// fails the pending record stays, and the next status delivers the same
    /// credential again. A credential other than the one already saved is
    /// refused as a storage conflict. A Terminal status for this enrollment, or
    /// an Unclaimed one (this device's attempt failed or was superseded),
    /// removes the device's record, pending or credential, before it is
    /// returned (design rows A14, A16), so the device can enroll again. Only a
    /// Pending attempt keeps it; `retry` reads the original status itself.
    pub async fn status(
        &self,
        stream: TcpStream,
        received: Option<DisclosedConsent>,
    ) -> Result<NativePairingStatus, NativeClientError> {
        self.status_completed(stream, received, || {}, |result| result)
            .await?
    }

    /// Begin and collect composition-owned effects inside the same physical
    /// admission as the pinned status exchange. Rejected admission invokes
    /// neither callback. The completion runs before the worker lease releases.
    pub(crate) async fn status_completed<T: Send + 'static>(
        &self,
        stream: TcpStream,
        received: Option<DisclosedConsent>,
        begin: impl FnOnce() + Send + 'static,
        complete: impl FnOnce(Result<NativePairingStatus, NativeClientError>) -> T + Send + 'static,
    ) -> Result<T, NativeClientError> {
        let endpoint = client_endpoint(&stream)?;
        let (stream, deadline) = DeadlineStream::new(stream, self.clock.clone(), endpoint.clone())
            .map_err(physical_error)?;
        self.dispatch_owned(vec![endpoint], move |pending| {
            begin();
            let result = (|| {
                let saved = match pending.load_pending().map_err(NativeClientError::Storage)? {
                    Some(saved) => saved,
                    None => pending
                        .load_credential()
                        .map_err(NativeClientError::Storage)?
                        .ok_or(NativeClientError::NoPending)?
                        .into_enrollment(),
                };
                status_exchange(stream, &deadline, pending, saved, received.as_ref())
            })();
            Ok(complete(result))
        })
        .await
    }

    #[cfg(all(test, feature = "test-support"))]
    pub(crate) async fn status_joined_completed<T: Send + 'static>(
        &self,
        route: crate::retained::joined_status::JoinedStatusRoute,
        stop: Arc<crate::retained::ReadStop>,
        expires_ms: u64,
        received: Option<DisclosedConsent>,
        begin: impl FnOnce() + Send + 'static,
        complete: impl FnOnce(Result<NativePairingStatus, NativeClientError>) -> T + Send + 'static,
    ) -> Result<T, NativeClientError> {
        self.status_joined_then(
            JoinedStatusPlan {
                route,
                stop,
                expires_ms,
                continuation: None,
            },
            received,
            begin,
            move |result, _, _, _| complete(result),
        )
        .await
    }

    #[cfg(feature = "joined-record-pilot")]
    pub(crate) async fn status_joined_then<T: Send + 'static>(
        &self,
        fixture: JoinedStatusPlan,
        received: Option<DisclosedConsent>,
        begin: impl FnOnce() + Send + 'static,
        complete: impl FnOnce(
                Result<NativePairingStatus, NativeClientError>,
                &dyn ClientPendingStore,
                JoinedEpisode,
                &tokio::runtime::Handle,
            ) -> T
            + Send
            + 'static,
    ) -> Result<T, NativeClientError> {
        let JoinedStatusPlan {
            route,
            stop,
            expires_ms,
            continuation,
        } = fixture;
        let wake = WakeEndpoint::new(route.address());
        let episode = JoinedEpisode::new(self.clock.clone(), stop, expires_ms);
        let reactor = tokio::runtime::Handle::current();
        let mut endpoints = vec![wake.clone()];
        endpoints.extend(continuation);
        self.dispatch_owned(endpoints, move |pending| {
            begin();
            let result = (|| {
                if pending
                    .load_pending()
                    .map_err(NativeClientError::Storage)?
                    .is_some()
                {
                    return Err(NativeClientError::PendingExists);
                }
                let saved = pending
                    .load_credential()
                    .map_err(NativeClientError::Storage)?
                    .ok_or(NativeClientError::NoPending)?
                    .into_enrollment();
                // This route is selected from the exact issued pin, not a
                // suggestion from the relay or another saved connection.
                if saved.gateway_pin() != route.pin() {
                    return Err(NativeClientError::Phase);
                }
                let (stream, deadline, _) = route
                    .join(&episode, wake, &reactor)
                    .map_err(|error| NativeClientError::Io(error.kind()))?;
                status_exchange(stream, &deadline, pending, saved, received.as_ref())
            })();
            Ok(complete(result, pending, episode, &reactor))
        })
        .await
    }

    /// Open discovery on the pinned session. Sends `openDiscovery` and nothing
    /// else of the enrollment exchange: no code, no new credential, no phase change.
    pub async fn open_discovery<T: Send + 'static>(
        &self,
        stream: TcpStream,
        expected: PublicIntent,
        credential: CredentialId,
        exchange: impl FnOnce(&mut EnrollmentChannel<DeadlineStream>) -> Result<T, NativeClientError>
            + Send
            + 'static,
    ) -> Result<T, NativeClientError> {
        let endpoint = client_endpoint(&stream)?;
        let (stream, deadline) = DeadlineStream::new(stream, self.clock.clone(), endpoint.clone())
            .map_err(physical_error)?;
        self.dispatch_owned(vec![endpoint], move |pending| {
            let saved = pending
                .load_credential()
                .map_err(NativeClientError::Storage)?
                .ok_or(NativeClientError::NoPending)?;
            if saved.intent() != expected || saved.credential() != &credential {
                return Err(NativeClientError::Storage(PrivateStateError::Conflict));
            }
            let (key, pin, _) = saved.into_enrollment().into_parts();
            let identity = NativeIdentity::restore(key).map_err(NativeClientError::Crypto)?;
            stream.blocking().map_err(physical_error)?;
            let channel = NativeTransport::connect(stream, &identity, GatewayTrust::Pinned(pin))
                .map_err(NativeClientError::Handshake)?;
            let mut channel = EnrollmentChannel::new(channel);
            begin_enrollment_phase(&deadline).map_err(physical_error)?;
            send(
                &mut channel,
                NativePairingRequest::OpenDiscovery {
                    public: expected,
                    credential,
                },
            )?;
            let result = exchange(&mut channel)?;
            check_deadline(&deadline).map_err(physical_error)?;
            Ok(result)
        })
        .await
    }

    pub(super) async fn dispatch_owned<T: Send + 'static>(
        &self,
        endpoints: Vec<Arc<WakeEndpoint>>,
        work: impl FnOnce(&dyn ClientPendingStore) -> Result<T, NativeClientError> + Send + 'static,
    ) -> Result<T, NativeClientError> {
        let (worker, lease) = {
            // `shutdown` closes the semaphore under this lock, so a permit acquired
            // here is registered before any wake sweep.
            let mut wake = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
            let permit = self
                .capacity
                .clone()
                .try_acquire_owned()
                .map_err(|_| NativeClientError::Busy)?;
            for endpoint in &endpoints {
                wake.register(endpoint);
            }
            let lease = Arc::new(ClientPermit {
                permit: Some(permit),
                drained: self.drained.clone(),
                endpoints,
            });
            let permit = lease.clone();
            let pending = self.pending.clone();
            let worker = tokio::task::spawn_blocking(move || {
                let _permit = permit;
                // The real private owner drops before capacity on success and unwind.
                let store = pending;
                work(store.as_ref())
            });
            (worker, lease)
        };
        let result = worker
            .await
            .map_err(|error| NativeClientError::WorkerFault(worker_fault(error)))?;
        drop(lease);
        result
    }
    /// The wake sweep from the first shutdown, if it has happened. A successful
    /// wake does not mean the worker has finished; `shutdown` reports that.
    pub fn wake_report(&self) -> Option<NativeWakeReport> {
        self.wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .report()
    }
    /// Exclude new operations and wake current sockets without waiting for the
    /// physical worker. Caller composition still awaits `shutdown()` before
    /// replacing private state; this signal does not prove drain.
    pub fn request_shutdown(&self) {
        let mut wake = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
        self.capacity.close();
        wake.close();
    }
    /// Exclude new operations and await actual KSF/IO/private-storage closure drain.
    pub async fn shutdown(&self) {
        self.request_shutdown();
        loop {
            let notified = self.drained.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.capacity.available_permits() == 1 {
                return;
            }
            notified.await;
        }
    }
}
/// The key a new enrollment claims. A device with a pending or issued
/// record does not begin another. A store that refers to a key it does not
/// own names that key; otherwise the key is new.
fn new_enrollment_identity(
    pending: &dyn ClientPendingStore,
    entropy: &mut (impl RngCore + CryptoRng),
) -> Result<NativeIdentity, NativeClientError> {
    if pending
        .load_pending()
        .map_err(NativeClientError::Storage)?
        .is_some()
    {
        return Err(NativeClientError::PendingExists);
    }
    if pending
        .load_credential()
        .map_err(NativeClientError::Storage)?
        .is_some()
    {
        return Err(NativeClientError::Enrolled);
    }
    match pending
        .enrollment_key()
        .map_err(NativeClientError::Storage)?
    {
        Some(key) => NativeIdentity::restore(key),
        None => NativeIdentity::generate(entropy),
    }
    .map_err(NativeClientError::Crypto)
}
pub(super) fn client_endpoint(stream: &TcpStream) -> Result<Arc<WakeEndpoint>, NativeClientError> {
    let target = stream
        .peer_addr()
        .map_err(|error| NativeClientError::Io(error.kind()))?;
    Ok(WakeEndpoint::new(target))
}
struct ClientPermit {
    endpoints: Vec<Arc<WakeEndpoint>>,
    permit: Option<OwnedSemaphorePermit>,
    drained: Arc<Notify>,
}
impl Drop for ClientPermit {
    fn drop(&mut self) {
        self.endpoints.clear();
        drop(self.permit.take());
        self.drained.notify_waiters();
    }
}
/// What an enrollment attempt must find in the gateway's first reply: the
/// class this client enrolls as and, on a retry, the original enrollment.
struct Expected {
    class: ConsentClass,
    original: Option<PublicIntent>,
}
fn status_exchange<S: NativeSocket>(
    stream: DeadlineStream<S>,
    deadline: &NativeDeadline,
    pending: &dyn ClientPendingStore,
    saved: PendingEnrollment,
    received: Option<&DisclosedConsent>,
) -> Result<NativePairingStatus, NativeClientError> {
    let (key, pin, public) = saved.into_parts();
    let identity = NativeIdentity::restore(key).map_err(NativeClientError::Crypto)?;
    stream.blocking().map_err(physical_error)?;
    let channel = NativeTransport::connect(stream, &identity, GatewayTrust::Pinned(pin))
        .map_err(NativeClientError::Handshake)?;
    let mut channel = EnrollmentChannel::new(channel);
    begin_enrollment_phase(deadline).map_err(physical_error)?;
    send(&mut channel, NativePairingRequest::Status(public))?;
    let status = receive_status(&mut channel, public, received)?;
    check_deadline(deadline).map_err(physical_error)?;
    match &status {
        NativePairingStatus::Active {
            credential,
            receiver,
            tunnel_secret,
            ..
        } => {
            pending
                .save_credential(credential, receiver, public)
                .map_err(NativeClientError::Storage)?;
            pending
                .save_tunnel_secret(tunnel_secret.expose())
                .map_err(NativeClientError::Storage)?;
        }
        // Authenticated end of this enrollment: the record goes, and
        // the returned status is the trusted end signal (row A14).
        // This device's attempt is no longer pending (failed or
        // superseded): it can never claim, so the person enters a code
        // again and enroll reserves a new attempt (row A16).
        NativePairingStatus::Terminal { .. } | NativePairingStatus::Unclaimed { .. } => pending
            .end_enrollment(public)
            .map_err(NativeClientError::Storage)?,
        NativePairingStatus::Pending(_)
        | NativePairingStatus::Claimed(_)
        | NativePairingStatus::Approved(_)
        | NativePairingStatus::Staging(_) => {}
    }
    Ok(status)
}

fn complete_enrollment<R: RngCore + CryptoRng>(
    channel: &mut EnrollmentChannel<DeadlineStream>,
    deadline: &NativeDeadline,
    pending: &dyn ClientPendingStore,
    identity: &NativeIdentity,
    code: &ManualCode,
    entropy: &mut R,
    expected: Expected,
) -> Result<NativePairingStatus, NativeClientError> {
    let Expected {
        class,
        original: expected,
    } = expected;
    let mut attempt = [0; 16];
    entropy
        .try_fill_bytes(&mut attempt)
        .map_err(|_| NativeClientError::Entropy)?;
    send(
        channel,
        NativePairingRequest::Hello(AttemptId::new(attempt)),
    )?;
    let NativePairingReply::Hello(public) = receive(channel)? else {
        return Err(NativeClientError::Phase);
    };
    if public.attempt() != AttemptId::new(attempt) {
        return Err(NativeClientError::Phase);
    }
    if !class.accepts(public.class()) {
        return Err(NativeClientError::OtherEnrollee);
    }
    if expected.is_some_and(|original: PublicIntent| {
        original.attempt() == AttemptId::new(attempt)
            || original.with_attempt(AttemptId::new(attempt)) != public
    }) {
        return Err(NativeClientError::Phase);
    }
    let (state, request) =
        ClientAttempt::start(entropy, code).map_err(NativeClientError::Crypto)?;
    send(channel, NativePairingRequest::Begin { public, request })?;
    let NativePairingReply::Challenge {
        public: received,
        response,
    } = receive(channel)?
    else {
        return Err(NativeClientError::Phase);
    };
    if received != public {
        return Err(NativeClientError::Phase);
    }
    check_deadline(deadline).map_err(physical_error)?;
    let context = channel
        .transport()
        .pairing_context(public)
        .map_err(NativeClientError::Crypto)?;
    let mut pending_error = None;
    let message = state.finish(entropy, code, &response, &context, |authenticated| {
        check_deadline(deadline).map_err(|error| {
            pending_error = Some(physical_error(error));
            PairingCryptoError::PendingStorage
        })?;
        pending
            .save_pending(
                identity.key_material(),
                &authenticated.gateway_spki(),
                public,
                expected,
            )
            .map_err(|error| {
                pending_error = Some(NativeClientError::Storage(error));
                PairingCryptoError::PendingStorage
            })
    });
    let message =
        message.map_err(|error| pending_error.unwrap_or(NativeClientError::Crypto(error)))?;
    // Saving may be slow; expiry after durable save sends no KE3 and keeps recovery state.
    check_deadline(deadline).map_err(physical_error)?;
    send(channel, NativePairingRequest::Confirm { public, message })?;
    let status = receive_status(channel, public, None)?;
    check_deadline(deadline).map_err(physical_error)?;
    Ok(status)
}

pub(super) fn physical_error(error: DeadlineError) -> NativeClientError {
    match error {
        DeadlineError::Io(kind) => NativeClientError::Io(kind),
        DeadlineError::Phase => NativeClientError::Phase,
    }
}
pub(super) fn send<S: Read + Write>(
    channel: &mut EnrollmentChannel<S>,
    request: NativePairingRequest,
) -> Result<(), NativeClientError> {
    let bytes = wire::encode_request(&request).map_err(NativeClientError::Wire)?;
    // `DeadlineStream` retries elapsed waits itself, so every error here is final.
    channel.send_envelope(&bytes).map_err(frame_error)
}
pub(super) fn receive<S: Read + Write>(
    channel: &mut EnrollmentChannel<S>,
) -> Result<NativePairingReply, NativeClientError> {
    let bytes = channel.receive_envelope().map_err(frame_error)?;
    match wire::decode_reply(&bytes).map_err(NativeClientError::Wire)? {
        NativePairingReply::Refused => Err(NativeClientError::Refused),
        reply => Ok(reply),
    }
}
fn receive_status<S: Read + Write>(
    channel: &mut EnrollmentChannel<S>,
    public: PublicIntent,
    received: Option<&DisclosedConsent>,
) -> Result<NativePairingStatus, NativeClientError> {
    let NativePairingReply::Status(status) = receive(channel)? else {
        return Err(NativeClientError::Phase);
    };
    status
        .correlate(public, received)
        .map_err(NativeClientError::Wire)?;
    Ok(status)
}

fn frame_error(error: NativeFrameError) -> NativeClientError {
    match error {
        NativeFrameError::Io(kind) => NativeClientError::Io(kind),
        NativeFrameError::Wire(error) => NativeClientError::Wire(error),
    }
}

#[cfg(test)]
#[path = "../../tests/pairing/completion.rs"]
mod completion_tests;
#[cfg(test)]
#[path = "../../tests/pairing/introduce.rs"]
mod introduce_tests;
