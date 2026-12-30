use async_trait::async_trait;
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
    application::{
        authorization::AuthorizeAction,
        credential_admin::AuthRevisionSource,
        ports::{
            AccessError, AccessReader, Clock as AuthClock, CredentialEvidence, CredentialVerifier,
            Decision, PolicyEvaluator,
        },
        session::{admit_session, AuthenticateSession, AuthenticatedSession, ReadCurrentSession},
    },
    domain::{Action, AudienceId, Resource},
};
use nessa_browser_sessions::served_origin::{BearerOrigin, ServedOrigin};
use nessa_docs_core::binary_sync::{
    SyncErrorCode, SyncFrame, SyncMessage, MAX_DOC_ID_BYTES, MAX_FRAME_PAYLOAD,
};
use nessa_gateway_cloud::live_docs::{DocHub, DocOwner};
use nessa_product_values::SharedRefusal;
use nessa_timer::clock::{self, Instant};
use serde::Serialize;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::sync::watch;
use uuid::Uuid;

pub const LIVE_DOCS_WS_PATH: &str = "/ws/live-docs";
pub const LIVE_DOCS_TICKET_PATH: &str = "/ws/live-docs/ticket";
const MAX_WS_MESSAGE_BYTES: usize = MAX_FRAME_PAYLOAD + MAX_DOC_ID_BYTES + 16;
const TICKET_TTL: Duration = Duration::from_secs(30);
const MAX_PENDING_TICKETS: usize = 4096;
const POLICY_CLOSE_CODE: u16 = 1008;

#[async_trait]
pub trait BinaryLibraryDoor: Send + Sync {
    async fn open(&self, session: &AuthenticatedSession) -> Result<(), SharedRefusal>;
}

struct BinaryLibrary(nessa_gateway::product::WhoseLibrary);

#[async_trait]
impl BinaryLibraryDoor for BinaryLibrary {
    async fn open(&self, session: &AuthenticatedSession) -> Result<(), SharedRefusal> {
        self.0.open(session).await
    }
}

#[derive(Clone)]
pub struct BinaryWsAuth {
    pub verifier: Arc<dyn CredentialVerifier>,
    pub access: Arc<dyn AccessReader>,
    pub policy: Arc<dyn PolicyEvaluator>,
    pub clock: Arc<dyn AuthClock>,
    pub audience: AudienceId,
    pub gateway: Resource,
    pub library: Arc<dyn BinaryLibraryDoor>,
    pub revisions: Option<Arc<dyn AuthRevisionSource>>,
    pub closing: Option<watch::Receiver<bool>>,
    pub recheck_interval: Duration,
}

impl BinaryWsAuth {
    pub fn from_product(product: &nessa_gateway::product::ProductRouteState) -> Self {
        Self {
            verifier: product.verifier.clone(),
            access: product.access.clone(),
            policy: product.policy.clone(),
            clock: product.clock.clone(),
            audience: product.audience.clone(),
            gateway: product.gateway.clone(),
            library: Arc::new(BinaryLibrary(nessa_gateway::product::WhoseLibrary::new(
                product.clone(),
            ))),
            revisions: None,
            closing: Some(product.closing.subscribe()),
            recheck_interval: product.settings.current_state_interval(),
        }
    }
}

#[derive(Serialize)]
struct TicketResponse {
    ticket: String,
}

struct PendingTicket {
    owner: DocOwner,
    session: Option<AuthenticatedSession>,
    expires: Instant,
}

#[derive(Default)]
pub struct BinaryDocTickets {
    pending: Mutex<HashMap<Uuid, PendingTicket>>,
}

impl BinaryDocTickets {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mint(&self, owner: DocOwner) -> Option<Uuid> {
        self.mint_entry(owner, None)
    }

    pub fn mint_session(&self, owner: DocOwner, session: AuthenticatedSession) -> Option<Uuid> {
        self.mint_entry(owner, Some(session))
    }

