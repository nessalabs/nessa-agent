use async_trait::async_trait;
use nessa_local_pages::THIS_COMPUTER;
use std::{io, net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::watch,
};

pub trait PreviewStream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> PreviewStream for T {}

pub struct ConnectedPeer {
    pub stream: Box<dyn PreviewStream>,
    pub service: SocketAddr,
    pub client: SocketAddr,
}

#[async_trait]
pub trait PreviewConnections: Send + Sync {
    async fn connect(&self, target: SocketAddr) -> io::Result<ConnectedPeer>;
    async fn held_by(
        &self,
        group: u32,
        service: SocketAddr,
        client: SocketAddr,
    ) -> io::Result<bool>;
}

pub(super) async fn connect_owned(
    connections: &dyn PreviewConnections,
    port: u16,
    lifetime: &watch::Receiver<u32>,
) -> Option<Box<dyn PreviewStream>> {
    let mut scope = lifetime.clone();
    let group = *scope.borrow();
    let opening = async {
        for ip in THIS_COMPUTER {
            let Ok(peer) = connections.connect(SocketAddr::new(ip, port)).await else {
                continue;
            };
            for attempt in 1..=8 {
                match connections.held_by(group, peer.service, peer.client).await {
                    Ok(true) => return Some(peer.stream),
                    Ok(false) if attempt < 8 => {
                        nessa_timer::clock::sleep(Duration::from_millis(25)).await
                    }
                    _ => break,
                }
            }
        }
        None
    };
    tokio::select! {
        biased;
        _ = scope.changed() => None,
        peer = opening => peer.filter(|_| matches!(lifetime.has_changed(), Ok(false))),
    }
}

#[cfg(test)]
mod tests;
