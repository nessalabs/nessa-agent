use super::{
    protected::{ProtectedConnection, ProtectedSessions},
    BeginPairing, GatewayPairing, PairingRuntimeError,
};
use nessa_auth_pairing::{
    adapters::pairing::CryptoRng, adapters::pairing::NativeTransport,
    adapters::pairing::PairingCryptoError, adapters::pairing::RngCore,
    application::pairing::DeviceConnectionProof, application::pairing::PairingStoreError,
    application::pairing::PairingWorkerFault, domain::pairing::AttemptFailure,
    domain::pairing::PublicIntent,
};
use nessa_peer_gateways::application::{
    encode_discovery_refusal, DiscoveryPipe, DiscoveryRefusal, GrantorDiscovery,
};
use nessa_protocol::clock::Clock;
use nessa_protocol::pairing::socket::{
    begin_enrollment_phase, check_deadline, worker_fault, DeadlineError, DeadlineStream,
    LiveRecordDeadline, NativeDeadline, NativeWakeReport, WakeEndpoint, WakeEndpoints,
    NATIVE_CONNECTION_CAPACITY,
};
use nessa_protocol::pairing::wire::PhoneOnListIntroduction;
use nessa_protocol::pairing::{
    wire::{self, NativePairingRequest, NativeWireError, RecordCarrierOpen},
    DevicePairingStatus, EnrollmentChannel, NativeFrameError,
};
use std::{
    io::{ErrorKind, Read, Result as IoResult, Write},
    net::TcpStream,
    sync::{Arc, Mutex, PoisonError},
};
use tokio::{
    runtime::Handle,
    sync::{Notify, OwnedSemaphorePermit, Semaphore},
    task::JoinHandle,
};

