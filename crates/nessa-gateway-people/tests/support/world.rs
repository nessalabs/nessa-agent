use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use async_trait::async_trait;
use nessa_auth::{
    application::org_publication::LeaveOutcome, application::org_publication::LeaveRequest,
    application::org_publication::OrganizationRegistry,
    application::org_publication::OrganizationSnapshot,
    application::org_publication::RegistryPerson, application::org_publication::RegistryTeam,
    application::org_publication::RuleChangeError, application::org_publication::RuleChangeRequest,
};
use nessa_auth::{
    application::ports::AccessError, application::ports::Clock, application::ports::PortFuture,
    application::ports::RegistryFence,
};
use nessa_auth::{
    domain::MembershipRole, domain::OrganizationId, domain::PersonName, domain::PrincipalId,
};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_enterprise::application::{
    AdminCaller, AdminChange, AdminPeopleAnswer, AdminRelayAnswer, ApplyAnswer, AuthorityAdmin,
    AuthorityApply, AuthorityFeed, EnterpriseWireCodec, FeedAnswer, JoinAnswer, JoinTarget,
    OrgBindAnswer,
};
use nessa_enterprise::domain::{
    Acceptance, AuthorityAddress, AuthorityTlsRoots, Binding, Change, ClientId, EnterpriseId,
    EnterpriseName, EnterpriseView, HeldMark, IdentitySource, InviteId, InviteToken, Issuer,
    Membership, MembershipSource, Milliseconds, OrgEntry, OrgKeys, OrgName, OrgPolicy, OrgState,
    PersonId, PinnedKeys, Revision, Standing, Subject, TeamEntry, VerifiedEmail, ViewInvite,
    ViewParts, ViewPerson, DIGEST_BYTES,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::signer::{AuthoritySigner, Ed25519ViewCheck};
use nessa_enterprise::link::application::{
    AuthorityConnector, ConnectedAuthority, EnterpriseLink, LinkPorts, LinkedOrganization, Offered,
    ViewCache,
};
use nessa_enterprise::link::publication::OwnFacts;
use nessa_gateway_frame::testing::{owner, person as signed_in, SignedIn};
use nessa_gateway_frame::Caller;
use nessa_gateway_people::EnterpriseArea;
use nessa_types::http_origin::HttpOrigin;

pub const NOW_MS: u64 = 150_000;
pub const GOOD_TOKEN: &str = "good";

pub fn org(name: &str) -> OrganizationId {
    OrganizationId::new(name).unwrap()
}

pub fn person(seed: u8) -> PersonId {
    PersonId::from_bytes([seed; 17])
}

pub fn caller() -> Caller {
    owner(signed_in(person(5).as_str(), "o1"))
}

pub fn token() -> InviteToken {
    InviteToken {
        enterprise: EnterpriseId::new("ent-e").unwrap(),
        enterprise_name: EnterpriseName::new("Acme").unwrap(),
        invite: InviteId::new("inv-1").unwrap(),
        organization_name: OrgName::new("Beta").unwrap(),
        expires_at_ms: Milliseconds::new(NOW_MS * 2).unwrap(),
        issued_at_ms: Milliseconds::new(NOW_MS).unwrap(),
        authority: AuthorityAddress::new(
            HttpOrigin::parse("https://acme.example").unwrap(),
            [7; DIGEST_BYTES],
        ),
        view_key: DeviceKey::new([9; 32]),
    }
}

pub fn view(of_one: bool, revision: u64) -> ViewParts {
    let entry = |name: &str, seed| OrgEntry {
        organization: org(name),
        name: OrgName::new(name).unwrap(),
        state: OrgState::Joined,
        keys: OrgKeys::new(vec![DeviceKey::new([seed; 32])]).unwrap(),
        origin: None,
        effective_policy: OrgPolicy::OPEN,
    };
    let member = |seed, organization| Membership {
        person: person(seed),
        organization: org(organization),
    };
    ViewParts {
        enterprise: EnterpriseId::new("ent-e").unwrap(),
        name: EnterpriseName::new("Acme").unwrap(),
        of_one,
        organization: org("o1"),
        revision: Revision::new(revision).unwrap(),
        issued_at_ms: NOW_MS,
        max_age_ms: 60_000,
        identity: IdentitySource {
            issuer: Issuer::new("https://sign-in.example").unwrap(),
            client: ClientId::new("nessa").unwrap(),
            membership: MembershipSource::TokenClaim,
        },
        directory_caught_up: true,
        policy: OrgPolicy::OPEN,
        orgs: if of_one {
            vec![entry("o1", 1)]
        } else {
            vec![entry("o1", 1), entry("o2", 2)]
        },
        people: vec![listed(5, "Ada"), listed(6, "Grace")],
        memberships: BTreeSet::from([member(5, "o1"), member(6, "o1")]),
        carried: BTreeSet::new(),
        admins: BTreeSet::from([person(5)]),
        teams: Vec::new(),
        team_members: Vec::new(),
        offers: BTreeSet::new(),
        recovery: None,
        authority_tls_roots: AuthorityTlsRoots::single([0; DIGEST_BYTES]),
        invites: vec![ViewInvite {
            invite: token().invite_ref(),
            organization_name: OrgName::new("Beta").unwrap(),
            issued_by: Some(person(5)),
            expires_at_ms: Milliseconds::new(NOW_MS * 2).unwrap(),
        }],
    }
}

fn listed(seed: u8, name: &str) -> ViewPerson {
    ViewPerson::from_parts(
        person(seed),
        BTreeSet::from([Binding {
            issuer: Issuer::new("https://sign-in.example").unwrap(),
            client: ClientId::new("nessa").unwrap(),
            subject: Subject::new(format!("sub-{seed}")).unwrap(),
        }]),
        None,
        PersonName::new(name).unwrap(),
        Standing::Active,
        None,
        Revision::FIRST,
    )
}

pub fn team(organization: &str, name: &str) -> TeamEntry {
    TeamEntry {
        organization: org(organization),
        group: nessa_auth::domain::GroupId::new(format!("group-{name}")).unwrap(),
        name: nessa_auth::domain::GroupName::new(name).unwrap(),
    }
}

pub struct At(pub u64);

impl Clock for At {
    fn unix_milliseconds(&self) -> u64 {
        self.0
    }
}

pub struct Relay {
    pub answer: AdminRelayAnswer,
    pub people: AdminPeopleAnswer,
    pub asked: Mutex<Vec<(String, u64, AdminChange)>>,
}

#[async_trait]
impl AuthorityAdmin for Relay {
    async fn relay_admin(
        &self,
        _: &EnterpriseId,
        caller: AdminCaller<'_>,
        expected: Revision,
        change: AdminChange,
    ) -> AdminRelayAnswer {
        let by = match caller {
            AdminCaller::Token(token) => format!("token {token}"),
            AdminCaller::Local(person) => person.as_str().to_owned(),
        };
        let mut asked = self.asked.lock().unwrap();
        asked.push((by, expected.get(), change));
        self.answer.clone()
    }

    async fn admin_people(
        &self,
        _: &PersonId,
        _: Option<&str>,
        _: Option<&PersonId>,
        _: Option<Standing>,
    ) -> AdminPeopleAnswer {
        self.people.clone()
    }

    fn authority_origin(&self) -> Option<HttpOrigin> {
        HttpOrigin::parse("https://acme.example")
    }
}

struct Feed(Mutex<Option<FeedAnswer>>);

#[async_trait]
impl AuthorityFeed for Feed {
    async fn view(&self, _: &OrganizationId, _: Option<HeldMark>) -> FeedAnswer {
        let next = self.0.lock().unwrap().take();
        next.unwrap_or(FeedAnswer::Unreachable)
    }
}

struct Authority {
    applies: ApplyAnswer,
    joins: JoinAnswer,
}

#[async_trait]
impl AuthorityApply for Authority {
    async fn apply(&self, _: &OrganizationId, _: Change) -> ApplyAnswer {
        self.applies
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

#[async_trait]
impl JoinTarget for Authority {
    async fn join(&self, _: Acceptance) -> JoinAnswer {
        self.joins.clone()
    }
}

struct Connector {
    joins: JoinAnswer,
    relay: Arc<Relay>,
}

impl AuthorityConnector for Connector {
    fn connect(
        &self,
        _: EnterpriseId,
        _: AuthorityAddress,
        _: Arc<ViewCache>,
    ) -> ConnectedAuthority {
        let authority = Arc::new(Authority {
            applies: ApplyAnswer::Unreachable,
            joins: self.joins.clone(),
        });
        ConnectedAuthority {
            feed: Arc::new(Feed(Mutex::default())),
            apply: authority.clone(),
            join: authority,
            admin: self.relay.clone(),
        }
    }
}

struct Codec {
    view_key: DeviceKey,
}

impl EnterpriseWireCodec for Codec {
    fn decode_invite_token(&self, raw: &str) -> Option<InviteToken> {
        (raw == GOOD_TOKEN).then(|| InviteToken {
            view_key: self.view_key,
            ..token()
        })
    }

    fn encode_invite_token(&self, _: &InviteToken) -> Option<String> {
        Some(GOOD_TOKEN.to_owned())
    }

    fn admin_intent_nonce(
        &self,
        _: &EnterpriseId,
        _: &HttpOrigin,
        _: &AdminChange,
        expected: Revision,
    ) -> String {
        format!("nonce-{}", expected.get())
    }
}

pub struct Registry {
    pub held: Result<OrganizationSnapshot, AccessError>,
    pub rules: Result<u64, RuleChangeError>,
    pub leaves: Result<u64, RuleChangeError>,
    pub asked: Mutex<Vec<RuleChangeRequest>>,
    pub reads: Arc<AtomicU32>,
}

impl Default for Registry {
    fn default() -> Self {
        let known = |seed| RegistryPerson {
            principal: PrincipalId::new(person(seed).as_str()).unwrap(),
            admin: seed == 5,
            sign_in: None,
            name: None,
        };
        Self {
            held: Ok(OrganizationSnapshot {
                revision: 4,
                people: vec![known(5), known(6)],
                teams: vec![RegistryTeam {
                    group: team("o1", "Design").group,
                    name: team("o1", "Design").name,
                    members: vec![known(6).principal],
                }],
                rule: None,
            }),
            rules: Ok(5),
            leaves: Ok(5),
            asked: Mutex::default(),
            reads: Arc::default(),
        }
    }
}

impl OrganizationRegistry for Registry {
    fn snapshot<'a>(&'a self, _: &'a OrganizationId) -> PortFuture<'a, OrganizationSnapshot> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { self.held.clone() })
    }

    fn set_rule<'a>(&'a self, request: RuleChangeRequest) -> PortFuture<'a, u64, RuleChangeError> {
        self.asked.lock().unwrap().push(request);
        Box::pin(async { self.rules })
    }

    fn note_leave<'a>(&'a self, _: LeaveRequest) -> PortFuture<'a, u64, RuleChangeError> {
        Box::pin(async { self.leaves })
    }

    fn settle_leave<'a>(
        &'a self,
        _: &'a OrganizationId,
        noted: u64,
        _: LeaveOutcome,
    ) -> PortFuture<'a, u64, RuleChangeError> {
        Box::pin(async move { Ok(noted) })
    }
}

