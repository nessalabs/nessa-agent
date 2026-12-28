use super::refusals::nothing_done;
use super::session_journal::SocketJournal;
use super::socket::{failure, serve_session, success, BearerProof, SessionProof};
use super::state::ProductRouteState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use futures_util::StreamExt;
use nessa_auth::{application::ports::AccessError, application::ports::CredentialVerifier};
use nessa_auth::{
    application::session::AuthenticatedSession, application::session::GuestCallPolicy,
    application::session::SessionEnd,
};
use nessa_auth::{domain::CredentialId, domain::GroupId, domain::OrganizationId};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth_pairing::{adapters::org_statement::open, adapters::org_statement::StatementSigner};
use nessa_enterprise::application::VisitorPolicyEvaluator;
use nessa_enterprise::domain::{PersonId, ShareSubject};
use nessa_enterprise::link::visitor::{
    sharing_out_now as linked_sharing_out, verify_dial_proof, OfferLedger, VisitorGate,
    VisitorRoster, VisitorSession,
};
use nessa_protocol::protocol::{OutgoingMessage, RequestFrame, MAX_PAYLOAD_BYTES};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;
use tokio::sync::{watch, Mutex};

const PROVE_TIMEOUT: Duration = Duration::from_secs(30);

pub struct VisitorRuntime {
    pub roster: Arc<VisitorRoster>,
    pub offers: Arc<OfferLedger>,
    pub policy: Arc<dyn VisitorPolicyEvaluator>,
    pub calls: Arc<dyn GuestCallPolicy>,
    pub origin: String,
    pub statement_signer: Arc<dyn StatementSigner>,
    pub seats: VisitorSeats,
}

#[derive(Default)]
pub struct VisitorSeats(RwLock<HashMap<CredentialId, Arc<VisitorSeat>>>);

pub(super) struct VisitorSeat {
    admitted: VisitorSession,
    gate: Mutex<VisitorGate>,
}

impl VisitorRuntime {
    pub(super) fn seat(&self, credential: &CredentialId) -> Option<Arc<VisitorSeat>> {
        let seats = self.seats.0.read().unwrap_or_else(PoisonError::into_inner);
        seats.get(credential).cloned()
    }

    fn sit(&self, admitted: VisitorSession, gate: VisitorGate) {
        let credential = admitted.identity.context().credential_id().clone();
        let gate = Mutex::new(gate);
        let mut seats = self.seats.0.write().unwrap_or_else(PoisonError::into_inner);
        seats.insert(credential, Arc::new(VisitorSeat { admitted, gate }));
    }

    pub(super) async fn forbidden(&self, seat: &VisitorSeat, method: &str) {
        let visitor = &seat.admitted;
        self.roster.journal_forbidden_call(visitor, method).await;
    }

    pub(super) async fn leave(&self, credential: &CredentialId, cause: SessionEnd) {
        let left = {
            let mut seats = self.seats.0.write().unwrap_or_else(PoisonError::into_inner);
            seats.remove(credential)
        };
        if let Some(seat) = left {
            let slot = &seat.admitted.slot;
            let _ = self.roster.release(slot, cause, None, None).await;
        }
    }
}

impl VisitorSeat {
    pub(super) fn end_watch(&self) -> watch::Receiver<Option<SessionEnd>> {
        self.admitted.end_watch()
    }

    pub(super) fn ended(&self) -> Option<SessionEnd> {
        *self.admitted.end_watch().borrow()
    }

    pub(super) async fn current(
        &self,
        state: &ProductRouteState,
        method: Option<&str>,
    ) -> Result<VisitorSession, ()> {
        let visitors = state.accounts.visitor.as_ref().ok_or(())?;
        let sharing_out = sharing_out_now(state).await;
        let mut gate = self.gate.lock().await;
        let slot = &self.admitted.slot;
        let asked = visitors
            .roster
            .check_call(slot, &mut gate, method, sharing_out);
        asked.await.map_err(|_| ())
    }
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

pub(super) struct VisitorDial {
    pub(super) window_key: DeviceKey,
    pub(super) subject: ShareSubject,
    pub(super) offer_revision: u64,
}

impl<S> SessionProof<S> for VisitorDial {
    fn verifier<'a>(
        &'a self,
        socket: &'a S,
        state: &'a ProductRouteState,
    ) -> Box<dyn CredentialVerifier + 'a> {
        BearerProof.verifier(socket, state)
    }

    fn dialed(&self) -> Option<&VisitorDial> {
        Some(self)
    }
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

async fn serve_visitor_socket(mut socket: WebSocket, state: ProductRouteState) {
    let Some(visitors) = state.accounts.visitor.clone() else {
        return;
    };
    let proving = nessa_timer::clock::timeout(PROVE_TIMEOUT, prove(&mut socket, &visitors));
    if let Ok(Some(dial)) = proving.await {
        serve_session(socket, state, &dial).await;
    }
}

