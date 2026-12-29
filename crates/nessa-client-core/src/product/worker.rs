//! The sole physical pump and its canonical retained-session handshake adapter.
mod direct;
use super::ports::{ConnectedProduct, ProductConnector, ProductPath, ProductStream};
use super::session::{lock, Owner, ProductCompletion, ProductFailure};
use super::silence::{Cadence, Quiet, Silence, DIRECT, STANDARD};
use crate::local_product::HostedAddress;
use crate::protected::{Channel, FramePoll};
use crate::read_only_sync::application::{
    Cancellation, GatewayConnector, GatewayError, GatewayPolicy, GatewayStream,
};
use crate::read_only_sync::infrastructure::gateway::{DeviceEvidence, Session};
use nessa_auth_pairing::adapters::pairing::NativeIdentity;
use nessa_contract_desk::methods::names::CONNECTION_GET;
use nessa_product_values::shapes::{ConnectionCloseReason, ProductSurfaceKind};
use nessa_protocol::product::handshake::accepted_termination;
use nessa_protocol::product::passive_read::encode_request;
use nessa_protocol::protocol::{EventFrame, OutgoingMessage};
use serde_json::json;
use std::cell::Cell;
use std::collections::VecDeque;
use std::io::{Error, Read, Result as IoResult, Write};
use std::net::SocketAddr;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Duration;

pub(super) struct Open {
    pub(super) route: Route,
    pub(super) instance: String,
    pub(super) connector: Arc<dyn ProductConnector>,
}
/// Which gateway a session opens to, with what it proves there.
pub(super) enum Route {
    /// A paired gateway's native address (none when only its relay is
    /// known), with the device's key, the gateway key it pinned, and its
    /// issued credential id.
    Native {
        address: Option<SocketAddr>,
        identity: Arc<NativeIdentity>,
        pin: [u8; 44],
        credential: String,
    },
    /// A hosted organization gateway, with the identity provider's ID token.
    Hosted {
        address: HostedAddress,
        id_token: String,
    },
}
struct Stop(Arc<Owner>);
impl Cancellation for Stop {
    fn cancelled(&self) -> bool {
        lock(&self.0.state).closing
    }
    fn record_failure(&self, error: GatewayError) {
        self.0.record(error.into());
    }
}
struct Connector<'a> {
    open: &'a Open,
    path: Cell<ProductPath>,
    owner: Arc<Owner>,
}
impl Connector<'_> {
    fn hosted(
        &self,
        address: &HostedAddress,
        timeout: Duration,
    ) -> IoResult<Box<dyn GatewayStream>> {
        let connected = self.open.connector.connect_hosted(address, timeout)?;
        Ok(self.adopt(connected))
    }
    fn adopt(&self, connected: ConnectedProduct) -> Box<dyn GatewayStream> {
        self.path.set(connected.stream.path());
        let stopped = {
            let mut state = lock(&self.owner.state);
            state.interrupt = Some(connected.interrupt.clone());
            state.closing
        };
        if stopped {
            self.owner.interrupt(connected.interrupt.as_ref());
        }
        Box::new(Stream {
            inner: connected.stream,
            owner: Some(self.owner.clone()),
        })
    }
}
impl GatewayConnector for Connector<'_> {
    fn direct_with_fallback(&self) -> bool {
        self.path.get() == ProductPath::DirectWithFallback
    }

    fn connect(
        &self,
        address: Option<SocketAddr>,
        timeout: Duration,
    ) -> IoResult<Box<dyn GatewayStream>> {
        let connected = self.open.connector.connect(address, timeout)?;
        let fallback = address.is_none() && self.direct_with_fallback();
        let stream = self.adopt(connected);
        if fallback {
            if let Route::Native {
                address: Some(direct),
                ..
            } = &self.open.route
            {
                self.path.set(ProductPath::Remote(*direct));
            }
        }
        Ok(stream)
    }
}
struct Stream {
    inner: Box<dyn ProductStream>,
    owner: Option<Arc<Owner>>,
}
fn guarded<T>(owner: Option<&Owner>, operation: impl FnOnce() -> IoResult<T>) -> IoResult<T> {
    catch_unwind(AssertUnwindSafe(operation)).unwrap_or_else(|_| {
        if let Some(owner) = owner {
            owner.record(ProductFailure::WorkerPanicked);
        }
        Err(Error::other("native product stream callback panicked"))
    })
}
impl Read for Stream {
    fn read(&mut self, bytes: &mut [u8]) -> IoResult<usize> {
        guarded(self.owner.as_deref(), || self.inner.read(bytes))
    }
}
impl Write for Stream {
    fn write(&mut self, bytes: &[u8]) -> IoResult<usize> {
        guarded(self.owner.as_deref(), || self.inner.write(bytes))
    }
    fn flush(&mut self) -> IoResult<()> {
        guarded(self.owner.as_deref(), || self.inner.flush())
    }
}
impl GatewayStream for Stream {
    fn read_timeout(&self, timeout: Duration) -> IoResult<()> {
        guarded(self.owner.as_deref(), || self.inner.read_timeout(timeout))
    }
    fn write_timeout(&self, timeout: Duration) -> IoResult<()> {
        guarded(self.owner.as_deref(), || self.inner.write_timeout(timeout))
    }
    fn shutdown(&self) -> IoResult<()> {
        guarded(self.owner.as_deref(), || self.inner.shutdown())
    }
}
pub(super) fn run(owner: Arc<Owner>, open: Open) {
    let cause = catch_unwind(AssertUnwindSafe(|| pump(&owner, &open)))
        .unwrap_or(Err(ProductFailure::WorkerPanicked))
        .err()
        .unwrap_or(ProductFailure::Cancelled);
    owner.finish(cause);
}
/// The client id the phone opens every product session as.
const CLIENT_ID: &str = "app.nessa.mobile";
fn pump(owner: &Arc<Owner>, open: &Open) -> Result<(), ProductFailure> {
    let limits = owner.limits;
    let connector = Connector {
        path: Cell::new(ProductPath::Single),
        open,
        owner: owner.clone(),
    };
    let policy = GatewayPolicy::new(limits.handshake_ms, limits.request_ms, limits.events)?;
    let stop = Arc::new(Stop(owner.clone()));
    let session = match &open.route {
        Route::Native {
            address,
            identity,
            pin,
            credential,
        } => Session::connect_surface(
            *address,
            DeviceEvidence {
                identity,
                pin: *pin,
                credential,
            },
            CLIENT_ID,
            ProductSurfaceKind::Panel,
            &open.instance,
            &connector,
            owner.clock.clone(),
            stop,
            policy,
        )?,
        Route::Hosted { address, id_token } => Session::connect_hosted_surface(
            &|timeout| connector.hosted(address, timeout),
            id_token,
            CLIENT_ID,
            ProductSurfaceKind::Panel,
            &open.instance,
            owner.clock.clone(),
            stop,
            policy,
        )?,
    };
    let (mut channel, ready) = session.into_product_channel();
    lock(&owner.state).ready = Some(Arc::new(ready));
    owner.notify();
    let path = connector.path.get();
    let cadence = if path == ProductPath::DirectWithFallback {
        DIRECT
    } else {
        STANDARD
    };
    let mut direct = direct::Return::new(path, open, owner);
    let result = catch_unwind(AssertUnwindSafe(|| {
        exchange(owner, &mut channel, &mut direct, cadence)
    }))
    .unwrap_or(Err(ProductFailure::WorkerPanicked));
    if let Err(cause) = result {
        owner.record(cause);
    }
    result
}
const ASK_ID: &str = "still-there";

