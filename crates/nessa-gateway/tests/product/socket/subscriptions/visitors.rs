use super::*;
use crate::product::visitor::{VisitorDial, VisitorRuntime};
use nessa_agent_ports::agent_execution::permissions::IdlePermissionRules;
use nessa_auth::{application::org_publication::LeaveOutcome, application::org_publication::LeaveRequest, application::org_publication::OrganizationRegistry, application::org_publication::OrganizationSnapshot, application::org_publication::RuleChangeError, application::org_publication::RuleChangeRequest};
use nessa_auth::application::ports::RegistryFence;
use nessa_auth::application::session::SessionJournal;
use nessa_auth::{domain::org_statement::CLOCK_SKEW_MS, domain::org_statement::MAX_SESSION_LIFE_MS};
use nessa_auth::domain::PersonName;
use nessa_conversation::application::{
    BrowserAudit, BrowserAuditRecord, ConversationFuture, EffectLink, EffectLinkFault,
};
use nessa_conversation_stores::infrastructure::CedarBrowserPolicyEvaluator;
use nessa_enterprise::application::{
    ApplyAnswer, AuthorityApply, AuthorityFeed, FeedAnswer, OrgBindAnswer,
};
use nessa_enterprise::domain::{
    AuthorityTlsRoots, Binding, Change, ClientId, EnterpriseId, EnterpriseName, EnterpriseView,
    HeldMark, IdentitySource, Issuer, Membership, MembershipSource, OrgEntry, OrgKeys, OrgName,
    OrgPolicy, OrgState, PersonId, PinnedKeys, Revision, ShareSubject, Standing, Subject,
    VerifiedEmail, ViewParts, ViewPerson, DEFAULT_MAX_AGE_MS, DIGEST_BYTES,
};
use nessa_enterprise::infrastructure::cedar::CedarVisitorPolicy;
use nessa_enterprise::infrastructure::signer::{AuthoritySigner, Ed25519ViewCheck};
use nessa_enterprise::link::application::{
    EnterpriseLink, LinkPorts, LinkedOrganization, Offered, ViewCache,
};
use nessa_enterprise::link::publication::OwnFacts;
use nessa_enterprise::link::visitor::{OfferLedger, VisitorRoster, VisitorRosterConfig};
use nessa_gateway_people::VisitorSessions;
use std::collections::BTreeSet;

struct Quiet;

impl BrowserAudit for Quiet {
    fn record(&self, _: BrowserAuditRecord) -> ConversationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

impl EffectLink for Quiet {
    fn exchange(&self, _: String) -> Result<String, EffectLinkFault> {
        Err(EffectLinkFault::Before)
    }
}

struct Silent;

#[async_trait::async_trait]
impl AuthorityFeed for Silent {
    async fn view(&self, _: &OrganizationId, _: Option<HeldMark>) -> FeedAnswer {
        FeedAnswer::Unreachable
    }
}

#[async_trait::async_trait]
impl AuthorityApply for Silent {
    async fn apply(&self, _: &OrganizationId, _: Change) -> ApplyAnswer {
        ApplyAnswer::Unreachable
    }

    async fn bind(
        &self,
        _: &OrganizationId,
        _: Binding,
        _: Option<VerifiedEmail>,
        _: PersonName,
    ) -> OrgBindAnswer {
        OrgBindAnswer::Unreachable
    }
}

impl RegistryFence for Silent {
    fn steady(&self) -> PortFuture<'_, Box<dyn Send>> {
        Box::pin(async { Ok(Box::new(()) as Box<dyn Send>) })
    }
}

impl OrganizationRegistry for Silent {
    fn snapshot<'a>(&'a self, _: &'a OrganizationId) -> PortFuture<'a, OrganizationSnapshot> {
        Box::pin(async { Err(AccessError::Unavailable) })
    }