async fn prove(socket: &mut WebSocket, visitors: &VisitorRuntime) -> Option<VisitorDial> {
    let mut nonce = [0u8; 32];
    getrandom::fill(&mut nonce).ok()?;
    let challenge = json!({
        "type": "event",
        "event": "visitor.challenge",
        "payload": {
            "kind": "challenge",
            "nonce": hex_encode(&nonce),
        }
    });
    let challenge = Message::Text(challenge.to_string().into());
    socket.send(challenge).await.ok()?;
    let Message::Text(asked) = socket.next().await?.ok()? else {
        return None;
    };
    let frame = serde_json::from_str::<RequestFrame>(&asked).ok()?;
    let (answer, dial) = match proved(frame.method.as_str(), frame.params, &nonce, visitors) {
        Ok(dial) => (success(&frame.id, &json!({ "ok": true })), Some(dial)),
        Err("not_allowed") => (nothing_done(&frame.id, "not_allowed"), None),
        Err(code) => (failure(&frame.id, code), None),
    };
    send_response(socket, &answer).await.ok()?;
    dial
}

fn proved(
    method: &str,
    params: serde_json::Value,
    nonce: &[u8; 32],
    visitors: &VisitorRuntime,
) -> Result<VisitorDial, &'static str> {
    if method != "visitor.prove" {
        return Err("not_allowed");
    }
    let asked: ProveParams = serde_json::from_value(params).map_err(|_| "invalid_request")?;
    let key = DeviceKey::from_hex(&asked.window_key).ok_or("invalid_request")?;
    let subject = asked.subject.into_domain().ok_or("invalid_request")?;
    let signature = decode_hex_64(&asked.signature).ok_or("invalid_request")?;
    let revision = asked.offer_revision;
    let origin = &visitors.origin;
    if !verify_dial_proof(&key, origin, nonce, &subject, revision, &signature) {
        return Err("invalid_proof");
    }
    Ok(VisitorDial {
        window_key: key,
        subject,
        offer_revision: revision,
    })
}

pub(super) async fn enter(
    state: &ProductRouteState,
    dial: &VisitorDial,
    credential: &str,
) -> Result<(AuthenticatedSession, SocketJournal), AccessError> {
    let visitors = state.accounts.visitor.clone();
    let visitors = visitors.ok_or(AccessError::InvalidCredential)?;
    let statement = open(credential).map_err(|_| AccessError::InvalidCredential)?;
    let sharing_out = sharing_out_now(state).await;
    let admitted = visitors.roster.admit(
        &statement,
        &dial.window_key,
        dial.subject.clone(),
        dial.offer_revision,
        sharing_out,
    );
    let admitted = admitted
        .await
        .map_err(|refused| match refused.is_momentary() {
            true => AccessError::Unavailable,
            false => AccessError::InvalidCredential,
        })?;
    let identity = admitted.session.identity.clone();
    visitors.sit(admitted.session, admitted.gate);
    let journal = SocketJournal::visitor(state, visitors, identity.clone());
    Ok((identity, journal))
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

    struct TestSigner(nessa_auth_pairing::adapters::pairing::NativeIdentity);

    impl StatementSigner for TestSigner {
        fn public_key(&self) -> DeviceKey {
            StatementSigner::public_key(&self.0)
        }

        fn sign(
            &self,
            kind: nessa_auth::domain::org_statement::StatementKind,
            body: &[u8],
        ) -> Result<[u8; 64], nessa_auth_pairing::adapters::org_statement::SignerError> {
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
        use nessa_auth::application::session::AuthenticateSession;
        use nessa_auth::{
            application::dto::CredentialGrantDto, application::dto::MembershipInputDto,
            application::dto::MembershipRoleDto, application::dto::MembershipStateDto,
            application::dto::OrganizationInputDto, application::dto::PrincipalInputDto,
            application::dto::PrincipalKindDto, application::dto::ResourceDto,
        };
        use nessa_auth::{domain::AudienceId, domain::ResourceId};
        use nessa_auth_adapters::cedar::CedarPolicyEvaluator;
        use nessa_auth_adapters::local::{
            BootstrapRequest, DeviceStore, RegistryFile, SignInStore,
        };
        use nessa_types::http_origin::HttpOrigin;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("auth");
        nessa_local_storage::create_directory(&root).unwrap();
        let policy = Arc::new(CedarPolicyEvaluator::new().unwrap());
        let file = Arc::new(RegistryFile::open(&root, "credentials.json", policy.clone()).unwrap());
        let auth = Arc::new(SignInStore::new(Arc::clone(&file)));
        let devices = Arc::new(DeviceStore::new(file));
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
                owner_phone_purpose: devices,
                owner_phone_policy: Arc::new(
                    nessa_conversation_stores::infrastructure::CedarOwnerPhonePolicyEvaluator::new(
                    )
                    .unwrap(),
                ),
                owner_phone_receivers: None,
                uptime_clock: crate::app::dependencies::RuntimeDependencies::default().clock,
                agents: Arc::new(crate::product::shown_agents::stand_in::ListedAgents::default()),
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
            calls: Arc::new(
                nessa_auth_adapters::cedar::guest_call::CedarGuestCallPolicy::new().unwrap(),
            ),
            origin: "https://a.example".to_owned(),
            statement_signer,
            seats: VisitorSeats::default(),
        }));
        (dir, state, session)
    }

    #[tokio::test]
    async fn visitor_session_upgrade_rejects_oversized_payload() {
        use futures_util::SinkExt;
        use nessa_auth::application::org_publication::OrganizationSnapshot;
        use nessa_auth_pairing::adapters::pairing::NativeIdentity;
        use nessa_auth_pairing::application::pairing::PrivateKeyMaterial;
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
}
