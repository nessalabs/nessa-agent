use futures_util::{SinkExt, StreamExt};
use nessa_cloud_contract::{LiveMessage, LiveMessageRequest};
use nessa_timer::clock;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio_tungstenite::{tungstenite::Message, MaybeTlsStream, WebSocketStream};

pub(super) type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub(super) const MOST_MESSAGE_BYTES: usize = 8 * 1024 * 1024;
const PING_EVERY: Duration = Duration::from_secs(30);
const QUIET_FOR: Duration = Duration::from_secs(75);
const SENDING_FOR: Duration = Duration::from_secs(20);

async fn send(socket: &mut Socket, text: String) -> bool {
    let sent = clock::timeout(SENDING_FOR, socket.send(Message::text(text))).await;
    matches!(sent, Ok(Ok(())))
}

fn read(text: &str) -> Option<LiveMessage> {
    serde_json::from_str(text)
        .inspect_err(|problem| {
            tracing::warn!(%problem, "the live service sent a message that can't be read");
        })
        .ok()
}

pub(super) async fn run(
    mut socket: Socket,
    mut to_send: mpsc::Receiver<LiveMessageRequest>,
    heard: mpsc::Sender<LiveMessage>,
) {
    let mut last_heard = clock::now();
    let mut next_ping = last_heard + PING_EVERY;
    loop {
        tokio::select! {
            message = to_send.recv() => {
                let text = message.and_then(|message| serde_json::to_string(&message).ok());
                let Some(text) = text else {
                    break;
                };
                if !send(&mut socket, text).await {
                    break;
                }
            }
            message = socket.next() => {
                last_heard = clock::now();
                match message {
                    Some(Ok(Message::Text(text))) if text.as_str() == "pong" => {}
                    Some(Ok(Message::Text(text))) => {
                        let Some(message) = read(text.as_str()) else {
                            break;
                        };
                        if heard.send(message).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                    _ => break,
                }
            }
            () = clock::sleep_until(next_ping) => {
                let now = clock::now();
                if now.duration_since(last_heard) > QUIET_FOR
                    || !send(&mut socket, "ping".to_owned()).await
                {
                    break;
                }
                next_ping = now + PING_EVERY;
            }
        }
    }
    let _closed = clock::timeout(SENDING_FOR, socket.close(None)).await;
}
