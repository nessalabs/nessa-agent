use super::*;
use crate::conversation::application::{
    ResourceShareChange, ResourceShareTransition, ResourceShares, SharedTarget,
};
use crate::product::GuestRoutes;
use nessa_auth::adapters::guest_roster::GuestRoster;
use nessa_auth_pairing::adapters::{org_statement::{SignerError, StatementSigner, seal}, pairing::NativeIdentity};
use nessa_auth::application::{group_admin::{GroupClosure, GroupClosureReader}, org_link::{OrgLink, OrgLinkParts, OrgLinks}};
use nessa_auth_pairing::application::pairing::PrivateKeyMaterial;
use nessa_auth::{application::{ports::{Clock, CredentialEvidence, CredentialVerifier, PortFuture, VerifiedCredential}, resource_shares::{ShareRole, SharedKind}}, domain::org_statement::{OrgStatement, StatementBody, StatementKind}};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_auth::domain::{AudienceId, GroupId, OwnerRef};
use nessa_contract_people::shapes::SharesListSessionsResult;
use nessa_conversation_stores::infrastructure::{
    CedarConversationAccessPolicy, DurableSessionJournal, LocalChannelStore, LocalShareRows,
};
use nessa_enterprise::link::visitor::VisitorGroupClosures;
use nessa_gateway_people::{
    GatewayProver, GuestSessionArea, GuestSessions, LinkingArea, NotShared, SharedChats,
    SharingArea, ThisGateway,
};
use zeroize::Zeroizing;

#[path = "visitors.rs"]
mod visitors;

struct OrgSigner(NativeIdentity);

impl StatementSigner for OrgSigner {
    fn public_key(&self) -> DeviceKey {
        self.0.device_key()
    }

    fn sign(&self, kind: StatementKind, body: &[u8]) -> Result<[u8; 64], SignerError> {
        self.0
            .sign_org_statement(kind, body)
            .map_err(|_| SignerError::Unavailable)
    }
}

fn identity(seed: u8) -> NativeIdentity {
    NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32]))).unwrap()
}

struct NoGroups;

impl GroupClosureReader for NoGroups {
    fn closure(&self, _: &OrganizationId, _: &PrincipalId) -> Result<GroupClosure, AccessError> {
        Ok(GroupClosure {
            revision: 0,
            groups: vec![],
            stands_for: None,
        })
    }
}

#[derive(Default)]
struct LateClock(std::sync::OnceLock<Arc<dyn Clock>>);

impl Clock for LateClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.get().map_or(0, |clock| clock.unix_milliseconds())
    }
}

struct GuestProof(DeviceKey);

struct RefusesEvery;

impl CredentialVerifier for RefusesEvery {
    fn verify<'a>(
        &'a self,
        _: &'a CredentialEvidence,
        _: &'a AudienceId,
    ) -> PortFuture<'a, VerifiedCredential> {
        Box::pin(async { Err(AccessError::InvalidCredential) })
    }
}

impl<S> SessionProof<S> for GuestProof {
    fn verifier<'a>(
        &'a self,
        _: &'a S,
        _: &'a ProductRouteState,
    ) -> Box<dyn CredentialVerifier + 'a> {
        Box::new(RefusesEvery)
    }

    fn proved_key(&self, _: &S) -> Option<DeviceKey> {
        Some(self.0)
    }
}

struct Org {
    signer: OrgSigner,
    gateway: DeviceKey,
}

impl Org {
    fn session(&self, guest: &DeviceKey, issued: u64, revision: u64) -> String {
        self.session_until(guest, issued, issued + 60_000, revision)
    }

    fn session_until(&self, guest: &DeviceKey, issued: u64, until: u64, revision: u64) -> String {
        let statement = OrgStatement::new(
            OrganizationId::new("acme").unwrap(),
            self.signer.public_key(),
            issued,
            until,
            StatementBody::GuestSession {
                person: PrincipalId::new("kai").unwrap(),
                guest_key: *guest,
                gateway_key: self.gateway,
                groups: vec![GroupId::new("platform").unwrap()],
                registry_revision: revision,
            },
        )
        .unwrap();
        seal(&statement, &self.signer).unwrap()
    }
}

struct GuestsAskTheRegistry {
    registry: nessa_auth_adapters::local::DeviceStore,
    people: Arc<dyn nessa_auth_pairing::application::pairing::OwnerPhonePurposeSource>,
}

impl nessa_auth_pairing::application::pairing::OwnerPhonePurposeSource for GuestsAskTheRegistry {
    fn owner_phone_purpose<'a>(
        &'a self,
        session: &'a AuthenticatedSession,
        clock: &'a dyn Clock,
    ) -> PortFuture<'a, Option<nessa_auth_pairing::application::pairing::OwnerPhonePurpose>> {
        if crate::product::socket::is_outside(session) {
            self.registry.owner_phone_purpose(session, clock)
        } else {
            self.people.owner_phone_purpose(session, clock)
        }
    }
}

struct RegistryOnly(Arc<dyn nessa_auth::application::ports::AccessReader>);

impl nessa_auth::application::ports::AccessReader for RegistryOnly {
    fn read<'a>(
        &'a self,
        credential: &'a nessa_auth::domain::CredentialId,
    ) -> PortFuture<'a, nessa_auth::application::ports::AccessSnapshot> {
        if credential
            .as_str()
            .starts_with(nessa_auth::application::session::GUEST_CREDENTIAL_PREFIX)
        {
            return Box::pin(async { Err(AccessError::InvalidCredential) });
        }
        self.0.read(credential)
    }
}

struct Linked {
    fixture: SubscriptionFixture,
    state: ProductRouteState,
    org: Org,
    journal: TempDir,
    policy: Arc<CedarConversationAccessPolicy>,
    visitors: visitors::Host,
}

fn journaled(journal: &TempDir) -> Vec<Value> {
    let mut kept: Vec<Value> = std::fs::read_dir(journal.path().join("sessions"))
        .unwrap()
        .filter_map(|entry| {
            let path = entry.unwrap().path();
            (path.extension()? == "json")
                .then(|| serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap())
        })
        .collect();
    kept.sort_by_key(|value| value["recordId"].as_str().unwrap().to_owned());
    kept
}

