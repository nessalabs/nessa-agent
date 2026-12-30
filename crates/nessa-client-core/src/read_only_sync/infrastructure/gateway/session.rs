//! One protected native connection and one attempt outcome. Facades never own
//! their own connection.
//!
//! The device dials the gateway's native address, proves its key over TLS with
//! the gateway key strictly pinned, selects the product session with a first
//! `openProduct` envelope, and authenticates with its issued credential id.
//! Product messages then travel one per length-prefixed frame (design
//! "Protected reads over the native channel", rows PR1, PR3, PR9).
use super::grant_follow::{GrantDelivery, GrantFollow, GRANT_FOLLOW_ID};
use super::view_follow::{ViewDelivery, ViewFollow, VIEW_FOLLOW_ID};
use crate::protected::{io_cause, Channel, DeadlineStream, FramePoll, Link, DIRECT_TLS_MS};
use crate::read_only_sync::application::{
    held_file::busy, Cancellation, FollowRefusal, GatewayConnector, GatewayError, GatewayOutcome,
    GatewayPolicy, GatewayStream, HeldFileRefusal,
};
use nessa_auth_pairing::adapters::pairing::{GatewayTrust, NativeIdentity, NativeTransport};
use nessa_contract_desk::shapes::{FollowsChanged, FollowsEnded, FollowsStopParams};
use nessa_contract_people::shapes::GrantsFollowParams;
use nessa_contract_sessions::shapes::{
    CatalogueReadErrorCode, RecordReadErrorCode, SessionsFollowViewParams,
};
use nessa_product_values::shapes::{SessionErrorCode, SessionViewCursor};
use nessa_product_values::{
    limits::{
        MAX_AUTH_CREDENTIAL_CHARACTERS, MAX_PRODUCT_CLIENT_ID_CHARACTERS,
        MAX_PRODUCT_SURFACE_INSTANCE_CHARACTERS, PRODUCT_HANDSHAKE_METHOD, PRODUCT_VERSION,
    },
    shapes::{
        wire_shape_connection_authenticate_params, wire_shape_connection_challenge,
        wire_shape_connection_ready, ConnectionAuthenticateParams, ConnectionChallenge,
        ConnectionReady, EmptyResult, FollowErrorCode, ProductClientMetadata, ProductSurface,
        ProductSurfaceKind,
    },
};
use nessa_protocol::clock::Clock;
use nessa_protocol::pairing::{
    wire::{
        decode_reply, encode_request as encode_envelope, NativePairingReply, NativePairingRequest,
    },
    EnrollmentChannel, FrameReader, MAX_PROTECTED_RESPONSE_BYTES,
};
use nessa_protocol::product::handshake::{
    accepted_termination, authentication_close_reason, supports_product_version,
};
use nessa_protocol::product::passive_read::{encode_request, ReadEncodeError};
use nessa_protocol::protocol::{EventFrame, OutgoingMessage, ResponseFrame};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use std::io::{Error as IoError, ErrorKind, Read, Result as IoResult, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Duration;

pub(crate) struct LocalConnector;
impl GatewayConnector for LocalConnector {
    fn connect(
        &self,
        address: Option<SocketAddr>,
        timeout: Duration,
    ) -> IoResult<Box<dyn GatewayStream>> {
        let address = address.ok_or_else(|| IoError::from(ErrorKind::AddrNotAvailable))?;
        TcpStream::connect_timeout(&address, timeout)
            .map(|socket| Box::new(Socket(socket)) as Box<dyn GatewayStream>)
    }
}
struct Socket(TcpStream);
impl Read for Socket {
    fn read(&mut self, bytes: &mut [u8]) -> IoResult<usize> {
        self.0.read(bytes)
    }
}
impl Write for Socket {
    fn write(&mut self, bytes: &[u8]) -> IoResult<usize> {
        self.0.write(bytes)
    }
    fn flush(&mut self) -> IoResult<()> {
        self.0.flush()
    }
}
impl GatewayStream for Socket {
    fn read_timeout(&self, timeout: Duration) -> IoResult<()> {
        self.0.set_read_timeout(Some(timeout))
    }
    fn write_timeout(&self, timeout: Duration) -> IoResult<()> {
        self.0.set_write_timeout(Some(timeout))
    }
    fn shutdown(&self) -> IoResult<()> {
        self.0.shutdown(Shutdown::Both)
    }
}

/// What a paired device presents on one protected connection: its key, the
/// gateway key it pinned at enrollment, and its issued credential id. The id
/// is evidence only together with the key; it is not a bearer secret.
pub(crate) struct DeviceEvidence<'a> {
    pub(crate) identity: &'a NativeIdentity,
    pub(crate) pin: [u8; 44],
    pub(crate) credential: &'a str,
}

