use std::sync::Arc;

use axum::extract::ws::Message;
use axum::Error;
use futures_util::{Sink, Stream, StreamExt};
use nessa_auth::application::dto::{CredentialGrantDto, ResourceDto};
use nessa_auth::application::ports::{
    CredentialEvidence, CredentialVerifier, PortFuture, SessionEvidence, VerifiedCredential,
};
use nessa_auth::application::session::{
    AuthenticateSession, AuthenticatedSession, ResumeSession, ScopedAppSession, SessionKind,
};
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::AudienceId;
use nessa_protocol::product::generated::{
    ProductSessionReady, SessionAuthenticateParams, SessionChallenge,
    MAX_PRODUCT_CLIENT_ID_CHARACTERS, MAX_PRODUCT_SURFACE_INSTANCE_CHARACTERS,
    PRODUCT_HANDSHAKE_METHOD, PRODUCT_READY_METHODS, PRODUCT_VERSION,
};
use nessa_protocol::product::handshake::{authentication_close_reason, supports_product_version};
use nessa_protocol::product_contract::generated::SessionCloseReason;
use nessa_protocol::protocol::{EventFrame, OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use nessa_timer::clock::{timeout_at, Instant};
use uuid::Uuid;

use super::org_attest_method;
use super::standing::{
    admission_code, close_reason, current_identity, enter_guest, guest_admits, Entered, Standing,
};
use super::writer::{close_session, send, send_error};
use crate::browser_session::application::{
    invalidation_reason, BrowserSessionVerifier, ReadBrowserSession,
};
use crate::product::app_session::SignInRefused;
use crate::product::session_journal::SocketJournal;
use crate::product::state::{note_limit, ProductRouteState};
use crate::product::wire::ready_frame;
use crate::timer::clock;

/// How credential evidence presented on one kind of connection is checked.
/// It is the only thing that differs between the browser socket and a native
/// device connection; authentication itself stays with `AuthenticateSession`
/// and every later admission with this socket (design row PR1).
pub trait SessionProof<S>: Send + Sync {
    /// The verifier for evidence presented on `socket`. It may borrow what the
    /// socket proved, but holds nothing of the socket across authentication.
    fn verifier<'a>(
        &'a self,
        socket: &'a S,
        state: &'a ProductRouteState,
    ) -> Box<dyn CredentialVerifier + 'a>;

    /// The key this socket's transport proved, for a guest's statement.
    fn proved_key(&self, _socket: &S) -> Option<DeviceKey> {
        None
    }
}

/// The browser socket's proof: the opaque bearer secret, checked by the
/// composed `state.verifier`.
pub(in crate::product) struct BearerProof;

impl<S> SessionProof<S> for BearerProof {
    fn verifier<'a>(
        &'a self,
        _: &'a S,
        state: &'a ProductRouteState,
    ) -> Box<dyn CredentialVerifier + 'a> {
        Box::new(Composed(state.verifier.as_ref()))
    }
}

pub(super) struct Composed<'a>(pub(super) &'a dyn CredentialVerifier);

impl CredentialVerifier for Composed<'_> {
    fn verify<'a>(
        &'a self,
        evidence: &'a CredentialEvidence,
        audience: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        self.0.verify(evidence, audience)
    }
}

pub(in crate::product) enum SignedIn {
    Session(Box<SignedInSession>),
    App {
        app: Box<ScopedAppSession>,
        request_id: String,
        client_id: String,
        journal: Arc<SocketJournal>,
    },
}

pub(in crate::product) struct SignedInSession {
    pub(in crate::product) request_id: String,
    pub(in crate::product) session: AuthenticatedSession,
    pub(in crate::product) standing: Standing,
    pub(in crate::product) journal: Arc<SocketJournal>,
    pub(in crate::product) handshake: RecordedHandshake,
}