struct OnApiKey;

impl nessa_conversation::application::AgentBillings for OnApiKey {
    fn billing(
        &self,
        _: Option<&ConversationId>,
        _: &nessa_auth::domain::Owner,
        _: nessa_types::agents::AgentId,
    ) -> Result<
        nessa_conversation::application::AgentBilling,
        nessa_auth::application::ports::AccessError,
    > {
        Ok(nessa_conversation::application::AgentBilling::ApiKey)
    }
}

async fn linked() -> Linked {
    linked_with_wiring(|_, _, _| {}).await
}

async fn linked_with_wiring(
    extra: impl FnOnce(
        &std::path::Path,
        &Arc<LocalConversationStore>,
        &mut crate::conversation::application::ConversationWiring,
    ),
) -> Linked {
    let organization = OrganizationId::new("organization").unwrap();
    let clock = Arc::new(LateClock::default());
    let roster = Arc::new(GuestRoster::new(
        organization.clone(),
        Arc::new(NoGroups),
        clock.clone(),
    ));
    let closures = Arc::new(VisitorGroupClosures::new(roster.clone()));
    let asked = closures.clone();
    let made = Arc::new(std::sync::OnceLock::new());
    let kept = made.clone();
    let fixture = SubscriptionFixture::open_with_wiring(
        |metadata| metadata.clone(),
        |storage| {
            storage.clone()
                as Arc<dyn nessa_agent_ports::agent_execution::commands::CreationStorage>
        },
        move |private| {
            let channels = private.join("channels.sqlite3");
            LocalChannelStore::open(&channels).unwrap();
            let policy = Arc::new(
                CedarConversationAccessPolicy::new()
                    .unwrap()
                    .with_groups(asked)
                    .with_shares(Arc::new(LocalShareRows::new(
                        &private.join("metadata.grants.sqlite3"),
                        &channels,
                    )))
                    .with_billings(Arc::new(OnApiKey)),
            );
            let _ = kept.set(policy.clone());
            policy
        },
        move |private, metadata| {
            let mut wiring = crate::conversation::application::ConversationWiring {
                org_links: Some(metadata.clone()),
                resource_shares: Some(metadata.clone()),
                ..Default::default()
            };
            extra(private, metadata, &mut wiring);
            wiring
        },
    )
    .await;
    let _ = clock.0.set(fixture.state.clock.clone());
    let org = Org {
        signer: OrgSigner(identity(41)),
        gateway: identity(42).device_key(),
    };
    let now = fixture.state.clock.unix_milliseconds();
    let link = OrgLink::restore(OrgLinkParts {
        organization: OrganizationId::new("acme").unwrap(),
        organization_name: "Acme".into(),
        keys: vec![org.signer.public_key()],
        registration: "sealed-registration".into(),
        registration_issued_at_ms: now,
        registered_until_ms: now + 86_400_000,
        relay: None,
    })
    .unwrap();
    fixture
        .service
        .link_org(
            |_| Ok::<_, ()>(link),
            &PrincipalId::new("principal").unwrap(),
            now,
        )
        .await
        .unwrap();
    let journal = TempDir::new().unwrap();
    let registry = journal.path().join("auth");
    nessa_local_storage::create_directory(&registry).unwrap();
    let mut registered = fixture.state.clone();
    registered.owner_phone.purpose = Arc::new(GuestsAskTheRegistry {
        registry: nessa_auth_adapters::local::DeviceStore::new(Arc::new(
            nessa_auth_adapters::local::RegistryFile::open(
                &registry,
                "credentials.json",
                Arc::new(nessa_auth_adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
            )
            .unwrap(),
        )),
        people: fixture.state.owner_phone.purpose.clone(),
    });
    registered.access = Arc::new(RegistryOnly(fixture.state.access.clone()));
    let sessions = Arc::new(
        DurableSessionJournal::new(journal.path().join("sessions"), fixture.state.clock.clone())
            .unwrap(),
    );
    let visitors = visitors::Host::new(
        fixture.state.clock.clone(),
        fixture.state.audience().clone(),
        sessions.clone(),
        &closures,
    );
    let guest_sessions = GuestSessionArea {
        sessions: Some(Arc::new(GuestSessions {
            roster: roster.clone(),
            this_gateway: org.gateway,
            organization: organization.clone(),
            audience: fixture.state.audience().clone(),
            links: Arc::new(HeldLink(fixture.service.clone())),
            journal: sessions.clone(),
            clock: fixture.state.clock.clone(),
        })),
        visitors: Some(visitors.sessions()),
    };
    let state = visitors
        .serve(registered)
        .with_areas(guest_sessions.routes())
        .with_session_journal(sessions)
        .with_guests(Arc::new(GuestRoutes {
            roster,
            this_gateway: org.gateway,
            organization,
            calls: Arc::new(
                nessa_auth_adapters::cedar::guest_call::CedarGuestCallPolicy::new().unwrap(),
            ),
        }));
    let state = crate::product::library_door::tests::with_work_follows(state, None);
    Linked {
        fixture,
        state,
        org,
        journal,
        policy: made.get().unwrap().clone(),
        visitors,
    }
}

struct HeldLink(Arc<ConversationService>);

impl OrgLinks for HeldLink {
    fn current(&self) -> PortFuture<'_, Option<OrgLink>, AccessError> {
        Box::pin(async move { crate::product::ServiceLinks(&self.0).current().await })
    }
}

struct NoProof;

impl GatewayProver for NoProof {
    fn prove(&self, _: &OrganizationId, _: &PrincipalId, _: u64) -> Option<[u8; 64]> {
        None
    }
}

struct ProjectChats(Arc<ConversationService>);