/// The absolute time one handshake must finish by.
fn handshake_deadline(clock: &dyn Clock, handshake_ms: u64) -> Result<u64, GatewayError> {
    clock
        .elapsed_ms()
        .checked_add(handshake_ms)
        .ok_or(GatewayError::TimedOut)
}

/// Connect with what is left of `deadline`, cut short by the run's own
/// cancellation time, whichever link `connect` opens.
fn dial_within(
    connect: &dyn Fn(Duration) -> IoResult<Box<dyn GatewayStream>>,
    clock: &dyn Clock,
    cancellation: &dyn Cancellation,
    deadline: u64,
) -> Result<Box<dyn GatewayStream>, GatewayError> {
    if cancellation.cancelled() {
        return Err(GatewayError::Cancelled);
    }
    let remaining = deadline
        .checked_sub(clock.elapsed_ms())
        .filter(|ms| *ms > 0)
        .ok_or(GatewayError::TimedOut)?;
    let cut = cancellation
        .until_ms()
        .map(|until| until.saturating_sub(clock.elapsed_ms()))
        .filter(|left| *left < remaining);
    if cut == Some(0) {
        return Err(GatewayError::Cancelled);
    }
    connect(Duration::from_millis(cut.unwrap_or(remaining))).map_err(|error| {
        match io_cause(&error) {
            GatewayError::TimedOut if cut.is_some() => GatewayError::Cancelled,
            cause => cause,
        }
    })
}

/// Dial, prove possession on the pinned TLS channel, and send exactly one
/// first native selector. The named protocol owns the next reply on that same
/// connection; only its caller may promote this channel to that protocol.
pub(crate) fn select_native(
    address: Option<SocketAddr>,
    device: &DeviceEvidence<'_>,
    connector: &dyn GatewayConnector,
    clock: Arc<dyn Clock>,
    cancellation: Arc<dyn Cancellation>,
    handshake_ms: u64,
    request: &NativePairingRequest,
) -> Result<EnrollmentChannel<DeadlineStream>, GatewayError> {
    let deadline = handshake_deadline(clock.as_ref(), handshake_ms)?;
    let mut target = address;
    let (transport, failure) = loop {
        let stream = dial_within(
            &|timeout| connector.connect(target, timeout),
            clock.as_ref(),
            cancellation.as_ref(),
            deadline,
        )?;
        let mut stream = DeadlineStream::new(stream, clock.clone(), cancellation.clone(), deadline);
        stream.remaining()?;
        let direct_until = clock.elapsed_ms().saturating_add(DIRECT_TLS_MS);
        let fallback =
            target.is_some() && connector.direct_with_fallback() && direct_until < deadline;
        if fallback {
            stream.begin_direct_tls(direct_until);
        }
        let failure = stream.failure_owner();
        crate::diag(&format!("tls starts target={target:?} fallback={fallback}"));
        let result = NativeTransport::connect_observed(
            stream,
            device.identity,
            GatewayTrust::Pinned(device.pin),
            |_| {
                let error = failure.get().unwrap_or(GatewayError::NativeHandshake);
                if !(fallback && error == GatewayError::TimedOut) {
                    cancellation.record_failure(error);
                }
            },
        );
        crate::diag(&format!(
            "tls ends ok={} failure={:?}",
            result.is_ok(),
            failure.get()
        ));
        match result {
            Ok(mut transport) => {
                transport.stream_mut().begin_operation(deadline);
                break (transport, failure);
            }
            Err(_) if fallback && failure.get() == Some(GatewayError::TimedOut) => target = None,
            Err(_) => return Err(failure.take().unwrap_or(GatewayError::NativeHandshake)),
        }
    };
    let mut selector = EnrollmentChannel::new(transport);
    let envelope = encode_envelope(request).map_err(|_| GatewayError::Protocol)?;
    selector
        .send_envelope(&envelope)
        .map_err(|_| failure.take().unwrap_or(GatewayError::Transport))?;
    Ok(selector)
}

