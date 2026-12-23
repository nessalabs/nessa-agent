//! The relay's listening socket and its random source.
use super::application::{OrgAdmission, Relay, RelayEntropy, RelayProofs};
use crate::timer::Timer;
use nessa_auth::{
    adapters::{
        org_statement::open,
        pairing::{verify_guest_relay_proof, verify_relay_proof},
    },
    application::ports::Clock,
    domain::{
        org_statement::{accept_guest_session, accept_registration, OrgTrust, StatementBody},
        pairing::DeviceKey,
        OrganizationId,
    },
};
use nessa_protocol::relay::{Credential, GatewayKey};
use socket2::{SockRef, TcpKeepalive};
use std::{future::Future, sync::Arc, time::Duration};
use tokio::{
    net::{TcpListener, TcpStream},
    task::JoinSet,
};

/// How long a connection may sit silent before TCP starts asking whether
/// the other end is still there. A joined pair has no idle limit of its
/// own, so this is what ends one whose end went away without a word.
const KEEPALIVE: Duration = Duration::from_secs(60);
/// Pause after a failed accept: the process may be out of descriptors, and
/// trying again at once would spin.
const ACCEPT_PAUSE: Duration = Duration::from_millis(100);

/// The operating system's random source.
pub struct OsRelayEntropy;

impl RelayEntropy for OsRelayEntropy {
    fn fill(&self, bytes: &mut [u8]) {
        // A relay that cannot draw a challenge or a token cannot work safely.
        getrandom::fill(bytes).expect("the operating system's random source failed");
    }
}

/// The gateway key's Ed25519 signature, checked as nessa-auth makes it.
pub struct Ed25519Proofs;

impl RelayProofs for Ed25519Proofs {
    fn verify(&self, key: &GatewayKey, challenge: &[u8; 32], signature: &[u8; 64]) -> bool {
        verify_relay_proof(key, challenge, signature)
    }
}

pub struct OrgStatements {
    organization: OrganizationId,
    keys: Vec<DeviceKey>,
    clock: Arc<dyn Clock>,
}

impl OrgStatements {
    pub fn new(organization: OrganizationId, keys: Vec<DeviceKey>, clock: Arc<dyn Clock>) -> Self {
        Self {
            organization,
            keys,
            clock,
        }
    }

    fn trust(&self) -> OrgTrust<'_> {
        OrgTrust {
            organization: &self.organization,
            keys: &self.keys,
        }
    }
}

impl OrgAdmission for OrgStatements {
    fn registration(&self, key: &GatewayKey, credential: &Credential) -> bool {
        let Some(Ok(verified)) = credential.text().map(open) else {
            return false;
        };
        accept_registration(
            &verified,
            &self.trust(),
            &DeviceKey::new(*key),
            None,
            self.clock.unix_milliseconds(),
        )
        .is_ok()
    }

    fn guest(
        &self,
        key: &GatewayKey,
        credential: &Credential,
        challenge: &[u8; 32],
        signature: &[u8; 64],
    ) -> bool {
        let Some(Ok(verified)) = credential.text().map(open) else {
            return false;
        };
        let StatementBody::GuestSession { guest_key, .. } = verified.statement().body() else {
            return false;
        };
        verify_guest_relay_proof(guest_key.bytes(), key, challenge, signature)
            && accept_guest_session(
                &verified,
                &self.trust(),
                &DeviceKey::new(*key),
                guest_key,
                None,
                self.clock.unix_milliseconds(),
            )
            .is_ok()
    }
}

/// Accept on `listener` and hand every connection to `relay`, until `stop`
/// completes; then close every connection still open.
///
/// A connection past the relay's connection limit is closed unread. A
/// failed accept is logged and retried after a pause: the relay serves
/// every peer through one socket and gives up on none of them for another's
/// fault.
pub async fn serve_tcp(
    listener: TcpListener,
    relay: Arc<Relay<TcpStream>>,
    timer: Arc<dyn Timer>,
    stop: impl Future<Output = ()>,
) {
    let mut connections = JoinSet::new();
    tokio::pin!(stop);
    loop {
        tokio::select! {
            biased;
            () = &mut stop => break,
            Some(_) = connections.join_next(), if !connections.is_empty() => {}
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    let Some(permit) = relay.admit() else {
                        tracing::debug!("relay at its connection limit; closed one");
                        continue;
                    };
                    // Small preamble frames go out at once.
                    let _ = stream.set_nodelay(true);
                    let _ = SockRef::from(&stream)
                        .set_tcp_keepalive(&TcpKeepalive::new().with_time(KEEPALIVE));
                    connections.spawn(relay.clone().handle(stream, permit));
                }
                Err(error) => {
                    tracing::warn!(kind = ?error.kind(), "relay accept failed; pausing");
                    tokio::select! {
                        biased;
                        () = &mut stop => break,
                        () = timer.sleep(ACCEPT_PAUSE) => {}
                    }
                }
            },
        }
    }
    connections.shutdown().await;
}

#[cfg(test)]
#[path = "../../tests/relay/tcp.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/relay/org_statements.rs"]
mod org_statements_tests;
