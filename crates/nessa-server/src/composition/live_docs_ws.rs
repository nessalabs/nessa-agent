use crate::server::entrypoint::origin::{self, with_cors};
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
            AccessError, AccessReader, Clock, CredentialEvidence, CredentialVerifier, Decision,
            GrantPolicyEvaluator, IssuePath, PolicyEvaluator, SessionEvidence,
        },
        session::{AuthenticateSession, AuthenticatedSession, ReadCurrentSession, ResumeSession},
    },
    domain::{Action, AudienceId, Grant, IssuanceCause, Resource},
};
use nessa_browser_sessions::{
    application::{invalidation_reason, BrowserSessionVerifier, ReadBrowserSession, SessionStore},
    served_origin::{BearerOrigin, ServedOrigin},
};
use nessa_docs_core::binary_sync::{SyncFrame, SyncMessage, MAX_DOC_ID_BYTES, MAX_FRAME_PAYLOAD};
use nessa_gateway::product::WhoseLibrary;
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
const MAX_PENDING_TICKETS_PER_PRINCIPAL: usize = 16;
const POLICY_CLOSE_CODE: u16 = 1008;
const DOCS_READ_ACTION: &str = "docs.read";
const DOCS_CHANGE_ACTION: &str = "docs.change";

#[derive(Clone)]
pub struct BinaryWsAuth {
    pub verifier: Arc<dyn CredentialVerifier>,
    pub access: Arc<dyn AccessReader>,
    pub clock: Arc<dyn Clock>,
    pub policy: Arc<dyn PolicyEvaluator>,
    pub grant_policy: Arc<dyn GrantPolicyEvaluator>,
    pub gateway: Resource,
    pub audience: AudienceId,
    pub browser_sessions: Option<Arc<dyn SessionStore>>,
    pub revisions: Option<Arc<dyn AuthRevisionSource>>,
    pub library: Option<Arc<WhoseLibrary>>,
}

#[derive(Serialize)]
struct TicketResponse {
    ticket: String,
}

#[derive(Clone)]
struct ActiveTicketAuth {
    session: AuthenticatedSession,
    browser_session: Option<(String, String)>,
}

#[derive(Clone)]
struct TicketGrant {
    owner: DocOwner,
    active_auth: Option<ActiveTicketAuth>,
}

#[derive(Debug, Eq, PartialEq)]
pub enum MintOutcome {
    Minted(Uuid),
    PrincipalQuotaExceeded,
    GlobalCapacityFull,
}

#[derive(Default)]
pub struct BinaryDocTickets {
    pending: Mutex<HashMap<Uuid, (TicketGrant, Instant)>>,
}

impl BinaryDocTickets {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mint(&self, owner: DocOwner) -> Option<Uuid> {
        match self.mint_grant(TicketGrant {
            owner,
            active_auth: None,
        }) {
            MintOutcome::Minted(ticket) => Some(ticket),
            MintOutcome::PrincipalQuotaExceeded | MintOutcome::GlobalCapacityFull => None,
        }
    }

    fn mint_grant(&self, grant: TicketGrant) -> MintOutcome {
        let now = clock::now();
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        pending.retain(|_, (_, expires)| *expires > now);
        if pending.len() >= MAX_PENDING_TICKETS {
            return MintOutcome::GlobalCapacityFull;
        }
        let principal_count = pending
            .values()
            .filter(|(held, _)| held.owner.principal == grant.owner.principal)
            .count();
        if principal_count >= MAX_PENDING_TICKETS_PER_PRINCIPAL {
            return MintOutcome::PrincipalQuotaExceeded;
        }
        let ticket = Uuid::new_v4();
        pending.insert(ticket, (grant, now + TICKET_TTL));
        MintOutcome::Minted(ticket)
    }

    pub fn take(&self, ticket: Uuid) -> Option<DocOwner> {
        self.take_grant(ticket).map(|grant| grant.owner)
    }

    fn take_grant(&self, ticket: Uuid) -> Option<TicketGrant> {
        let now = clock::now();
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let (grant, expires) = pending.remove(&ticket)?;
        (expires > now).then_some(grant)
    }
}

#[derive(Clone)]
struct LiveDocsWsState {
    hub: DocHub,
    tickets: Arc<BinaryDocTickets>,
    auth: Option<BinaryWsAuth>,
    revisions: Option<watch::Receiver<u64>>,
    served: ServedOrigin,
    said_within: Duration,
}

