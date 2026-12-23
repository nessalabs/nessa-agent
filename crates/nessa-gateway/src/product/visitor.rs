use super::refusals::{from_handler, nothing_done};
use super::socket::{failure, success};
use super::state::ProductRouteState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use futures_util::StreamExt;
use nessa_auth::adapters::org_statement::{open, StatementSigner};
use nessa_auth::application::session::{AuthenticatedSession, SessionEnd};
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{GroupId, OrganizationId};
use nessa_enterprise::application::VisitorPolicyEvaluator;
use nessa_enterprise::domain::{PersonId, ShareSubject};
use nessa_enterprise::link::visitor::{
    sharing_out_now as linked_sharing_out, verify_dial_proof, OfferLedger, VisitorAdmitError,
    VisitorGate, VisitorRoster, VisitorSession,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

mod way_in;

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
    if state.areas.routes().answers(&method) {
        return way_in::answer(state, identity, frame).await;
    }
    let answer = match way_in::standing(state, identity, &frame).await {
        Err(code) => nothing_done(&frame.id, code),
        Ok(initiation) => match method.as_str() {
            "artifact.read" => super::attachment::dispatch_read(state, identity, frame).await,
            _ => super::conversation::dispatch_from(state, identity, frame, initiation, None).await,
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

#[cfg(test)]
mod tests {
    use super::*;

    struct TestClock(std::sync::atomic::AtomicU64);

    impl TestClock {
        fn new(now_ms: u64) -> Self {
            Self(std::sync::atomic::AtomicU64::new(now_ms))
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

    async fn visitor_fixture(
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
                    action: "machines.read".into(),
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
        }));
        (dir, state, session)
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
        let (_dir, state, _session) = visitor_fixture(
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