pub struct Steady;

impl RegistryFence for Steady {
    fn steady(&self) -> PortFuture<'_, Box<dyn Send>> {
        Box::pin(async { Ok(Box::new(()) as Box<dyn Send>) })
    }
}

pub struct World {
    pub held: Option<ViewParts>,
    pub next: Option<ViewParts>,
    pub relays: AdminRelayAnswer,
    pub people: AdminPeopleAnswer,
    pub applies: ApplyAnswer,
    pub joins: JoinAnswer,
    pub registry: Registry,
    pub access: SignedIn,
    pub now_ms: u64,
}

impl World {
    pub fn holding(held: Option<ViewParts>) -> Self {
        Self {
            held,
            next: None,
            relays: AdminRelayAnswer::Unavailable,
            people: AdminPeopleAnswer::Unavailable,
            applies: ApplyAnswer::Unreachable,
            joins: JoinAnswer::Unreachable,
            registry: Registry::default(),
            access: SignedIn::now(person(5).as_str(), "o1", MembershipRole::Admin),
            now_ms: NOW_MS,
        }
    }

    pub fn served() -> Self {
        Self::holding(Some(view(false, 2)))
    }

    pub fn linked(self) -> (EnterpriseArea, Arc<Relay>) {
        let signer = AuthoritySigner::ephemeral("o1").unwrap();
        let cache = Arc::new(ViewCache::new(
            PinnedKeys::new(
                EnterpriseId::new("ent-e").unwrap(),
                org("o1"),
                [signer.key().unwrap()],
            ),
            Arc::new(Ed25519ViewCheck),
        ));
        let signed = |parts| signer.sign_view(EnterpriseView::new(parts)).unwrap();
        if let Some(held) = self.held {
            assert_eq!(cache.offer(&signed(held)), Offered::Applied);
        }
        let next = self
            .next
            .map(|next| FeedAnswer::View(Box::new(signed(next))));
        let relay = Arc::new(Relay {
            answer: self.relays,
            people: self.people,
            asked: Mutex::default(),
        });
        let link = EnterpriseLink::new(
            org("o1"),
            LinkPorts {
                feed: Arc::new(Feed(Mutex::new(next))),
                apply: Arc::new(Authority {
                    applies: self.applies,
                    joins: self.joins.clone(),
                }),
            },
            cache,
            OwnFacts {
                keys: OrgKeys::new(vec![DeviceKey::new([1; 32])]).unwrap(),
                origin: None,
                local_issuer: None,
            },
        );
        let linked = LinkedOrganization {
            link: Arc::new(link),
            registry: Arc::new(self.registry),
            fence: Arc::new(Steady),
            codec: Some(Arc::new(Codec {
                view_key: signer.key().unwrap(),
            })),
            connector: Some(Arc::new(Connector {
                joins: self.joins,
                relay: relay.clone(),
            })),
            admin_relay: RwLock::new(Some(relay.clone())),
            policy: Some(Arc::new(CedarEnterprisePolicy::new().unwrap())),
        };
        let area = EnterpriseArea {
            linked: Some(Arc::new(linked)),
            access: Arc::new(self.access),
            clock: Arc::new(At(self.now_ms)),
        };
        (area, relay)
    }

    pub fn area(self) -> EnterpriseArea {
        self.linked().0
    }
}