pub(in crate::product) async fn sign_in<S, P>(
    socket: &mut S,
    state: &ProductRouteState,
    proof: &P,
) -> Option<SignedIn>
where
    S: Stream<Item = Result<Message, Error>> + Sink<Message> + Unpin + Send + 'static,
    P: SessionProof<S>,
{
    let deadline = clock::now() + state.settings.handshake_timeout();
    let nonce = Uuid::new_v4().to_string();
    let challenge_expires_at = state
        .clock
        .unix_milliseconds()
        .saturating_add(state.settings.handshake_timeout().as_millis() as u64)
        .div_ceil(1000);
    let challenge = SessionChallenge {
        min_version: PRODUCT_VERSION,
        max_version: PRODUCT_VERSION,
        nonce: nonce.clone(),
        expires_at: challenge_expires_at,
    };
    let challenge = OutgoingMessage::Event(
        EventFrame::push("session.challenge", &challenge, CHALLENGE_EVENT_SEQUENCE, 0).ok()?,
    );
    let authenticated = timeout_at(deadline, async {
        send(state.settings.write_timeout(), socket, challenge)
            .await
            .map_err(|_| (String::new(), "temporarily_unavailable"))?;
        receive_authentication(socket, state, &nonce, deadline, proof).await
    })
    .await;
    let (request_id, entered, handshake) = match authenticated {
        Ok(Ok(value)) => value,
        Ok(Err((request_id, code))) => {
            if code != "handshake_timeout" {
                let _ = send_error(state.settings.write_timeout(), socket, &request_id, code).await;
            }
            let reason = authentication_close_reason(code);
            close_session(state.settings.write_timeout(), socket, reason).await;
            return None;
        }
        Err(_) => {
            close_session(
                state.settings.write_timeout(),
                socket,
                SessionCloseReason::HandshakeTimeout,
            )
            .await;
            return None;
        }
    };
    let (session, journal) = match entered {
        Entered::Person(session) => {
            match SocketJournal::enter(state, SessionKind::Person, session.clone()).await {
                Ok(journal) => (session, journal),
                Err(error) => {
                    close_session(state.settings.write_timeout(), socket, close_reason(error))
                        .await;
                    return None;
                }
            }
        }
        Entered::Guest(session, journal) => (session, *journal),
        Entered::App(app) => {
            let journal =
                match SocketJournal::enter(state, SessionKind::App, app.app_identity().clone())
                    .await
                {
                    Ok(journal) => journal,
                    Err(error) => {
                        close_session(state.settings.write_timeout(), socket, close_reason(error))
                            .await;
                        return None;
                    }
                };
            return Some(SignedIn::App {
                app,
                request_id,
                client_id: handshake.client_id,
                journal: Arc::new(journal),
            });
        }
    };
    let journal = Arc::new(journal);
    let (session, standing) = match current_identity(state, &session).await {
        Ok(current) => current,
        Err(error) => {
            close_session(state.settings.write_timeout(), socket, close_reason(error)).await;
            return None;
        }
    };
    Some(SignedIn::Session(Box::new(SignedInSession {
        request_id,
        session,
        standing,
        journal,
        handshake,
    })))
}

/// Surface and client id a successful handshake named. Neither grants
/// permissions; the credential's principal is the identity.
pub(in crate::product) struct RecordedHandshake {
    pub(in crate::product) client_id: String,
    pub(super) surface_kind: &'static str,
    pub(super) surface_instance: String,
    pub(in crate::product) client: serde_json::Value,
    pub(in crate::product) surface: serde_json::Value,
}