#[async_trait::async_trait]
impl SharedChats for ProjectChats {
    async fn in_project(
        &self,
        caller: &nessa_gateway_frame::Caller,
        project: &str,
    ) -> Result<SharesListSessionsResult, NotShared> {
        let by = crate::conversation::application::ConversationCaller::signed_in(
            caller.session(),
            caller.frame().to_owned(),
        );
        let read = self.0.shared_chats(&by, project).await?;
        Ok(SharesListSessionsResult {
            items: read
                .chats
                .into_iter()
                .map(crate::product::wire_summary)
                .collect(),
            complete: read.complete,
        })
    }
}

async fn share_with_kai(fixture: &SubscriptionFixture, conversation: &ConversationId) {
    share_with_kai_to(ShareRole::Read, fixture, conversation).await;
}

async fn share_with_kai_to(
    role: ShareRole,
    fixture: &SubscriptionFixture,
    conversation: &ConversationId,
) {
    share_to("org:acme/kai", role, fixture, conversation).await;
}

async fn share_to(
    person: &str,
    role: ShareRole,
    fixture: &SubscriptionFixture,
    conversation: &ConversationId,
) {
    let transition = ResourceShareTransition::Grant {
        role,
        ends_at_ms: None,
    };
    change_share(person, transition, None, fixture, conversation).await;
}

async fn change_kais_share(
    transition: ResourceShareTransition,
    expected_revision: Option<u64>,
    fixture: &SubscriptionFixture,
    conversation: &ConversationId,
) {
    let kai = "org:acme/kai";
    change_share(kai, transition, expected_revision, fixture, conversation).await;
}

async fn change_share(
    person: &str,
    transition: ResourceShareTransition,
    expected_revision: Option<u64>,
    fixture: &SubscriptionFixture,
    conversation: &ConversationId,
) {
    let now = fixture.state.clock.unix_milliseconds();
    let receipt = fixture
        .metadata
        .change_share(ResourceShareChange {
            target: SharedTarget {
                organization: OrganizationId::new("organization").unwrap(),
                kind: SharedKind::Conversation,
                id: conversation.to_string(),
            },
            subject: OwnerRef::Person(PrincipalId::new(person).unwrap()),
            transition,
            expected_revision,
            initiator: PrincipalId::new("principal").unwrap(),
            request: Uuid::new_v4().to_string(),
            at_ms: now,
            enterprise_subject: person == visitors::ada_there(),
        })
        .await
        .unwrap();
    assert!(receipt.applied);
}

struct Guest {
    input: tokio::sync::mpsc::UnboundedSender<Result<Message, Error>>,
    output: tokio::sync::mpsc::UnboundedReceiver<Message>,
    socket: JoinHandle<()>,
    next: u64,
    events: Vec<Value>,
}

impl Guest {
    fn open(state: ProductRouteState, key: DeviceKey) -> Self {
        Self::proving(state, GuestProof(key))
    }

    fn proving<P>(state: ProductRouteState, proof: P) -> Self
    where
        P: SessionProof<GatedSocket> + Send + Sync + 'static,
    {
        let state = crate::product::chat_access::tests::with_sessions_area(&state);
        let (input, incoming) = tokio::sync::mpsc::unbounded_channel();
        let (outgoing, output) = tokio::sync::mpsc::unbounded_channel();
        let socket = tokio::spawn(async move {
            serve_session(
                GatedSocket {
                    incoming,
                    outgoing,
                    gate: Arc::new(Gate::default()),
                    pending: Vec::new(),
                },
                state,
                &proof,
            )
            .await;
        });
        Self {
            input,
            output,
            socket,
            next: 0,
            events: Vec::new(),
        }
    }

    async fn frame(&mut self) -> Option<Value> {
        loop {
            match timeout(EXPECTED, self.output.recv()).await.unwrap()? {
                Message::Text(text) => return Some(serde_json::from_str(&text).unwrap()),
                Message::Close(_) => return None,
                _ => {}
            }
        }
    }

    async fn close_code(&mut self) -> Option<u16> {
        loop {
            if let Message::Close(frame) = timeout(EXPECTED, self.output.recv()).await.unwrap()? {
                return frame.map(|frame| frame.code);
            }
        }
    }

    async fn call(&mut self, method: &str, params: Value) -> Option<Value> {
        self.next += 1;
        let id = self.next.to_string();
        let frame = RequestFrame::new(&id, method, &params).unwrap();
        self.input
            .send(Ok(Message::Text(
                serde_json::to_string(&frame).unwrap().into(),
            )))
            .ok()?;
        loop {
            let frame = self.frame().await?;
            if frame["type"] == "res" && frame["id"] == id.as_str() {
                return Some(frame);
            }
            if frame["event"].is_string() {
                self.events.push(frame);
            }
        }
    }

    async fn view_told(&mut self, follow: &str, id: &ConversationId) -> Value {
        let asked = json!({"followId": follow, "sessionId": id.to_string()});
        self.first_told("sessions.followView", asked).await
    }

    async fn first_told(&mut self, method: &str, asked: Value) -> Value {
        let follow = asked["followId"].clone();
        let answer = self.call(method, asked).await.unwrap();
        assert_eq!(answer["ok"], true, "{answer}");
        loop {
            let event = match self.events.pop() {
                Some(event) => event,
                None => self.frame().await.unwrap(),
            };
            if event["payload"]["followId"] == follow {
                return event;
            }
        }
    }

    async fn authenticate(&mut self, statement: &str) -> Value {
        let challenge = self.frame().await.unwrap();
        assert_eq!(challenge["event"], "connection.challenged", "{challenge}");
        self.call(
            "connection.authenticate",
            json!({"minVersion":1,"maxVersion":1,"nonce":challenge["payload"]["nonce"],
                "credential":statement,"client":{"id":"guest"},
                "surface":{"kind":"panel","instance":"guest"}}),
        )
        .await
        .unwrap()
    }
}