#[derive(Clone, Copy)]
pub(super) enum RpcKind {
    Authentication,
    Record,
    Catalogue,
    HeldFile,
    Follow,
}

struct Events {
    policy: GatewayPolicy,
    unexpected: usize,
    view: Option<ViewFollow>,
    grants: Option<GrantFollow>,
}
impl Events {
    fn new(policy: GatewayPolicy) -> Self {
        Self {
            policy,
            unexpected: 0,
            view: None,
            grants: None,
        }
    }
    /// `connection.ended` is this connection's close, the same acceptance
    /// the product worker uses. It is not queued and it does not count as
    /// unexpected. A malformed termination is a protocol failure.
    fn observe(&mut self, event: EventFrame) -> Result<(), GatewayError> {
        match event.event.as_str() {
            nessa_product_values::events::CONNECTION_ENDED => {
                match accepted_termination(&event.payload) {
                    Some(termination) => Err(GatewayError::Closed(Some(termination.code))),
                    None => Err(GatewayError::Protocol),
                }
            }
            nessa_contract_desk::events::FOLLOWS_CHANGED => self.observe_change(event.payload),
            nessa_contract_desk::events::FOLLOWS_ENDED => self.observe_end(event.payload),
            _ => self.count_unexpected(),
        }
    }
    fn observe_change(&mut self, payload: Value) -> Result<(), GatewayError> {
        let told = strict_decode::<FollowsChanged>(payload)?;
        let changed = match told.follow_id.as_str() {
            GRANT_FOLLOW_ID => self.grants.as_mut().map(|grants| grants.changed(told)),
            VIEW_FOLLOW_ID => self.view.as_mut().map(|view| view.changed(told)),
            _ => return Err(GatewayError::Protocol),
        };
        changed.unwrap_or_else(|| self.count_unexpected())
    }
    fn observe_end(&mut self, payload: Value) -> Result<(), GatewayError> {
        let ended = strict_decode::<FollowsEnded>(payload)?;
        let known = match ended.follow_id.as_str() {
            GRANT_FOLLOW_ID => self.grants.as_mut().map(|grants| grants.ended(ended)),
            VIEW_FOLLOW_ID => self.view.as_mut().map(|view| view.ended(ended)),
            _ => return Err(GatewayError::Protocol),
        };
        known.map_or_else(|| self.count_unexpected(), Ok)
    }
    fn count_unexpected(&mut self) -> Result<(), GatewayError> {
        if self.unexpected >= self.policy.unexpected_events() {
            return Err(GatewayError::EventCapacity);
        }
        self.unexpected += 1;
        Ok(())
    }
}

/// One `sessions.send` or `sessions.getReceipt` exchange.
/// A typed refusal leaves the connection up. Transport and protocol failures
/// are [`Lost`](Self::Lost) and the connection is closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CommandExchange {
    /// The call did not finish, or the connection was closed.
    Lost(GatewayError),
    /// The gateway refused with this code. The connection stays up.
    Refused(String),
}
enum CommandInner {
    Transport(GatewayError),
    Refused(String),
    Protocol,
}

/// Who a session opens as and from where, checked against the wire's
/// ceilings before anything owned is built from it.
struct Surface<'a> {
    credential: &'a str,
    client_id: &'a str,
    kind: ProductSurfaceKind,
    instance: &'a str,
}
impl Surface<'_> {
    fn fits(&self) -> Result<(), GatewayError> {
        for (value, ceiling) in [
            (self.credential, MAX_AUTH_CREDENTIAL_CHARACTERS),
            (self.client_id, MAX_PRODUCT_CLIENT_ID_CHARACTERS),
            (self.instance, MAX_PRODUCT_SURFACE_INSTANCE_CHARACTERS),
        ] {
            if value.chars().take(ceiling + 1).count() > ceiling {
                return Err(GatewayError::InvalidCredential);
            }
        }
        Ok(())
    }
}