fn exchange(
    owner: &Arc<Owner>,
    channel: &mut Channel,
    direct: &mut Option<direct::Return>,
    cadence: Cadence,
) -> Result<(), ProductFailure> {
    let limits = owner.limits;
    let mut silence = Silence::new(owner.clock.elapsed_ms(), cadence);
    let mut asked_through = VecDeque::new();
    loop {
        let now = owner.clock.elapsed_ms();
        let (overdue, next, undelivered, changed) = {
            let mut state = lock(&owner.state);
            if state.closing {
                return Err(state.failure.unwrap_or(ProductFailure::Cancelled));
            }
            let overdue = state.calls.take_overdue(now);
            let next = state.calls.send_next();
            let changed = next.is_none() && std::mem::take(&mut state.network_changed);
            (overdue, next, state.calls.undelivered_bytes(), changed)
        };
        for (ticket, completion) in overdue {
            ticket.complete(completion);
        }
        let write_deadline = now.saturating_add(limits.request_ms);
        if let Some(ticket) = next {
            let deadline = ticket.deadline.min(write_deadline);
            channel.transport.stream_mut().begin_operation(deadline);
            channel.send(&ticket.text)?;
            continue;
        }
        if changed {
            silence.path_changed(now);
            if let Some(probe) = direct.as_mut() {
                probe.network_changed(now);
            }
        }
        if let Some(deadline) = direct.as_mut().and_then(|probe| probe.verified_until(now)) {
            if !channel.transport.stream_mut().is_mid_frame() && owner.return_to_direct(deadline) {
                return Err(ProductFailure::Closed(Some(
                    ConnectionCloseReason::TransportInterrupted,
                )));
            }
        }
        let (still, quiet) = silence.at(now, undelivered);
        silence = still;
        match quiet {
            Quiet::Wait => {}
            Quiet::Ask => {
                let ask = encode_request(ASK_ID, CONNECTION_GET, &json!({}))
                    .map_err(|_| ProductFailure::Protocol)?;
                asked_through.push_back(lock(&owner.state).calls.count_sent(ask.len()));
                channel
                    .transport
                    .stream_mut()
                    .begin_operation(write_deadline);
                channel.send(&ask)?;
            }
            Quiet::Gone => {
                return Err(ProductFailure::Closed(Some(
                    ConnectionCloseReason::TransportInterrupted,
                )))
            }
        }
        channel
            .transport
            .stream_mut()
            .begin_poll(None, limits.poll_ms, limits.frame_ms);
        let polled = channel.poll()?;
        if polled == FramePoll::Idle {
            continue;
        }
        silence = Silence::new(owner.clock.elapsed_ms(), cadence);
        let FramePoll::Complete(text) = polled else {
            continue;
        };
        let message = OutgoingMessage::decode(&text).map_err(|_| ProductFailure::Protocol)?;
        match message {
            OutgoingMessage::Response(response) if response.id == ASK_ID => {
                let through = asked_through
                    .pop_front()
                    .ok_or(ProductFailure::Correlation)?;
                lock(&owner.state).calls.count_delivered(through);
            }
            OutgoingMessage::Response(response) => {
                let answered = lock(&owner.state).calls.answered(&response.id)?;
                if let Some(ticket) = answered {
                    ticket.complete(ProductCompletion::Response(Box::new(response)));
                }
            }
            OutgoingMessage::Event(event) => {
                if let Some(termination) = session_termination(&event) {
                    return Err(termination);
                }
                let mut state = lock(&owner.state);
                let bytes = state
                    .event_bytes
                    .checked_add(text.len())
                    .ok_or(ProductFailure::Capacity)?;
                if state.event_count >= limits.events || bytes > limits.event_bytes {
                    return Err(ProductFailure::Capacity);
                }
                state.event_bytes = bytes;
                state.event_count += 1;
                state.events.push_back((event, text.len()));
                drop(state);
                owner.notify();
            }
        }
    }
}