const PRODUCT_SESSION_CAPACITY: usize = NATIVE_CONNECTION_CAPACITY;
const GUEST_SESSION_CAPACITY: usize = NATIVE_CONNECTION_CAPACITY;
pub const RELAY_CAPACITY: usize = 4;
pub const TUNNEL_CAPACITY: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeConnectionFailure {
    Capacity,
    Crypto(PairingCryptoError),
    Wire(NativeWireError),
    Phase,
    Io(ErrorKind),
    Runtime(PairingRuntimeError),
    WorkerFault(PairingWorkerFault),
    ClaimReply(NativeFrameError),
    ProductUnavailable,
    ProductCapacity,
    ProductUnregistered,
    ProductUnverifiable,
    GuestsNotServed,
    GuestCapacity,
    TunnelUnregistered,
    TunnelUnverifiable,
    TunnelLocalOnly,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeConnectionError {
    pub failure: NativeConnectionFailure,
    pub settlement: Option<PairingStoreError>,
}
impl From<NativeConnectionFailure> for NativeConnectionError {
    fn from(failure: NativeConnectionFailure) -> Self {
        Self {
            failure,
            settlement: None,
        }
    }
}
impl From<DeadlineError> for NativeConnectionError {
    fn from(error: DeadlineError) -> Self {
        match error {
            DeadlineError::Io(kind) => NativeConnectionFailure::Io(kind),
            DeadlineError::Phase => NativeConnectionFailure::Phase,
        }
        .into()
    }
}

pub struct NativeEnrollmentConnections {
    record_carrier: Option<Arc<dyn RecordCarrier>>,
    gateway: Arc<GatewayPairing>,
    clock: Arc<dyn Clock>,
    capacity: Arc<Semaphore>,
    drained: Arc<Notify>,
    wake: Arc<Mutex<WakeEndpoints>>,
    product: Pool,
    guest: Pool,
    sessions: Option<Arc<dyn ProtectedSessions>>,
    relay: Pool,
    tunnel: Pool,
    discovery: Option<Arc<dyn GrantorDiscovery>>,
}

enum Source {
    Direct,
    Relay(RelayPermit),
    Tunnel(TunnelPermit),
}

#[derive(Clone)]
struct Pool {
    capacity: Arc<Semaphore>,
    wake: Arc<Mutex<WakeEndpoints>>,
    size: usize,
}

impl Pool {
    fn new(size: usize) -> Self {
        Self {
            capacity: Arc::new(Semaphore::new(size)),
            wake: Arc::new(Mutex::new(WakeEndpoints::new())),
            size,
        }
    }

    fn close(&self) {
        let mut wake = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
        self.capacity.close();
        wake.close();
    }

    fn report(&self) -> Option<NativeWakeReport> {
        self.wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .report()
    }

    fn drained(&self) -> bool {
        self.capacity.available_permits() == self.size
    }
}
impl NativeEnrollmentConnections {
    pub fn new(gateway: Arc<GatewayPairing>, clock: Arc<dyn Clock>) -> Self {
        Self {
            gateway,
            clock,
            capacity: Arc::new(Semaphore::new(NATIVE_CONNECTION_CAPACITY)),
            drained: Arc::new(Notify::new()),
            wake: Arc::new(Mutex::new(WakeEndpoints::new())),
            product: Pool::new(PRODUCT_SESSION_CAPACITY),
            guest: Pool::new(GUEST_SESSION_CAPACITY),
            sessions: None,
            relay: Pool::new(RELAY_CAPACITY),
            tunnel: Pool::new(TUNNEL_CAPACITY),
            discovery: None,
            record_carrier: None,
        }
    }
    pub fn with_record_carrier(mut self, carrier: Arc<dyn RecordCarrier>) -> Self {
        self.record_carrier = Some(carrier);
        self
    }

    pub fn with_discovery(mut self, discovery: Arc<dyn GrantorDiscovery>) -> Self {
        self.discovery = Some(discovery);
        self
    }
    pub fn with_protected_sessions(mut self, sessions: Arc<dyn ProtectedSessions>) -> Self {
        self.sessions = Some(sessions);
        self
    }
    pub async fn serve<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        stream: TcpStream,
        entropy: R,
    ) -> Result<(), NativeConnectionError> {
        self.start(stream, entropy)?.wait().await
    }
    pub fn relay_permit(&self) -> Option<RelayPermit> {
        let permit = self.relay.capacity.clone().try_acquire_owned().ok()?;
        Some(RelayPermit {
            permit: Some(permit),
            drained: self.drained.clone(),
        })
    }
    pub fn tunnel_permit(&self) -> Option<TunnelPermit> {
        let permit = self.tunnel.capacity.clone().try_acquire_owned().ok()?;
        Some(TunnelPermit(RelayPermit {
            permit: Some(permit),
            drained: self.drained.clone(),
        }))
    }
    pub(super) fn start<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        stream: TcpStream,
        entropy: R,
    ) -> Result<NativeConnectionTask, NativeConnectionError> {
        self.start_from(stream, entropy, Source::Direct)
    }
    pub(super) fn start_relayed<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        stream: TcpStream,
        permit: RelayPermit,
        entropy: R,
    ) -> Result<NativeConnectionTask, NativeConnectionError> {
        self.start_from(stream, entropy, Source::Relay(permit))
    }
    pub(super) fn start_tunneled<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        stream: TcpStream,
        permit: TunnelPermit,
        entropy: R,
    ) -> Result<NativeConnectionTask, NativeConnectionError> {
        self.start_from(stream, entropy, Source::Tunnel(permit))
    }
    fn start_from<R: RngCore + CryptoRng + Send + 'static>(
        &self,
        stream: TcpStream,
        entropy: R,
        source: Source,
    ) -> Result<NativeConnectionTask, NativeConnectionError> {
        let endpoint = WakeEndpoint::new(
            stream
                .peer_addr()
                .map_err(|error| NativeConnectionFailure::Io(error.kind()))?,
        );
        let (stream, deadline) = DeadlineStream::new(stream, self.clock.clone(), endpoint.clone())?;
        let connections = match source {
            Source::Direct => self.wake.clone(),
            Source::Relay(_) => self.relay.wake.clone(),
            Source::Tunnel(_) => self.tunnel.wake.clone(),
        };
        let mut wake = connections.lock().unwrap_or_else(PoisonError::into_inner);
        let capacity = match &source {
            Source::Direct => &self.capacity,
            Source::Relay(_) => &self.relay.capacity,
            Source::Tunnel(_) => &self.tunnel.capacity,
        };
        if capacity.is_closed() {
            return Err(NativeConnectionFailure::Capacity.into());
        }
        let tunneled = matches!(source, Source::Tunnel(_));
        let permit = match source {
            Source::Direct => self.capacity.clone().try_acquire_owned().ok(),
            Source::Relay(mut relayed) | Source::Tunnel(TunnelPermit(mut relayed)) => {
                relayed.permit.take()
            }
        }
        .ok_or(NativeConnectionError::from(
            NativeConnectionFailure::Capacity,
        ))?;
        wake.register(&endpoint);
        let lease = Arc::new(ConnectionPermit {
            permit: Mutex::new(Some(permit)),
            drained: self.drained.clone(),
            endpoint: Some(endpoint),
        });
        let permit = lease.clone();
        let gateway = self.gateway.clone();
        let handle = Handle::current();
        let admission = |pool: &Pool| Admission {
            capacity: pool.capacity.clone(),
            wake: pool.wake.clone(),
            connections: connections.clone(),
            endpoint: endpoint_of(&lease),
            drained: self.drained.clone(),
        };
        let admissions = Admissions {
            product: self.sessions.as_ref().map(|sessions| ProductAdmission {
                sessions: sessions.clone(),
                pool: admission(&self.product),
            }),
            guest: self.sessions.as_ref().map(|sessions| ProductAdmission {
                sessions: sessions.clone(),
                pool: admission(&self.guest),
            }),
            discovery: self.discovery.clone(),
            record_carrier: self.record_carrier.clone(),
        };
        let worker = nessa_telemetry::blocking(move || {
            let _permit = permit;
            let runtime = gateway;
            serve_exchange(
                &runtime,
                &handle,
                stream,
                deadline,
                entropy,
                admissions,
                (tunneled, &_permit),
            )
        });
        drop(wake);
        Ok(NativeConnectionTask {
            worker,
            lease,
            sessions: self.sessions.clone(),
        })
    }
    pub(crate) fn close(&self) {
        let mut wake = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
        self.capacity.close();
        wake.close();
        drop(wake);
        self.product.close();
        self.guest.close();
        self.relay.close();
        self.tunnel.close();
    }
    pub fn wake_report(&self) -> Option<NativeWakeReport> {
        self.wake
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .report()
    }
    pub fn product_wake_report(&self) -> Option<NativeWakeReport> {
        self.product.report()
    }
    pub async fn shutdown(&self) {
        self.close();
        loop {
            let notified = self.drained.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.capacity.available_permits() == NATIVE_CONNECTION_CAPACITY
                && self.product.drained()
                && self.guest.drained()
                && self.relay.drained()
                && self.tunnel.drained()
            {
                return;
            }
            notified.await;
        }
    }
}
pub(super) struct NativeConnectionTask {
    worker: JoinHandle<Result<Served, NativeConnectionError>>,
    lease: Arc<ConnectionPermit>,
    sessions: Option<Arc<dyn ProtectedSessions>>,
}
impl NativeConnectionTask {
    pub(super) async fn complete(self) -> NativeConnectionCompletion {
        let mut lease = Some(self.lease);
        let outcome = self
            .worker
            .await
            .map_err(|error| {
                NativeConnectionError::from(NativeConnectionFailure::WorkerFault(worker_fault(
                    error,
                )))
            })
            .and_then(|result| result);
        let outcome = match outcome {
            Ok(Served::Enrollment) => Ok(()),
            Ok(Served::Product(channel, product)) => match self.sessions {
                Some(sessions) => {
                    drop(lease.take());
                    let served = match ProtectedConnection::open(channel.into_transport()) {
                        Ok(connection) => {
                            sessions.serve(connection).await;
                            Ok(())
                        }
                        Err(error) => Err(NativeConnectionFailure::Io(error.kind()).into()),
                    };
                    drop(product);
                    served
                }
                None => Err(NativeConnectionFailure::ProductUnavailable.into()),
            },
            Err(error) => Err(error),
        };
        NativeConnectionCompletion { outcome, lease }
    }
    async fn wait(self) -> Result<(), NativeConnectionError> {
        self.complete().await.into_result()
    }
}
pub(super) struct NativeConnectionCompletion {
    outcome: Result<(), NativeConnectionError>,
    lease: Option<Arc<ConnectionPermit>>,
}
impl NativeConnectionCompletion {
    pub(super) fn into_result(self) -> Result<(), NativeConnectionError> {
        drop(self.lease);
        self.outcome
    }
}
struct ConnectionPermit {
    endpoint: Option<Arc<WakeEndpoint>>,
    permit: Mutex<Option<OwnedSemaphorePermit>>,
    drained: Arc<Notify>,
}
impl ConnectionPermit {
    fn release_capacity(&self) {
        let permit = self
            .permit
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(permit) = permit {
            drop(permit);
            self.drained.notify_waiters();
        }
    }
}
impl Drop for ConnectionPermit {
    fn drop(&mut self) {
        drop(self.endpoint.take());
        self.release_capacity();
    }
}
fn endpoint_of(lease: &ConnectionPermit) -> Arc<WakeEndpoint> {
    lease
        .endpoint
        .clone()
        .expect("a live connection permit holds its endpoint")
}
pub struct RelayPermit {
    permit: Option<OwnedSemaphorePermit>,
    drained: Arc<Notify>,
}
impl Drop for RelayPermit {
    fn drop(&mut self) {
        drop(self.permit.take());
        self.drained.notify_waiters();
    }
}
impl std::fmt::Debug for RelayPermit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RelayPermit")
    }
}
pub struct TunnelPermit(RelayPermit);
impl std::fmt::Debug for TunnelPermit {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("TunnelPermit")
    }
}
struct Admissions {
    record_carrier: Option<Arc<dyn RecordCarrier>>,
    product: Option<ProductAdmission>,
    guest: Option<ProductAdmission>,
    discovery: Option<Arc<dyn GrantorDiscovery>>,
}
impl Admissions {
    fn admit_tunneled(&self, proof: &DeviceConnectionProof) -> Result<(), NativeConnectionError> {
        let mut unverifiable = false;
        if let Some(product) = &self.product {
            match product.sessions.admits(proof) {
                Ok(true) => return Ok(()),
                Ok(false) => {}
                Err(_) => unverifiable = true,
            }
        }
        Err(if unverifiable {
            NativeConnectionFailure::TunnelUnverifiable
        } else {
            NativeConnectionFailure::TunnelUnregistered
        }
        .into())
    }
}
struct ProductAdmission {
    sessions: Arc<dyn ProtectedSessions>,
    pool: Admission,
}
struct Admission {
    capacity: Arc<Semaphore>,
    wake: Arc<Mutex<WakeEndpoints>>,
    connections: Arc<Mutex<WakeEndpoints>>,
    endpoint: Arc<WakeEndpoint>,
    drained: Arc<Notify>,
}
impl Admission {
    fn admit(&self, full: NativeConnectionFailure) -> Result<PoolPermit, NativeConnectionError> {
        let mut wake = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
        let permit = self
            .capacity
            .clone()
            .try_acquire_owned()
            .map_err(|_| NativeConnectionError::from(full))?;
        wake.register(&self.endpoint);
        drop(wake);
        self.connections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.endpoint);
        Ok(PoolPermit {
            endpoint: self.endpoint.clone(),
            wake: self.wake.clone(),
            permit: Some(permit),
            drained: self.drained.clone(),
        })
    }
}
pub(super) struct PoolPermit {
    endpoint: Arc<WakeEndpoint>,
    wake: Arc<Mutex<WakeEndpoints>>,
    permit: Option<OwnedSemaphorePermit>,
    drained: Arc<Notify>,
}
impl Drop for PoolPermit {
    fn drop(&mut self) {
        let mut wake = self.wake.lock().unwrap_or_else(PoisonError::into_inner);
        wake.remove(&self.endpoint);
        drop(self.permit.take());
        drop(wake);
        self.drained.notify_waiters();
    }
}

