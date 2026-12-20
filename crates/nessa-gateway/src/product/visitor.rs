use super::socket::{failure, success};
use super::state::ProductRouteState;
use crate::enterprise::visitor::{
    sharing_out_now as linked_sharing_out, verify_dial_proof, OfferLedger, VisitorAdmitError,
    VisitorGate, VisitorRoster, VisitorSession,
};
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
use nessa_protocol::product::generated::{VisitorStatementParams, VisitorStatementResult};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame};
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
    let now_ms = state.clock.unix_milliseconds();
    let view = enterprise.link.cache().held();
    let resolved_person = enterprise.local_person(caller_principal).await;
    let snapshot = enterprise
        .registry
        .snapshot(enterprise.link.organization())
        .await
        .ok();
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
    ws.on_upgrade(move |socket| serve_visitor_socket(socket, state))
        .into_response()
}

pub fn dispatch_visitor_method(method: &str) -> bool {
    matches!(
        method,
        "visitor.refresh" | "visitor.hangUp" | "visitor.status"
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
                    let resp = failure(&frame.id, "forbidden");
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
                    let resp = failure(&frame.id, &code);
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
                    _ => {}
                }
            }
        }
    }

    let _ = visitor_rt
        .roster
        .release(&slot, exit_cause, None, None)
        .await;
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
        let _ = send_response(socket, &failure(&prove_frame.id, "forbidden")).await;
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
        let _ = send_response(socket, &failure(&auth_frame.id, "forbidden")).await;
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
    slot: Option<crate::enterprise::visitor::VisitorSlot>,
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
}