    fn mint_entry(&self, owner: DocOwner, session: Option<AuthenticatedSession>) -> Option<Uuid> {
        let now = clock::now();
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        pending.retain(|_, entry| entry.expires > now);
        if pending.len() >= MAX_PENDING_TICKETS {
            return None;
        }
        let ticket = Uuid::new_v4();
        pending.insert(
            ticket,
            PendingTicket {
                owner,
                session,
                expires: now + TICKET_TTL,
            },
        );
        Some(ticket)
    }

    pub fn take(&self, ticket: Uuid) -> Option<(DocOwner, Option<AuthenticatedSession>)> {
        let now = clock::now();
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = pending.remove(&ticket)?;
        (entry.expires > now).then_some((entry.owner, entry.session))
    }
}

#[derive(Clone)]
struct LiveDocsWsState {
    hub: DocHub,
    tickets: Arc<BinaryDocTickets>,
    auth: Option<BinaryWsAuth>,
    revocations: Option<watch::Receiver<u64>>,
    served: ServedOrigin,
    said_within: Duration,
}

fn spawn_revocation_bridge(auth: &BinaryWsAuth) -> Option<watch::Receiver<u64>> {
    let rx = auth.revisions.as_ref()?.subscribe().ok()?;
    let (tx, watch_rx) = watch::channel(0u64);
    drop(nessa_telemetry::blocking(move || {
        while let Ok(revision) = rx.recv() {
            if tx.is_closed() {
                break;
            }
            tx.send_replace(revision);
        }
    }));
    Some(watch_rx)
}

pub fn router(
    hub: DocHub,
    tickets: Arc<BinaryDocTickets>,
    auth: Option<BinaryWsAuth>,
    served: ServedOrigin,
    said_within: Duration,
) -> Router {
    let revocations = auth.as_ref().and_then(spawn_revocation_bridge);
    let state = LiveDocsWsState {
        hub,
        tickets,
        auth,
        revocations,
        served,
        said_within,
    };
    Router::new()
        .route(LIVE_DOCS_TICKET_PATH, post(issue_ticket))
        .route(LIVE_DOCS_WS_PATH, get(upgrade))
        .with_state(state)
}

fn status_for_access(error: AccessError) -> StatusCode {
    match error {
        AccessError::InvalidCredential
        | AccessError::CredentialExpired
        | AccessError::IdentityMismatch => StatusCode::UNAUTHORIZED,
        AccessError::Denied
        | AccessError::CredentialRevoked
        | AccessError::InactiveMembership
        | AccessError::StaleRevision => StatusCode::FORBIDDEN,
        AccessError::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
    }
}

fn status_for_library(refusal: SharedRefusal) -> StatusCode {
    match refusal {
        SharedRefusal::NotSignedIn => StatusCode::UNAUTHORIZED,
        SharedRefusal::NotAllowed => StatusCode::FORBIDDEN,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    }
}