#[tokio::test]
async fn spec_artstore_029_a_guest_follows_through_the_shared_chat() {
    let (_store, chat_parts, built_artifacts) =
        crate::conversation_test_support::memory_chat_artifacts_wiring();
    let Linked {
        mut fixture,
        state,
        org,
        journal: _journal,
        ..
    } = linked_with_wiring(|_, _, wiring| {
        wiring.chat_parts = Some(chat_parts);
    })
    .await;
    let artifacts = built_artifacts.get();
    fixture.state = with_follows(fixture.state.with_artifacts(artifacts.clone()), None);
    let state = crate::product::library_door::tests::with_work_follows(
        state.with_artifacts(artifacts),
        None,
    );
    grants(
        &fixture.authority,
        &nessa_types::permissions::person_and(&[]),
    );
    let fixture = fixture.with_folders();
    let unshared = fixture.create().await;
    share_with_kai(&fixture, &fixture.id).await;
    let artifact = fixture.note("plan.md").await;
    let link =
        json!({"requestId": "link", "artifactId": artifact, "sessionId": fixture.id.to_string()});
    fixture.carried_out("artifacts.linkSession", link).await;
    let key = identity(43).device_key();
    let mut guest = Guest::open(state.clone(), key);
    let statement = org.session(&key, state.clock.unix_milliseconds(), 1);
    assert_eq!(guest.authenticate(&statement).await["ok"], true);
    let through = |follow: &str, chat: &ConversationId| json!({"followId": follow, "artifactId": artifact, "sessionId": chat.to_string()});
    let told = guest
        .first_told("artifacts.follow", through("shared", &fixture.id))
        .await;
    assert_eq!(told["payload"]["change"]["version"], 1, "{told}");
    let told = guest
        .first_told("artifacts.follow", through("unshared", &unshared))
        .await;
    assert_eq!(told["event"], "follows.ended", "{told}");
    assert_eq!(told["payload"]["again"], false, "{told}");
    let anywhere = json!({"followId": "anywhere", "artifactId": artifact});
    let told = guest.first_told("artifacts.follow", anywhere).await;
    assert_eq!(refusal(&told), "invalid_request");
}

#[tokio::test]
async fn spec_chatview_027_a_guest_keeps_and_follows_no_pages() {
    let (_store, chat_parts, built_artifacts) =
        crate::conversation_test_support::memory_chat_artifacts_wiring();
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        ..
    } = linked_with_wiring(|_, _, wiring| {
        wiring.chat_parts = Some(chat_parts);
    })
    .await;
    let state = state.with_artifacts(built_artifacts.get());
    let state = crate::product::library_door::tests::with_library_areas(state);
    let state = crate::product::library_door::tests::with_work_follows(state, None);
    share_with_kai(&fixture, &fixture.id).await;
    let key = identity(43).device_key();
    let mut guest = Guest::open(state.clone(), key);
    let statement = org.session(&key, state.clock.unix_milliseconds(), 1);
    assert_eq!(guest.authenticate(&statement).await["ok"], true);
    let artifact = "0123456789abcdef0123456789abcdef";
    for (method, ask) in [
        (
            "keptPages.add",
            json!({"requestId": "kept", "artifactId": artifact, "version": 1, "title": "Tempo"}),
        ),
        ("keptPages.remove", json!({"requestId": "kept", "artifactId": artifact})),
    ] {
        let answer = guest.call(method, ask).await.unwrap();
        assert_eq!(answer["error"]["code"], "not_allowed", "{answer}");
    }
    let told = guest
        .first_told("keptPages.follow", json!({"followId": "kept"}))
        .await;
    assert_eq!(refusal(&told), "not_allowed");
}

#[tokio::test]
async fn spec_follow_033_a_quiet_view_ends_within_a_minute_of_its_share() {
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        ..
    } = linked().await;
    share_with_kai(&fixture, &fixture.id).await;
    let key = identity(43).device_key();
    let mut guest = Guest::open(state.clone(), key);
    let statement = org.session(&key, state.clock.unix_milliseconds(), 1);
    assert_eq!(guest.authenticate(&statement).await["ok"], true);
    let told = guest.view_told("view", &fixture.id).await;
    assert_eq!(told["event"], "follows.changed", "{told}");
    change_kais_share(
        ResourceShareTransition::Revoke,
        Some(1),
        &fixture,
        &fixture.id,
    )
    .await;
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(61)).await;
    tokio::time::resume();
    let ended = loop {
        let frame = guest.frame().await.unwrap();
        if frame["event"] == "follows.ended" {
            break frame;
        }
    };
    assert_eq!(ended["payload"]["again"], false, "{ended}");
    assert_eq!(refusal(&ended), "session_not_found");
}

#[tokio::test]
async fn a_guest_reads_what_was_shared_with_its_org_principal_and_nothing_else() {
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        ..
    } = linked().await;
    let unshared = fixture.create().await;
    share_with_kai(&fixture, &fixture.id).await;
    let key = identity(43).device_key();
    let now = state.clock.unix_milliseconds();
    let mut guest = Guest::open(state.clone(), key);
    let ready = guest.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    assert_eq!(ready["payload"]["principalId"], "org:acme/kai", "{ready}");
    let read = guest
        .call("sessions.get", json!({"sessionId": fixture.id.to_string()}))
        .await
        .unwrap();
    assert_eq!(read["ok"], true, "{read}");
    assert_eq!(
        guest.view_told("shared", &fixture.id).await["event"],
        "follows.changed"
    );
    let refused = guest.view_told("unshared", &unshared).await;
    assert_eq!(refusal(&refused), "session_not_found");
    let other = guest
        .call("sessions.get", json!({"sessionId": unshared.to_string()}))
        .await
        .unwrap();
    assert_eq!(other["ok"], false, "{other}");
    let create = guest
        .call(
            "sessions.create",
            json!({"sessionId": Uuid::new_v4().to_string(), "requestId": "guest-create"}),
        )
        .await
        .unwrap();
    assert_eq!(create["error"]["code"], "not_allowed", "{create}");
    let refreshed = guest
        .call(
            "guests.refresh",
            json!({"statement": org.session(&key, now + 1, 2)}),
        )
        .await
        .unwrap();
    assert_eq!(refreshed["ok"], true, "{refreshed}");
    let older = guest
        .call(
            "guests.refresh",
            json!({"statement": org.session(&key, now, 1)}),
        )
        .await
        .unwrap();
    assert_eq!(older["error"]["code"], "statement_older", "{older}");
    let stranger = identity(44).device_key();
    let other_key = guest
        .call(
            "guests.refresh",
            json!({"statement": org.session(&stranger, now + 2, 3)}),
        )
        .await
        .unwrap();
    assert_eq!(
        other_key["error"]["code"], "statement_other_key",
        "{other_key}"
    );
    drop(guest.input);
    timeout(EXPECTED, guest.socket).await.unwrap().unwrap();
}