pub(super) enum Served {
    Enrollment,
    Product(Box<EnrollmentChannel<DeadlineStream>>, PoolPermit),
}
pub trait RecordCarrier: Send + Sync {
    fn serve(
        &self,
        runtime: &Handle,
        selection: PendingRecordCarrier<'_>,
        opening: RecordCarrierOpen,
    ) -> Result<(), NativeConnectionError>;
}

pub struct PendingRecordCarrier<'a> {
    channel: EnrollmentChannel<DeadlineStream>,
    ingress: &'a ConnectionPermit,
    product: &'a Admission,
}

impl PendingRecordCarrier<'_> {
    pub fn device_proof(&self) -> &DeviceConnectionProof {
        self.channel.transport().device_proof()
    }

    pub fn refuse(mut self) -> Result<(), NativeConnectionError> {
        write_reply(&mut self.channel, wire::encode_refused())
    }

    pub fn accept(mut self) -> Result<SelectedRecordCarrier, NativeConnectionError> {
        let permit = match self.product.admit(NativeConnectionFailure::ProductCapacity) {
            Ok(permit) => permit,
            Err(error) => {
                write_reply(&mut self.channel, wire::encode_refused()).ok();
                return Err(error);
            }
        };
        let mut owned = PoolOwned {
            io: self.channel,
            permit,
        };
        self.ingress.release_capacity();
        write_reply(&mut owned.io, wire::encode_record_carrier_accepted())?;
        let PoolOwned { io, permit } = owned;
        Ok(SelectedRecordCarrier(PoolOwned {
            io: io.into_transport(),
            permit,
        }))
    }

    pub fn accept_live(
        self,
    ) -> Result<(SelectedRecordCarrier, LiveRecordDeadline), NativeConnectionError> {
        let mut selected = self.accept()?;
        let deadline = selected.0.io.stream_mut().begin_live_record_phase()?;
        Ok((selected, deadline))
    }
}