fn docs_action(name: &'static str) -> Action {
    Action::new(name).expect("static docs action is valid")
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
    let session = match (AuthenticateSession {
        policy: auth.policy.as_ref(),
        verifier: auth.verifier.as_ref(),
        access: auth.access.as_ref(),
        clock: auth.clock.as_ref(),
    })
    .execute(&evidence, &auth.audience)
    .await
    {
        Ok(session) => session,
        Err(error) => return status_for_access(error).into_response(),
    };
    let read_decision = (AuthorizeAction {
        access: auth.access.as_ref(),
        clock: auth.clock.as_ref(),
        policy: auth.policy.as_ref(),
    })
    .execute(&session, &docs_action("docs.read"), &auth.gateway)
    .await;
    match read_decision {
        Ok(Decision::Allow) => {}
        Ok(Decision::Deny) => return StatusCode::FORBIDDEN.into_response(),
        Err(error) => return status_for_access(error).into_response(),
    }
    if let Err(refusal) = auth.library.open(&session).await {
        return status_for_library(refusal).into_response();
    }
    let owner = DocOwner {
        organization: session.context().organization_id().clone(),
        principal: session.context().principal_id().clone(),
        app: session.context().app_namespace().clone(),
        surface: session.context().credential_id().as_str().to_owned(),
    };
    let Some(ticket) = state.tickets.mint_session(owner, session) else {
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

const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

async fn close_with_reason(socket: &mut WebSocket, reason: &'static str) {
    let _ = clock::timeout(
        WRITE_TIMEOUT,
        socket.send(Message::Close(Some(CloseFrame {
            code: POLICY_CLOSE_CODE,
            reason: reason.into(),
        }))),
    )
    .await;
}

async fn send_binary(socket: &mut WebSocket, bytes: Vec<u8>) -> bool {
    matches!(
        clock::timeout(WRITE_TIMEOUT, socket.send(Message::Binary(bytes.into()))).await,
        Ok(Ok(()))
    )
}

enum FrameAuth {
    Allowed,
    Denied,
    SessionEnded(&'static str),
}

fn close_reason_for(error: AccessError) -> &'static str {
    match error {
        AccessError::CredentialRevoked => "credential_revoked",
        AccessError::CredentialExpired => "credential_expired",
        AccessError::InactiveMembership => "inactive_membership",
        _ => "session_ended",
    }
}

async fn verify_standing(
    auth: &BinaryWsAuth,
    session: &AuthenticatedSession,
) -> Result<(), &'static str> {
    let snapshot = (ReadCurrentSession {
        access: auth.access.as_ref(),
        clock: auth.clock.as_ref(),
    })
    .execute(session)
    .await
    .map_err(close_reason_for)?;
    admit_session(auth.policy.as_ref(), &snapshot).map_err(close_reason_for)?;
    let decision = auth
        .policy
        .evaluate(
            session.context(),
            &docs_action("docs.read"),
            &auth.gateway,
            &snapshot,
        )
        .map_err(close_reason_for)?;
    if decision != Decision::Allow {
        return Err("forbidden");
    }
    Ok(())
}

async fn authorize_frame(
    auth: &BinaryWsAuth,
    session: &AuthenticatedSession,
    action: &'static str,
) -> FrameAuth {
    let snapshot = match (ReadCurrentSession {
        access: auth.access.as_ref(),
        clock: auth.clock.as_ref(),
    })
    .execute(session)
    .await
    {
        Ok(snapshot) => snapshot,
        Err(error) => return FrameAuth::SessionEnded(close_reason_for(error)),
    };
    if let Err(error) = admit_session(auth.policy.as_ref(), &snapshot) {
        return FrameAuth::SessionEnded(close_reason_for(error));
    }
    match auth.policy.evaluate(
        session.context(),
        &docs_action(action),
        &auth.gateway,
        &snapshot,
    ) {
        Ok(Decision::Allow) => FrameAuth::Allowed,
        Ok(Decision::Deny) => FrameAuth::Denied,
        Err(error) => FrameAuth::SessionEnded(close_reason_for(error)),
    }
}

async fn wait_expiry(auth: Option<&BinaryWsAuth>, session: Option<&AuthenticatedSession>) {
    let (Some(auth), Some(session)) = (auth, session) else {
        return std::future::pending().await;
    };
    let Some(expires_at) = session.expires_at() else {
        return std::future::pending().await;
    };
    loop {
        let now = auth.clock.unix_seconds();
        let remaining = expires_at.saturating_sub(now);
        if remaining == 0 {
            return;
        }
        clock::sleep(Duration::from_secs(remaining.min(60))).await;
    }
}

async fn wait_recheck(auth: Option<&BinaryWsAuth>, has_session: bool) {
    match auth.filter(|_| has_session) {
        Some(auth) if !auth.recheck_interval.is_zero() => clock::sleep(auth.recheck_interval).await,
        _ => std::future::pending().await,
    }
}

async fn wait_watch<T: Clone>(rx: &mut Option<watch::Receiver<T>>) {
    match rx {
        Some(rx) => {
            if rx.changed().await.is_err() {
                std::future::pending::<()>().await;
            }
        }
        None => std::future::pending().await,
    }
}

async fn serve(mut socket: WebSocket, state: LiveDocsWsState) {
    let ticket = clock::timeout(state.said_within, read_ticket(&mut socket))
        .await
        .ok()
        .flatten();
    let Some((owner, auth_session)) = ticket.and_then(|id| state.tickets.take(id)) else {
        close_with_reason(&mut socket, "unauthorized").await;
        return;
    };
    if let (Some(auth), Some(auth_session)) = (state.auth.as_ref(), auth_session.as_ref()) {
        if let Err(reason) = verify_standing(auth, auth_session).await {
            close_with_reason(&mut socket, reason).await;
            return;
        }
    }
    let mut revocations = state
        .revocations
        .clone()
        .filter(|_| state.auth.is_some() && auth_session.is_some());
    if let Some(rx) = &mut revocations {
        let _ = rx.borrow_and_update();
    }
    let mut closing = state.auth.as_ref().and_then(|auth| auth.closing.clone());
    if let Some(rx) = &mut closing {
        if *rx.borrow_and_update() {
            close_with_reason(&mut socket, "closing").await;
            return;
        }
    }
    let (session, mut outbound) = state.hub.connect_binary(owner);
    let expiry = wait_expiry(state.auth.as_ref(), auth_session.as_ref());
    tokio::pin!(expiry);
    let recheck = wait_recheck(state.auth.as_ref(), auth_session.is_some());
    tokio::pin!(recheck);
    loop {
        tokio::select! {
            biased;
            () = wait_watch(&mut closing) => {
                if closing.as_ref().is_some_and(|rx| *rx.borrow()) {
                    close_with_reason(&mut socket, "closing").await;
                    break;
                }
            }
            () = &mut expiry => {
                close_with_reason(&mut socket, "credential_expired").await;
                break;
            }
            () = wait_watch(&mut revocations) => {
                if let (Some(auth), Some(auth_session)) = (state.auth.as_ref(), auth_session.as_ref()) {
                    if let Err(reason) = verify_standing(auth, auth_session).await {
                        close_with_reason(&mut socket, reason).await;
                        break;
                    }
                }
            }
            () = &mut recheck => {
                recheck.set(wait_recheck(state.auth.as_ref(), auth_session.is_some()));
                if let (Some(auth), Some(auth_session)) = (state.auth.as_ref(), auth_session.as_ref()) {
                    if let Err(reason) = verify_standing(auth, auth_session).await {
                        close_with_reason(&mut socket, reason).await;
                        break;
                    }
                }
            }
            frame = outbound.recv() => {
                let Some(frame) = frame else {
                    break;
                };
                if !send_binary(&mut socket, frame).await {
                    break;
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Binary(bytes))) => {
                        let Ok(frame) = SyncFrame::decode(&bytes) else {
                            close_with_reason(&mut socket, "invalid sync frame").await;
                            break;
                        };
                        if let (Some(auth), Some(auth_session)) =
                            (state.auth.as_ref(), auth_session.as_ref())
                        {
                            let action = match frame.message() {
                                SyncMessage::SyncStep1(_) => Some("docs.read"),
                                SyncMessage::Update { .. } => Some("docs.change"),
                                _ => None,
                            };
                            if let Some(action) = action {
                                match authorize_frame(auth, auth_session, action).await {
                                    FrameAuth::Allowed => {}
                                    FrameAuth::Denied => {
                                        if let Ok(err) = SyncFrame::new(
                                            frame.doc_id(),
                                            SyncMessage::error(SyncErrorCode::Forbidden),
                                        ) {
                                            if !send_binary(&mut socket, err.encode()).await {
                                                break;
                                            }
                                        }
                                        continue;
                                    }
                                    FrameAuth::SessionEnded(reason) => {
                                        close_with_reason(&mut socket, reason).await;
                                        break;
                                    }
                                }
                            }
                        }
                        match session.handle_frame(&frame).await {
                            Ok(Some(reply)) => {
                                if !send_binary(&mut socket, reply).await {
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