/// Write the handshake's surface to the gateway log. The callsite is not
/// cached: a test that authenticates before a subscriber exists must not
/// silence this line for the rest of the process.
pub(super) fn record_authenticated_surface(principal_id: &str, handshake: &RecordedHandshake) {
    static CALLSITE: tracing::callsite::DefaultCallsite =
        tracing::callsite::DefaultCallsite::new(&META);
    static META: tracing::Metadata<'static> = tracing::Metadata::new(
        "authenticated product session",
        "nessa_server::product::socket",
        tracing::Level::INFO,
        Some(file!()),
        Some(line!()),
        Some(module_path!()),
        tracing::field::FieldSet::new(
            &[
                "message",
                "principal_id",
                "client_id",
                "surface_kind",
                "surface_instance",
            ],
            tracing::callsite::Identifier(&CALLSITE),
        ),
        tracing::metadata::Kind::EVENT,
    );

    tracing::dispatcher::get_default(|dispatch| {
        if !dispatch.enabled(&META) {
            return;
        }
        let fields = META.fields();
        let message_field = fields
            .field("message")
            .expect("message is one of the handshake record's fields");
        let principal_field = fields
            .field("principal_id")
            .expect("principal_id is one of the handshake record's fields");
        let client_field = fields
            .field("client_id")
            .expect("client_id is one of the handshake record's fields");
        let kind_field = fields
            .field("surface_kind")
            .expect("surface_kind is one of the handshake record's fields");
        let instance_field = fields
            .field("surface_instance")
            .expect("surface_instance is one of the handshake record's fields");
        let message = "authenticated product session";
        let client_id = handshake.client_id.as_str();
        let surface_kind = handshake.surface_kind;
        let surface_instance = handshake.surface_instance.as_str();
        let values = [
            (&message_field, Some(&message as &dyn tracing::field::Value)),
            (
                &principal_field,
                Some(&principal_id as &dyn tracing::field::Value),
            ),
            (
                &client_field,
                Some(&client_id as &dyn tracing::field::Value),
            ),
            (
                &kind_field,
                Some(&surface_kind as &dyn tracing::field::Value),
            ),
            (
                &instance_field,
                Some(&surface_instance as &dyn tracing::field::Value),
            ),
        ];
        let values = fields.value_set(&values);
        dispatch.event(&tracing::Event::new(&META, &values));
    });
}

/// Refuse an instance the product schema does not admit. Kind is the generated
/// enum, so an unknown kind never reaches here.
pub(super) fn bounded_surface(
    params: &SessionAuthenticateParams,
) -> Result<RecordedHandshake, &'static str> {
    let characters = params.surface.instance.chars().count();
    if characters == 0 {
        return Err("unauthorized");
    }
    if characters > MAX_PRODUCT_SURFACE_INSTANCE_CHARACTERS {
        note_limit("product.max_surface_instance_characters");
        return Err("unauthorized");
    }
    Ok(RecordedHandshake {
        client_id: params.client.id.clone(),
        surface_kind: params.surface.kind.as_str(),
        surface_instance: params.surface.instance.clone(),
        client: serde_json::to_value(&params.client).map_err(|_| "unauthorized")?,
        surface: serde_json::to_value(&params.surface).map_err(|_| "unauthorized")?,
    })
}

