use super::application::{DialFailure, GuestDialer, GuestLink, GuestRoute};
use futures_util::future::BoxFuture;
use nessa_auth::adapters::pairing::{
    spki_of, FilePairingState, GatewayTrust, NativeIdentity, NativeTransport, OsEntropy,
};
use nessa_auth::application::pairing::{GatewayKeyStore, PrivateStateError};
use nessa_auth::application::ports::Clock;
use nessa_auth::domain::AudienceId;
use nessa_device_pairing::infrastructure::GatewayIdentityError;
use nessa_protocol::clock::Clock as MonotonicClock;
use nessa_protocol::pairing::socket::{DeadlineStream, WakeEndpoint};
use nessa_protocol::pairing::wire::{encode_request, NativePairingRequest};
use nessa_protocol::pairing::EnrollmentChannel;
use nessa_protocol::relay::wire::{join, GuestJoin};
use nessa_protocol::relay::{Credential, RelayRefusal, JOIN_DEADLINE};
use std::io::Error;
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

pub const GUEST_KEY_DIRECTORY: &str = "native-guest";

const RELAY_CONNECT: Duration = Duration::from_secs(5);

/// Why the gateway's native guest key could not be restored or created.
#[derive(Debug)]
pub enum GuestKeyFailure {
    /// Opening or writing the private pairing state failed.
    PrivateState(PrivateStateError),
    /// Restoring or generating the native guest identity failed.
    Identity(GatewayIdentityError),
}

pub fn restore_guest_key(
    root: &Path,
    gateway: &AudienceId,
    clock: &dyn Clock,
) -> Result<Arc<NativeIdentity>, GuestKeyFailure> {
    let keys = FilePairingState::open(root, Path::new(GUEST_KEY_DIRECTORY))
        .map_err(GuestKeyFailure::PrivateState)?;
    if let Some(seed) = keys
        .restore_gateway_key(gateway, clock)
        .map_err(GuestKeyFailure::PrivateState)?
    {
        return NativeIdentity::restore(seed)
            .map(Arc::new)
            .map_err(|error| GuestKeyFailure::Identity(GatewayIdentityError::Crypto(error)));
    }
    let identity = NativeIdentity::generate(&mut OsEntropy)
        .map_err(|error| GuestKeyFailure::Identity(GatewayIdentityError::Crypto(error)))?;
    keys.save_gateway_key(identity.key_material(), gateway, clock)
        .map_err(GuestKeyFailure::PrivateState)?;
    Ok(Arc::new(identity))
}

pub struct RelayGuestDialer {
    identity: Arc<NativeIdentity>,
    clock: Arc<dyn MonotonicClock>,
}

impl RelayGuestDialer {
    pub fn new(identity: Arc<NativeIdentity>, clock: Arc<dyn MonotonicClock>) -> Self {
        Self { identity, clock }
    }
}

impl GuestDialer for RelayGuestDialer {
    fn dial(&self, route: GuestRoute) -> BoxFuture<'static, Result<GuestLink, DialFailure>> {
        let clock = self.clock.clone();
        let identity = self.identity.clone();
        Box::pin(async move {
            let stream = relay_leg(&route, identity.clone()).await?;
            let joined = nessa_telemetry::blocking(move || {
                let peer = stream.peer_addr().map_err(|_| DialFailure::Unreachable)?;
                let (stream, _deadline) =
                    DeadlineStream::new(stream, clock, WakeEndpoint::new(peer))
                        .map_err(|_| DialFailure::Unreachable)?;
                let transport = NativeTransport::connect(
                    stream,
                    &identity,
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

async fn relay_leg(
    route: &GuestRoute,
    identity: Arc<NativeIdentity>,
) -> Result<TcpStream, DialFailure> {
    let joining = async {
        let mut stream = tokio::net::TcpStream::connect(route.relay.as_str()).await?;
        stream.set_nodelay(true)?;
        let credential = Credential::new(route.statement.as_bytes().to_vec())
            .ok_or_else(|| Error::from(std::io::ErrorKind::InvalidInput))?;
        let gateway = *route.gateway.bytes();
        let sign =
            move |nonce: &[u8; 32]| identity.sign_guest_relay_challenge(&gateway, nonce).ok();
        join(
            &mut stream,
            gateway,
            Some(GuestJoin {
                credential,
                sign: &sign,
            }),
        )
        .await?;
        let stream = stream.into_std()?;
        stream.set_nonblocking(false)?;
        Ok::<_, Error>(stream)
    };
    match nessa_timer::clock::timeout(RELAY_CONNECT + JOIN_DEADLINE, joining).await {
        Ok(Ok(stream)) => Ok(stream),
        Ok(Err(error)) if RelayRefusal::carried(&error) == Some(RelayRefusal::Offline) => {
            Err(DialFailure::Away)
        }
        _ => Err(DialFailure::Unreachable),
    }
}
