use super::refusals::{from_handler, nothing_done};
use super::socket::{failure, success};
use super::state::ProductRouteState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use futures_util::StreamExt;
use nessa_auth::adapters::org_statement::{open, seal, StatementSigner};
use nessa_auth::application::session::{
    AuthenticatedSession, SessionEnd, SessionEvent, SessionKind, SessionRecord, VisitorRecordFacts,
};
use nessa_auth::domain::org_statement::{OrgStatement, StatementBody, MAX_SESSION_LIFE_MS};
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{GroupId, OrganizationId, PrincipalId};
use nessa_enterprise::application::{VisitorDecision, VisitorPolicyEvaluator};
use nessa_enterprise::domain::{vouch_facts, PersonId, ShareSubject, Sharing, VisitorVouchFacts};
use nessa_enterprise::link::visitor::{
    sharing_out_now as linked_sharing_out, verify_dial_proof, OfferLedger, VisitorAdmitError,
    VisitorGate, VisitorRoster, VisitorSession,
};
use nessa_protocol::product::generated::{VisitorStatementParams, VisitorStatementResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

const PROVE_TIMEOUT: Duration = Duration::from_secs(30);

pub struct VisitorRuntime {
    pub roster: Arc<VisitorRoster>,
    pub offers: Arc<OfferLedger>,
    pub policy: Arc<dyn VisitorPolicyEvaluator>,
    pub origin: String,
    pub statement_signer: Arc<dyn StatementSigner>,
    pub offer_sync: tokio::sync::Mutex<()>,
    pub offer_reconcile_wake: tokio::sync::Notify,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProveParams {
    window_key: String,
    subject: SubjectWire,
    offer_revision: u64,
    signature: String,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum SubjectWire {
    Person { person: String },
    Team { organization: String, group: String },
}

impl SubjectWire {
    fn into_domain(self) -> Option<ShareSubject> {
        match self {
            Self::Person { person } => Some(ShareSubject::Person(PersonId::new(person).ok()?)),
            Self::Team {
                organization,
                group,
            } => Some(ShareSubject::Team {
                organization: OrganizationId::new(organization).ok()?,
                group: GroupId::new(group).ok()?,
            }),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AuthParams {
    credential: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RefreshParams {
    statement: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VisitorStatusResult {
    kind: &'static str,
    enterprise: String,
    signer: String,
    person: String,
    dialed_revision: u64,
    until_ms: u64,
}

pub async fn handle_vouch(
    state: &ProductRouteState,
    session: &AuthenticatedSession,
    has_grant: bool,
    frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<VisitorStatementParams>(frame.params) else {
        return failure(&frame.id, "invalid_request");
    };
    let Some(toward) = OrganizationId::new(params.toward).ok() else {
        return failure(&frame.id, "invalid_request");
    };
    let Some(window_key) = DeviceKey::from_hex(&params.window_key) else {
        return failure(&frame.id, "invalid_request");
    };
    let (Some(enterprise), Some(visitor_rt)) = (
        state.accounts.enterprise.as_ref(),
        state.accounts.visitor.as_ref(),
    ) else {
        return failure(&frame.id, "unavailable");
    };

    let caller_principal = session.context().principal_id();
    let resolved_person = enterprise.local_person(caller_principal).await;
    let snapshot = enterprise
        .registry
        .snapshot(enterprise.link.organization())
        .await
        .ok();
    let now_ms = state.clock.unix_milliseconds();
    let view = enterprise.link.cache().held();
    let registry_revision = snapshot.as_ref().map_or(0, |snap| snap.revision);

    let (vouch_check, person_id, target_origin, effective_sharing_in, view_ent, view_rev) =
        match view.as_ref() {
            Some(view) => {
                let (check, pid) = match resolved_person {
                    Some(person_id) => (
                        vouch_facts(view, &person_id, &toward, now_ms),
                        Some(person_id),
                    ),
                    None => (
                        nessa_enterprise::domain::VouchFacts {
                            target_joined: toward != *view.organization()
                                && view.is_joined(&toward),
                            active_member_here: false,
                            view_fresh: nessa_enterprise::domain::fresh(view, now_ms),
                        },
                        None,
                    ),
                };
                let sharing_in = snapshot
                    .as_ref()
                    .and_then(|snap| snap.rule.as_ref())
                    .map(|rule| rule.sharing_in)
                    .unwrap_or_else(|| view.policy().sharing_in == Sharing::On);
                let origin = view
                    .org(&toward)
                    .and_then(|entry| entry.origin.as_ref())
                    .map(|origin| origin.as_str().to_owned());
                (
                    check,
                    pid,
                    origin,
                    sharing_in,
                    view.enterprise().as_str().to_owned(),
                    view.revision().get(),
                )
            }
            None => (
                nessa_enterprise::domain::VouchFacts {
                    target_joined: false,
                    active_member_here: false,
                    view_fresh: false,
                },
                resolved_person,
                None,
                false,
                String::new(),
                0,
            ),
        };

    let facts = VisitorVouchFacts {
        is_person_session: session.kind() == SessionKind::Person,
        has_grant,
        view_fresh: vouch_check.view_fresh,
        target_joined: vouch_check.target_joined,
        active_member_here: vouch_check.active_member_here,
        sharing_in_on: effective_sharing_in,
        target_has_origin: target_origin.is_some(),
    };
    if let VisitorDecision::Deny(code) = visitor_rt.policy.evaluate_vouch(&facts) {
        if let Some(journal) = state.accounts.sessions.as_ref() {
            let static_code = vouch_code(&code);
            let person_principal = person_id
                .as_ref()
                .and_then(|pid| PrincipalId::new(pid.as_str()).ok())
                .unwrap_or_else(|| caller_principal.clone());
            let record = build_vouch_record(VouchRecordInput {
                event: SessionEvent::VouchRefused(static_code),
                kind: session.kind(),
                credential: session.context().credential_id(),
                caller_principal,
                organization: enterprise.link.organization(),
                person: person_principal,
                window_key,
                enterprise: view_ent,
                statement_view_revision: view_rev,
                registry_revision,
                toward: &toward,
                rule: Some(static_code),
                until_ms: 0,
            });
            let _ = journal.record(record).await;
        }
        return failure(&frame.id, &code);
    }

    let (Some(view), Some(person_id), Some(origin)) = (view, person_id, target_origin) else {
        return failure(&frame.id, "unavailable");
    };
    let groups: Vec<GroupId> = snapshot
        .as_ref()
        .map(|snap| {
            snap.teams
                .iter()
                .filter(|team| {
                    team.members
                        .iter()
                        .any(|m| m.as_str() == person_id.as_str() || m == caller_principal)
                })
                .map(|team| team.group.clone())
                .collect()
        })
        .unwrap_or_default();
    let until_ms = now_ms.saturating_add(MAX_SESSION_LIFE_MS);
    let Ok(person_principal) = PrincipalId::new(person_id.as_str()) else {
        return failure(&frame.id, "unavailable");
    };
    let Ok(stmt) = OrgStatement::new(
        enterprise.link.organization().clone(),
        visitor_rt.statement_signer.public_key(),
        now_ms,
        until_ms,
        StatementBody::VisitorSession {
            person: person_principal.clone(),
            window_key,
            toward: toward.clone(),
            enterprise: view.enterprise().as_str().to_owned(),
            view_revision: view.revision().get(),
            registry_revision,
            groups,
        },
    ) else {
        return failure(&frame.id, "unavailable");
    };

    let Ok(sealed) = seal(&stmt, visitor_rt.statement_signer.as_ref()) else {
        return failure(&frame.id, "unavailable");
    };

    if let Some(journal) = state.accounts.sessions.as_ref() {
        let record = build_vouch_record(VouchRecordInput {
            event: SessionEvent::Vouched,
            kind: SessionKind::Person,
            credential: session.context().credential_id(),
            caller_principal,
            organization: enterprise.link.organization(),
            person: person_principal,
            window_key,
            enterprise: view.enterprise().as_str().to_owned(),
            statement_view_revision: view.revision().get(),
            registry_revision,
            toward: &toward,
            rule: None,
            until_ms,
        });
        if journal.record(record).await.is_err() {
            return failure(&frame.id, "unavailable");
        }
    }

    success(
        &frame.id,
        &VisitorStatementResult {
            statement: sealed,
            until_ms,
            origin,
        },
    )
}

pub async fn visitor_session_upgrade(
    ws: WebSocketUpgrade,
    State(state): State<ProductRouteState>,
) -> impl IntoResponse {
    if state.accounts.visitor.is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    ws.max_message_size(MAX_PAYLOAD_BYTES as usize)
        .max_frame_size(MAX_PAYLOAD_BYTES as usize)
        .on_upgrade(move |socket| serve_visitor_socket(socket, state))
        .into_response()
}

pub fn dispatch_visitor_method(method: &str) -> bool {
    matches!(
        method,
        "visitor.refresh"
            | "visitor.hangUp"
            | "visitor.status"
            | "conversation.read"
            | "conversation.observe"
            | "conversation.readEarlier"
            | "conversation.peek"
            | "conversation.receipt"
            | "conversation.messageStatus"
            | "conversation.decisions"
            | "conversation.message"
            | "conversation.send"
            | "conversation.steer"
            | "conversation.stop"
            | "conversation.answer"
            | "artifact.read"
            | "artifact.get"
            | "artifact.versions"
            | "artifact.comments"
            | "artifact.replies"
            | "artifact.comment"
            | "artifact.reply"
            | "artifact.resolve"
            | "share.received"
            | "share.chats"
    )
}

async fn serve_visitor_socket(mut socket: WebSocket, state: ProductRouteState) {
    let Some(visitor_rt) = state.accounts.visitor.clone() else {
        return;
    };
    let mut nonce = [0u8; 32];
    if getrandom::fill(&mut nonce).is_err() {
        return;
    }
    let challenge = json!({
        "type": "event",
        "event": "visitor.challenge",
        "payload": {
            "kind": "challenge",
            "nonce": hex_encode(&nonce),
        }
    });
    if socket
        .send(Message::Text(challenge.to_string().into()))
        .await
        .is_err()
    {
        return;
    }

    let proved = match nessa_timer::clock::timeout(
        PROVE_TIMEOUT,
        read_prove_and_auth(&mut socket, &nonce, &visitor_rt, &state),
    )
    .await
    {
        Ok(Some(admitted)) => admitted,
        _ => return,
    };

    let (mut session, mut gate) = proved;
    let slot = session.slot;
    let mut end_rx = session.end_watch();
    let closed = state.closed();
    tokio::pin!(closed);
    let mut exit_cause = SessionEnd::Closed;

    loop {
        tokio::select! {
            biased;
            _ = &mut closed => {
                exit_cause = SessionEnd::Restart;
                break;
            }
            changed = end_rx.changed() => {
                if changed.is_err() || end_rx.borrow().is_some() {
                    break;
                }
            }
            next = socket.next() => {
                let Some(Ok(message)) = next else {
                    break;
                };
                let Message::Text(text) = message else {
                    if matches!(message, Message::Close(_)) {
                        break;
                    }
                    continue;
                };
                let Ok(frame) = serde_json::from_str::<RequestFrame>(&text) else {
                    break;
                };
                if !dispatch_visitor_method(&frame.method) {
                    visitor_rt
                        .roster
                        .journal_forbidden_call(&session, &frame.method)
                        .await;
                    let resp = nothing_done(&frame.id, "forbidden");
                    if send_response(&mut socket, &resp).await.is_err() {
                        break;
                    }
                    continue;
                }
                let b_sharing_out = sharing_out_now(&state).await;
                if let Err(code) = visitor_rt
                    .roster
                    .check_call(&slot, &mut gate, &frame.method, b_sharing_out)
                    .await
                {
                    let resp = nothing_done(&frame.id, &code);
                    let _ = send_response(&mut socket, &resp).await;
                    break;
                }
                match frame.method.as_str() {
                    "visitor.status" => {
                        let resp = success(
                            &frame.id,
                            &VisitorStatusResult {
                                kind: "visitor",
                                enterprise: session.claim.enterprise.as_str().to_owned(),
                                signer: session.claim.signer.as_str().to_owned(),
                                person: session.claim.person.as_str().to_owned(),
                                dialed_revision: session.dialed_revision,
                                until_ms: session.claim.until_ms,
                            },
                        );
                        if send_response(&mut socket, &resp).await.is_err() {
                            break;
                        }
                    }
                    "visitor.hangUp" => {
                        let initiator = Some(session.identity.context().principal_id().clone());
                        let resp = match visitor_rt
                            .roster
                            .release(&slot, SessionEnd::HungUp, initiator, None)
                            .await
                        {
                            Some(released) if released.journaled => {
                                success(&frame.id, &json!({ "ok": true }))
                            }
                            Some(_) => failure(&frame.id, "audit_unavailable"),
                            None => failure(&frame.id, "session_closed"),
                        };
                        let _ = send_response(&mut socket, &resp).await;
                        break;
                    }
                    "visitor.refresh" => {
                        let Ok(params) = serde_json::from_value::<RefreshParams>(frame.params) else {
                            let resp = failure(&frame.id, "invalid_request");
                            if send_response(&mut socket, &resp).await.is_err() {
                                break;
                            }
                            continue;
                        };
                        let Ok(verified) = open(&params.statement) else {
                            let resp = failure(&frame.id, "statement_malformed");
                            let _ = send_response(&mut socket, &resp).await;
                            continue;
                        };
                        match visitor_rt
                            .roster
                            .refresh(&slot, &verified, &slot.window_key, b_sharing_out)
                            .await
                        {
                            Ok(updated) => {
                                session = updated;
                                let resp = success(
                                    &frame.id,
                                    &json!({ "untilMs": session.claim.until_ms }),
                                );
                                if send_response(&mut socket, &resp).await.is_err() {
                                    break;
                                }
                            }
                            Err(VisitorAdmitError::Refused(code)) => {
                                let resp = failure(&frame.id, &code);
                                let _ = send_response(&mut socket, &resp).await;
                                if session.is_ended() {
                                    break;
                                }
                            }
                            Err(VisitorAdmitError::Unavailable) => {
                                let resp = failure(&frame.id, "unavailable");
                                let _ = send_response(&mut socket, &resp).await;
                            }
                        }
                    }
                    _ => {
                        let resp = shared_answer(&state, &session.identity, frame).await;
                        if send_response(&mut socket, &resp).await.is_err() {
                            break;
                        }
                    }
                }
            }
        }
    }

    let _ = visitor_rt
        .roster
        .release(&slot, exit_cause, None, None)
        .await;
}

pub(super) async fn shared_answer(
    state: &ProductRouteState,
    identity: &AuthenticatedSession,
    frame: RequestFrame,
) -> OutgoingMessage {
    let method = frame.method.clone();
    let answer = match method.as_str() {
        "share.received" | "share.chats" => super::shares::dispatch(state, identity, frame).await,
        "artifact.read" if super::artifacts::names_no_chat(&frame) => {
            nothing_done(&frame.id, "invalid_request")
        }
        "artifact.read" => super::attachment::dispatch_read(state, identity, frame).await,
        _ => match super::read_access::shared_standing(state, identity, &frame).await {
            Ok(initiation) => {
                super::conversation::dispatch_from(state, identity, frame, initiation, None).await
            }
            Err(code) => nothing_done(&frame.id, code),
        },
    };
    from_handler(&method, answer)
}

async fn read_prove_and_auth(
    socket: &mut WebSocket,
    nonce: &[u8; 32],
    visitor_rt: &VisitorRuntime,
    state: &ProductRouteState,
) -> Option<(VisitorSession, VisitorGate)> {
    let first = socket.next().await?.ok()?;
    let Message::Text(text) = first else {
        return None;
    };
    let prove_frame = serde_json::from_str::<RequestFrame>(&text).ok()?;
    if prove_frame.method != "visitor.prove" {
        let _ = send_response(socket, &nothing_done(&prove_frame.id, "forbidden")).await;
        return None;
    }
    let Ok(prove) = serde_json::from_value::<ProveParams>(prove_frame.params) else {
        let _ = send_response(socket, &failure(&prove_frame.id, "invalid_request")).await;
        return None;
    };
    let (Some(window_key), Some(subject), Some(sig_bytes)) = (
        DeviceKey::from_hex(&prove.window_key),
        prove.subject.into_domain(),
        decode_hex_64(&prove.signature),
    ) else {
        let _ = send_response(socket, &failure(&prove_frame.id, "invalid_request")).await;
        return None;
    };
    if !verify_dial_proof(
        &window_key,
        &visitor_rt.origin,
        nonce,
        &subject,
        prove.offer_revision,
        &sig_bytes,
    ) {
        let _ = send_response(socket, &failure(&prove_frame.id, "invalid_proof")).await;
        return None;
    }
    send_response(socket, &success(&prove_frame.id, &json!({ "ok": true })))
        .await
        .ok()?;

    let second = socket.next().await?.ok()?;
    let Message::Text(auth_text) = second else {
        return None;
    };
    let auth_frame = serde_json::from_str::<RequestFrame>(&auth_text).ok()?;
    if auth_frame.method != "session.authenticate" {
        let _ = send_response(socket, &nothing_done(&auth_frame.id, "forbidden")).await;
        return None;
    }
    let Ok(auth) = serde_json::from_value::<AuthParams>(auth_frame.params) else {
        let _ = send_response(socket, &failure(&auth_frame.id, "invalid_request")).await;
        return None;
    };
    let Ok(verified) = open(&auth.credential) else {
        let _ = send_response(socket, &failure(&auth_frame.id, "statement_malformed")).await;
        return None;
    };
    let b_sharing_out = sharing_out_now(state).await;
    match visitor_rt
        .roster
        .admit(
            &verified,
            &window_key,
            subject,
            prove.offer_revision,
            b_sharing_out,
        )
        .await
    {
        Ok(admitted) => {
            let slot = admitted.session.slot;
            let mut release_guard = AdmitReleaseGuard {
                roster: visitor_rt.roster.clone(),
                slot: Some(slot),
            };
            if send_response(
                socket,
                &success(
                    &auth_frame.id,
                    &json!({
                        "kind": "visitor",
                        "untilMs": admitted.session.claim.until_ms,
                    }),
                ),
            )
            .await
            .is_err()
            {
                release_guard.disarm();
                let _ = visitor_rt
                    .roster
                    .release(&slot, SessionEnd::Closed, None, None)
                    .await;
                return None;
            }
            release_guard.disarm();
            Some((admitted.session, admitted.gate))
        }
        Err(VisitorAdmitError::Refused(code)) => {
            let _ = send_response(socket, &failure(&auth_frame.id, &code)).await;
            None
        }
        Err(VisitorAdmitError::Unavailable) => {
            let _ = send_response(socket, &failure(&auth_frame.id, "unavailable")).await;
            None
        }
    }
}

struct AdmitReleaseGuard {
    roster: Arc<VisitorRoster>,
    slot: Option<nessa_enterprise::link::visitor::VisitorSlot>,
}

impl AdmitReleaseGuard {
    fn disarm(&mut self) {
        self.slot = None;
    }
}

impl Drop for AdmitReleaseGuard {
    fn drop(&mut self) {
        if let Some(slot) = self.slot.take() {
            let roster = self.roster.clone();
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn(async move {
                    let _ = roster.release(&slot, SessionEnd::Closed, None, None).await;
                });
            }
        }
    }
}

async fn sharing_out_now(state: &ProductRouteState) -> bool {
    let Some(enterprise) = state.accounts.enterprise.as_ref() else {
        return false;
    };
    linked_sharing_out(enterprise).await
}

async fn send_response(socket: &mut WebSocket, response: &OutgoingMessage) -> Result<(), ()> {
    let text = serde_json::to_string(response).map_err(|_| ())?;
    socket
        .send(Message::Text(text.into()))
        .await
        .map_err(|_| ())
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn decode_hex_64(hex: &str) -> Option<[u8; 64]> {
    if hex.len() != 128 {
        return None;
    }
    let mut out = [0u8; 64];
    for (idx, chunk) in hex.as_bytes().as_chunks::<2>().0.iter().enumerate() {
        let s = std::str::from_utf8(chunk).ok()?;
        out[idx] = u8::from_str_radix(s, 16).ok()?;
    }
    Some(out)
}

fn vouch_code(code: &str) -> &'static str {
    match code {
        "not_person_session" => "not_person_session",
        "grant_missing" => "grant_missing",
        "view_too_old" => "view_too_old",
        "target_not_joined" => "target_not_joined",
        "not_active_member" => "not_active_member",
        "sharing_in_off" => "sharing_in_off",
        "target_has_no_origin" => "target_has_no_origin",
        _ => "denied",
    }
}

struct VouchRecordInput<'a> {
    event: SessionEvent,
    kind: SessionKind,
    credential: &'a nessa_auth::domain::CredentialId,
    caller_principal: &'a PrincipalId,
    organization: &'a OrganizationId,
    person: PrincipalId,
    window_key: DeviceKey,
    enterprise: String,
    statement_view_revision: u64,
    registry_revision: u64,
    toward: &'a OrganizationId,
    rule: Option<&'static str>,
    until_ms: u64,
}

fn build_vouch_record(input: VouchRecordInput<'_>) -> SessionRecord {
    SessionRecord {
        event: input.event,
        kind: input.kind,
        session: input.credential.as_str().to_owned(),
        credential: Some(input.credential.clone()),
        principal: Some(input.caller_principal.clone()),
        organization: Some(input.organization.clone()),
        initiator: Some(input.caller_principal.clone()),
        method: Some("visitor.statement".to_owned()),
        guest: None,
        visitor: Some(VisitorRecordFacts {
            signer: input.organization.clone(),
            person: input.person,
            window_key: input.window_key,
            enterprise: input.enterprise,
            statement_view_revision: input.statement_view_revision,
            registry_revision: input.registry_revision,
            b_view_revision: 0,
            subject: format!("org:{}", input.toward.as_str()),
            dialed_revision: 0,
            rule: input.rule,
            until_ms: input.until_ms,
        }),
        bridge: None,
        app: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vouch_records_attribute_initiator_to_caller_principal() {
        let credential = nessa_auth::domain::CredentialId::new("cred_1").unwrap();
        let caller = PrincipalId::new("person_caller").unwrap();
        let org_a = OrganizationId::new("org_a").unwrap();
        let org_b = OrganizationId::new("org_b").unwrap();
        let window_key = DeviceKey::new([7u8; 32]);

        let vouched = build_vouch_record(VouchRecordInput {
            event: SessionEvent::Vouched,
            kind: SessionKind::Person,
            credential: &credential,
            caller_principal: &caller,
            organization: &org_a,
            person: caller.clone(),
            window_key,
            enterprise: "ent_1".to_owned(),
            statement_view_revision: 3,
            registry_revision: 2,
            toward: &org_b,
            rule: None,
            until_ms: 900_000,
        });
        assert_eq!(vouched.initiator.as_ref(), Some(&caller));
        assert_eq!(vouched.principal.as_ref(), Some(&caller));
        assert_eq!(vouched.method.as_deref(), Some("visitor.statement"));

        let refused = build_vouch_record(VouchRecordInput {
            event: SessionEvent::VouchRefused("sharing_in_off"),
            kind: SessionKind::Person,
            credential: &credential,
            caller_principal: &caller,
            organization: &org_a,
            person: caller.clone(),
            window_key,
            enterprise: "ent_1".to_owned(),
            statement_view_revision: 3,
            registry_revision: 2,
            toward: &org_b,
            rule: Some("sharing_in_off"),
            until_ms: 0,
        });
        assert_eq!(refused.initiator.as_ref(), Some(&caller));
        assert_eq!(refused.principal.as_ref(), Some(&caller));
        assert_eq!(refused.method.as_deref(), Some("visitor.statement"));
    }

    struct TestClock(std::sync::atomic::AtomicU64);

    impl TestClock {
        fn new(now_ms: u64) -> Self {
            Self(std::sync::atomic::AtomicU64::new(now_ms))
        }
        fn set(&self, now_ms: u64) {
            self.0.store(now_ms, std::sync::atomic::Ordering::Release);
        }
    }

    impl nessa_auth::application::ports::Clock for TestClock {
        fn unix_milliseconds(&self) -> u64 {
            self.0.load(std::sync::atomic::Ordering::Acquire)
        }
    }

    struct NoopProbe;
    impl nessa_gateway_machines::agents::application::AgentProbe for NoopProbe {
        fn evidence(
            &self,
            _agent: nessa_types::agents::AgentId,
        ) -> Option<nessa_gateway_machines::agents::application::AgentProbeEvidence> {
            None
        }
    }

    struct NoopFeed;
    #[async_trait::async_trait]
    impl nessa_enterprise::application::AuthorityFeed for NoopFeed {
        async fn view(
            &self,
            _organization: &OrganizationId,
            _after: Option<nessa_enterprise::domain::HeldMark>,
        ) -> nessa_enterprise::application::FeedAnswer {
            nessa_enterprise::application::FeedAnswer::Unreachable
        }
    }

    struct NoopApply;
    #[async_trait::async_trait]
    impl nessa_enterprise::application::AuthorityApply for NoopApply {
        async fn apply(
            &self,
            _organization: &OrganizationId,
            _change: nessa_enterprise::domain::Change,
        ) -> nessa_enterprise::application::ApplyAnswer {
            nessa_enterprise::application::ApplyAnswer::Unreachable
        }

        async fn bind(
            &self,
            _organization: &OrganizationId,
            _binding: nessa_enterprise::domain::Binding,
            _email: Option<nessa_enterprise::domain::VerifiedEmail>,
            _display_name: nessa_auth::domain::PersonName,
        ) -> nessa_enterprise::application::OrgBindAnswer {
            nessa_enterprise::application::OrgBindAnswer::Unreachable
        }
    }

    struct NoopFence;
    impl nessa_auth::application::ports::RegistryFence for NoopFence {
        fn steady(&self) -> nessa_auth::application::ports::PortFuture<'_, Box<dyn Send>> {
            Box::pin(async { Ok(Box::new(()) as Box<dyn Send>) })
        }
    }

    struct ShiftingRegistry {
        snapshot: nessa_auth::application::org_publication::OrganizationSnapshot,
        calls: std::sync::atomic::AtomicUsize,
        on_second_snapshot: Option<Box<dyn Fn() + Send + Sync>>,
    }

    impl nessa_auth::application::org_publication::OrganizationRegistry for ShiftingRegistry {
        fn snapshot<'a>(
            &'a self,
            _organization: &'a OrganizationId,
        ) -> nessa_auth::application::ports::PortFuture<
            'a,
            nessa_auth::application::org_publication::OrganizationSnapshot,
        > {
            let call = self.calls.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
            if call == 1 {
                if let Some(hook) = self.on_second_snapshot.as_ref() {
                    hook();
                }
            }
            let snap = self.snapshot.clone();
            Box::pin(async move { Ok(snap) })
        }

        fn set_rule<'a>(
            &'a self,
            _request: nessa_auth::application::org_publication::RuleChangeRequest,
        ) -> nessa_auth::application::ports::PortFuture<
            'a,
            u64,
            nessa_auth::application::org_publication::RuleChangeError,
        > {
            Box::pin(async {
                Err(nessa_auth::application::org_publication::RuleChangeError::Unavailable)
            })
        }

        fn note_leave<'a>(
            &'a self,
            _request: nessa_auth::application::org_publication::LeaveRequest,
        ) -> nessa_auth::application::ports::PortFuture<
            'a,
            u64,
            nessa_auth::application::org_publication::RuleChangeError,
        > {
            Box::pin(async {
                Err(nessa_auth::application::org_publication::RuleChangeError::Unavailable)
            })
        }

        fn settle_leave<'a>(
            &'a self,
            _organization: &'a OrganizationId,
            _noted: u64,
            _outcome: nessa_auth::application::org_publication::LeaveOutcome,
        ) -> nessa_auth::application::ports::PortFuture<
            'a,
            u64,
            nessa_auth::application::org_publication::RuleChangeError,
        > {
            Box::pin(async {
                Err(nessa_auth::application::org_publication::RuleChangeError::Unavailable)
            })
        }
    }

    struct TestSigner(nessa_auth::adapters::pairing::NativeIdentity);

    impl StatementSigner for TestSigner {
        fn public_key(&self) -> DeviceKey {
            StatementSigner::public_key(&self.0)
        }

        fn sign(
            &self,
            kind: nessa_auth::domain::org_statement::StatementKind,
            body: &[u8],
        ) -> Result<[u8; 64], nessa_auth::adapters::org_statement::SignerError> {
            StatementSigner::sign(&self.0, kind, body)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn build_signed_view(
        authority: &nessa_enterprise::infrastructure::signer::AuthoritySigner,
        enterprise_id: &nessa_enterprise::domain::EnterpriseId,
        org_a: &OrganizationId,
        org_b: &OrganizationId,
        person_id: &PersonId,
        signer_key: DeviceKey,
        revision: u64,
        issued_at_ms: u64,
        standing: nessa_enterprise::domain::Standing,
    ) -> nessa_enterprise::application::SignedView {
        use nessa_enterprise::domain::{
            AuthorityTlsRoots, Binding, ClientId, EnterpriseName, EnterpriseView, IdentitySource,
            Issuer, Membership, MembershipSource, OrgEntry, OrgKeys, OrgName, OrgPolicy, OrgState,
            Revision, Subject, ViewParts, ViewPerson, DEFAULT_MAX_AGE_MS, DIGEST_BYTES,
        };
        use nessa_types::http_origin::HttpOrigin;
        use std::collections::BTreeSet;

        let people = vec![ViewPerson::from_parts(
            person_id.clone(),
            BTreeSet::from([Binding {
                issuer: Issuer::new("https://idp.example").unwrap(),
                client: ClientId::new("client-1").unwrap(),
                subject: Subject::new("sub-ada").unwrap(),
            }]),
            None,
            nessa_auth::domain::PersonName::new("Ada").unwrap(),
            standing,
            None,
            Revision::FIRST,
        )];
        let memberships = BTreeSet::from([Membership {
            person: person_id.clone(),
            organization: org_a.clone(),
        }]);
        let orgs = vec![
            OrgEntry {
                organization: org_a.clone(),
                name: OrgName::new("Org A").unwrap(),
                state: OrgState::Joined,
                keys: OrgKeys::new(vec![signer_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                effective_policy: OrgPolicy::OPEN,
            },
            OrgEntry {
                organization: org_b.clone(),
                name: OrgName::new("Org B").unwrap(),
                state: OrgState::Joined,
                keys: OrgKeys::new(vec![DeviceKey::new([2u8; 32])]).unwrap(),
                origin: Some(HttpOrigin::parse("https://b.example").unwrap()),
                effective_policy: OrgPolicy::OPEN,
            },
        ];
        let view = EnterpriseView::new(ViewParts {
            enterprise: enterprise_id.clone(),
            name: EnterpriseName::new("Acme").unwrap(),
            of_one: false,
            organization: org_a.clone(),
            revision: Revision::new(revision).unwrap(),
            issued_at_ms,
            max_age_ms: DEFAULT_MAX_AGE_MS,
            identity: IdentitySource {
                issuer: Issuer::new("https://idp.example").unwrap(),
                client: ClientId::new("client-1").unwrap(),
                membership: MembershipSource::TokenClaim,
            },
            directory_caught_up: true,
            policy: OrgPolicy::OPEN,
            orgs,
            people,
            memberships,
            carried: BTreeSet::new(),
            admins: BTreeSet::new(),
            teams: Vec::new(),
            team_members: Vec::new(),
            offers: BTreeSet::new(),
            recovery: None,
            authority_tls_roots: AuthorityTlsRoots::single([1u8; DIGEST_BYTES]),
            invites: Vec::new(),
        });
        authority.sign_view(view).unwrap()
    }

    async fn vouch_fixture(
        clock: Arc<TestClock>,
        view_cache: Arc<nessa_enterprise::link::application::ViewCache>,
        registry: Arc<dyn nessa_auth::application::org_publication::OrganizationRegistry>,
        org_a: &OrganizationId,
        signer_key: DeviceKey,
        statement_signer: Arc<dyn StatementSigner>,
    ) -> (tempfile::TempDir, ProductRouteState, AuthenticatedSession) {
        use nessa_auth::adapters::cedar::CedarPolicyEvaluator;
        use nessa_auth::adapters::local::{BootstrapRequest, LocalCredentialStore};
        use nessa_auth::application::dto::{
            CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
            OrganizationInputDto, PrincipalInputDto, PrincipalKindDto, ResourceDto,
        };
        use nessa_auth::application::session::AuthenticateSession;
        use nessa_auth::domain::{AudienceId, ResourceId};
        use nessa_types::http_origin::HttpOrigin;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("auth");
        nessa_local_storage::create_directory(&root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let auth = Arc::new(
            LocalCredentialStore::open(&root, "credentials.json", policy.clone()).unwrap(),
        );
        let issued = auth
            .bootstrap(BootstrapRequest {
                gateway_id: "gateway".into(),
                organization: OrganizationInputDto {
                    id: org_a.as_str().to_owned(),
                },
                principal: PrincipalInputDto {
                    id: "owner".into(),
                    kind: PrincipalKindDto::Human,
                    display_name: Some("Ada".to_owned()),
                },
                membership: MembershipInputDto {
                    id: "member".into(),
                    principal_id: "owner".into(),
                    organization_id: org_a.as_str().to_owned(),
                    role: MembershipRoleDto::Admin,
                    state: MembershipStateDto::Active,
                },
                credential_id: "cred-1".into(),
                issued_at: 1,
                expires_at: None,
                grants: vec![CredentialGrantDto {
                    action: "server.read".into(),
                    resource: ResourceDto {
                        organization_id: org_a.as_str().to_owned(),
                        id: "gateway".into(),
                    },
                }],
            })
            .unwrap();
        let session = AuthenticateSession {
            policy: policy.as_ref(),
            verifier: auth.as_ref(),
            access: auth.as_ref(),
            clock: clock.as_ref(),
        }
        .execute(&issued.evidence, &AudienceId::new("gateway").unwrap())
        .await
        .unwrap();

        let mut state = ProductRouteState::new(
            ResourceId::new("gateway").unwrap(),
            org_a.clone(),
            AudienceId::new("gateway").unwrap(),
            crate::product::state::ProductDependencies {
                verifier: auth.clone(),
                access: auth.clone(),
                clock: clock.clone(),
                policy,
                owner_phone_purpose: auth,
                owner_phone_policy: Arc::new(
                    nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new(
                    )
                    .unwrap(),
                ),
                owner_phone_receivers: None,
                uptime_clock: crate::app::dependencies::RuntimeDependencies::default().clock,
                agent_probe: Arc::new(NoopProbe),
            },
        );
        let link = Arc::new(nessa_enterprise::link::application::EnterpriseLink::new(
            org_a.clone(),
            nessa_enterprise::link::application::LinkPorts {
                feed: Arc::new(NoopFeed),
                apply: Arc::new(NoopApply),
            },
            view_cache.clone(),
            nessa_enterprise::link::publication::OwnFacts {
                keys: nessa_enterprise::domain::OrgKeys::new(vec![signer_key]).unwrap(),
                origin: Some(HttpOrigin::parse("https://a.example").unwrap()),
                local_issuer: Some(
                    nessa_enterprise::domain::Issuer::new("https://idp.example").unwrap(),
                ),
            },
        ));
        state.accounts.enterprise = Some(Arc::new(
            nessa_enterprise::link::application::LinkedOrganization {
                link,
                registry,
                fence: Arc::new(NoopFence),
                codec: None,
                connector: None,
                admin_relay: std::sync::RwLock::new(None),
                policy: None,
            },
        ));
        let offers = Arc::new(OfferLedger::new());
        let visitor_policy: Arc<dyn VisitorPolicyEvaluator> =
            Arc::new(nessa_enterprise::infrastructure::cedar::CedarVisitorPolicy::new().unwrap());
        let roster = Arc::new(VisitorRoster::new(
            nessa_enterprise::link::visitor::VisitorRosterConfig {
                view_cache,
                offers: offers.clone(),
                policy: visitor_policy.clone(),
                journal: None,
                clock,
                audience: AudienceId::new("gateway").unwrap(),
                organization: org_a.clone(),
                started_at_ms: 0,
            },
        ));
        state.accounts.visitor = Some(Arc::new(VisitorRuntime {
            roster,
            offers,
            policy: visitor_policy,
            origin: "https://a.example".to_owned(),
            statement_signer,
            offer_sync: tokio::sync::Mutex::new(()),
            offer_reconcile_wake: tokio::sync::Notify::new(),
        }));
        (dir, state, session)
    }

    #[tokio::test]
    async fn handle_vouch_resamples_clock_and_view_after_registry_reads() {
        use nessa_auth::adapters::pairing::NativeIdentity;
        use nessa_auth::application::org_publication::{
            ExternalSignIn, OrganizationSnapshot, RegistryPerson,
        };
        use nessa_auth::application::pairing::PrivateKeyMaterial;
        use nessa_enterprise::domain::{EnterpriseId, PinnedKeys, Standing, DEFAULT_MAX_AGE_MS};
        use nessa_enterprise::infrastructure::signer::{AuthoritySigner, Ed25519ViewCheck};
        use zeroize::Zeroizing;

        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org_a").unwrap();
        let org_b = OrganizationId::new("org_b").unwrap();
        let person_id = PersonId::from_random([9u8; 17]);
        let signer = Arc::new(TestSigner(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([3u8; 32]))).unwrap(),
        ));
        let authority = AuthoritySigner::ephemeral("org_a").unwrap();
        let pinned = PinnedKeys::new(enterprise_id.clone(), org_a.clone(), authority.key());
        let snapshot = OrganizationSnapshot {
            revision: 1,
            people: vec![RegistryPerson {
                principal: PrincipalId::new("owner").unwrap(),
                admin: false,
                sign_in: Some(ExternalSignIn {
                    issuer: "https://idp.example".to_owned(),
                    subject: "sub-ada".to_owned(),
                }),
                name: None,
            }],
            teams: Vec::new(),
            rule: None,
        };

        let vouch_frame = || -> RequestFrame {
            serde_json::from_value(json!({
                "type": "req",
                "id": "r1",
                "method": "visitor.statement",
                "params": {
                    "toward": "org_b",
                    "windowKey": hex_encode(&[5u8; 32]),
                }
            }))
            .unwrap()
        };

        let clock_expired = Arc::new(TestClock::new(1_000));
        let cache_expired = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned.clone(),
            Arc::new(Ed25519ViewCheck),
        ));
        let _ = cache_expired.offer(&build_signed_view(
            &authority,
            &enterprise_id,
            &org_a,
            &org_b,
            &person_id,
            signer.public_key(),
            1,
            1_000,
            Standing::Active,
        ));
        let clock_hook = clock_expired.clone();
        let reg_expired = Arc::new(ShiftingRegistry {
            snapshot: snapshot.clone(),
            calls: std::sync::atomic::AtomicUsize::new(0),
            on_second_snapshot: Some(Box::new(move || {
                clock_hook.set(1_000 + DEFAULT_MAX_AGE_MS + 1);
            })),
        });
        let (_dir1, state1, session1) = vouch_fixture(
            clock_expired,
            cache_expired,
            reg_expired,
            &org_a,
            signer.public_key(),
            signer.clone(),
        )
        .await;
        let resp1 = handle_vouch(&state1, &session1, true, vouch_frame()).await;
        match resp1 {
            OutgoingMessage::Response(frame) => {
                assert_eq!(
                    frame.error.as_ref().map(|e| e.code.as_str()),
                    Some("view_too_old")
                );
            }
            OutgoingMessage::Event(_) => panic!("expected response frame"),
        }

        let clock_suspended = Arc::new(TestClock::new(1_000));
        let cache_suspended = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            pinned,
            Arc::new(Ed25519ViewCheck),
        ));
        let _ = cache_suspended.offer(&build_signed_view(
            &authority,
            &enterprise_id,
            &org_a,
            &org_b,
            &person_id,
            signer.public_key(),
            1,
            1_000,
            Standing::Active,
        ));
        let suspended_view = build_signed_view(
            &authority,
            &enterprise_id,
            &org_a,
            &org_b,
            &person_id,
            signer.public_key(),
            2,
            1_000,
            Standing::Suspended,
        );
        let cache_hook = cache_suspended.clone();
        let reg_suspended = Arc::new(ShiftingRegistry {
            snapshot,
            calls: std::sync::atomic::AtomicUsize::new(0),
            on_second_snapshot: Some(Box::new(move || {
                let _ = cache_hook.offer(&suspended_view);
            })),
        });
        let (_dir2, state2, session2) = vouch_fixture(
            clock_suspended,
            cache_suspended,
            reg_suspended,
            &org_a,
            signer.public_key(),
            signer,
        )
        .await;
        let resp2 = handle_vouch(&state2, &session2, true, vouch_frame()).await;
        match resp2 {
            OutgoingMessage::Response(frame) => {
                assert_eq!(
                    frame.error.as_ref().map(|e| e.code.as_str()),
                    Some("not_active_member")
                );
            }
            OutgoingMessage::Event(_) => panic!("expected response frame"),
        }
    }

    #[tokio::test]
    async fn visitor_session_upgrade_rejects_oversized_payload() {
        use futures_util::SinkExt;
        use nessa_auth::adapters::pairing::NativeIdentity;
        use nessa_auth::application::org_publication::OrganizationSnapshot;
        use nessa_auth::application::pairing::PrivateKeyMaterial;
        use nessa_enterprise::domain::{EnterpriseId, PinnedKeys};
        use nessa_enterprise::infrastructure::signer::{AuthoritySigner, Ed25519ViewCheck};
        use zeroize::Zeroizing;

        let enterprise_id = EnterpriseId::new("ent-1").unwrap();
        let org_a = OrganizationId::new("org_a").unwrap();
        let signer = Arc::new(TestSigner(
            NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([6u8; 32]))).unwrap(),
        ));
        let authority = AuthoritySigner::ephemeral("org_a").unwrap();
        let cache = Arc::new(nessa_enterprise::link::application::ViewCache::new(
            PinnedKeys::new(enterprise_id, org_a.clone(), authority.key()),
            Arc::new(Ed25519ViewCheck),
        ));
        let reg = Arc::new(ShiftingRegistry {
            snapshot: OrganizationSnapshot {
                revision: 1,
                people: Vec::new(),
                teams: Vec::new(),
                rule: None,
            },
            calls: std::sync::atomic::AtomicUsize::new(0),
            on_second_snapshot: None,
        });
        let (_dir, state, _session) = vouch_fixture(
            Arc::new(TestClock::new(1_000)),
            cache,
            reg,
            &org_a,
            signer.public_key(),
            signer,
        )
        .await;

        let app = axum::Router::new()
            .route(
                "/visitor/session",
                axum::routing::get(visitor_session_upgrade),
            )
            .with_state(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/visitor/session"))
            .await
            .unwrap();
        let first = ws.next().await.unwrap().unwrap();
        assert!(matches!(first, tungstenite::Message::Text(_)));

        let oversized = json!({
            "type": "req",
            "id": "r-oversized",
            "method": "other.method",
            "params": { "pad": "x".repeat(MAX_PAYLOAD_BYTES as usize) },
        })
        .to_string();
        assert!(oversized.len() > MAX_PAYLOAD_BYTES as usize);
        let _ = ws.send(tungstenite::Message::Text(oversized.into())).await;
        let next = ws.next().await;
        assert!(
            matches!(
                next,
                None | Some(Err(_)) | Some(Ok(tungstenite::Message::Close(_)))
            ),
            "expected oversized payload to close connection, got {next:?}"
        );

        server.abort();
    }

    #[test]
    fn spec_visit008_visitor_reaches_only_visitor_methods() {
        assert!(dispatch_visitor_method("visitor.status"));
        assert!(dispatch_visitor_method("visitor.refresh"));
        assert!(dispatch_visitor_method("visitor.hangUp"));

        for disallowed in [
            "visitor.statement",
            "conversation.list",
            "conversation.create",
            "channel.list",
            "enterprise.status",
            "enterprise.people",
            "directory.search",
            "terminal.open",
            "vault.read",
            "guest.refresh",
            "org.unlink",
            "issues.list",
        ] {
            assert!(
                !dispatch_visitor_method(disallowed),
                "visitor must not reach {disallowed}"
            );
        }
    }

    #[test]
    fn spec_visit006_visitor_reaches_the_shared_chat_methods() {
        assert!(dispatch_visitor_method("conversation.read"));
        assert!(dispatch_visitor_method("conversation.send"));
        assert!(dispatch_visitor_method("share.received"));
        assert!(dispatch_visitor_method("share.chats"));
        assert!(!dispatch_visitor_method("conversation.list"));
        assert!(!dispatch_visitor_method("terminal.open"));
    }
}
