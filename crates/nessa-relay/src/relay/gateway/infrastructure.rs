use super::application::{PortFuture, RelayAdmission, RelayDial, RelayKey, Relayed};
use nessa_auth_ports::application::org_relay::OrgRelayServe;
use nessa_device_pairing::infrastructure::{
    Accepted, EnrollmentAccept, GatewayPairing, NativeEnrollmentConnections, RelayPermit,
};
use nessa_protocol::relay::GatewayKey;
use socket2::{SockRef, TcpKeepalive};
use std::{io, sync::Arc, time::Duration};
use tokio::{
    net::TcpStream,
    sync::{mpsc, watch},
};

const KEEPALIVE: Duration = Duration::from_secs(60);

pub struct TcpRelayDial(pub String);

impl RelayDial<TcpStream> for TcpRelayDial {
    fn dial(&self) -> PortFuture<'_, io::Result<TcpStream>> {
        Box::pin(dial_tcp(self.0.clone()))
    }
}

pub struct OrgRelayDial(pub watch::Receiver<Option<OrgRelayServe>>);

impl RelayDial<TcpStream> for OrgRelayDial {
    fn dial(&self) -> PortFuture<'_, io::Result<TcpStream>> {
        let relay = self.0.borrow().as_ref().map(|serve| serve.relay.clone());
        Box::pin(async move {
            let relay = relay.ok_or_else(|| io::Error::from(io::ErrorKind::NotConnected))?;
            dial_tcp(relay).await
        })
    }
}

async fn dial_tcp(address: String) -> io::Result<TcpStream> {
    let stream = TcpStream::connect(address.as_str()).await?;
    stream.set_nodelay(true)?;
    SockRef::from(&stream).set_tcp_keepalive(&TcpKeepalive::new().with_time(KEEPALIVE))?;
    Ok(stream)
}

pub struct IdentityKey(pub Arc<GatewayPairing>);

impl RelayKey for IdentityKey {
    fn key(&self) -> GatewayKey {
        self.0.identity().public_key()
    }
    fn prove(&self, challenge: &[u8; 32]) -> Option<[u8; 64]> {
        self.0.identity().sign_relay_challenge(challenge).ok()
    }
    fn sign_origin(&self, origin: &[u8]) -> Option<[u8; 64]> {
        self.0.identity().sign_tunnel_origin(origin).ok()
    }
}

impl RelayAdmission<RelayPermit> for NativeEnrollmentConnections {
    fn admit(&self) -> Option<RelayPermit> {
        self.relay_permit()
    }
}

pub struct RelayedAccept<A> {
    socket: A,
    joined: mpsc::Receiver<Relayed<TcpStream, RelayPermit>>,
    open: bool,
}

impl<A> RelayedAccept<A> {
    pub fn new(socket: A, joined: mpsc::Receiver<Relayed<TcpStream, RelayPermit>>) -> Self {
        Self {
            socket,
            joined,
            open: true,
        }
    }
}

impl<A: EnrollmentAccept> EnrollmentAccept for RelayedAccept<A> {
    async fn accept(&mut self) -> Accepted {
        loop {
            tokio::select! {
                accepted = self.socket.accept() => return accepted,
                relayed = self.joined.recv(), if self.open => match relayed {
                    Some(Relayed { stream, permit }) => {
                        return match stream.into_std() {
                            Ok(stream) => Accepted::Relayed(stream, permit),
                            Err(error) => Accepted::ConnectionUnusable(error),
                        };
                    }
                    None => self.open = false,
                },
            }
        }
    }
}
