use crate::application::{PeerConnectFuture, PeerConnector};
use nessa_protocol::relay::wire::join;
use nessa_protocol::relay::{GatewayKey, RelayAddress};
use std::future::Future;
use std::io;
use std::net::{SocketAddr, TcpStream};
use std::sync::{Mutex, PoisonError};

pub struct TcpPeerConnector;
impl PeerConnector for TcpPeerConnector {
    fn connect(&self, address: SocketAddr) -> PeerConnectFuture<'_> {
        Box::pin(async move {
            let stream = tokio::net::TcpStream::connect(address).await?;
            blocking(stream)
        })
    }
    fn relay<'a>(&'a self, relay: &'a RelayAddress, key: GatewayKey) -> PeerConnectFuture<'a> {
        Box::pin(relay_leg(relay, key))
    }
}

fn blocking(stream: tokio::net::TcpStream) -> io::Result<TcpStream> {
    let stream = stream.into_std()?;
    stream.set_nonblocking(false)?;
    Ok(stream)
}

pub(super) async fn raced(
    direct: impl Future<Output = io::Result<TcpStream>>,
    relay: Option<impl Future<Output = io::Result<TcpStream>>>,
    head_start: impl Future<Output = ()>,
    refused: &Mutex<Option<io::Error>>,
) -> io::Result<TcpStream> {
    let Some(leg) = relay else {
        return direct.await;
    };
    tokio::pin!(direct);
    let direct_failed = tokio::select! {
        biased;
        connected = &mut direct => match connected {
            Ok(stream) => return Ok(stream),
            Err(_) => true,
        },
        () = head_start => false,
    };
    tokio::pin!(leg);
    if direct_failed {
        return leg.await;
    }
    tokio::select! {
        connected = &mut direct => match connected {
            Ok(stream) => Ok(stream),
            Err(_) => leg.await,
        },
        joined = &mut leg => match joined {
            Ok(stream) => Ok(stream),
            Err(error) => {
                *refused.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
                let connected = direct.await;
                let error = refused.lock().unwrap_or_else(PoisonError::into_inner).take();
                connected.map_err(|direct| error.unwrap_or(direct))
            }
        },
    }
}

async fn relay_leg(address: &RelayAddress, key: GatewayKey) -> io::Result<TcpStream> {
    let mut stream = tokio::net::TcpStream::connect(address.as_str()).await?;
    stream.set_nodelay(true)?;
    join(&mut stream, key, None).await?;
    blocking(stream)
}

#[cfg(test)]
#[path = "../../tests/connector.rs"]
mod tests;