struct PoolOwned<T> {
    io: T,
    permit: PoolPermit,
}

pub struct SelectedRecordCarrier(PoolOwned<NativeTransport<DeadlineStream>>);

impl Read for SelectedRecordCarrier {
    fn read(&mut self, bytes: &mut [u8]) -> IoResult<usize> {
        self.0.io.read(bytes)
    }
}

impl Write for SelectedRecordCarrier {
    fn write(&mut self, bytes: &[u8]) -> IoResult<usize> {
        self.0.io.write(bytes)
    }

    fn flush(&mut self) -> IoResult<()> {
        self.0.io.flush()
    }
}

fn serve_exchange<R: RngCore + CryptoRng>(
    gateway: &GatewayPairing,
    handle: &Handle,
    stream: DeadlineStream,
    deadline: Arc<NativeDeadline>,
    mut entropy: R,
    admissions: Admissions,
    (tunneled, ingress): (bool, &ConnectionPermit),
) -> Result<Served, NativeConnectionError> {
    stream.blocking()?;
    let channel = NativeTransport::accept(stream, gateway.identity())
        .map_err(|error| NativeConnectionError::from(NativeConnectionFailure::Crypto(error)))?;
    if tunneled {
        admissions.admit_tunneled(channel.device_proof())?;
    }
    let mut channel = EnrollmentChannel::new(channel);
    let first = begin_enrollment_phase(&deadline)
        .map_err(NativeConnectionError::from)
        .and_then(|()| read_request(&mut channel));
    let result = match first {
        Ok(NativePairingRequest::OpenRecordCarrierV1(opening)) if !tunneled => {
            if let (Some(carrier), Some(product)) =
                (&admissions.record_carrier, &admissions.product)
            {
                check_deadline(&deadline)?;
                let selection = PendingRecordCarrier {
                    channel,
                    ingress,
                    product: &product.pool,
                };
                return carrier
                    .serve(handle, selection, opening)
                    .map(|()| Served::Enrollment);
            }
            Err(NativeConnectionFailure::Phase.into())
        }
        other => other.and_then(|first| {
            check_deadline(&deadline)?;
            exchange(
                gateway,
                handle,
                &mut channel,
                &deadline,
                &mut entropy,
                &admissions,
                (tunneled, first),
            )
        }),
    };
    match result {
        Ok(Exchanged::ProductSelected(permit)) => Ok(Served::Product(Box::new(channel), permit)),
        Ok(Exchanged::Finished) => Ok(Served::Enrollment),
        Err(error) => Err(refuse_failed_exchange(&mut channel, error)),
    }
}

