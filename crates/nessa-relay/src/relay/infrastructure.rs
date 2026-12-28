use super::application::{OrgAdmission, Relay, RelayEntropy, RelayProofs};
use nessa_auth_pairing::{
    adapters::org_statement::open, adapters::pairing::verify_guest_relay_proof,
    adapters::pairing::verify_relay_proof, domain::pairing::DeviceKey,
};
use nessa_auth_ports::{
    application::ports::Clock, domain::org_statement::accept_guest_session,
    domain::org_statement::accept_registration, domain::org_statement::OrgTrust,
    domain::org_statement::StatementBody, domain::OrganizationId,
};
use nessa_protocol::relay::{Credential, GatewayKey};
use nessa_timer::Timer;
use socket2::{SockRef, TcpKeepalive};
use std::{future::Future, sync::Arc, time::Duration};
use tokio::{
    net::{TcpListener, TcpStream},
    task::JoinSet,
};

const KEEPALIVE: Duration = Duration::from_secs(60);
const ACCEPT_PAUSE: Duration = Duration::from_millis(100);

pub struct OsRelayEntropy;

impl RelayEntropy for OsRelayEntropy {
    fn fill(&self, bytes: &mut [u8]) {
        getrandom::fill(bytes).expect("the operating system's random source failed");
    }
}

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
