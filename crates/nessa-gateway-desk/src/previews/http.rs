use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use futures_util::SinkExt;
use nessa_timer::clock::timeout;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

use super::{Held, NotShown, PreviewStream, Previews, StreamPlace};

const LARGEST_FRAME: usize = 64 * 1024;
const PINGS_WITHIN: Duration = Duration::from_secs(25);
const PONG_MAY_TAKE: Duration = Duration::from_secs(3);

fn status(why: NotShown) -> StatusCode {
    match why {
        NotShown::NoSuchTicket => StatusCode::UNAUTHORIZED,
        NotShown::NotAllowed => StatusCode::FORBIDDEN,
        NotShown::OutOfTurn => StatusCode::CONFLICT,
        NotShown::TooManyStreams => StatusCode::TOO_MANY_REQUESTS,
    }
}

fn ticket(headers: &HeaderMap) -> Option<Uuid> {
    let given = headers.get("authorization")?.to_str().ok()?;
    Uuid::parse_str(given.strip_prefix("Bearer ")?).ok()
}

pub fn preview_routes(previews: Arc<Previews>) -> Router {
    Router::new()
        .route("/preview/{channel}", get(upgrade))
        .with_state(previews)
}

async fn upgrade(
    State(previews): State<Arc<Previews>>,
    Path(channel): Path<String>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if headers.contains_key("origin") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(ticket) = ticket(&headers) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let ws = ws
        .max_message_size(LARGEST_FRAME)
        .max_frame_size(LARGEST_FRAME);
    match channel.as_str() {
        "control" => match previews.hold(ticket).await {
            Ok(held) => ws.on_upgrade(move |socket| keep_open(socket, held)),
            Err(why) => status(why).into_response(),
        },
        "stream" => match previews.connect(ticket).await {
            Ok((stream, place)) => ws.on_upgrade(move |socket| carry(socket, stream, place)),
            Err(why) => status(why).into_response(),
        },
        _ => StatusCode::CONFLICT.into_response(),
    }
}

async fn keep_open(mut socket: WebSocket, held: Held) {
    loop {
        tokio::select! {
            frame = timeout(PINGS_WITHIN, socket.recv()) => {
                let Ok(Some(Ok(Message::Ping(_)))) = frame else { return };
                let Ok(Ok(())) = timeout(PONG_MAY_TAKE, socket.flush()).await else { return };
            }
            () = held.closed() => return,
        }
    }
}

async fn carry(socket: WebSocket, stream: Box<dyn PreviewStream>, mut place: StreamPlace) {
    tokio::select! {
        () = bridge(socket, stream) => {}
        () = place.ends() => {}
    }
}

async fn bridge(mut socket: WebSocket, mut stream: Box<dyn PreviewStream>) {
    let mut buffer = [0; 16384];
    loop {
        tokio::select! {
            frame = socket.recv() => match frame {
                Some(Ok(Message::Binary(data))) => {
                    if stream.write_all(&data).await.is_err() {
                        return;
                    }
                }
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                _ => return,
            },
            read = stream.read(&mut buffer) => match read {
                Ok(n) if n > 0 => {
                    let data = Message::Binary(buffer[..n].to_vec().into());
                    if socket.send(data).await.is_err() {
                        return;
                    }
                }
                _ => return,
            },
        }
    }
}