    fn set_rule(&self, _: RuleChangeRequest) -> PortFuture<'_, u64, RuleChangeError> {
        Box::pin(async { Err(RuleChangeError::Unavailable) })
    }

    fn note_leave(&self, _: LeaveRequest) -> PortFuture<'_, u64, RuleChangeError> {
        Box::pin(async { Err(RuleChangeError::Unavailable) })
    }

    fn settle_leave<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: u64,
        _: LeaveOutcome,
    ) -> PortFuture<'a, u64, RuleChangeError> {
        Box::pin(async { Err(RuleChangeError::Unavailable) })
    }
}

struct Warmed(Arc<dyn Clock>);

impl Clock for Warmed {
    fn unix_milliseconds(&self) -> u64 {
        self.0.unix_milliseconds() + MAX_SESSION_LIFE_MS + CLOCK_SKEW_MS
    }
}

pub(super) struct Host {
    clock: Arc<dyn Clock>,
    authority: AuthoritySigner,
    cache: Arc<ViewCache>,
    offers: Arc<OfferLedger>,
    roster: Arc<VisitorRoster>,
    linked: Arc<LinkedOrganization>,
}

fn here() -> OrganizationId {
    OrganizationId::new("organization").unwrap()
}

fn sibling() -> OrganizationId {
    OrganizationId::new("sibling").unwrap()
}

fn ada() -> PersonId {
    PersonId::from_bytes([7; 17])
}

pub(super) fn ada_there() -> String {
    format!("org:sibling/{}", ada().as_str())
}

impl Host {
    pub(super) fn new(
        clock: Arc<dyn Clock>,
        audience: AudienceId,
        journal: Arc<dyn SessionJournal>,
        closures: &VisitorGroupClosures,
    ) -> Self {
        let authority = AuthoritySigner::ephemeral("organization").unwrap();
        let enterprise = EnterpriseId::new("enterprise").unwrap();
        let pinned = PinnedKeys::new(enterprise, here(), authority.key());
        let cache = Arc::new(ViewCache::new(pinned, Arc::new(Ed25519ViewCheck)));
        let offers = Arc::new(OfferLedger::new());
        let started_at_ms = clock.unix_milliseconds();
        let clock: Arc<dyn Clock> = Arc::new(Warmed(clock));
        let roster = Arc::new(VisitorRoster::new(VisitorRosterConfig {
            view_cache: cache.clone(),
            offers: offers.clone(),
            policy: Arc::new(CedarVisitorPolicy::new().unwrap()),
            journal: Some(journal),
            started_at_ms,
            clock: clock.clone(),
            audience,
            organization: here(),
        }));
        closures.attach(roster.clone());
        let ports = LinkPorts {
            feed: Arc::new(Silent),
            apply: Arc::new(Silent),
        };
        let own = OwnFacts {
            keys: OrgKeys::new(vec![identity(42).device_key()]).unwrap(),
            origin: None,
            local_issuer: None,
        };
        let linked = Arc::new(LinkedOrganization {
            link: Arc::new(EnterpriseLink::new(here(), ports, cache.clone(), own)),
            registry: Arc::new(Silent),
            fence: Arc::new(Silent),
            codec: None,
            connector: None,
            admin_relay: std::sync::RwLock::new(None),
            policy: None,
        });
        Self {
            clock,
            authority,
            cache,
            offers,
            roster,
            linked,
        }
    }

    pub(super) fn now(&self) -> u64 {
        self.clock.unix_milliseconds()
    }

    pub(super) fn sessions(&self) -> VisitorSessions {
        VisitorSessions {
            roster: self.roster.clone(),
            linked: self.linked.clone(),
        }
    }

    pub(super) fn serve(&self, state: ProductRouteState) -> ProductRouteState {
        state
            .with_enterprise(self.linked.clone())
            .with_visitor(Arc::new(VisitorRuntime {
                roster: self.roster.clone(),
                offers: self.offers.clone(),
                policy: Arc::new(CedarVisitorPolicy::new().unwrap()),
                calls: Arc::new(
                    nessa_auth_adapters::cedar::guest_call::CedarGuestCallPolicy::new().unwrap(),
                ),
                origin: String::new(),
                statement_signer: Arc::new(OrgSigner(identity(42))),
                seats: Default::default(),
            }))
    }

