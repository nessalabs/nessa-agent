//! A preview ticket is issued on the authenticated product socket. A native
//! control socket holds it open and each browser connection uses one data
//! socket. Closing the control or losing the worker drops all data streams.
mod connections;
mod owned_socket;
use connections::connect_owned;
pub use connections::{ConnectedPeer, PreviewConnections, PreviewStream};
pub use owned_socket::GatewayPreviewConnections;

use super::{
    conversation::caller,
    socket::{admit_now, failure, success},
    ProductRouteState,
};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, State,
    },
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_contract_desk::shapes::{PreviewOpenParams, PreviewOpenResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
use nessa_session_view::domain::ConversationId;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::{watch, Semaphore},
};
use uuid::Uuid;

#[derive(Default, Clone)]
pub(crate) struct Previews(Arc<Mutex<HashMap<Uuid, Arc<Grant>>>>);

struct Grant {
    connections: Arc<dyn PreviewConnections>,
    session: AuthenticatedSession,
    conversation: ConversationId,
    port: u16,
    group: watch::Receiver<u32>,
    attached: AtomicBool,
    closed: watch::Sender<bool>,
    streams: Arc<Semaphore>,
}

async fn still_authorized(state: &ProductRouteState, grant: &Grant) -> bool {
    if admit_now(state, &grant.session, "preview.open")
        .await
        .is_err()
    {
        return false;
    }
    let Some(service) = &state.conversation.service else {
        return false;
    };
    service
        .preview_group(
            &caller(&grant.session, "preview-access".into()),
            &grant.conversation,
        )
        .await
        .is_ok_and(|scope| {
            scope.same_channel(&grant.group) && matches!(scope.has_changed(), Ok(false))
        })
}

async fn connect(grant: &Grant) -> Option<Box<dyn PreviewStream>> {
    let mut closed = grant.closed.subscribe();
    tokio::select! {
        biased;
        _ = closed.wait_for(|closed| *closed) => None,
        stream = connect_owned(grant.connections.as_ref(), grant.port, &grant.group) => stream,
    }
}

pub(super) async fn open(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<PreviewOpenParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let (Ok(id), Ok(port)) = (
        ConversationId::new(&params.conversation_id),
        u16::try_from(params.port),
    ) else {
        return failure(&frame.id, "invalid_request");
    };
    if port == 0 {
        return failure(&frame.id, "invalid_request");
    }
    let Some(service) = &state.conversation.service else {
        return failure(&frame.id, "preview_unavailable");
    };
    let Ok(group) = service
        .preview_group(&caller(session, frame.id.clone()), &id)
        .await
    else {
        return failure(&frame.id, "preview_unavailable");
    };
    let Some(connections) = state.preview_connections.clone() else {
        return failure(&frame.id, "preview_unavailable");
    };
    let grant = Arc::new(Grant {
        connections,
        session: session.clone(),
        conversation: id,
        port,
        group,
        attached: AtomicBool::new(false),
        closed: watch::Sender::new(false),
        streams: Arc::new(Semaphore::new(16)),
    });
    let probe = async {
        let mut stream = connect(&grant).await?;
        stream
            .write_all(
                format!("HEAD / HTTP/1.1\r\nHost: localhost:{port}\r\nConnection: close\r\n\r\n")
                    .as_bytes(),
            )
            .await
            .ok()?;
        let mut prefix = [0; 7];
        stream.read_exact(&mut prefix).await.ok()?;
        (prefix == *b"HTTP/1.").then_some(())
    };
    if nessa_timer::clock::timeout(Duration::from_secs(5), probe)
        .await
        .ok()
        .flatten()
        .is_none()
    {
        return failure(&frame.id, "preview_service_unavailable");
    }
    let ticket = Uuid::new_v4();
    let mut closed = grant.closed.subscribe();
    {
        let Ok(mut map) = state.previews.0.lock() else {
            return failure(&frame.id, "preview_unavailable");
        };
        if map.len() >= 32
            || map
                .values()
                .filter(|existing| existing.group.same_channel(&grant.group))
                .count()
                >= 12
        {
            return failure(&frame.id, "preview_limit");
        }
        map.insert(ticket, grant.clone());
    }
    let registry = state.previews.clone();
    let mut group = grant.group.clone();
    let monitored = state.clone();
    tokio::spawn(async move {
        let deadline = nessa_timer::clock::sleep(Duration::from_secs(15));
        tokio::pin!(deadline);
        let mut check = nessa_timer::clock::interval(Duration::from_secs(1));
        let mut shutdown = monitored.closing.subscribe();
        let cause = loop {
            tokio::select! {
                _=group.changed()=>break "worker closed",
                _=shutdown.changed()=>break "gateway closed",
                _=closed.changed()=>break "control closed",
                _=&mut deadline, if !grant.attached.load(Ordering::Acquire)=>break "control timed out",
                _ = check.tick() => if !still_authorized(&monitored, &grant).await { break "access revoked" }
            }
        };
        if let Ok(mut map) = registry.0.lock() {
            map.remove(&ticket);
        }
        grant.closed.send_replace(true);
        tracing::info!(conversation=%grant.conversation, port=grant.port, principal=%grant.session.context().principal_id().as_str(), cause, "preview closed");
    });
    tracing::info!(conversation=%params.conversation_id,port,principal=%session.context().principal_id().as_str(),"preview admitted");
    success(
        &frame.id,
        &PreviewOpenResult {
            ticket: ticket.to_string(),
        },
    )
}