/// `connection.ended` is the connection's close, read before any caller
/// event is queued. A malformed payload is a protocol failure. Any other
/// event is caller data.
fn session_termination(event: &EventFrame) -> Option<ProductFailure> {
    if event.event != nessa_product_values::events::CONNECTION_ENDED {
        return None;
    }
    Some(match accepted_termination(&event.payload) {
        Some(termination) => ProductFailure::Closed(Some(termination.code)),
        None => ProductFailure::Protocol,
    })
}

#[cfg(test)]
mod tests {
    use super::session_termination;
    use nessa_product_values::shapes::ConnectionCloseReason;
    use nessa_product_values::shapes::ConnectionEnded;
    use nessa_protocol::protocol::EventFrame;
    use serde_json::json;

    fn frame(payload: &serde_json::Value) -> EventFrame {
        EventFrame::push(
            nessa_product_values::events::CONNECTION_ENDED,
            payload,
            1,
            0,
        )
        .unwrap()
    }

    #[test]
    fn probe_callback_panic_is_an_isolated_io_failure() {
        let result = super::guarded::<()>(None, || panic!("probe failed"));
        assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::Other);
    }

    #[test]
    fn every_termination_reason_closes_and_a_malformed_one_does_not_queue() {
        for reason in [
            ConnectionCloseReason::AuthenticationFailed,
            ConnectionCloseReason::CredentialRevoked,
            ConnectionCloseReason::CredentialExpired,
            ConnectionCloseReason::AuthorizationLost,
            ConnectionCloseReason::ProtocolIncompatible,
            ConnectionCloseReason::HandshakeTimeout,
            ConnectionCloseReason::TemporaryUnavailable,
            ConnectionCloseReason::GatewayRestarting,
            ConnectionCloseReason::GatewayOverloaded,
            ConnectionCloseReason::ServerShutdown,
            ConnectionCloseReason::TransportInterrupted,
        ] {
            let event = frame(
                &serde_json::to_value(ConnectionEnded {
                    code: reason,
                    retryable: reason.retryable(),
                    retry_after_ms: None,
                })
                .unwrap(),
            );
            let failure = session_termination(&event);
            assert_eq!(failure, Some(super::ProductFailure::Closed(Some(reason))));
            assert_eq!(
                failure.unwrap().connection_outcome(),
                Some(nessa_protocol::product_contract::connection_outcome(Some(
                    reason
                )))
            );
        }
        let ordinary = EventFrame::push("artifact.changed", &json!({}), 1, 0).unwrap();
        assert_eq!(session_termination(&ordinary), None);
        assert_eq!(
            session_termination(&frame(
                &json!({"code":"credential_revoked","retryable":true})
            )),
            Some(super::ProductFailure::Protocol)
        );
        assert_eq!(
            session_termination(&frame(&json!({
                "code": "temporary_unavailable",
                "retryable": true,
                "retryAfterMs": 60_001
            }))),
            Some(super::ProductFailure::Protocol)
        );
        assert_eq!(
            super::ProductFailure::Closed(None).connection_outcome(),
            Some(nessa_protocol::product_contract::ConnectionOutcome::Retryable)
        );
        assert_eq!(super::ProductFailure::Protocol.connection_outcome(), None);
    }
}