fn spawn_revision_watcher(source: &dyn AuthRevisionSource) -> Option<watch::Receiver<u64>> {
    let std_rx = source.subscribe().ok()?;
    let (tx, rx) = watch::channel(0u64);
    drop(nessa_telemetry::blocking(move || loop {
        if tx.is_closed() {
            break;
        }
        match std_rx.recv_timeout(Duration::from_millis(50)) {
            Ok(rev) => {
                if tx.send(rev).is_err() {
                    break;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }));
    Some(rx)
}

pub fn router(
    hub: DocHub,
    tickets: Arc<BinaryDocTickets>,
    auth: Option<BinaryWsAuth>,
    served: ServedOrigin,
    said_within: Duration,
) -> Router {
    let revisions = auth
        .as_ref()
        .and_then(|a| a.revisions.as_deref())
        .and_then(spawn_revision_watcher);
    let state = LiveDocsWsState {
        hub,
        tickets,
        auth,
        revisions,
        served,
        said_within,
    };
    Router::new()
        .route(
            LIVE_DOCS_TICKET_PATH,
            post(issue_ticket).options(preflight_ticket),
        )
        .route(LIVE_DOCS_WS_PATH, get(upgrade))
        .with_state(state)
}

async fn preflight_ticket(headers: HeaderMap, State(state): State<LiveDocsWsState>) -> Response {
    origin::preflight(
        &state.served,
        &headers,
        "POST, OPTIONS",
        "authorization, content-type",
    )
}

fn issue_path_for(cause: IssuanceCause) -> IssuePath {
    match cause {
        IssuanceCause::Bootstrap => IssuePath::Bootstrap,
        IssuanceCause::AppIssue => IssuePath::AppIssue,
        IssuanceCause::WebhookIssue => IssuePath::WebhookIssue,
        IssuanceCause::SurfaceProvision => IssuePath::SurfaceProvision,
        IssuanceCause::OwnerRecovery => IssuePath::OwnerRecovery,
        IssuanceCause::WindowIssue => IssuePath::Window,
        IssuanceCause::ExternalSignIn => IssuePath::ExternalSignIn,
        IssuanceCause::AdminIssue | IssuanceCause::DevicePairing => IssuePath::ProductIssue,
    }
}

fn status_for_access_error(error: AccessError) -> StatusCode {
    if error.is_momentary() {
        StatusCode::SERVICE_UNAVAILABLE
    } else if matches!(
        error,
        AccessError::InvalidCredential
            | AccessError::CredentialExpired
            | AccessError::CredentialRevoked
    ) {
        StatusCode::UNAUTHORIZED
    } else {
        StatusCode::FORBIDDEN
    }
}

async fn authenticate_ticket_caller(
    headers: &HeaderMap,
    state: &LiveDocsWsState,
    auth: &BinaryWsAuth,
) -> Result<
    (
        AuthenticatedSession,
        nessa_auth::application::ports::AccessSnapshot,
        Option<(String, String)>,
    ),
    StatusCode,
> {
    if let Some(raw_auth) = headers.get(header::AUTHORIZATION) {
        let Some(token) = raw_auth
            .to_str()
            .ok()
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            return Err(StatusCode::UNAUTHORIZED);
        };
        let evidence = CredentialEvidence::new(token.as_bytes().to_vec())
            .map_err(|_| StatusCode::UNAUTHORIZED)?;
        let session = AuthenticateSession {
            policy: auth.policy.as_ref(),
            verifier: auth.verifier.as_ref(),
            access: auth.access.as_ref(),
            clock: auth.clock.as_ref(),
        }
        .execute_identified(&evidence, &auth.audience)
        .await
        .map_err(|refused| status_for_access_error(refused.error))?;
        let snapshot = auth
            .access
            .read(session.context().credential_id())
            .await
            .map_err(status_for_access_error)?;
        return Ok((session, snapshot, None));
    }

    let Some(page) = state.served.page_origin(headers) else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    let (Some(store), Some(cookie_id)) = (&auth.browser_sessions, page.cookie(headers)) else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    let now = auth.clock.unix_seconds();
    let stored = clock::timeout(
        state.said_within,
        ReadBrowserSession {
            store: store.as_ref(),
        }
        .execute(cookie_id, now),
    )
    .await
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let Some(stored) = stored else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    if page.as_str() != stored.origin() {
        return Err(StatusCode::FORBIDDEN);
    }
    let evidence = SessionEvidence::new(cookie_id.as_bytes().to_vec())
        .map_err(|_| StatusCode::UNAUTHORIZED)?;
    let verifier = BrowserSessionVerifier {
        store: store.as_ref(),
        expected_origin: page.as_str(),
        served: &state.served,
        now,
    };
    match (ResumeSession {
        policy: auth.policy.as_ref(),
        verifier: &verifier,
        access: auth.access.as_ref(),
        clock: auth.clock.as_ref(),
    })
    .execute(&evidence, &auth.audience)
    .await
    {
        Ok((session, snapshot)) => Ok((
            session,
            snapshot,
            Some((cookie_id.to_owned(), page.as_str().to_owned())),
        )),
        Err(error) => {
            if let Some(reason) = invalidation_reason(error) {
                let _ = store.remove(cookie_id.to_owned(), now, reason, None).await;
            }
            Err(status_for_access_error(error))
        }
    }
}

fn status_for_shared_refusal(refusal: SharedRefusal) -> StatusCode {
    match refusal {
        SharedRefusal::NotSignedIn => StatusCode::UNAUTHORIZED,
        SharedRefusal::NotAllowed => StatusCode::FORBIDDEN,
        SharedRefusal::InvalidRequest => StatusCode::BAD_REQUEST,
        SharedRefusal::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        SharedRefusal::Busy => StatusCode::TOO_MANY_REQUESTS,
        SharedRefusal::RevisionMoved { .. } => StatusCode::CONFLICT,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    }
}

async fn authorize_docs_action(
    auth: &BinaryWsAuth,
    session: &AuthenticatedSession,
    snapshot: &nessa_auth::application::ports::AccessSnapshot,
    action_name: &'static str,
) -> Result<(), StatusCode> {
    if let Some(library) = &auth.library {
        library
            .open(session)
            .await
            .map_err(status_for_shared_refusal)?;
    }
    let action = Action::new(action_name).expect("static action is valid");
    let grant = Grant::new(action.clone(), auth.gateway.clone());
    let may_hold = auth
        .grant_policy
        .may_hold(
            snapshot.principal_kind,
            &grant,
            issue_path_for(snapshot.origin.cause()),
        )
        .map_err(status_for_access_error)?;
    if may_hold != Decision::Allow {
        return Err(StatusCode::FORBIDDEN);
    }
    let decision = AuthorizeAction {
        access: auth.access.as_ref(),
        clock: auth.clock.as_ref(),
        policy: auth.policy.as_ref(),
    }
    .execute(session, &action, &auth.gateway)
    .await
    .map_err(status_for_access_error)?;
    if decision != Decision::Allow {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(())
}

async fn issue_ticket(headers: HeaderMap, State(state): State<LiveDocsWsState>) -> Response {
    let allowed = state.served.bearer(&headers);
    if matches!(allowed, BearerOrigin::Refused) {
        return with_cors(StatusCode::FORBIDDEN.into_response(), allowed);
    }
    let Some(auth) = &state.auth else {
        return with_cors(StatusCode::SERVICE_UNAVAILABLE.into_response(), allowed);
    };
    let (session, snapshot, browser_session) =
        match authenticate_ticket_caller(&headers, &state, auth).await {
            Ok(caller) => caller,
            Err(status) => return with_cors(status.into_response(), allowed),
        };
    if let Err(status) = authorize_docs_action(auth, &session, &snapshot, DOCS_READ_ACTION).await {
        return with_cors(status.into_response(), allowed);
    }
    let owner = DocOwner {
        organization: session.context().organization_id().clone(),
        principal: session.context().principal_id().clone(),
        app: session.context().app_namespace().clone(),
        surface: session.context().credential_id().as_str().to_owned(),
    };
    let ticket = match state.tickets.mint_grant(TicketGrant {
        owner,
        active_auth: Some(ActiveTicketAuth {
            session,
            browser_session,
        }),
    }) {
        MintOutcome::Minted(ticket) => ticket,
        MintOutcome::PrincipalQuotaExceeded => {
            return with_cors(StatusCode::TOO_MANY_REQUESTS.into_response(), allowed);
        }
        MintOutcome::GlobalCapacityFull => {
            return with_cors(StatusCode::SERVICE_UNAVAILABLE.into_response(), allowed);
        }
    };
    with_cors(
        (
            [(header::CACHE_CONTROL, "no-store")],
            Json(TicketResponse {
                ticket: ticket.to_string(),
            }),
        )
            .into_response(),
        allowed,
    )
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

async fn still_authorized(
    state: &LiveDocsWsState,
    auth: &BinaryWsAuth,
    active: &ActiveTicketAuth,
    action_name: &'static str,
) -> bool {
    let snapshot = if let Some((cookie_id, expected_origin)) = &active.browser_session {
        let Some(store) = &auth.browser_sessions else {
            return false;
        };
        let now = auth.clock.unix_seconds();
        let Ok(evidence) = SessionEvidence::new(cookie_id.as_bytes().to_vec()) else {
            return false;
        };
        let verifier = BrowserSessionVerifier {
            store: store.as_ref(),
            expected_origin: expected_origin.as_str(),
            served: &state.served,
            now,
        };
        match (ResumeSession {
            policy: auth.policy.as_ref(),
            verifier: &verifier,
            access: auth.access.as_ref(),
            clock: auth.clock.as_ref(),
        })
        .execute(&evidence, &auth.audience)
        .await
        {
            Ok((current, snapshot))
                if current.context().credential_id()
                    == active.session.context().credential_id() =>
            {
                snapshot
            }
            _ => return false,
        }
    } else {
        let Ok(snapshot) = (ReadCurrentSession {
            access: auth.access.as_ref(),
            clock: auth.clock.as_ref(),
        })
        .execute(&active.session)
        .await
        else {
            return false;
        };
        if nessa_auth::application::session::admit_session(auth.policy.as_ref(), &snapshot).is_err()
        {
            return false;
        }
        snapshot
    };
    authorize_docs_action(auth, &active.session, &snapshot, action_name)
        .await
        .is_ok()
}

async fn recv_revision(revisions: &mut Option<watch::Receiver<u64>>) -> Option<u64> {
    match revisions {
        Some(rx) => rx.changed().await.ok().map(|()| *rx.borrow_and_update()),
        None => std::future::pending().await,
    }
}

async fn serve(mut socket: WebSocket, state: LiveDocsWsState) {
    let ticket = clock::timeout(state.said_within, read_ticket(&mut socket))
        .await
        .ok()
        .flatten();
    let Some(grant) = ticket.and_then(|id| state.tickets.take_grant(id)) else {
        close_with_reason(&mut socket, "unauthorized").await;
        return;
    };
    let mut revisions = match (&state.auth, &grant.active_auth) {
        (Some(_), Some(_)) => state.revisions.clone(),
        _ => None,
    };
    if let (Some(auth), Some(active)) = (&state.auth, &grant.active_auth) {
        if !still_authorized(&state, auth, active, DOCS_READ_ACTION).await {
            close_with_reason(&mut socket, "revoked").await;
            return;
        }
    }
    let (session, mut outbound) = state.hub.connect_binary(grant.owner);
    loop {
        tokio::select! {
            biased;
            rev = recv_revision(&mut revisions) => {
                match rev {
                    Some(_) => {
                        if let (Some(auth), Some(active)) = (&state.auth, &grant.active_auth) {
                            if !still_authorized(&state, auth, active, DOCS_READ_ACTION).await {
                                close_with_reason(&mut socket, "revoked").await;
                                break;
                            }
                        }
                    }
                    None => {
                        revisions = None;
                    }
                }
            }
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
                        let Ok(frame) = SyncFrame::decode(&bytes) else {
                            close_with_reason(&mut socket, "invalid sync frame").await;
                            break;
                        };
                        if matches!(frame.message(), SyncMessage::Update(_)) {
                            if let (Some(auth), Some(active)) = (&state.auth, &grant.active_auth) {
                                if !still_authorized(&state, auth, active, DOCS_CHANGE_ACTION).await {
                                    close_with_reason(&mut socket, "forbidden").await;
                                    break;
                                }
                            }
                        }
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
#[path = "../../tests/unit/live_docs_ws.rs"]
mod tests;