fn refuse_failed_exchange(
    channel: &mut EnrollmentChannel<DeadlineStream>,
    error: NativeConnectionError,
) -> NativeConnectionError {
    if answers_with_refusal(error.failure) {
        write_reply(channel, wire::encode_refused()).ok();
    }
    error
}
fn answers_with_refusal(failure: NativeConnectionFailure) -> bool {
    match failure {
        NativeConnectionFailure::Runtime(_)
        | NativeConnectionFailure::Phase
        | NativeConnectionFailure::Wire(_)
        | NativeConnectionFailure::ProductUnavailable
        | NativeConnectionFailure::ProductCapacity
        | NativeConnectionFailure::ProductUnregistered
        | NativeConnectionFailure::ProductUnverifiable
        | NativeConnectionFailure::GuestsNotServed
        | NativeConnectionFailure::GuestCapacity => true,
        NativeConnectionFailure::Capacity
        | NativeConnectionFailure::Crypto(_)
        | NativeConnectionFailure::Io(_)
        | NativeConnectionFailure::WorkerFault(_)
        | NativeConnectionFailure::ClaimReply(_)
        | NativeConnectionFailure::TunnelUnregistered
        | NativeConnectionFailure::TunnelUnverifiable
        | NativeConnectionFailure::TunnelLocalOnly => false,
    }
}
enum Exchanged {
    Finished,
    ProductSelected(PoolPermit),
}
fn answer_introduction<R: RngCore + CryptoRng>(
    gateway: &GatewayPairing,
    handle: &Handle,
    channel: &mut EnrollmentChannel<DeadlineStream>,
    deadline: &NativeDeadline,
    entropy: &mut R,
    introduction: &PhoneOnListIntroduction,
) -> Result<(), NativeConnectionError> {
    let answered = handle.block_on(gateway.introduce(channel.transport(), introduction, entropy));
    let reply = match answered {
        Ok((public, status)) => wire::encode_status(public, &status),
        Err(cause) => wire::encode_introduction_refused(cause),
    };
    check_deadline(deadline)?;
    write_reply(channel, reply)
}

