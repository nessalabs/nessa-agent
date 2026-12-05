//! The phone's link to a hosted organization gateway: one WebSocket to the
//! gateway's `/session`, joined to one end of a loopback TCP pair. Each text
//! message the gateway sends is written to the pair as one length-prefixed
//! frame, and each frame the phone writes leaves as one text message. So the
//! other end carries the same framing a native gateway's product channel
//! does, and the phone's product session keeps its deadlines, stop and drain.
//!
//! ```text
//! gateway ◀── text messages ──▶ bridge ◀── frames ──▶ loopback socket (ours)
//!                                                    ▲
//!                     the paired loopback socket ────┘ handed to the product session
//! ```
//!
//! The bridge decides nothing: it copies until either side ends, then closes
//! the other, as `tunnel::bridge` does. A message or frame past the limits,
//! or one that is not text, ends it.
use crate::local_product::HostedAddress;
use crate::tunnel::{loopback_pair, platform_tls, Transport};
use futures_util::{SinkExt, StreamExt};
use nessa_protocol::pairing::{
    encode_frame, FrameReader, MAX_PROTECTED_REQUEST_BYTES, MAX_PROTECTED_RESPONSE_BYTES,
};
use nessa_protocol::tunnel::TUNNEL_PING;
use std::io::{Error, ErrorKind, Result as IoResult};
use std::net::SocketAddr;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::protocol::{Message, WebSocketConfig};
use tokio_tungstenite::WebSocketStream;

/// The WebSocket limits the link holds: no message larger than the product
/// frames it carries, and writes sent as they are made.
fn websocket_config() -> WebSocketConfig {
    let largest = MAX_PROTECTED_RESPONSE_BYTES.max(MAX_PROTECTED_REQUEST_BYTES);
    WebSocketConfig::default()
        .max_message_size(Some(largest))
        .max_frame_size(Some(largest))
        .write_buffer_size(0)
}

/// Open `address`'s `/session` within `timeout` and return the loopback
/// socket bridged to it. Over `https://` the gateway's certificate is checked
/// against the platform's trust store; `http://` is only for a loopback
/// host, checked on every address the name resolves to. The bridge runs on
/// a thread of its own until either side ends; dropping the returned socket
/// ends it.
///
/// # Errors
/// The gateway could not be reached, its TLS or WebSocket upgrade failed, a
/// plain address resolved off this machine, or none of it finished within
/// `timeout`.
pub(crate) fn dial(address: &HostedAddress, timeout: Duration) -> IoResult<std::net::TcpStream> {
    let deadline = nessa_timer::clock::os::now()
        .checked_add(timeout)
        .ok_or_else(|| Error::from(ErrorKind::InvalidInput))?;
    let address = address.clone();
    let (sender, opened) = mpsc::channel();
    thread::Builder::new()
        .name("nessa-hosted-link".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = sender.send(Err(error));
                    return;
                }
            };
            runtime.block_on(async move {
                let left = deadline.saturating_duration_since(nessa_timer::clock::os::now());
                let joined = tokio::time::timeout(left, open(&address)).await;
                let (websocket, ours, theirs) = match joined {
                    Ok(Ok(joined)) => joined,
                    Ok(Err(error)) => {
                        let _ = sender.send(Err(error));
                        return;
                    }
                    Err(_) => {
                        let _ = sender.send(Err(Error::from(ErrorKind::TimedOut)));
                        return;
                    }
                };
                // A caller that gave up drops the socket, which ends the bridge.
                if sender.send(Ok(theirs)).is_ok() {
                    bridge(websocket, ours).await;
                }
            });
        })?;
    opened
        .recv_timeout(timeout)
        .map_err(|_| Error::from(ErrorKind::TimedOut))?
}

/// Every address `address` names. A plain origin that resolves anywhere but
/// this machine is refused before anything is dialed.
async fn resolve(address: &HostedAddress) -> IoResult<Vec<SocketAddr>> {
    let resolved =
        tokio::net::lookup_host((address.host().trim_matches(['[', ']']), address.port()))
            .await?
            .collect::<Vec<_>>();
    if !address.tls() && resolved.iter().any(|each| !each.ip().is_loopback()) {
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            "a plain hosted origin must be on this machine",
        ));
    }
    if resolved.is_empty() {
        return Err(Error::from(ErrorKind::NotFound));
    }
    Ok(resolved)
}

type Opened = (
    WebSocketStream<Box<dyn Transport>>,
    TcpStream,
    std::net::TcpStream,
);

async fn open(address: &HostedAddress) -> IoResult<Opened> {
    let resolved = resolve(address).await?;
    let tcp = TcpStream::connect(resolved.as_slice()).await?;
    tcp.set_nodelay(true)?;
    let transport: Box<dyn Transport> = if address.tls() {
        Box::new(platform_tls(address.host(), tcp).await?)
    } else {
        Box::new(tcp)
    };
    let (websocket, _) = tokio_tungstenite::client_async_with_config(
        address.socket_url(),
        transport,
        Some(websocket_config()),
    )
    .await
    .map_err(|error| Error::new(ErrorKind::ConnectionRefused, error))?;
    let (ours, theirs) = loopback_pair(Duration::from_secs(5)).await?;
    Ok((websocket, ours, theirs))
}

/// Copy text messages to frames and frames to text messages until either
/// side ends, then close both.
async fn bridge<S>(websocket: WebSocketStream<S>, socket: TcpStream)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (mut sink, mut messages) = websocket.split();
    let (mut from_socket, mut to_socket) = socket.into_split();
    let inbound = async {
        while let Some(Ok(message)) = messages.next().await {
            match message {
                Message::Text(text) => {
                    let Ok(frame) = encode_frame(MAX_PROTECTED_RESPONSE_BYTES, text.as_bytes())
                    else {
                        break;
                    };
                    if to_socket.write_all(&frame).await.is_err() {
                        break;
                    }
                }
                // Pongs are answered by the WebSocket itself as it reads.
                Message::Ping(_) | Message::Pong(_) => {}
                Message::Binary(_) | Message::Close(_) | Message::Frame(_) => break,
            }
        }
    };
    let outbound = async {
        let mut frames = FrameReader::new(MAX_PROTECTED_REQUEST_BYTES);
        let mut ping =
            tokio::time::interval_at(nessa_timer::clock::now() + TUNNEL_PING, TUNNEL_PING);
        while let Ok(buffer) = frames.unfilled() {
            let read = tokio::select! {
                read = from_socket.read(buffer) => Some(read),
                _ = ping.tick() => None,
            };
            let Some(read) = read else {
                if sink.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
                continue;
            };
            let count = match read {
                Ok(0) | Err(_) => break,
                Ok(count) => count,
            };
            let body = match frames.filled(count) {
                Ok(Some(body)) => body,
                Ok(None) => continue,
                Err(_) => break,
            };
            let Ok(text) = String::from_utf8(body) else {
                break;
            };
            if sink.send(Message::text(text)).await.is_err() {
                break;
            }
        }
        // Tell the gateway the session is over, as a TCP close would.
        let _ = sink.send(Message::Close(None)).await;
        let _ = sink.close().await;
    };
    // Whichever direction ends first ends the bridge; dropping the other
    // half closes the socket and the WebSocket's transport.
    tokio::select! {
        () = inbound => {}
        () = outbound => {}
    }
}

#[cfg(test)]
#[path = "../tests/hosted_link/bridge.rs"]
mod tests;