pub(crate) async fn upgrade(
    State(state): State<ProductRouteState>,
    Path(channel): Path<String>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if headers.contains_key("origin") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let ticket = headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .and_then(|s| Uuid::parse_str(s).ok());
    let grant = ticket.and_then(|key| state.previews.0.lock().ok()?.get(&key).cloned());
    let Some(grant) = grant else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if *grant.closed.borrow()
        || !matches!(grant.group.has_changed(), Ok(false))
        || !still_authorized(&state, &grant).await
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let ws = ws.max_message_size(65536).max_frame_size(65536);
    match channel.as_str() {
        "control" if !grant.attached.swap(true, Ordering::AcqRel) => ws
            .on_failed_upgrade({
                let grant = grant.clone();
                move |_| {
                    grant.closed.send_replace(true);
                }
            })
            .on_upgrade(move |mut socket| async move {
                let mut closed = grant.closed.subscribe();
                loop {
                    tokio::select! {
                        frame = nessa_timer::clock::timeout(Duration::from_secs(25),socket.recv()) => match frame {
                            // Axum queues the matching Pong when a Ping is read.
                            Ok(Some(Ok(Message::Ping(_)))) => {
                                if nessa_timer::clock::timeout(Duration::from_secs(3), futures_util::SinkExt::flush(&mut socket)).await.ok().and_then(Result::ok).is_none() { break }
                            }
                            _ => break,
                        },
                        _ = async { let _ = closed.wait_for(|c| *c).await; } => break,
                    }
                }
                grant.closed.send_replace(true);
            }),
        "stream" if grant.attached.load(Ordering::Acquire) => {
            let Ok(permit) = grant.streams.clone().try_acquire_owned() else {
                return StatusCode::TOO_MANY_REQUESTS.into_response();
            };
            let Some(stream) = connect(&grant).await else {
                return StatusCode::FORBIDDEN.into_response();
            };
            ws.on_upgrade(move |socket| async move {
                let _permit = permit;
                let mut closed = grant.closed.subscribe();
                tokio::select! {_=bridge(socket,stream)=>{},_=closed.wait_for(|c|*c)=>{}}
            })
        }
        _ => StatusCode::CONFLICT.into_response(),
    }
}

async fn bridge(mut socket: WebSocket, mut stream: Box<dyn PreviewStream>) {
    let mut buffer = [0; 16384];
    loop {
        tokio::select! {
            frame=socket.recv()=>match frame {
                Some(Ok(Message::Binary(data)))=>if stream.write_all(&data).await.is_err(){break},
                Some(Ok(Message::Ping(_) | Message::Pong(_)))=>{},
                _=>break
            },
            read=stream.read(&mut buffer)=>match read {
                Ok(n) if n>0=>if socket.send(Message::Binary(buffer[..n].to_vec().into())).await.is_err(){break},
                _=>break
            }
        }
    }
}