fn exchange<R: RngCore + CryptoRng>(
    gateway: &GatewayPairing,
    handle: &Handle,
    channel: &mut EnrollmentChannel<DeadlineStream>,
    deadline: &NativeDeadline,
    entropy: &mut R,
    admissions: &Admissions,
    (tunneled, first): (bool, NativePairingRequest),
) -> Result<Exchanged, NativeConnectionError> {
    if tunneled && !matches!(first, NativePairingRequest::OpenProduct) {
        return Err(NativeConnectionFailure::TunnelLocalOnly.into());
    }
    let public = match first {
        NativePairingRequest::RecoverOwnerPhone { request_id, digest } => {
            let (public, status) = gateway
                .recover_owner_phone(channel.transport(), request_id, &digest)
                .map_err(|error| {
                    NativeConnectionError::from(NativeConnectionFailure::Runtime(error))
                })?;
            check_deadline(deadline)?;
            return write_reply(
                channel,
                wire::encode_owner_phone_recovery(request_id, digest, public, &status),
            )
            .map(|()| Exchanged::Finished);
        }
        NativePairingRequest::OpenProduct => {
            let product = admissions
                .product
                .as_ref()
                .ok_or(NativeConnectionFailure::ProductUnavailable)?;
            match product.sessions.admits(channel.transport().device_proof()) {
                Ok(true) => {}
                Ok(false) => return Err(NativeConnectionFailure::ProductUnregistered.into()),
                Err(_) => return Err(NativeConnectionFailure::ProductUnverifiable.into()),
            }
            return product
                .pool
                .admit(NativeConnectionFailure::ProductCapacity)
                .map(Exchanged::ProductSelected);
        }
        NativePairingRequest::OpenGuest => {
            let guest = admissions
                .guest
                .as_ref()
                .ok_or(NativeConnectionFailure::ProductUnavailable)?;
            match guest.sessions.admits_guest() {
                Ok(true) => {}
                Ok(false) | Err(_) => return Err(NativeConnectionFailure::GuestsNotServed.into()),
            }
            return guest
                .pool
                .admit(NativeConnectionFailure::GuestCapacity)
                .map(Exchanged::ProductSelected);
        }
        NativePairingRequest::OpenDiscovery { public, credential } => {
            let Some(discovery) = admissions.discovery.as_ref() else {
                channel
                    .send_envelope(&encode_discovery_refusal(DiscoveryRefusal::Unavailable))
                    .map_err(frame_error)?;
                return Ok(Exchanged::Finished);
            };
            let peer = channel.transport().device_proof().key();
            let served = {
                let mut pipe = ChannelPipe { channel };
                discovery.serve(peer, public, &credential, &mut pipe)
            };
            return match served {
                Ok(()) => Ok(Exchanged::Finished),
                Err(reason) => {
                    channel
                        .send_envelope(&encode_discovery_refusal(reason))
                        .map_err(frame_error)?;
                    Ok(Exchanged::Finished)
                }
            };
        }
        NativePairingRequest::Status(public) => {
            return send_status(gateway, handle, channel, public).map(|()| Exchanged::Finished);
        }
        NativePairingRequest::IntroduceDevice(introduction) => {
            return answer_introduction(gateway, handle, channel, deadline, entropy, &introduction)
                .map(|()| Exchanged::Finished);
        }
        NativePairingRequest::Hello(attempt) => {
            handle.block_on(gateway.hello(attempt)).map_err(|error| {
                NativeConnectionError::from(NativeConnectionFailure::Runtime(error))
            })?
        }
        _ => return Err(NativeConnectionFailure::Phase.into()),
    };
    write_reply(channel, wire::encode_hello(public))?;
    let NativePairingRequest::Begin {
        public: received,
        request,
    } = read_request(channel)?
    else {
        return Err(NativeConnectionFailure::Phase.into());
    };
    check_deadline(deadline)?;
    if received != public {
        return Err(NativeConnectionFailure::Phase.into());
    }
    let handshake = match handle
        .block_on(gateway.begin(channel.transport(), public, &request, entropy))
        .map_err(|error| NativeConnectionError::from(NativeConnectionFailure::Runtime(error)))?
    {
        BeginPairing::Existing(status) => {
            return write_reply(channel, wire::encode_status(public, &status))
                .map(|()| Exchanged::Finished);
        }
        BeginPairing::Admitted(handshake) => handshake,
    };
    let confirmation: Result<Vec<u8>, NativeConnectionError> = (|| {
        write_reply(
            channel,
            wire::encode_challenge(public, handshake.response()),
        )?;
        check_deadline(deadline)?;
        let request = read_request(channel)?;
        admit_confirmation(deadline, public, request)
    })();
    let message = match confirmation {
        Ok(message) => message,
        Err(mut error) => {
            let cause = match error.failure {
                NativeConnectionFailure::Io(ErrorKind::TimedOut) => {
                    AttemptFailure::HandshakeDeadline
                }
                NativeConnectionFailure::Io(_) => AttemptFailure::ConnectionClosed,
                _ => AttemptFailure::InvalidProof,
            };
            error.settlement = gateway
                .end_attempt(channel.transport(), public, cause)
                .err();
            return Err(error);
        }
    };
    let record = handle
        .block_on(gateway.finish(channel.transport(), *handshake, &message))
        .map_err(|error| NativeConnectionError::from(NativeConnectionFailure::Runtime(error)))?;
    let status = DevicePairingStatus::Claimed(Box::new(record));
    let bytes = wire::encode_status(public, &status).map_err(|error| {
        NativeConnectionError::from(NativeConnectionFailure::ClaimReply(NativeFrameError::Wire(
            error,
        )))
    })?;
    write_reply(channel, Ok(bytes))
        .map(|()| Exchanged::Finished)
        .map_err(|error| match error.failure {
            NativeConnectionFailure::Io(kind) => {
                NativeConnectionFailure::ClaimReply(NativeFrameError::Io(kind)).into()
            }
            NativeConnectionFailure::Wire(wire) => {
                NativeConnectionFailure::ClaimReply(NativeFrameError::Wire(wire)).into()
            }
            _ => error,
        })
}
fn admit_confirmation(
    deadline: &NativeDeadline,
    public: PublicIntent,
    request: NativePairingRequest,
) -> Result<Vec<u8>, NativeConnectionError> {
    check_deadline(deadline)?;
    match request {
        NativePairingRequest::Confirm {
            public: received,
            message,
        } if received == public => Ok(message),
        _ => Err(NativeConnectionFailure::Phase.into()),
    }
}
struct ChannelPipe<'a, S: Read + Write> {
    channel: &'a mut EnrollmentChannel<S>,
}

