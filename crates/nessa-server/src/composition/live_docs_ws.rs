use axum::{
    extract::{
        ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade},
        State,
    },
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use nessa_auth::{
    application::ports::{AccessReader, CredentialEvidence, CredentialVerifier, PersonStanding},
    domain::{AppNamespace, AudienceId},
};
use nessa_browser_sessions::served_origin::{BearerOrigin, ServedOrigin};
use nessa_docs_core::binary_sync::{MAX_DOC_ID_BYTES, MAX_FRAME_PAYLOAD};
use nessa_gateway_cloud::live_docs::{DocHub, DocOwner};
use nessa_timer::clock::{self, Instant};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use uuid::Uuid;

pub const LIVE_DOCS_WS_PATH: &str = "/ws/live-docs";
pub const LIVE_DOCS_TICKET_PATH: &str = "/ws/live-docs/ticket";
const MAX_WS_MESSAGE_BYTES: usize = MAX_FRAME_PAYLOAD + MAX_DOC_ID_BYTES + 16;
const TICKET_TTL: Duration = Duration::from_secs(30);
const MAX_PENDING_TICKETS: usize = 4096;
const POLICY_CLOSE_CODE: u16 = 1008;

#[derive(Clone)]
pub struct BinaryWsAuth {
    pub verifier: Arc<dyn CredentialVerifier>,
    pub access: Arc<dyn AccessReader>,
    pub audience: AudienceId,
}

#[derive(Serialize)]
struct TicketResponse {
    ticket: String,
}

#[derive(Default)]
pub struct BinaryDocTickets {
    pending: Mutex<HashMap<Uuid, (DocOwner, Instant)>>,
}

impl BinaryDocTickets {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mint(&self, owner: DocOwner) -> Option<Uuid> {
        let now = clock::now();
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        pending.retain(|_, (_, expires)| *expires > now);
        if pending.len() >= MAX_PENDING_TICKETS {
            return None;
        }
        let ticket = Uuid::new_v4();
        pending.insert(ticket, (owner, now + TICKET_TTL));
        Some(ticket)
    }

    pub fn take(&self, ticket: Uuid) -> Option<DocOwner> {
        let now = clock::now();
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let (owner, expires) = pending.remove(&ticket)?;
        (expires > now).then_some(owner)
    }
}

#[derive(Clone)]
struct LiveDocsWsState {
    hub: DocHub,
    tickets: Arc<BinaryDocTickets>,
    auth: Option<BinaryWsAuth>,
    served: ServedOrigin,
    said_within: Duration,
}

pub fn router(
    hub: DocHub,
    tickets: Arc<BinaryDocTickets>,
    auth: Option<BinaryWsAuth>,
    served: ServedOrigin,
    said_within: Duration,
) -> Router {
    let state = LiveDocsWsState {
        hub,
        tickets,
        auth,
        served,
        said_within,
    };
    Router::new()
        .route(LIVE_DOCS_TICKET_PATH, post(issue_ticket))
        .route(LIVE_DOCS_WS_PATH, get(upgrade))
        .with_state(state)
}

async fn issue_ticket(headers: HeaderMap, State(state): State<LiveDocsWsState>) -> Response {
    if state.served.bearer(&headers) == BearerOrigin::Refused {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(auth) = &state.auth else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let Some(token) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Ok(evidence) = CredentialEvidence::new(token.as_bytes().to_vec()) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Ok(verified) = auth.verifier.verify(&evidence, &auth.audience).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Ok(snapshot) = auth.access.read(&verified.credential_id).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !matches!(snapshot.revocation_fact(), Ok(None))
        || !snapshot.membership.is_active()
        || snapshot.standing != PersonStanding::Active
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let owner = DocOwner {
        organization: snapshot.credential.organization_id().clone(),
        principal: snapshot.credential.principal_id().clone(),
        app: AppNamespace::DEFAULT,
        surface: "binary-ws".into(),
    };
    let Some(ticket) = state.tickets.mint(owner) else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(TicketResponse {
            ticket: ticket.to_string(),
        }),
    )
        .into_response()
}