#[tokio::test]
async fn a_guest_reads_the_files_of_shared_chats_only() {
    use nessa_attachments::application::{AttachmentLimits, HeldReads};
    use nessa_attachments::test_support::{digest_of, Fixture};
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        policy,
        ..
    } = linked().await;
    let unshared = fixture.create().await;
    share_with_kai(&fixture, &fixture.id).await;
    let held = Fixture::new(AttachmentLimits::default());
    for conversation in [&fixture.id, &unshared] {
        held.held.hold(
            "organization",
            &conversation.to_string(),
            b"a held file",
            "text/plain",
        );
    }
    let state = state.with_attachments(
        held.service.clone(),
        HeldReads::new(
            held.held.clone(),
            Arc::new(nessa_conversation::attachments::RepositoryOwnership::new(
                fixture.metadata.clone(),
                policy,
                crate::conversation::application::AccessAction::ArtifactRead,
            )),
        ),
    );
    let state = crate::product::chat_access::tests::with_sessions_area(&state);
    let key = identity(43).device_key();
    let now = state.clock.unix_milliseconds();
    let mut guest = Guest::open(state.clone(), key);
    let ready = guest.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let file = |conversation: &ConversationId| {
        json!({
            "sessionId": conversation.to_string(),
            "digest": digest_of(b"a held file").to_string(),
            "mediaType": "text/plain",
            "size": 11,
            "offset": 0,
            "maxBytes": 5
        })
    };
    let shared = guest
        .call("artifacts.read", file(&fixture.id))
        .await
        .unwrap();
    assert_eq!(shared["ok"], true, "{shared}");
    assert_eq!(shared["payload"]["data"], "YSBoZWw=", "{shared}");
    let other = guest.call("artifacts.read", file(&unshared)).await.unwrap();
    assert_eq!(other["error"]["code"], "session_not_found", "{other}");
    drop(guest.input);
    timeout(EXPECTED, guest.socket).await.unwrap().unwrap();
}

#[tokio::test]
async fn a_statement_for_another_key_or_an_unlinked_gateway_opens_nothing() {
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        ..
    } = linked().await;
    let key = identity(43).device_key();
    let now = state.clock.unix_milliseconds();
    let mut guest = Guest::open(state.clone(), identity(45).device_key());
    let refused = guest.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(refused["ok"], false, "{refused}");
    fixture
        .service
        .unlink_org(&PrincipalId::new("principal").unwrap(), now)
        .await
        .unwrap();
    let mut guest = Guest::open(state, key);
    let unlinked = guest.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(unlinked["ok"], false, "{unlinked}");
}

#[tokio::test]
async fn unlinking_ends_a_live_guest_session() {
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        ..
    } = linked().await;
    *fixture.authority.snapshot.lock().unwrap() = super::super::route_fixture::snapshot_with(
        MembershipRole::Admin,
        nessa_auth::domain::MembershipStatus::Active,
        &nessa_types::permissions::owner(),
    );
    share_with_kai(&fixture, &fixture.id).await;
    let key = identity(43).device_key();
    let now = state.clock.unix_milliseconds();
    let mut guest = Guest::open(state.clone(), key);
    let ready = guest.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let guests = state.accounts.guests.clone().unwrap();
    let linking = LinkingArea {
        links: Some(fixture.service.clone()),
        this_gateway: Some(ThisGateway {
            key: guests.this_gateway,
            prover: Arc::new(NoProof),
            guests: guests.roster.clone(),
        }),
        visits: None,
        clock: state.clock.clone(),
    };
    let state = state.with_areas(linking.routes());
    let frame = RequestFrame::new("unlink", "organization.unlink", &json!({})).unwrap();
    let OutgoingMessage::Response(unlinked) = dispatch(&state, &fixture.session, frame).await
    else {
        panic!("response expected")
    };
    assert!(unlinked.ok, "{:?}", unlinked.error);
    assert_eq!(
        guest.close_code().await,
        Some(ConnectionCloseReason::AuthorizationLost.web_socket_code())
    );
    timeout(EXPECTED, guest.socket).await.unwrap().unwrap();
}

#[tokio::test]
async fn a_refreshed_guest_session_outlives_its_first_statement() {
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        ..
    } = linked().await;
    share_with_kai(&fixture, &fixture.id).await;
    let key = identity(43).device_key();
    let now = state.clock.unix_milliseconds();
    let mut guest = Guest::open(state.clone(), key);
    let ready = guest
        .authenticate(&org.session_until(&key, now, now + 2_000, 1))
        .await;
    assert_eq!(ready["ok"], true, "{ready}");
    let methods = ready["payload"]["methods"].as_array().unwrap();
    assert!(methods.iter().any(|method| method == "sessions.get"));
    assert!(!methods.iter().any(|method| method == "sessions.create"));
    let refreshed = guest
        .call(
            "guests.refresh",
            json!({"statement": org.session(&key, now + 1, 2)}),
        )
        .await
        .unwrap();
    assert_eq!(refreshed["ok"], true, "{refreshed}");
    fixture
        .authority
        .now
        .fetch_add(3, std::sync::atomic::Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(3_000)).await;
    let read = guest
        .call("sessions.get", json!({"sessionId": fixture.id.to_string()}))
        .await;
    assert!(
        read.as_ref().is_some_and(|frame| frame["ok"] == true),
        "{read:?}"
    );
}