impl<S: Read + Write> DiscoveryPipe for ChannelPipe<'_, S> {
    fn send_frame(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.channel
            .send_envelope(bytes)
            .map_err(discovery_frame_error)
    }
    fn recv_frame(&mut self) -> std::io::Result<Vec<u8>> {
        self.channel
            .receive_envelope()
            .map_err(discovery_frame_error)
    }
}

fn discovery_frame_error(error: NativeFrameError) -> std::io::Error {
    let kind = match error {
        NativeFrameError::Io(kind) => kind,
        NativeFrameError::Wire(_) => std::io::ErrorKind::InvalidData,
    };
    std::io::Error::new(kind, "discovery frame")
}

fn read_request<S: Read + Write>(
    channel: &mut EnrollmentChannel<S>,
) -> Result<NativePairingRequest, NativeConnectionError> {
    let bytes = channel.receive_envelope().map_err(frame_error)?;
    wire::decode_request(&bytes).map_err(|error| NativeConnectionFailure::Wire(error).into())
}
fn write_reply<S: Read + Write>(
    channel: &mut EnrollmentChannel<S>,
    bytes: Result<Vec<u8>, NativeWireError>,
) -> Result<(), NativeConnectionError> {
    let bytes =
        bytes.map_err(|error| NativeConnectionError::from(NativeConnectionFailure::Wire(error)))?;
    channel.send_envelope(&bytes).map_err(frame_error)
}
fn send_status<S: Read + Write>(
    gateway: &GatewayPairing,
    handle: &Handle,
    channel: &mut EnrollmentChannel<S>,
    public: PublicIntent,
) -> Result<(), NativeConnectionError> {
    let status = handle
        .block_on(gateway.status(channel.transport(), public))
        .map_err(|error| NativeConnectionError::from(NativeConnectionFailure::Runtime(error)))?;
    write_reply(channel, wire::encode_status(public, &status))
}

