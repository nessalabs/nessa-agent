use super::application::{DialFailure, GuestDialer, GuestLink, GuestRoute};
use futures_util::future::BoxFuture;
use nessa_auth::adapters::pairing::{
    spki_of, FilePairingState, GatewayTrust, NativeIdentity, NativeTransport, OsEntropy,
};
use crate::core::NativeFailure;
use nessa_auth::application::pairing::GatewayKeyStore;
use nessa_device_pairing::infrastructure::GatewayIdentityError;
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::AudienceId;
use nessa_protocol::clock::Clock as MonotonicClock;
use nessa_protocol::pairing::socket::{DeadlineStream, WakeEndpoint};
use nessa_protocol::pairing::wire::{encode_request, NativePairingRequest};
use nessa_protocol::pairing::EnrollmentChannel;
use nessa_protocol::relay::{read_frame, write_frame, Credential, RelayFrame, JOIN_DEADLINE};
use std::io::Error;
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

pub const GUEST_KEY_DIRECTORY: &str = "native-guest";

const RELAY_CONNECT: Duration = Duration::from_secs(5);

pub fn restore_guest_key(
    root: &Path,
    gateway: &AudienceId,
    clock: &dyn Clock,
) -> Result<Arc<NativeIdentity>, NativeFailure> {
    nessa_local_storage::create_directory_beneath(root, Path::new(GUEST_KEY_DIRECTORY))
        .map_err(NativeFailure::Directory)?;
    let keys = FilePairingState::open(root, Path::new(GUEST_KEY_DIRECTORY))
        .map_err(NativeFailure::PrivateState)?;
    if let Some(seed) = keys
        .restore_gateway_key(gateway, clock)
        .map_err(NativeFailure::PrivateState)?
    {
        return NativeIdentity::restore(seed)
            .map(Arc::new)
            .map_err(|error| NativeFailure::Identity(GatewayIdentityError::Crypto(error)));
    }
    let identity = NativeIdentity::generate(&mut OsEntropy)
        .map_err(|error| NativeFailure::Identity(GatewayIdentityError::Crypto(error)))?;
    keys.save_gateway_key(identity.key_material(), gateway, clock)
        .map_err(NativeFailure::PrivateState)?;
    Ok(Arc::new(identity))
}

pub struct RelayGuestDialer {
    clock: Arc<dyn MonotonicClock>,
}

impl RelayGuestDialer {
    pub fn new(clock: Arc<dyn MonotonicClock>) -> Self {
        Self { clock }
    }
}

impl GuestDialer for RelayGuestDialer {
    fn dial(&self, route: GuestRoute) -> BoxFuture<'static, Result<GuestLink, DialFailure>> {
        let clock = self.clock.clone();
        Box::pin(async move {
            let joined = tokio::task::spawn_blocking(move || {
                let stream = relay_leg(&route)?;
                let peer = stream
                    .peer_addr()
                    .map_err(|_| DialFailure::Unreachable)?;
                let (stream, _deadline) =
                    DeadlineStream::new(stream, clock, WakeEndpoint::new(peer))
                        .map_err(|_| DialFailure::Unreachable)?;
                let transport = NativeTransport::connect(
                    stream,
                    &route.identity,
                    GatewayTrust::Pinned(spki_of(&route.gateway)),
                )
                .map_err(|_| DialFailure::Unreachable)?;
                let mut selector = EnrollmentChannel::new(transport);
                let envelope = encode_request(&NativePairingRequest::OpenGuest)
                    .map_err(|_| DialFailure::Unreachable)?;
                selector
                    .send_envelope(&envelope)
                    .map_err(|_| DialFailure::Unreachable)?;
                Ok::<_, DialFailure>(selector.into_transport())
            })
            .await
            .map_err(|_| DialFailure::Unreachable)??;
            let connection =
                nessa_device_pairing::infrastructure::ProtectedConnection::dialed(joined)
                    .map_err(|_| DialFailure::Unreachable)?;
            Ok(Box::pin(connection) as GuestLink)
        })
    }
}

fn relay_leg(route: &GuestRoute) -> Result<TcpStream, DialFailure> {
    let unreachable = |_: Error| DialFailure::Unreachable;
    let address = route
        .relay
        .to_socket_addrs()
        .map_err(unreachable)?
        .next()
        .ok_or(DialFailure::Unreachable)?;
    let mut stream = TcpStream::connect_timeout(&address, RELAY_CONNECT).map_err(unreachable)?;
    stream.set_nodelay(true).map_err(unreachable)?;
    stream
        .set_write_timeout(Some(RELAY_CONNECT))
        .map_err(unreachable)?;
    stream
        .set_read_timeout(Some(RELAY_CONNECT + JOIN_DEADLINE))
        .map_err(unreachable)?;
    let gateway = *route.gateway.bytes();
    write_frame(&mut stream, &RelayFrame::Connect { key: gateway }).map_err(unreachable)?;
    let RelayFrame::Challenge { nonce } = read_frame(&mut stream).map_err(unreachable)? else {
        return Err(DialFailure::Unreachable);
    };
    let bytes = Credential::new(route.statement.as_bytes().to_vec())
        .ok_or(DialFailure::Unreachable)?;
    write_frame(&mut stream, &RelayFrame::Credential { bytes }).map_err(unreachable)?;
    let signature = route
        .identity
        .sign_guest_relay_challenge(&gateway, &nonce)
        .map_err(|_| DialFailure::Unreachable)?;
    write_frame(&mut stream, &RelayFrame::Proof { signature }).map_err(unreachable)?;
    let answer = read_frame(&mut stream).map_err(unreachable)?;
    stream.set_read_timeout(None).map_err(unreachable)?;
    stream.set_write_timeout(None).map_err(unreachable)?;
    match answer {
        RelayFrame::Joined => Ok(stream),
        RelayFrame::Offline => Err(DialFailure::Away),
        _ => Err(DialFailure::Unreachable),
    }
}
