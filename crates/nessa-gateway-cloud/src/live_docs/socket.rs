use super::desk::{DocHub, DocOwner};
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
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use nessa_auth::{
    application::{
        authorization::AuthorizeAction,
        credential_admin::AuthRevisionSource,
        ports::{
            AccessError, AccessReader, Clock as AuthClock, CredentialEvidence, CredentialVerifier,
            Decision, PolicyEvaluator,
        },
        session::{
            admit_session, AuthenticateSession, AuthenticatedSession, ReadCurrentSession,
            StandingSession,
        },
    },
    domain::{
        Action, AppNamespace, AudienceId, CredentialId, OrganizationId, PrincipalId, Resource,
    },
};
use nessa_browser_sessions::served_origin::{BearerOrigin, ServedOrigin};
use nessa_docs_core::binary_sync::{
    SyncErrorCode, SyncFrame, SyncMessage, MAX_DOC_ID_BYTES, MAX_FRAME_PAYLOAD,
};
use nessa_product_values::SharedRefusal;
use nessa_timer::clock;
use ring::hmac;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, UNIX_EPOCH},
};
use tokio::sync::watch;
use uuid::Uuid;
use zeroize::Zeroize;

pub const LIVE_DOCS_WS_PATH: &str = "/ws/live-docs";
pub const LIVE_DOCS_TICKET_PATH: &str = "/ws/live-docs/ticket";
const MAX_WS_MESSAGE_BYTES: usize = MAX_FRAME_PAYLOAD + MAX_DOC_ID_BYTES + 16;
const TICKET_TTL: Duration = Duration::from_secs(30);
const TICKET_VERSION: u8 = 1;
const TICKET_DOMAIN: &[u8] = b"nessa-live-docs-ticket-v1:";
const MAX_TICKET_BYTES: usize = 2048;
const MAX_PENDING_TICKETS: usize = 4096;
const MAX_TRACKED_NONCES: usize = 16_384;
const POLICY_CLOSE_CODE: u16 = 1008;

fn wall_ms() -> u64 {
    clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0)
}

#[async_trait]
pub trait BinaryLibraryDoor: Send + Sync {
    async fn open(&self, session: &AuthenticatedSession) -> Result<(), SharedRefusal>;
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

#[derive(Serialize)]
struct TicketResponse {
    ticket: String,
}

#[derive(Serialize, Deserialize)]
struct TicketClaims {
    v: u8,
    n: String,
    o: String,
    p: String,
    a: String,
    s: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    c: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    r: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    se: Option<u64>,
    e: u64,
}

struct RedeemedTicket {
    owner: DocOwner,
    session: Option<AuthenticatedSession>,
    credential_id: Option<CredentialId>,
    auth_revision: Option<u64>,
    session_expires_at: Option<u64>,
}

#[async_trait]
pub trait TicketRedemptions: Send + Sync {
    async fn consume(&self, nonce: Uuid, expires_at_ms: u64, now_ms: u64) -> bool;
}

#[derive(Default)]
pub struct MemoryTicketRedemptions {
    used_nonces: Mutex<HashMap<Uuid, u64>>,
}

#[async_trait]
impl TicketRedemptions for MemoryTicketRedemptions {
    async fn consume(&self, nonce: Uuid, expires_at_ms: u64, now_ms: u64) -> bool {
        let mut used = self
            .used_nonces
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        used.retain(|_, exp| *exp > now_ms);
        if used.contains_key(&nonce) || used.len() >= MAX_TRACKED_NONCES {
            return false;
        }
        used.insert(nonce, expires_at_ms);
        true
    }
}

pub struct BinaryDocTickets {
    key: hmac::Key,
    ttl: Duration,
    redemptions: Arc<dyn TicketRedemptions>,
    local_sessions: Mutex<HashMap<Uuid, (AuthenticatedSession, u64)>>,
}

impl Default for BinaryDocTickets {
    fn default() -> Self {
        Self::new()
    }
}

impl BinaryDocTickets {
    pub fn new() -> Self {
        let mut secret = [0u8; 32];
        getrandom::fill(&mut secret).expect("os randomness for live docs ticket secret");
        let tickets = Self::with_secret(&secret, Arc::new(MemoryTicketRedemptions::default()));
        secret.zeroize();
        tickets
    }