fn frame_error(error: NativeFrameError) -> NativeConnectionError {
    match error {
        NativeFrameError::Io(kind) => NativeConnectionFailure::Io(kind),
        NativeFrameError::Wire(error) => NativeConnectionFailure::Wire(error),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::{
        endpoint_of, Admission, ConnectionPermit, NativeConnectionFailure, Pool, PoolOwned,
        PRODUCT_SESSION_CAPACITY,
    };
    use nessa_protocol::pairing::socket::WakeEndpoint;
    use std::sync::{Arc, Mutex};
    use tokio::sync::Notify;

    #[test]
    fn a_closed_product_slot_can_be_reused_while_ingress_completion_still_owns_its_endpoint() {
        let product = Pool::new(PRODUCT_SESSION_CAPACITY);
        let ingress = Pool::new(PRODUCT_SESSION_CAPACITY);
        let drained = Arc::new(Notify::new());
        let arrive = |port| {
            let endpoint = WakeEndpoint::new(([127, 0, 0, 1], port).into());
            let permit = ingress.capacity.clone().try_acquire_owned().unwrap();
            ingress.wake.lock().unwrap().register(&endpoint);
            let completion = ConnectionPermit {
                endpoint: Some(endpoint.clone()),
                permit: Mutex::new(Some(permit)),
                drained: drained.clone(),
            };
            let admission = Admission {
                capacity: product.capacity.clone(),
                wake: product.wake.clone(),
                connections: ingress.wake.clone(),
                endpoint,
                drained: drained.clone(),
            };
            (completion, admission)
        };
        let finish_admission = |completion: &ConnectionPermit, admission: &Admission| {
            let permit = admission
                .admit(NativeConnectionFailure::ProductCapacity)
                .unwrap();
            completion.release_capacity();
            PoolOwned { io: (), permit }
        };
        let peer = 12000;
        let (prior_completion, first_opening) = arrive(peer);
        let first = finish_admission(&prior_completion, &first_opening);
        drop(first_opening);
        let other_sessions = (1..PRODUCT_SESSION_CAPACITY as u16)
            .map(|index| {
                let (completion, admission) = arrive(peer + index);
                finish_admission(&completion, &admission)
            })
            .collect::<Vec<_>>();
        assert_eq!(product.capacity.available_permits(), 0);
        assert!(ingress.drained());

        drop(first);
        assert_eq!(product.capacity.available_permits(), 1);
        let (replacement_completion, replacement_opening) = arrive(peer);
        let replacement = finish_admission(&replacement_completion, &replacement_opening);
        assert_eq!(product.capacity.available_permits(), 0);

        product.close();
        let report = product.report().unwrap();
        assert_eq!(report.iter().count(), PRODUCT_SESSION_CAPACITY);
        assert!(!endpoint_of(&prior_completion).woken());
        assert!(endpoint_of(&replacement_completion).woken());
        drop(replacement);
        drop(other_sessions);
        assert!(product.drained());
    }
}