#[tokio::test]
async fn a_guest_sessions_entry_refresh_and_end_are_journaled() {
    let Linked {
        fixture,
        state,
        org,
        journal,
        ..
    } = linked().await;
    share_with_kai(&fixture, &fixture.id).await;
    let key = identity(43).device_key();
    let now = state.clock.unix_milliseconds();
    let mut stranger = Guest::open(state.clone(), identity(45).device_key());
    let refused = stranger.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(refused["ok"], false, "{refused}");
    let mut guest = Guest::open(state.clone(), key);
    let ready = guest.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let refreshed = guest
        .call(
            "guests.refresh",
            json!({"statement": org.session(&key, now + 1, 2)}),
        )
        .await
        .unwrap();
    assert_eq!(refreshed["ok"], true, "{refreshed}");
    drop(guest.input);
    timeout(EXPECTED, guest.socket).await.unwrap().unwrap();
    let kept = timeout(EXPECTED, async {
        loop {
            let kept = journaled(&journal);
            if kept.len() == 4 {
                return kept;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    let mut events: Vec<(&str, u64)> = kept
        .iter()
        .map(|record| {
            (
                record["event"].as_str().unwrap(),
                record["guest"]["registryRevision"].as_u64().unwrap(),
            )
        })
        .collect();
    events.sort();
    assert_eq!(
        events,
        [
            ("ended", 2),
            ("entered", 1),
            ("refreshed", 2),
            ("refused", 1)
        ]
    );
    assert!(kept
        .iter()
        .all(|record| record["guest"]["personId"] == "kai"
            && record["guest"]["guestKey"] == key.hex()));
    let refused = kept
        .iter()
        .find(|record| record["event"] == "refused")
        .unwrap();
    assert_eq!(refused["code"], "statement_other_key");
}

#[tokio::test]
async fn a_second_socket_with_the_same_key_ends_the_first() {
    let Linked {
        fixture,
        state,
        org,
        journal,
        ..
    } = linked().await;
    share_with_kai(&fixture, &fixture.id).await;
    let key = identity(43).device_key();
    let now = state.clock.unix_milliseconds();
    let mut first = Guest::open(state.clone(), key);
    let ready = first.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let mut second = Guest::open(state.clone(), key);
    let ready = second.authenticate(&org.session(&key, now, 2)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let read = json!({"sessionId": fixture.id.to_string()});
    let stale = first.call("sessions.get", read.clone()).await;
    assert!(
        stale.as_ref().is_none_or(|frame| frame["ok"] == false),
        "{stale:?}"
    );
    let refreshed = first
        .call(
            "guests.refresh",
            json!({"statement": org.session(&key, now + 1, 3)}),
        )
        .await;
    assert!(
        refreshed.as_ref().is_none_or(|frame| frame["ok"] == false),
        "{refreshed:?}"
    );
    let current = second.call("sessions.get", read).await.unwrap();
    assert_eq!(current["ok"], true, "{current}");
    timeout(EXPECTED, first.socket).await.unwrap().unwrap();
    let replaced = timeout(EXPECTED, async {
        loop {
            if let Some(record) = journaled(&journal)
                .into_iter()
                .find(|record| record["event"] == "ended")
            {
                return record;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(replaced["code"], "replaced");
    assert_eq!(replaced["guest"]["registryRevision"], 1);
    let entered: Vec<Value> = journaled(&journal)
        .into_iter()
        .filter(|record| record["event"] == "entered")
        .collect();
    assert_eq!(entered.len(), 2);
    assert_ne!(entered[0]["sessionId"], entered[1]["sessionId"]);
    let first_entry = entered
        .iter()
        .find(|record| record["guest"]["registryRevision"] == 1)
        .unwrap();
    assert_eq!(replaced["sessionId"], first_entry["sessionId"]);
}

#[tokio::test]
async fn a_guest_is_not_sent_the_owners_waiting_reviews() {
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        ..
    } = linked().await;
    share_with_kai(&fixture, &fixture.id).await;
    let (_rules, board) = super::open_rules();
    board.waiting(&ReviewNotice {
        conversation_id: fixture.id.to_string(),
        execution_id: ExecutionId::new("turn").unwrap(),
        permission_id: PermissionId::new("waiting").unwrap(),
        tool: "Bash".into(),
    });
    let state = state.with_permission_rules(board);
    let key = identity(43).device_key();
    let now = state.clock.unix_milliseconds();
    let mut guest = Guest::open(state, key);
    let ready = guest.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let read = json!({"sessionId": fixture.id.to_string()});
    for _ in 0..3 {
        let answer = guest.call("sessions.get", read.clone()).await.unwrap();
        assert_eq!(answer["ok"], true, "{answer}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        guest
            .events
            .iter()
            .all(|event| event["event"] != nessa_contract_sessions::events::REVIEWS_WAITING_CHANGED),
        "{:?}",
        guest.events
    );
}

#[tokio::test]
async fn reconnecting_with_an_older_statement_cannot_roll_back_the_newer_session() {
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        ..
    } = linked().await;
    share_with_kai(&fixture, &fixture.id).await;
    let key = identity(43).device_key();
    let now = state.clock.unix_milliseconds();
    let mut current = Guest::open(state.clone(), key);
    let ready = current.authenticate(&org.session(&key, now, 2)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let mut stale = Guest::open(state.clone(), key);
    let refused = stale.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(refused["ok"], false, "{refused}");
    let read = current
        .call("sessions.get", json!({"sessionId": fixture.id.to_string()}))
        .await
        .unwrap();
    assert_eq!(read["ok"], true, "{read}");
}

#[tokio::test]
async fn concurrent_links_each_decide_against_the_link_the_other_wrote() {
    let Linked {
        fixture,
        journal: _journal,
        ..
    } = linked().await;
    let first = fixture.service.org_link().await.unwrap().unwrap();
    let by = PrincipalId::new("principal").unwrap();
    let newer = |issued_at_ms: u64| {
        let parts = first.parts();
        OrgLink::restore(OrgLinkParts {
            organization: parts.organization.clone(),
            organization_name: parts.organization_name.clone(),
            keys: parts.keys.clone(),
            registration: parts.registration.clone(),
            registration_issued_at_ms: issued_at_ms,
            registered_until_ms: parts.registered_until_ms,
            relay: None,
        })
        .unwrap()
    };
    let issued = first.registration_issued_at_ms();
    let seen = std::sync::Mutex::new(Vec::new());
    let decide = |link: OrgLink| {
        let seen = &seen;
        move |held: Option<&OrgLink>| {
            let held = held.unwrap().registration_issued_at_ms();
            let mine = link.registration_issued_at_ms();
            seen.lock().unwrap().push((held, mine));
            (held < mine).then_some(link).ok_or(())
        }
    };
    let (one, two) = tokio::join!(
        fixture
            .service
            .link_org(decide(newer(issued + 1)), &by, issued + 1),
        fixture
            .service
            .link_org(decide(newer(issued + 2)), &by, issued + 2),
    );
    let seen = seen.into_inner().unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].0, issued);
    assert_eq!(seen[1].0, seen[0].1);
    assert!(one.is_ok() || two.is_ok());
    assert_eq!(
        fixture
            .service
            .org_link()
            .await
            .unwrap()
            .unwrap()
            .registration_issued_at_ms(),
        issued + 2
    );
}

#[tokio::test]
async fn someone_from_outside_reaches_a_shared_issue_only_through_its_share_and_owns_no_board() {
    use nessa_auth::{application::owner_moves::OwnerMoves, domain::Owner};
    use nessa_issues::application::{CreateIssue, IssuesService};
    use nessa_issues::domain::{Actor, Description, Labels, Priority, ProjectId, Title};
    use nessa_issues::infrastructure::{
        cedar::CedarIssuePolicyEvaluator, LocalIssueStore, SystemWallClock,
    };
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        visitors,
        ..
    } = linked().await;
    let private = fixture._directory.path().join("conversations");
    let roster = state.accounts.guests.as_ref().unwrap().roster.clone();
    let issues = Arc::new(IssuesService::new(
        Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap()),
        Arc::new(
            CedarIssuePolicyEvaluator::new()
                .unwrap()
                .with_groups(roster)
                .with_shares(Arc::new(LocalShareRows::new(
                    &private.join("metadata.grants.sqlite3"),
                    &private.join("channels.sqlite3"),
                ))),
        ),
        Arc::new(SystemWallClock),
    ));
    let state =
        crate::product::issue_access::tests::with_work_areas(state.with_issues(issues.clone()));
    let organization = OrganizationId::new("organization").unwrap();
    let owner = Owner::person(organization.clone(), PrincipalId::new("principal").unwrap());
    let open = |title: &'static str| {
        let issues = issues.clone();
        let owner = owner.clone();
        async move {
            issues
                .create(
                    owner,
                    Actor::Person(PrincipalId::new("principal").unwrap()),
                    CreateIssue {
                        named: None,
                        project: ProjectId::new("default").unwrap(),
                        title: Title::new(title).unwrap(),
                        description: Description::default(),
                        priority: Priority::None,
                        labels: Labels::default(),
                        parent: None,
                        external: Vec::new(),
                        lead: None,
                    },
                    &OwnerMoves::default().steady().await,
                )
                .await
                .unwrap()
        }
    };
    let shared = open("Shared with Kai").await;
    let unshared = open("Kept").await;
    let now = state.clock.unix_milliseconds();
    let ada = visitors::ada_there();
    for person in ["org:acme/kai", ada.as_str()] {
        let receipt = fixture
            .metadata
            .change_share(ResourceShareChange {
                target: SharedTarget {
                    organization: organization.clone(),
                    kind: SharedKind::Issue,
                    id: shared.id.to_string(),
                },
                subject: OwnerRef::Person(PrincipalId::new(person).unwrap()),
                transition: ResourceShareTransition::Grant {
                    role: ShareRole::Comment,
                    ends_at_ms: None,
                },
                expected_revision: None,
                initiator: PrincipalId::new("principal").unwrap(),
                request: Uuid::new_v4().to_string(),
                at_ms: now,
                enterprise_subject: person == ada,
            })
            .await
            .unwrap();
        assert!(receipt.applied);
    }
    let key = identity(43).device_key();
    let guest = Guest::open(state.clone(), key);
    let visitor = visitors.arrives(state.clone(), 44);
    for (mut guest, statement) in [
        (guest, org.session(&key, now, 1)),
        (visitor, visitors::statement(44, visitors.now(), 1)),
    ] {
        let ready = guest.authenticate(&statement).await;
        assert_eq!(ready["ok"], true, "{ready}");
        let board = json!({"kind": "person", "id": "principal"});
        let read = guest
            .call(
                "issues.get",
                json!({"owner": board, "issueId": shared.id.to_string()}),
            )
            .await
            .unwrap();
        assert_eq!(read["ok"], true, "{read}");
        let comment = guest
            .call(
                "issues.addComment",
                json!({"requestId": "looks", "owner": board, "issueId": shared.id.to_string(), "body": "Looks right"}),
            )
            .await
            .unwrap();
        assert_eq!(comment["ok"], true, "{comment}");
        let other = guest
            .call(
                "issues.get",
                json!({"owner": board, "issueId": unshared.id.to_string()}),
            )
            .await
            .unwrap();
        assert_eq!(other["error"]["code"], "not_allowed", "{other}");
        let own = guest
            .call("issues.list", json!({"projectId": "default"}))
            .await
            .unwrap();
        assert_eq!(own["error"]["code"], "invalid_request", "{own}");
        for owner in [
            json!({"kind": "person", "id": "org:acme/kai"}),
            json!({"kind": "group", "id": "platform"}),
        ] {
            let named = guest
                .call(
                    "issues.list",
                    json!({"owner": owner, "projectId": "default"}),
                )
                .await
                .unwrap();
            assert_eq!(named["error"]["code"], "not_allowed", "{named}");
        }
        let create = guest
            .call(
                "issues.create",
                json!({"requestId": "guest", "owner": board, "projectId": "default", "title": "From a guest"}),
            )
            .await
            .unwrap();
        assert_eq!(create["error"]["code"], "not_allowed", "{create}");
        drop(guest.input);
        timeout(EXPECTED, guest.socket).await.unwrap().unwrap();
    }
}

#[tokio::test]
async fn a_guest_lists_the_chats_of_a_project_shared_with_it() {
    use crate::conversation::application::{ChannelStore, ConversationSummaries};
    use crate::conversation::domain::{
        Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes,
        ChannelParts, ChannelPath, ChannelResources,
    };
    use nessa_conversation_stores::infrastructure::LocalChannelFolders;
    let kept_channels = Arc::new(std::sync::OnceLock::new());
    let store_channels = kept_channels.clone();
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        ..
    } = linked_with_wiring(move |private, _, wiring| {
        let channels = Arc::new(LocalChannelStore::open(&private.join("channels.sqlite3")).unwrap());
        let _ = store_channels.set(channels.clone());
        wiring.channels = Some(crate::conversation::application::ChannelsWiring {
            store: channels,
            folders: Arc::new(LocalChannelFolders::new(private, None).unwrap()),
        });
    })
    .await;
    let outside = fixture.create().await;
    let folder = TempDir::new().unwrap();
    let sharing = SharingArea {
        shares: Some(fixture.service.clone()),
        chats: Some(Arc::new(ProjectChats(fixture.service.clone()))),
        groups: Arc::new(nessa_auth_adapters::local::GroupStore::new(
            crate::product::groups::registry(&folder),
        )),
        admission: None,
        offers: None,
        clock: state.clock.clone(),
        reaches: None,
    };
    let state = state.with_areas(sharing.routes());
    let now = state.clock.unix_milliseconds();
    let key = identity(43).device_key();
    let mut guest = Guest::open(state.clone(), key);
    let ready = guest.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let private = fixture._directory.path().join("conversations");
    let channels = kept_channels.get().unwrap().clone();
    let channel = ChannelId::new("ch_aaaaaaaaaa").unwrap();
    channels
        .create(
            Channel::new(
                channel.clone(),
                nessa_auth::domain::Owner::person(
                    OrganizationId::new("organization").unwrap(),
                    PrincipalId::new("principal").unwrap(),
                ),
                ChannelParts {
                    name: ChannelName::new("Garden").unwrap(),
                    folder: ChannelFolder {
                        path: ChannelPath::new(private.clone()).unwrap(),
                        made: false,
                    },
                    defaults: ChannelDefaults {
                        agent: nessa_types::agents::AgentId::CLAUDE,
                        model: nessa_session_view::domain::ConversationModelId::new("test")
                            .unwrap(),
                        mode: nessa_session_view::domain::ConversationApprovalMode::Ask,
                    },
                    notes: ChannelNotes::new("").unwrap(),
                    resources: ChannelResources::new(Vec::new()).unwrap(),
                },
                channel.as_str().to_owned(),
                1,
            )
            .unwrap(),
        )
        .await
        .unwrap();
    channels.place(&fixture.id, &channel).await.unwrap();
    for (id, at) in [(&fixture.id, 2), (&outside, 1)] {
        fixture
            .metadata
            .record(
                id,
                nessa_session_view::domain::ConversationSummary::new(None, None, at, false)
                    .unwrap(),
                "default",
                None,
            )
            .await
            .unwrap();
    }
    let receipt = fixture
        .metadata
        .change_share(ResourceShareChange {
            target: SharedTarget {
                organization: OrganizationId::new("organization").unwrap(),
                kind: SharedKind::Channel,
                id: channel.as_str().to_owned(),
            },
            subject: OwnerRef::Person(PrincipalId::new("org:acme/kai").unwrap()),
            transition: ResourceShareTransition::Grant {
                role: ShareRole::Read,
                ends_at_ms: None,
            },
            expected_revision: None,
            initiator: PrincipalId::new("principal").unwrap(),
            request: Uuid::new_v4().to_string(),
            at_ms: now,
            enterprise_subject: false,
        })
        .await
        .unwrap();
    assert!(receipt.applied);
    let listed = guest
        .call(
            "shares.listSessions",
            json!({"projectId": channel.as_str()}),
        )
        .await
        .unwrap();
    assert_eq!(listed["ok"], true, "{listed}");

    let ids: Vec<&str> = listed["payload"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|chat| chat["sessionId"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec![fixture.id.to_string().as_str()], "{listed}");
    assert!(!ids.contains(&outside.to_string().as_str()));
    let read = guest
        .call("sessions.get", json!({"sessionId": fixture.id.to_string()}))
        .await
        .unwrap();
    assert_eq!(read["ok"], true, "{read}");
    drop(guest.input);
    timeout(EXPECTED, guest.socket).await.unwrap().unwrap();
}

#[derive(Default)]
struct Heard(std::sync::Mutex<Vec<String>>);

impl nessa_gateway_frame::OnConnection for Heard {
    fn opened(&self, connection: nessa_gateway_frame::Opened) -> nessa_gateway_frame::UntilItEnds {
        let who = connection.principal.as_str().to_owned();
        self.0.lock().unwrap().push(who);
        Box::new(())
    }
}

#[tokio::test]
async fn spec_connwork_010_a_guest_connects() {
    let Linked {
        fixture,
        state,
        org,
        journal: _journal,
        ..
    } = linked().await;
    share_with_kai(&fixture, &fixture.id).await;
    let heard = Arc::new(Heard::default());
    let areas = nessa_gateway_frame::OnConnections::default().and("heard", heard.clone());
    let state = state.with_connection_work(areas);
    let key = identity(43).device_key();
    let now = state.clock.unix_milliseconds();
    let mut guest = Guest::open(state, key);
    let ready = guest.authenticate(&org.session(&key, now, 1)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    let read = json!({"sessionId": fixture.id.to_string()});
    guest.call("sessions.get", read).await.unwrap();
    assert_eq!(heard.0.lock().unwrap().len(), 1);
}