    fn joined(&self, revision: u64, now_ms: u64, sibling_joined: bool) {
        let entry = |organization: OrganizationId, name: &str, seed: u8| OrgEntry {
            organization,
            name: OrgName::new(name).unwrap(),
            keys: OrgKeys::new(vec![identity(seed).device_key()]).unwrap(),
            origin: None,
            state: OrgState::Joined,
            effective_policy: OrgPolicy::OPEN,
        };
        let mut orgs = vec![entry(here(), "Here", 42)];
        let (mut people, mut memberships) = (Vec::new(), BTreeSet::new());
        let issuer = Issuer::new("https://sign-in.example").unwrap();
        let client = ClientId::new("client").unwrap();
        if sibling_joined {
            orgs.push(entry(sibling(), "Sibling", 45));
            people.push(ViewPerson::from_parts(
                ada(),
                BTreeSet::from([Binding {
                    issuer: issuer.clone(),
                    client: client.clone(),
                    subject: Subject::new("ada").unwrap(),
                }]),
                None,
                PersonName::new("Ada").unwrap(),
                Standing::Active,
                None,
                Revision::FIRST,
            ));
            memberships.insert(Membership {
                person: ada(),
                organization: sibling(),
            });
        }
        let view = EnterpriseView::new(ViewParts {
            enterprise: EnterpriseId::new("enterprise").unwrap(),
            name: EnterpriseName::new("Enterprise").unwrap(),
            of_one: false,
            organization: here(),
            revision: Revision::new(revision).unwrap(),
            issued_at_ms: now_ms,
            max_age_ms: DEFAULT_MAX_AGE_MS,
            identity: IdentitySource {
                issuer,
                client,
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
            authority_tls_roots: AuthorityTlsRoots::single([0; DIGEST_BYTES]),
            invites: Vec::new(),
        });
        let held = self.cache.offer(&self.authority.sign_view(view).unwrap());
        assert_eq!(held, Offered::Applied);
    }

    pub(super) fn arrives(&self, state: ProductRouteState, window: u8) -> Guest {
        self.joined(1, self.now(), true);
        Guest::proving(state, self.dial(window))
    }

    fn dial(&self, seed: u8) -> VisitorDial {
        let subject = ShareSubject::Person(ada());
        VisitorDial {
            window_key: identity(seed).device_key(),
            offer_revision: self.offers.offer(subject.clone()).revision,
            subject,
        }
    }
}

pub(super) fn statement(window: u8, issued: u64, revision: u64) -> String {
    let signer = OrgSigner(identity(45));
    let statement = OrgStatement::new(
        sibling(),
        signer.public_key(),
        issued,
        issued + MAX_SESSION_LIFE_MS,
        StatementBody::VisitorSession {
            person: PrincipalId::new(ada().as_str()).unwrap(),
            window_key: identity(window).device_key(),
            toward: here(),
            enterprise: "enterprise".to_owned(),
            view_revision: 1,
            registry_revision: revision,
            groups: Vec::new(),
        },
    );
    seal(&statement.unwrap(), &signer).unwrap()
}

struct Visit {
    linked: Linked,
    visitor: Guest,
    now: u64,
}

async fn visit() -> Visit {
    visit_to(linked().await).await
}

async fn visit_to(linked: Linked) -> Visit {
    let now = linked.visitors.now();
    let mut visitor = linked.visitors.arrives(linked.state.clone(), 43);
    let ready = visitor.authenticate(&statement(43, now, 1)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    assert_eq!(ready["payload"]["principalId"], ada_there(), "{ready}");
    Visit {
        linked,
        visitor,
        now,
    }
}

fn about(chat: &ConversationId) -> Value {
    json!({ "sessionId": chat.to_string() })
}

#[tokio::test]
async fn spec_visit_015_a_visitor_follows_a_shared_chat_and_nothing_else() {
    let mut visit = visit().await;
    let fixture = &visit.linked.fixture;
    let unshared = fixture.create().await;
    share_to(&ada_there(), ShareRole::Read, fixture, &fixture.id).await;
    let visitor = &mut visit.visitor;
    let read = visitor.call("sessions.get", about(&fixture.id)).await;
    assert_eq!(read.unwrap()["ok"], true);
    let told = visitor.view_told("shared", &fixture.id).await;
    assert_eq!(told["event"], "follows.changed", "{told}");
    let refused = visitor.view_told("unshared", &unshared).await;
    assert_eq!(refusal(&refused), "session_not_found");
    for method in [
        "sessions.list",
        "sessions.create",
        "visitors.attest",
        "enterprise.get",
        "enterprise.listAdmins",
        "vault.list",
        "terminals.open",
    ] {
        let refused = visitor.call(method, json!({})).await.unwrap();
        assert_eq!(refused["error"]["code"], "not_allowed", "{method}");
    }
}

#[tokio::test]
async fn spec_visit_015_a_refresh_keeps_the_session() {
    let mut visit = visit().await;
    let now = visit.now;
    let fixture = &visit.linked.fixture;
    share_to(&ada_there(), ShareRole::Read, fixture, &fixture.id).await;
    let visitor = &mut visit.visitor;
    let refresh = |statement: String| json!({ "statement": statement });
    let kept = visitor
        .call("guests.refresh", refresh(statement(43, now + 1, 2)))
        .await
        .unwrap();
    assert_eq!(
        kept["payload"]["untilMs"],
        now + 1 + MAX_SESSION_LIFE_MS,
        "{kept}"
    );
    for (again, code) in [
        (statement(43, now, 1), "statement_older"),
        (statement(44, now + 2, 3), "statement_other_key"),
        ("nonsense".to_owned(), "statement_malformed"),
    ] {
        let refused = visitor.call("guests.refresh", refresh(again)).await;
        assert_eq!(refused.unwrap()["error"]["code"], code);
    }
    let read = visitor.call("sessions.get", about(&fixture.id)).await;
    assert_eq!(read.unwrap()["ok"], true);
}

#[tokio::test]
async fn spec_visit_015_the_socket_closes_when_the_visit_ends() {
    for ends in [
        |host: &Host, _: u64| {
            host.offers.withdraw(&ShareSubject::Person(ada()));
        },
        |host: &Host, now: u64| host.joined(2, now, false),
    ] {
        let mut visit = visit().await;
        let host = &visit.linked.visitors;
        ends(host, visit.now);
        assert_eq!(host.roster.sweep(true).await.released.len(), 1);
        assert_eq!(visit.visitor.close_code().await, Some(4004));
        timeout(EXPECTED, visit.visitor.socket)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(host.roster.live_count().await, 0);
    }
}

#[tokio::test]
async fn spec_visit_007_the_call_that_found_the_visit_over_is_named() {
    for method in ["sessions.get", "shares.listReceived", "guests.refresh"] {
        let mut visit = visit().await;
        let host = &visit.linked.visitors;
        host.offers.withdraw(&ShareSubject::Person(ada()));
        let asked = about(&visit.linked.fixture.id);
        let answer = visit.visitor.call(method, asked).await;
        assert!(answer.is_none_or(|answer| answer["ok"] == false));
        let records = journaled(&visit.linked.journal);
        let denied = records.iter().find(|record| record["method"] == method);
        let denied = denied.unwrap_or_else(|| panic!("{method}: {records:#?}"));
        assert!(denied["initiatorId"].is_string(), "{denied:#?}");
    }
}

#[tokio::test]
async fn spec_visit_015_hanging_up_lets_the_visit_go() {
    let visit = visit().await;
    let roster = visit.linked.visitors.roster.clone();
    assert_eq!(roster.live_count().await, 1);
    drop(visit.visitor.input);
    timeout(EXPECTED, async {
        while roster.live_count().await > 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn spec_visit_015_a_statement_opens_only_a_dialed_connection_of_its_own_key() {
    let linked = linked().await;
    let now = linked.visitors.now();
    linked.visitors.joined(1, now, true);
    let mut plain = Guest::proving(linked.state.clone(), crate::product::socket::BearerProof);
    let refused = plain.authenticate(&statement(43, now, 1)).await;
    assert_eq!(refused["ok"], false, "{refused}");
    let mut other = Guest::proving(linked.state.clone(), linked.visitors.dial(44));
    let refused = other.authenticate(&statement(43, now, 1)).await;
    assert_eq!(refused["ok"], false, "{refused}");
    assert_eq!(linked.visitors.roster.live_count().await, 0);
}

#[tokio::test]
async fn spec_visit_015_a_visitor_is_not_sent_the_owners_notices() {
    let linked = linked().await;
    let now = linked.visitors.now();
    let fixture = &linked.fixture;
    share_to(&ada_there(), ShareRole::Read, fixture, &fixture.id).await;
    let (_rules, board) = super::super::open_rules();
    board.waiting(&ReviewNotice {
        conversation_id: fixture.id.to_string(),
        execution_id: ExecutionId::new("turn").unwrap(),
        permission_id: PermissionId::new("waiting").unwrap(),
        tool: "Bash".into(),
    });
    let state = linked.state.clone().with_permission_rules(board);
    let service = state.conversation.service.as_ref().unwrap();
    let policy = CedarBrowserPolicyEvaluator::validated().unwrap();
    let (rules, quiet) = (Arc::new(IdlePermissionRules), Arc::new(Quiet));
    service.bind_browser_acts(Arc::new(policy), rules, quiet.clone(), quiet);
    let mut visitor = linked.visitors.arrives(state, 43);
    let ready = visitor.authenticate(&statement(43, now, 1)).await;
    assert_eq!(ready["ok"], true, "{ready}");
    for _ in 0..3 {
        let read = visitor.call("sessions.get", about(&fixture.id)).await;
        assert_eq!(read.unwrap()["ok"], true);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(visitor.events.is_empty(), "{:?}", visitor.events);
}

#[tokio::test]
async fn spec_gwcall_014_a_visitor_by_the_share() {
    use super::super::super::sessions_area::SessionsArea;
    use nessa_gateway_frame::AdmittedAs;

    let (area, routes) = SessionsArea::received();
    let mut linked = linked().await;
    linked.state = linked.state.with_areas(routes);
    let mut visit = visit_to(linked).await;
    let fixture = &visit.linked.fixture;
    let (read, commented) = (fixture.create().await, fixture.create().await);
    let unshared = fixture.create().await;
    let ada = ada_there();
    share_to(&ada, ShareRole::Read, fixture, &read).await;
    share_to(&ada, ShareRole::Comment, fixture, &commented).await;
    share_to(&ada, ShareRole::Use, fixture, &fixture.id).await;
    let visitor = &mut visit.visitor;
    for (chat, code) in [
        (&unshared, "session_not_found"),
        (&read, "not_allowed"),
        (&commented, "share_comment_only"),
    ] {
        let refused = visitor.call("sessions.listDecisions", about(chat)).await;
        assert_eq!(refused.unwrap()["error"]["code"], code);
    }
    let told = visitor
        .call("sessions.listDecisions", about(&fixture.id))
        .await
        .unwrap();
    let nothing = json!({"items": [], "complete": true});
    assert_eq!(told["payload"], nothing, "{told}");
    let listed = visitor.call("shares.listReceived", json!({})).await;
    let listed = listed.unwrap();
    assert_eq!(listed["ok"], true, "{listed}");
    let person = PrincipalId::new(ada).unwrap();
    assert_eq!(area.reached_by(), [AdmittedAs::Visitor { person }]);
}

#[tokio::test]
async fn spec_contract_020_a_visitor_is_told_whether_a_refused_call_may_have_happened() {
    let mut visit = visit().await;
    let unshared = visit.linked.fixture.create().await;
    for (method, params) in [
        ("sessions.get", about(&unshared)),
        ("sessions.listDecisions", about(&unshared)),
        ("sessions.create", json!({})),
        ("shares.set", json!({ "nonsense": true })),
        ("issues.create", json!({ "nonsense": true })),
    ] {
        let refused = visit.visitor.call(method, params).await.unwrap();
        assert_eq!(refused["error"]["applied"], "no", "{method} {refused}");
    }
}
