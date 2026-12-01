//! A connected pair's addresses identify the exact accepted socket whose
//! ownership must be proved before any browser bytes reach the service.
use async_trait::async_trait;
use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    sync::watch,
};

/// The verified stream passed to the HTTP probe or the upgraded data channel.
pub trait PreviewStream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> PreviewStream for T {}

/// Endpoints observed on the connected stream, in server/client order.
pub struct ConnectedPeer {
    pub stream: Box<dyn PreviewStream>,
    pub service: SocketAddr,
    pub client: SocketAddr,
}

/// Host-supplied transport and descriptor lookup for conversation-scoped previews.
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
        for ip in [
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
        ] {
            let Ok(peer) = connections.connect(SocketAddr::new(ip, port)).await else {
                continue;
            };
            // accept(2) may not yet have installed the worker's descriptor.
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
    // Replacing or dropping this worker invalidates even an in-flight dial or
    // ownership check. Recheck before handing off a stream ready on the same poll.
    tokio::select! {
        biased;
        _ = scope.changed() => None,
        peer = opening => peer.filter(|_| matches!(lifetime.has_changed(), Ok(false))),
    }
}

#[cfg(test)]
mod tests;