pub(crate) struct Session {
    socket: Option<Channel>,
    clock: Arc<dyn Clock>,
    policy: GatewayPolicy,
    next_request: u64,
    next_operation: u64,
    active: Option<GatewayOutcome>,
    ready: ConnectionReady,
    events: Events,
}
impl Session {
    /// Open one protected product session at the gateway's native `address`.
    /// Every step, from the TCP connect to ready, shares one absolute
    /// handshake deadline.
    pub(crate) fn connect(
        address: Option<SocketAddr>,
        device: DeviceEvidence<'_>,
        client_id: &str,
        connector: &dyn GatewayConnector,
        clock: Arc<dyn Clock>,
        cancellation: Arc<dyn Cancellation>,
        policy: GatewayPolicy,
    ) -> Result<Self, GatewayError> {
        Self::connect_surface(
            address,
            device,
            client_id,
            ProductSurfaceKind::Cli,
            client_id,
            connector,
            clock,
            cancellation,
            policy,
        )
    }
    /// The shared canonical handshake with caller-owned public surface metadata.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn connect_surface(
        address: Option<SocketAddr>,
        device: DeviceEvidence<'_>,
        client_id: &str,
        surface_kind: ProductSurfaceKind,
        instance: &str,
        connector: &dyn GatewayConnector,
        clock: Arc<dyn Clock>,
        cancellation: Arc<dyn Cancellation>,
        policy: GatewayPolicy,
    ) -> Result<Self, GatewayError> {
        let surface = Surface {
            credential: device.credential,
            client_id,
            kind: surface_kind,
            instance,
        };
        surface.fits()?;
        let selector = select_native(
            address,
            &device,
            connector,
            clock.clone(),
            cancellation,
            policy.handshake_ms(),
            &NativePairingRequest::OpenProduct,
        )?;
        let socket = Channel {
            transport: Link::Native(Box::new(selector.into_transport())),
            frames: FrameReader::new(MAX_PROTECTED_RESPONSE_BYTES),
        };
        Self::open(socket, &surface, Some(device.credential), clock, policy)
    }
    /// The same handshake with a hosted organization gateway, over the link
    /// `dial` opens (`hosted_link`). The credential is the identity
    /// provider's ID token; the gateway answers with the credential id of the
    /// person it signed in, which is not the token, so it is not compared.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn connect_hosted_surface(
        dial: &dyn Fn(Duration) -> IoResult<Box<dyn GatewayStream>>,
        id_token: &str,
        client_id: &str,
        surface_kind: ProductSurfaceKind,
        instance: &str,
        clock: Arc<dyn Clock>,
        cancellation: Arc<dyn Cancellation>,
        policy: GatewayPolicy,
    ) -> Result<Self, GatewayError> {
        let surface = Surface {
            credential: id_token,
            client_id,
            kind: surface_kind,
            instance,
        };
        surface.fits()?;
        let deadline = handshake_deadline(clock.as_ref(), policy.handshake_ms())?;
        let stream = dial_within(dial, clock.as_ref(), cancellation.as_ref(), deadline)?;
        let stream = DeadlineStream::new(stream, clock.clone(), cancellation, deadline);
        stream.remaining()?;
        let socket = Channel {
            transport: Link::Hosted(stream),
            frames: FrameReader::new(MAX_PROTECTED_RESPONSE_BYTES),
        };
        Self::open(socket, &surface, None, clock, policy)
    }
    /// Challenge, authenticate, ready on an open channel. `expected` is the
    /// credential id ready must name, when the credential is one.
    fn open(
        mut socket: Channel,
        surface: &Surface<'_>,
        expected: Option<&str>,
        clock: Arc<dyn Clock>,
        policy: GatewayPolicy,
    ) -> Result<Self, GatewayError> {
        let opened = catch_unwind(AssertUnwindSafe(|| {
            let mut events = Events::new(policy);
            let mut message = read_opening_frame(&mut socket)?;
            let challenge = loop {
                match message {
                    OutgoingMessage::Event(event)
                        if event.event == nessa_product_values::events::CONNECTION_CHALLENGED =>
                    {
                        break shape_decode::<ConnectionChallenge>(
                            event.payload,
                            wire_shape_connection_challenge,
                        )?;
                    }
                    OutgoingMessage::Response(_) => return Err(GatewayError::Correlation),
                    OutgoingMessage::Event(event) => events.observe(event)?,
                }
                message = read_frame(&mut socket)?;
            };
            if !supports_product_version(challenge.min_version, challenge.max_version) {
                return Err(GatewayError::Protocol);
            }
            let params = ConnectionAuthenticateParams {
                min_version: PRODUCT_VERSION,
                max_version: PRODUCT_VERSION,
                nonce: challenge.nonce,
                credential: surface.credential.to_owned(),
                client: ProductClientMetadata {
                    id: surface.client_id.to_owned(),
                },
                surface: ProductSurface {
                    kind: surface.kind,
                    instance: surface.instance.to_owned(),
                },
            };
            if !wire_shape_connection_authenticate_params(
                &serde_json::to_value(&params).map_err(|_| GatewayError::Protocol)?,
            ) {
                return Err(GatewayError::InvalidCredential);
            }
            let request_id = "0";
            send_request(&mut socket, request_id, PRODUCT_HANDSHAKE_METHOD, &params)?;
            let response = read_response(&mut socket, request_id, &mut events)?;
            let ready = shape_decode::<ConnectionReady>(
                response_payload(response, RpcKind::Authentication)?,
                wire_shape_connection_ready,
            )?;
            if expected
                .is_some_and(|credential| ready.credential_id.as_bytes() != credential.as_bytes())
            {
                return Err(GatewayError::Correlation);
            }
            Ok(ready)
        }))
        .unwrap_or(Err(GatewayError::DriverPanicked));
        let ready = match opened {
            Ok(ready) => ready,
            Err(error) => {
                socket.transport.stream_mut().record_failure(error);
                return Err(error);
            }
        };
        Ok(Self {
            socket: Some(socket),
            clock,
            policy,
            next_request: 1,
            next_operation: 1,
            active: None,
            ready,
            events: Events::new(policy),
        })
    }
    pub(crate) fn into_product_channel(mut self) -> (Channel, ConnectionReady) {
        (self.socket.take().expect("connected channel"), self.ready)
    }
    #[cfg(feature = "joined-record-pilot")]
    pub(super) fn is_connected(&self) -> bool {
        self.socket.is_some()
    }

    pub(crate) fn ready(&self) -> &ConnectionReady {
        &self.ready
    }
    pub(crate) fn begin(&mut self) -> Result<u64, GatewayError> {
        if self.active.is_some() {
            return Err(GatewayError::Busy);
        }
        let operation = self.next_operation;
        self.next_operation = operation.checked_add(1).ok_or(GatewayError::Busy)?;
        let deadline = self
            .clock
            .elapsed_ms()
            .checked_add(self.policy.operation_ms())
            .ok_or_else(|| self.fail(GatewayError::TimedOut))?;
        let socket = self.socket.as_mut().ok_or(GatewayError::Transport)?;
        socket.transport.stream_mut().begin_operation(deadline);
        if let Err(error) = socket.transport.stream_mut().remaining() {
            return Err(self.fail(error));
        }
        self.active = Some(GatewayOutcome {
            operation,
            failure: None,
        });
        self.events.unexpected = 0;
        Ok(operation)
    }
    pub(crate) fn finish(&mut self) -> Result<GatewayOutcome, GatewayError> {
        self.active.take().ok_or(GatewayError::Busy)
    }
    /// Fail the current operation with its first cause. The connection is
    /// closed unless `error` is a typed refusal the gateway answered on an
    /// intact connection that a later operation may ask again (row W17).
    pub(crate) fn fail(&mut self, error: GatewayError) -> GatewayError {
        let retained = self
            .active
            .as_mut()
            .map(|active| *active.failure.get_or_insert(error))
            .unwrap_or(error);
        if !keeps_connection(error) {
            self.socket.take();
        }
        retained
    }
    pub(crate) fn disconnect(&mut self) {
        self.socket.take();
    }
    pub(super) fn rpc<T: Serialize>(
        &mut self,
        method: &str,
        params: &T,
        kind: RpcKind,
    ) -> Result<Value, GatewayError> {
        let active = self.active.as_ref().ok_or(GatewayError::Busy)?;
        if let Some(error) = active.failure {
            return Err(error);
        }
        let result = self.rpc_inner(method, params, kind);
        result.map_err(|error| self.fail(error))
    }
    fn open_follow<T: Serialize>(&mut self, method: &str, params: &T) -> Result<(), GatewayError> {
        let answer = self.rpc(method, params, RpcKind::Follow)?;
        strict_decode::<EmptyResult>(answer)
            .map(|_| ())
            .map_err(|error| self.fail(error))
    }
    pub(crate) fn follow_view(
        &mut self,
        conversation: String,
        shown: Option<SessionViewCursor>,
    ) -> Result<(), GatewayError> {
        if self.events.view.is_some() {
            return Err(self.fail(GatewayError::Busy));
        }
        self.events.view = Some(ViewFollow::new(conversation.clone(), shown));
        let params = SessionsFollowViewParams {
            follow_id: VIEW_FOLLOW_ID.to_owned(),
            session_id: conversation,
        };
        let method = nessa_contract_sessions::methods::names::SESSIONS_FOLLOW_VIEW;
        self.open_follow(method, &params)
            .inspect_err(|_| self.events.view = None)
    }
    pub(crate) fn follow_grants(&mut self, after: Option<String>) -> Result<(), GatewayError> {
        if self.events.grants.is_some() {
            return Err(self.fail(GatewayError::Busy));
        }
        self.events.grants = Some(GrantFollow::default());
        let params = GrantsFollowParams {
            follow_id: GRANT_FOLLOW_ID.to_owned(),
            after,
        };
        let method = nessa_contract_people::methods::names::GRANTS_FOLLOW;
        self.open_follow(method, &params)
            .inspect_err(|_| self.events.grants = None)
    }
    pub(crate) fn poll_grant(
        &mut self,
        wait_ms: u64,
    ) -> Result<Option<GrantDelivery>, GatewayError> {
        if let Some(error) = self.active.as_ref().and_then(|active| active.failure) {
            return Err(error);
        }
        loop {
            let grants = self.events.grants.as_mut().ok_or(GatewayError::Busy)?;
            if let Some(delivery) = grants.take() {
                if !matches!(delivery, GrantDelivery::Changed(_)) {
                    self.events.grants = None;
                }
                return Ok(Some(delivery));
            }
            if !self.poll_socket(wait_ms)? {
                return Ok(None);
            }
        }
    }
    pub(crate) fn poll_view(&mut self, wait_ms: u64) -> Result<Option<ViewDelivery>, GatewayError> {
        if let Some(error) = self.active.as_ref().and_then(|active| active.failure) {
            return Err(error);
        }
        loop {
            if let Some(delivery) = self.take_view()? {
                return Ok(Some(delivery));
            }
            if !self.poll_socket(wait_ms)? {
                return Ok(None);
            }
        }
    }
    fn take_view(&mut self) -> Result<Option<ViewDelivery>, GatewayError> {
        let view = self.events.view.as_mut().ok_or(GatewayError::Busy)?;
        let delivery = view.take();
        if matches!(
            delivery,
            Some(ViewDelivery::Again | ViewDelivery::Refused(_))
        ) {
            self.events.view = None;
        }
        Ok(delivery)
    }
    /// Read one product frame without treating an idle tick as a failed
    /// operation. `true` when a frame was observed.
    fn poll_socket(&mut self, slice_ms: u64) -> Result<bool, GatewayError> {
        let polled = {
            let socket = self.socket.as_mut().ok_or(GatewayError::Transport)?;
            socket
                .transport
                .stream_mut()
                .begin_poll(None, slice_ms, 5_000);
            socket.poll()
        };
        let text = match polled {
            Ok(text) => text,
            Err(error) => return Err(self.fail(error)),
        };
        let FramePoll::Complete(text) = text else {
            return Ok(false);
        };
        let message =
            OutgoingMessage::decode(&text).map_err(|_| self.fail(GatewayError::Protocol))?;
        match message {
            OutgoingMessage::Response(_) => Err(self.fail(GatewayError::Correlation)),
            OutgoingMessage::Event(event) => {
                self.events
                    .observe(event)
                    .map_err(|error| self.fail(error))?;
                Ok(true)
            }
        }
    }
    pub(crate) fn wait_view(&mut self) -> Result<ViewDelivery, GatewayError> {
        let active = self.active.as_ref().ok_or(GatewayError::Busy)?;
        if let Some(error) = active.failure {
            return Err(error);
        }
        self.wait_view_inner().map_err(|error| self.fail(error))
    }
    fn wait_view_inner(&mut self) -> Result<ViewDelivery, GatewayError> {
        loop {
            if let Some(delivery) = self.take_view()? {
                return Ok(delivery);
            }
            let socket = self.socket.as_mut().ok_or(GatewayError::Transport)?;
            match read_frame(socket)? {
                OutgoingMessage::Response(_) => return Err(GatewayError::Correlation),
                OutgoingMessage::Event(event) => self.events.observe(event)?,
            }
        }
    }
    pub(crate) fn view_waits(&self) -> bool {
        self.events.view.as_ref().is_some_and(ViewFollow::waits)
    }
    pub(crate) fn stop_view(&mut self) -> Result<(), GatewayError> {
        self.events.view = None;
        let params = FollowsStopParams {
            follow_id: VIEW_FOLLOW_ID.to_owned(),
        };
        self.open_follow(nessa_contract_desk::methods::names::FOLLOWS_STOP, &params)
    }
    /// One `sessions.send` or `sessions.getReceipt` inside the current
    /// operation. A typed refusal leaves the connection up. A transport or
    /// protocol failure closes it, as other product calls do.
    pub(crate) fn product_command<T: Serialize>(
        &mut self,
        method: &str,
        params: &T,
    ) -> Result<Value, CommandExchange> {
        let active = match self.active.as_ref() {
            Some(active) => active,
            None => return Err(CommandExchange::Lost(GatewayError::Busy)),
        };
        if let Some(error) = active.failure {
            return Err(CommandExchange::Lost(error));
        }
        match self.command_inner(method, params) {
            Ok(value) => Ok(value),
            Err(CommandInner::Transport(error)) => Err(CommandExchange::Lost(self.fail(error))),
            Err(CommandInner::Refused(code)) => Err(CommandExchange::Refused(code)),
            Err(CommandInner::Protocol) => {
                Err(CommandExchange::Lost(self.fail(GatewayError::Protocol)))
            }
        }
    }
    fn command_inner<T: Serialize>(
        &mut self,
        method: &str,
        params: &T,
    ) -> Result<Value, CommandInner> {
        let id = self.next_request.to_string();
        self.next_request = self
            .next_request
            .checked_add(1)
            .ok_or(CommandInner::Transport(GatewayError::Busy))?;
        let socket = self
            .socket
            .as_mut()
            .ok_or(CommandInner::Transport(GatewayError::Transport))?;
        send_request(socket, &id, method, params).map_err(CommandInner::Transport)?;
        let response =
            read_response(socket, &id, &mut self.events).map_err(CommandInner::Transport)?;
        if response.ok {
            return response.payload.ok_or(CommandInner::Protocol);
        }
        let error = response.error.ok_or(CommandInner::Protocol)?;
        if error.code.is_empty() {
            return Err(CommandInner::Protocol);
        }
        Err(CommandInner::Refused(error.code))
    }
    fn rpc_inner<T: Serialize>(
        &mut self,
        method: &str,
        params: &T,
        kind: RpcKind,
    ) -> Result<Value, GatewayError> {
        let id = self.next_request.to_string();
        self.next_request = self.next_request.checked_add(1).ok_or(GatewayError::Busy)?;
        let socket = self.socket.as_mut().ok_or(GatewayError::Transport)?;
        send_request(socket, &id, method, params)?;
        let response = read_response(socket, &id, &mut self.events)?;
        response_payload(response, kind)
    }
}
/// `source_preparing` is a complete, correlated answer: the gateway keeps its
/// preparation progress for the same read, so the connection stays usable for
/// the next operation. `wrong_owner` is one too: the gateway answered that
/// this reader holds no grant on that one conversation, which says nothing
/// about the next read on another. A busy `artifacts.read` range is one as
/// well: the same range is asked again on this connection. Every other
/// failure leaves the stream's state unknown.
fn keeps_connection(error: GatewayError) -> bool {
    matches!(
        error,
        GatewayError::Record(
            RecordReadErrorCode::SourcePreparing | RecordReadErrorCode::WrongOwner
        ) | GatewayError::Follow(_)
    ) || busy(error)
}
fn shape_decode<T: DeserializeOwned>(
    value: Value,
    shape: fn(&Value) -> bool,
) -> Result<T, GatewayError> {
    if !shape(&value) {
        return Err(GatewayError::Protocol);
    }
    serde_json::from_value(value).map_err(|_| GatewayError::Protocol)
}
/// The generated DTOs refuse unknown fields; no other shape check exists.
pub(super) fn strict_decode<T: DeserializeOwned>(value: Value) -> Result<T, GatewayError> {
    serde_json::from_value(value).map_err(|_| GatewayError::Protocol)
}
fn send_request<T: Serialize>(
    socket: &mut Channel,
    id: &str,
    method: &str,
    params: &T,
) -> Result<(), GatewayError> {
    let text = encode_request(id, method, params).map_err(|error| match error {
        ReadEncodeError::ResponseTooLarge => GatewayError::RequestTooLarge,
        ReadEncodeError::InvalidPayload => GatewayError::Protocol,
    })?;
    socket.send(&text)
}
fn read_response(
    socket: &mut Channel,
    id: &str,
    events: &mut Events,
) -> Result<ResponseFrame, GatewayError> {
    loop {
        match read_frame(socket)? {
            OutgoingMessage::Response(response) if response.id == id => return Ok(response),
            OutgoingMessage::Response(_) => return Err(GatewayError::Correlation),
            OutgoingMessage::Event(event) => events.observe(event)?,
        }
    }
}
/// The frame answering `openProduct`. A gateway that takes no product permit
/// for this connection answers the enrollment `Refused` reply on the same
/// framing (design rows PR2, PR10, PR13, PR15); otherwise product messages
/// begin. Only this frame is read through the enrollment reply decoder; every
/// later frame is a product message (`read_frame`), as
/// `open_product_refusal_is_typed_and_other_frames_stay_protocol` checks.
fn read_opening_frame(socket: &mut Channel) -> Result<OutgoingMessage, GatewayError> {
    let text = receive_text(socket)?;
    OutgoingMessage::decode(&text).map_err(|_| match decode_reply(text.as_bytes()) {
        Ok(NativePairingReply::Refused) => GatewayError::ProductRefused,
        _ => GatewayError::Protocol,
    })
}
fn read_frame(socket: &mut Channel) -> Result<OutgoingMessage, GatewayError> {
    let text = receive_text(socket)?;
    OutgoingMessage::decode(&text).map_err(|_| GatewayError::Protocol)
}
fn receive_text(socket: &mut Channel) -> Result<String, GatewayError> {
    socket.transport.stream_mut().remaining()?;
    let text = socket.receive()?;
    socket.transport.stream_mut().remaining()?;
    Ok(text)
}
fn response_payload(response: ResponseFrame, kind: RpcKind) -> Result<Value, GatewayError> {
    if response.ok {
        return response.payload.ok_or(GatewayError::Protocol);
    }
    let error = response.error.ok_or(GatewayError::Protocol)?;
    match kind {
        RpcKind::Record => serde_json::from_value::<RecordReadErrorCode>(Value::String(error.code))
            .map(GatewayError::Record)
            .map_or_else(|_| Err(GatewayError::Protocol), Err),
        RpcKind::Catalogue => {
            serde_json::from_value::<CatalogueReadErrorCode>(Value::String(error.code))
                .map(GatewayError::Catalogue)
                .map_or_else(|_| Err(GatewayError::Protocol), Err)
        }
        RpcKind::HeldFile => Err(held_file_refusal(error.code)),
        RpcKind::Follow => Err(follow_refusal(error.code)),
        RpcKind::Authentication => Err(GatewayError::Authentication(authentication_close_reason(
            &error.code,
        ))),
    }
}
pub(super) fn follow_refusal(code: String) -> GatewayError {
    let refusal = match code.as_str() {
        "not_allowed" => FollowRefusal::Forbidden,
        "not_signed_in" => FollowRefusal::Unauthorized,
        "too_large" => FollowRefusal::TooLarge,
        code if code == FollowErrorCode::FollowLimitReached.as_str() => FollowRefusal::LimitReached,
        _ => match serde_json::from_value::<SessionErrorCode>(Value::String(code)) {
            Ok(code) => FollowRefusal::Conversation(code),
            Err(_) => return GatewayError::Protocol,
        },
    };
    GatewayError::Follow(refusal)
}
/// An `artifacts.read` refusal: a conversation code, or the socket's access
/// refusals. A code this client was not taught is a protocol failure, never
/// passed on as if known.
fn held_file_refusal(code: String) -> GatewayError {
    let refusal = match code.as_str() {
        "not_allowed" => HeldFileRefusal::Forbidden,
        "not_signed_in" => HeldFileRefusal::Unauthorized,
        code if code == SessionErrorCode::NotSupported.as_str() => HeldFileRefusal::UnknownMethod,
        _ => match serde_json::from_value::<SessionErrorCode>(Value::String(code)) {
            Ok(code) => HeldFileRefusal::Conversation(code),
            Err(_) => return GatewayError::Protocol,
        },
    };
    GatewayError::HeldFile(refusal)
}
