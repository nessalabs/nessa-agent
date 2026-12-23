use super::slow_line::time_to_carry;
use futures_util::{SinkExt, StreamExt};
use nessa_cloud_contract::{LiveMessage, LiveMessageRequest};
use nessa_timer::clock;
use std::future::Future;
use std::pin::pin;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_tungstenite::{tungstenite::Message, MaybeTlsStream, WebSocketStream};

pub(super) type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub(super) const MOST_MESSAGE_BYTES: usize = 8 * 1024 * 1024;
const PING_EVERY: Duration = Duration::from_secs(30);
const QUIET_FOR: Duration = Duration::from_secs(75);
const CLOSING_FOR: Duration = Duration::from_secs(20);

async fn send<Io: AsyncRead + AsyncWrite + Unpin>(
    socket: &mut WebSocketStream<Io>,
    text: String,
) -> bool {
    let sent = clock::timeout(time_to_carry(text.len()), socket.send(Message::text(text))).await;
    matches!(sent, Ok(Ok(())))
}

fn read(text: &str) -> Option<LiveMessage> {
    serde_json::from_str(text)
        .inspect_err(|problem| {
            tracing::warn!(%problem, "the live service sent a message that can't be read");
        })
        .ok()
}

pub(super) async fn run<Io: AsyncRead + AsyncWrite + Unpin>(
    mut socket: WebSocketStream<Io>,
    mut to_send: mpsc::Receiver<LiveMessageRequest>,
    heard: mpsc::Sender<LiveMessage>,
    leaves: impl Future<Output = ()>,
) {
    let mut leaves = pin!(leaves);
    let mut last_heard = clock::now();
    let mut next_ping = last_heard + PING_EVERY;
    let mut waiting: Option<LiveMessage> = None;
    loop {
        tokio::select! {
            () = &mut leaves => break,
            message = to_send.recv() => {
                let text = message.and_then(|message| serde_json::to_string(&message).ok());
                let Some(text) = text else {
                    break;
                };
                if !send(&mut socket, text).await {
                    break;
                }
            }
            room = heard.reserve(), if waiting.is_some() => {
                let (Ok(room), Some(message)) = (room, waiting.take()) else {
                    break;
                };
                room.send(message);
                last_heard = clock::now();
            }
            message = socket.next(), if waiting.is_none() => {
                last_heard = clock::now();
                match message {
                    Some(Ok(Message::Text(text))) if text.as_str() == "pong" => {}
                    Some(Ok(Message::Text(text))) => {
                        waiting = read(text.as_str());
                        if waiting.is_none() {
                            break;
                        }
                    }
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                    _ => break,
                }
            }
            () = clock::sleep_until(next_ping) => {
                let now = clock::now();
                if (waiting.is_none() && now.duration_since(last_heard) > QUIET_FOR)
                    || !send(&mut socket, "ping".to_owned()).await
                {
                    break;
                }
                next_ping = now + PING_EVERY;
            }
        }
    }
    let _closed = clock::timeout(CLOSING_FOR, socket.close(None)).await;
}

#[cfg(test)]
mod tests;