    pub fn with_secret(secret: &[u8], redemptions: Arc<dyn TicketRedemptions>) -> Self {
        assert!(
            !secret.is_empty(),
            "ticket signing secret must not be empty"
        );
        Self {
            key: hmac::Key::new(hmac::HMAC_SHA256, secret),
            ttl: TICKET_TTL,
            redemptions,
            local_sessions: Mutex::new(HashMap::new()),
        }
    }

    pub fn with_ttl(mut self, ttl: Duration) -> Self {
        self.ttl = ttl;
        self
    }

    fn sign(&self, payload_b64: &str) -> String {
        let mut ctx = hmac::Context::with_key(&self.key);
        ctx.update(TICKET_DOMAIN);
        ctx.update(payload_b64.as_bytes());
        URL_SAFE_NO_PAD.encode(ctx.sign().as_ref())
    }

    fn verify(&self, payload_b64: &str, tag_b64: &str) -> bool {
        let Ok(tag) = URL_SAFE_NO_PAD.decode(tag_b64) else {
            return false;
        };
        let mut signed = Vec::with_capacity(TICKET_DOMAIN.len() + payload_b64.len());
        signed.extend_from_slice(TICKET_DOMAIN);
        signed.extend_from_slice(payload_b64.as_bytes());
        hmac::verify(&self.key, &signed, &tag).is_ok()
    }

    pub fn mint(&self, owner: DocOwner) -> Option<String> {
        self.mint_entry(owner, None)
    }

    pub fn mint_session(&self, owner: DocOwner, session: AuthenticatedSession) -> Option<String> {
        self.mint_entry(owner, Some(session))
    }

    fn mint_entry(&self, owner: DocOwner, session: Option<AuthenticatedSession>) -> Option<String> {
        let now = wall_ms();
        let ttl_ms = u64::try_from(self.ttl.as_millis()).unwrap_or(u64::MAX);
        let expires_at_ms = now.saturating_add(ttl_ms);
        let nonce = Uuid::new_v4();
        let claims = TicketClaims {
            v: TICKET_VERSION,
            n: nonce.to_string(),
            o: owner.organization.as_str().to_owned(),
            p: owner.principal.as_str().to_owned(),
            a: owner.app.as_str().to_owned(),
            s: owner.surface,
            c: session
                .as_ref()
                .map(|s| s.context().credential_id().as_str().to_owned()),
            r: session.as_ref().map(AuthenticatedSession::auth_revision),
            se: session.as_ref().and_then(AuthenticatedSession::expires_at),
            e: expires_at_ms,
        };
        let payload = serde_json::to_vec(&claims).ok()?;
        let payload_b64 = URL_SAFE_NO_PAD.encode(payload);
        let tag_b64 = self.sign(&payload_b64);
        let encoded = format!("{payload_b64}.{tag_b64}");
        if encoded.len() > MAX_TICKET_BYTES {
            return None;
        }
        if let Some(session) = session {
            let mut local = self
                .local_sessions
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            local.retain(|_, (_, exp)| *exp > now);
            if local.len() >= MAX_PENDING_TICKETS {
                return None;
            }
            local.insert(nonce, (session, expires_at_ms));
        }
        Some(encoded)
    }

    pub async fn take(&self, ticket: &str) -> Option<(DocOwner, Option<AuthenticatedSession>)> {
        self.take_redeemed(ticket)
            .await
            .map(|redeemed| (redeemed.owner, redeemed.session))
    }