async fn upgrade(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    State(state): State<LiveDocsWsState>,
) -> Response {
    if state.served.bearer(&headers) == BearerOrigin::Refused {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(MAX_WS_MESSAGE_BYTES)
        .max_frame_size(MAX_WS_MESSAGE_BYTES)
        .on_upgrade(move |socket| serve(socket, state))
        .into_response()
}

async fn read_ticket(socket: &mut WebSocket) -> Option<Uuid> {
    loop {
        match socket.recv().await?.ok()? {
            Message::Text(word) => return Uuid::parse_str(word.as_str()).ok(),
            Message::Ping(_) | Message::Pong(_) => {}
            Message::Binary(_) | Message::Close(_) => return None,
        }
    }
}

async fn close_with_reason(socket: &mut WebSocket, reason: &'static str) {
    let _ = socket
        .send(Message::Close(Some(CloseFrame {
            code: POLICY_CLOSE_CODE,
            reason: reason.into(),
        })))
        .await;
}

async fn serve(mut socket: WebSocket, state: LiveDocsWsState) {
    let ticket = clock::timeout(state.said_within, read_ticket(&mut socket))
        .await
        .ok()
        .flatten();
    let Some(owner) = ticket.and_then(|id| state.tickets.take(id)) else {
        close_with_reason(&mut socket, "unauthorized").await;
        return;
    };
    let (session, mut outbound) = state.hub.connect_binary(owner);
    loop {
        tokio::select! {
            biased;
            frame = outbound.recv() => {
                let Some(frame) = frame else {
                    break;
                };
                if socket.send(Message::Binary(frame.into())).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Binary(bytes))) => {
                        match session.handle_bytes(&bytes).await {
                            Ok(Some(reply)) => {
                                if socket.send(Message::Binary(reply.into())).await.is_err() {
                                    break;
                                }
                            }
                            Ok(None) => {}
                            Err(_) => {
                                close_with_reason(&mut socket, "invalid sync frame").await;
                                break;
                            }
                        }
                    }
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                    Some(Ok(Message::Text(_) | Message::Close(_))) | Some(Err(_)) | None => break,
                }
            }
        }
    }
    session.close().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::{SinkExt, StreamExt};
    use nessa_auth::domain::{AppNamespace, OrganizationId, PrincipalId};
    use nessa_docs::{
        application::{AccessAsk, DocMerge, DocPorts, LiveDocs},
        domain::{DocId, PersonId, WriterId},
        infrastructure::YrsMerge,
        stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions},
    };
    use nessa_docs_core::binary_sync::{SyncFrame, SyncMessage};
    use tokio::net::TcpListener;
    use tokio_tungstenite::{connect_async, tungstenite::Message as WsMessage};

    fn owner(person: &str) -> DocOwner {
        DocOwner {
            organization: OrganizationId::new("org").unwrap(),
            principal: PrincipalId::new(person).unwrap(),
            app: AppNamespace::DEFAULT,
            surface: "desktop".into(),
        }
    }

    #[tokio::test]
    async fn binary_ws_route_authenticates_tickets_and_syncs_two_live_clients() {
        let doc = DocId::new("ws-doc-1");
        let access = MemoryAccess::default();
        for person in ["alice", "bob"] {
            access.allow(&doc, &PersonId::new(person), Some(AccessAsk::Write));
        }
        let versions = MemoryVersions::new(200);
        versions.publish(&doc, "hello");
        let docs = Arc::new(LiveDocs::new(DocPorts {
            merge: Arc::new(YrsMerge),
            log: Arc::new(MemoryDocLog::default()),
            versions: Arc::new(versions),
            access: Arc::new(access),
            clock: Arc::new(ManualClock::default()),
            document_bytes: 1024 * 1024,
        }));
        let hub = DocHub::new(docs, None);
        let tickets = Arc::new(BinaryDocTickets::new());
        let app = router(
            hub,
            tickets.clone(),
            None,
            ServedOrigin::Loopback,
            Duration::from_secs(5),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let url = format!("ws://{addr}{LIVE_DOCS_WS_PATH}");

        let (mut bad_ws, _) = connect_async(&url).await.unwrap();
        bad_ws
            .send(WsMessage::Text(Uuid::new_v4().to_string().into()))
            .await
            .unwrap();
        let closed = bad_ws.next().await;
        assert!(matches!(closed, Some(Ok(WsMessage::Close(_))) | None));

        let alice_ticket = tickets.mint(owner("alice")).unwrap();
        let bob_ticket = tickets.mint(owner("bob")).unwrap();

        let (mut alice_ws, _) = connect_async(&url).await.unwrap();
        alice_ws
            .send(WsMessage::Text(alice_ticket.to_string().into()))
            .await
            .unwrap();
        let (mut bob_ws, _) = connect_async(&url).await.unwrap();
        bob_ws
            .send(WsMessage::Text(bob_ticket.to_string().into()))
            .await
            .unwrap();

        let join = SyncFrame::new(doc.as_str(), SyncMessage::sync_step_1([]).unwrap())
            .unwrap()
            .encode();
        alice_ws
            .send(WsMessage::Binary(join.clone().into()))
            .await
            .unwrap();
        let alice_reply = match alice_ws.next().await.unwrap().unwrap() {
            WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
            other => panic!("expected binary SyncStep2, got {other:?}"),
        };
        let alice_state = match alice_reply.message() {
            SyncMessage::SyncStep2(payload) => payload.as_bytes().to_vec(),
            other => panic!("expected SyncStep2, got {other:?}"),
        };

        bob_ws.send(WsMessage::Binary(join.into())).await.unwrap();
        let bob_reply = match bob_ws.next().await.unwrap().unwrap() {
            WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
            other => panic!("expected binary SyncStep2, got {other:?}"),
        };
        let bob_state = match bob_reply.message() {
            SyncMessage::SyncStep2(payload) => payload.as_bytes().to_vec(),
            other => panic!("expected SyncStep2, got {other:?}"),
        };

        let mut alice_doc = YrsMerge.open(WriterId::new(1)).unwrap();
        alice_doc.merge(&alice_state).unwrap();
        assert_eq!(alice_doc.text(), "hello");

        let mut bob_doc = YrsMerge.open(WriterId::new(2)).unwrap();
        bob_doc.merge(&bob_state).unwrap();
        assert_eq!(bob_doc.text(), "hello");

        let awareness = SyncFrame::new(
            doc.as_str(),
            SyncMessage::awareness(b"cursor:3".to_vec()).unwrap(),
        )
        .unwrap()
        .encode();
        alice_ws
            .send(WsMessage::Binary(awareness.into()))
            .await
            .unwrap();
        let bob_msg = clock::timeout(Duration::from_secs(2), bob_ws.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let bob_frame = match bob_msg {
            WsMessage::Binary(bytes) => SyncFrame::decode(&bytes).unwrap(),
            other => panic!("expected binary awareness, got {other:?}"),
        };
        assert_eq!(
            bob_frame.message(),
            &SyncMessage::awareness(b"cursor:3".to_vec()).unwrap()
        );

        let _ = alice_ws.close(None).await;
        let _ = bob_ws.close(None).await;
        server.abort();
    }
}