pub(super) async fn receive_authentication<S, P>(
    socket: &mut S,
    state: &ProductRouteState,
    nonce: &str,
    deadline: Instant,
    proof: &P,
) -> Result<(String, Entered, RecordedHandshake), (String, &'static str)>
where
    S: Stream<Item = Result<Message, Error>> + Unpin,
    P: SessionProof<S>,
{
    let Some(Ok(Message::Text(text))) = socket.next().await else {
        return Err((String::new(), "unauthorized"));
    };
    if clock::now() >= deadline {
        return Err((String::new(), "handshake_timeout"));
    }
    if text.len() > MAX_PAYLOAD_BYTES as usize {
        note_limit("product.max_payload_bytes");
        return Err((String::new(), "unauthorized"));
    }
    let frame = RequestFrame::decode(&text).map_err(|_| (String::new(), "unauthorized"))?;
    if frame.kind != "req"
        || frame.id.is_empty()
        || frame.id.len() > 256
        || frame.method != PRODUCT_HANDSHAKE_METHOD
    {
        return Err((frame.id, "authentication_required"));
    }
    let params: SessionAuthenticateParams =
        serde_json::from_value(frame.params).map_err(|_| (frame.id.clone(), "unauthorized"))?;
    if !supports_product_version(params.min_version, params.max_version) {
        return Err((frame.id, "protocol_incompatible"));
    }
    if params.nonce != nonce || params.client.id.is_empty() {
        return Err((frame.id, "unauthorized"));
    }
    if params.client.id.len() > MAX_PRODUCT_CLIENT_ID_CHARACTERS {
        note_limit("product.max_client_id_characters");
        return Err((frame.id, "unauthorized"));
    }
    let handshake = match bounded_surface(&params) {
        Ok(handshake) => handshake,
        Err(code) => return Err((frame.id, code)),
    };
    if !params.credential.is_empty()
        && nessa_auth::adapters::org_statement::open(&params.credential).is_ok_and(|verified| {
            verified.statement().kind()
                == nessa_auth::domain::org_statement::StatementKind::VisitorSession
        })
    {
        return Err((frame.id, "unauthorized"));
    }
    if let Some(id) = &state.browser.session_id {
        if !params.credential.is_empty() {
            return Err((frame.id, "unauthorized"));
        }
        let store = state
            .browser
            .sessions
            .as_ref()
            .ok_or_else(|| (frame.id.clone(), "unauthorized"))?;
        let expected_origin = state
            .browser
            .session_origin
            .as_deref()
            .ok_or_else(|| (frame.id.clone(), "unauthorized"))?;
        let _verified_record = ReadBrowserSession {
            store: store.as_ref(),
        }
        .execute(id, state.clock.unix_seconds())
        .await
        .map_err(|_| (frame.id.clone(), "temporarily_unavailable"))?
        .filter(|session| session.origin() == expected_origin)
        .ok_or_else(|| (frame.id.clone(), "unauthorized"))?;
        let evidence = SessionEvidence::new(id.as_bytes().to_vec())
            .map_err(|_| (frame.id.clone(), "unauthorized"))?;
        let verifier = BrowserSessionVerifier {
            store: store.as_ref(),
            expected_origin,
            served: &state.browser.served,
            now: state.clock.unix_seconds(),
        };
        let identity = (ResumeSession {
            policy: state.policy.as_ref(),
            verifier: &verifier,
            access: state.access.as_ref(),
            clock: state.clock.as_ref(),
        })
        .execute(&evidence, &state.audience)
        .await;
        let identity = match identity {
            Ok((identity, _)) => identity,
            Err(error) => {
                if let Some(reason) = invalidation_reason(error) {
                    store
                        .remove(id.clone(), state.clock.unix_seconds(), reason, None)
                        .await
                        .map_err(|_| (frame.id.clone(), "temporarily_unavailable"))?;
                }
                return Err((frame.id, admission_code(error)));
            }
        };
        return Ok((frame.id, Entered::Person(identity), handshake));
    }
    let proved = proof.proved_key(socket);
    if let Some(entered) = enter_guest(state, proved, &params.credential).await {
        return match entered {
            Ok((identity, journal)) => Ok((
                frame.id,
                Entered::Guest(identity, Box::new(journal)),
                handshake,
            )),
            Err(error) => Err((frame.id, admission_code(error))),
        };
    }
    let evidence = CredentialEvidence::new(params.credential.into_bytes())
        .map_err(|_| (frame.id.clone(), "unauthorized"))?;
    let verifier = proof.verifier(socket, state);
    let session = AuthenticateSession {
        policy: state.policy.as_ref(),
        verifier: verifier.as_ref(),
        access: state.access.as_ref(),
        clock: state.clock.as_ref(),
    }
    .execute_identified(&evidence, &state.audience)
    .await;
    let session = match session {
        Ok(session) => Entered::Person(session),
        Err(refused) if !refused.error.is_momentary() => {
            match crate::product::app_session::authenticate(state, &evidence).await {
                Some(Ok(app)) => Entered::App(Box::new(app)),
                Some(Err(SignInRefused::Credential(error))) if error.is_momentary() => {
                    return Err((frame.id, "temporarily_unavailable"));
                }
                Some(Err(SignInRefused::App(app, code))) => {
                    crate::product::session_journal::refused_app(state, &app, code);
                    return Err((frame.id, "unauthorized"));
                }
                _ => {
                    crate::product::session_journal::refused_sign_in(state, &refused);
                    return Err((frame.id, "unauthorized"));
                }
            }
        }
        Err(_) => return Err((frame.id, "temporarily_unavailable")),
    };
    if clock::now() >= deadline {
        return Err((frame.id, "handshake_timeout"));
    }
    Ok((frame.id, session, handshake))
}

/// The socket's event sequence: `session.challenge` is its first event, and
/// every event after authentication (subscription frames and review notices,
/// from the connection's [`EventSequence`]) continues from here, so one socket
/// never repeats a sequence number.
pub(in crate::product) const CHALLENGE_EVENT_SEQUENCE: u64 = 1;

pub(in crate::product) fn session_ready(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    standing: &Standing,
) -> ProductSessionReady {
    let Standing::Registry(snapshot) = standing else {
        return ready_frame(
            state.gateway_id().as_str(),
            session,
            Vec::new(),
            PRODUCT_READY_METHODS
                .iter()
                .filter(|method| guest_admits(state, session, method).unwrap_or(false))
                .map(|method| (*method).to_owned())
                .collect(),
        );
    };
    let grants = snapshot
        .credential
        .grants()
        .iter()
        .map(|grant| CredentialGrantDto {
            action: grant.action().as_str().to_owned(),
            resource: ResourceDto {
                organization_id: grant.resource().organization_id().as_str().to_owned(),
                id: grant.resource().id().as_str().to_owned(),
            },
        })
        .collect();
    let org_configured = state.accounts.org.is_some();
    ready_frame(
        state.gateway_id().as_str(),
        session,
        grants,
        PRODUCT_READY_METHODS
            .iter()
            .filter(|method| org_configured || !org_attest_method(method))
            .map(|method| (*method).to_owned())
            .collect(),
    )
}

/// Who a handshake signed in: a person's surface, an organization's guest,
/// or an installed app.
enum Entered {
    Person(AuthenticatedSession),
    Guest(AuthenticatedSession, Box<SocketJournal>),
    App(Box<ScopedAppSession>),
}

async fn enter_guest(
    state: &ProductRouteState,
    proved: Option<DeviceKey>,
    credential: &str,
) -> Option<Result<(AuthenticatedSession, SocketJournal), AccessError>> {
    let guests = Arc::clone(state.accounts.guests.as_ref()?);
    let proved = proved?;
    let statement = nessa_auth::adapters::org_statement::open(credential).ok()?;
    state.conversation.service.as_ref()?;
    let Some(journal) = state.accounts.sessions.clone() else {
        return Some(Err(AccessError::Unavailable));
    };
    let state = state.clone();
    let roster = Arc::clone(&guests.roster);
    let entered = roster
        .transact(move |transition| async move {
            let service = state
                .conversation
                .service
                .as_ref()
                .ok_or(GuestRefusal::Unavailable)?;
            let ticket = guests
                .roster
                .mint(&transition, &proved)
                .ok_or(GuestRefusal::Unavailable)?;
            let session = EnterGuestSession {
                links: &crate::product::org_link::ServiceLinks(service),
                clock: state.clock.as_ref(),
                this_gateway: &guests.this_gateway,
                organization: &guests.organization,
                audience: &state.audience,
                journal: journal.as_ref(),
                held: guests.roster.as_ref(),
            }
            .execute(&statement, &proved, GuestEntry::New(ticket.session()))
            .await?;
            let (slot, held) = guests.roster.hold(&transition, ticket, session);
            let identity = held.identity().clone();
            let journal = SocketJournal::guest(&state, guests, slot, identity.clone());
            Ok((identity, journal))
        })
        .await;
    Some(entered.map_err(|refusal| match refusal {
        GuestRefusal::Unavailable => AccessError::Unavailable,
        refusal => {
            tracing::info!(?refusal, "guest session refused");
            AccessError::InvalidCredential
        }
    }))
}