    async fn take_redeemed(&self, ticket: &str) -> Option<RedeemedTicket> {
        if ticket.is_empty() || ticket.len() > MAX_TICKET_BYTES {
            return None;
        }
        let (payload_b64, tag_b64) = ticket.split_once('.')?;
        if tag_b64.contains('.') || !self.verify(payload_b64, tag_b64) {
            return None;
        }
        let payload = URL_SAFE_NO_PAD.decode(payload_b64).ok()?;
        let claims: TicketClaims = serde_json::from_slice(&payload).ok()?;
        if claims.v != TICKET_VERSION {
            return None;
        }
        let nonce = Uuid::parse_str(&claims.n).ok()?;
        let now = wall_ms();
        if claims.e <= now {
            return None;
        }
        let owner = DocOwner {
            organization: OrganizationId::new(claims.o).ok()?,
            principal: PrincipalId::new(claims.p).ok()?,
            app: AppNamespace::parse(&claims.a).ok()?,
            surface: claims.s,
        };
        let credential_id = match claims.c {
            Some(id) => Some(CredentialId::new(id).ok()?),
            None => None,
        };
        if !self.redemptions.consume(nonce, claims.e, now).await {
            return None;
        }
        let session = {
            let mut local = self
                .local_sessions
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            local.retain(|_, (_, exp)| *exp > now);
            local.remove(&nonce).map(|(session, _)| session)
        };
        Some(RedeemedTicket {
            owner,
            session,
            credential_id,
            auth_revision: claims.r,
            session_expires_at: claims.se,
        })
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

pub fn binary_ws_router(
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
        Json(TicketResponse { ticket }),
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

async fn read_ticket(socket: &mut WebSocket) -> Option<String> {
    loop {
        match socket.recv().await?.ok()? {
            Message::Text(word) => {
                let text = word.as_str();
                return (!text.is_empty() && text.len() <= MAX_TICKET_BYTES)
                    .then(|| text.to_owned());
            }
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
    effective_expiry: Option<u64>,
) -> Result<(), &'static str> {
    if effective_expiry.is_some_and(|exp| auth.clock.unix_seconds() >= exp) {
        return Err("credential_expired");
    }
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

async fn resolve_session(
    auth: &BinaryWsAuth,
    redeemed: &RedeemedTicket,
) -> Result<AuthenticatedSession, &'static str> {
    if let Some(session) = &redeemed.session {
        verify_standing(auth, session, redeemed.session_expires_at).await?;
        return Ok(session.clone());
    }
    let Some(credential_id) = &redeemed.credential_id else {
        return Err("unauthorized");
    };
    if redeemed
        .session_expires_at
        .is_some_and(|exp| auth.clock.unix_seconds() >= exp)
    {
        return Err("credential_expired");
    }
    let (session, snapshot) = (StandingSession {
        policy: auth.policy.as_ref(),
        access: auth.access.as_ref(),
        clock: auth.clock.as_ref(),
    })
    .execute(credential_id, &auth.audience)
    .await
    .map_err(close_reason_for)?;
    if redeemed
        .auth_revision
        .is_some_and(|rev| snapshot.revision < rev)
    {
        return Err("session_ended");
    }
    if session.context().organization_id() != &redeemed.owner.organization
        || session.context().principal_id() != &redeemed.owner.principal
        || session.context().app_namespace() != &redeemed.owner.app
    {
        return Err("unauthorized");
    }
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
    if auth.library.open(&session).await.is_err() {
        return Err("forbidden");
    }
    Ok(session)
}

async fn authorize_frame(
    auth: &BinaryWsAuth,
    session: &AuthenticatedSession,
    effective_expiry: Option<u64>,
    action: &'static str,
) -> FrameAuth {
    if effective_expiry.is_some_and(|exp| auth.clock.unix_seconds() >= exp) {
        return FrameAuth::SessionEnded("credential_expired");
    }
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

async fn wait_expiry(auth: Option<&BinaryWsAuth>, expires_at: Option<u64>) {
    let (Some(auth), Some(expires_at)) = (auth, expires_at) else {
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
    let redeemed = match ticket {
        Some(raw) => state.tickets.take_redeemed(&raw).await,
        None => None,
    };
    let Some(redeemed) = redeemed else {
        close_with_reason(&mut socket, "unauthorized").await;
        return;
    };
    let auth_session = if let Some(auth) = state.auth.as_ref() {
        match resolve_session(auth, &redeemed).await {
            Ok(session) => Some(session),
            Err(reason) => {
                close_with_reason(&mut socket, reason).await;
                return;
            }
        }
    } else {
        redeemed.session
    };
    let effective_expiry = match (
        auth_session
            .as_ref()
            .and_then(AuthenticatedSession::expires_at),
        redeemed.session_expires_at,
    ) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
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
    let (session, mut outbound) = state.hub.connect_binary(redeemed.owner);
    let expiry = wait_expiry(state.auth.as_ref(), effective_expiry);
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
                    if let Err(reason) = verify_standing(auth, auth_session, effective_expiry).await {
                        close_with_reason(&mut socket, reason).await;
                        break;
                    }
                }
            }
            () = &mut recheck => {
                recheck.set(wait_recheck(state.auth.as_ref(), auth_session.is_some()));
                if let (Some(auth), Some(auth_session)) = (state.auth.as_ref(), auth_session.as_ref()) {
                    if let Err(reason) = verify_standing(auth, auth_session, effective_expiry).await {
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
                                match authorize_frame(auth, auth_session, effective_expiry, action).await {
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
