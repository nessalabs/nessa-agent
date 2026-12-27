use super::application::{EnterpriseLink, Left, LinkPorts, OwnTeamsRefused, Passed, ViewCache};
use super::infrastructure::{InProcessApply, InProcessFeed, RandomIds};
use super::publication::{content_of, publication_of, OwnFacts};
use crate::application::{
    ApplyAnswer, Authority, AuthorityApply, AuthorityCalls, EnterpriseFeed, EnterpriseStore,
    OrgBindAnswer, StoreAnswer, ViewAnswer,
};
use crate::domain::{
    Acceptance, Actor, Binding, Change, ClientId, Directory, EnterpriseId, EnterpriseName,
    EnterpriseOfOne, EnterpriseRecord, EnterpriseView, Founder, IdentitySource, InviteId, Issuer,
    JoiningPeople, ListedPerson, MembershipSource, Milliseconds, OrgKeys, OrgName, OrgState,
    PersonId, PinnedKeys, Refusal, ServedEnterprise, Subject, VerifiedEmail, DEFAULT_MAX_AGE_MS,
    LEAVE_MARGIN_MS, MAX_PUBLISHED_PEOPLE,
};
use crate::infrastructure::cedar::CedarEnterprisePolicy;
use crate::infrastructure::memory::MemoryAuthority;
use crate::infrastructure::signer::{AuthoritySigner, Ed25519ViewCheck};
use async_trait::async_trait;
use nessa_auth::application::org_publication::{
    ExternalSignIn, LeaveOutcome, LeaveRequest, OrganizationRegistry, OrganizationSnapshot,
    RegistryPerson, RegistryTeam, RuleChangeError, RuleChangeRequest,
};
use nessa_auth::application::ports::{AccessError, Clock, PortFuture, RegistryFence};
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{
    DirectoryListing, GroupId, GroupName, OrganizationId, OrganizationRule, PersonName, PrincipalId,
};
use nessa_types::http_origin::HttpOrigin;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const ISSUER: &str = "https://sign-in.example";
const OWN_SEED: u8 = 11;

fn org(name: &str) -> OrganizationId {
    OrganizationId::new(name).unwrap()
}

fn enterprise(name: &str) -> EnterpriseId {
    EnterpriseId::new(name).unwrap()
}

fn identity() -> IdentitySource {
    IdentitySource {
        issuer: Issuer::new(ISSUER).unwrap(),
        client: ClientId::new("nessa").unwrap(),
        membership: MembershipSource::TokenClaim,
    }
}

fn binding(subject: &str) -> Binding {
    Binding {
        issuer: Issuer::new(ISSUER).unwrap(),
        client: ClientId::new("nessa").unwrap(),
        subject: Subject::new(subject).unwrap(),
    }
}

fn keys(seed: u8) -> OrgKeys {
    OrgKeys::new(vec![DeviceKey::new([seed; DeviceKey::LENGTH])]).unwrap()
}

fn principal(seed: u8) -> PrincipalId {
    PrincipalId::new(format!("p{seed}")).unwrap()
}

fn registry_person(seed: u8, admin: bool) -> RegistryPerson {
    RegistryPerson {
        principal: principal(seed),
        admin,
        sign_in: Some(ExternalSignIn {
            issuer: ISSUER.to_owned(),
            subject: format!("sub-{seed}"),
        }),
        name: Some(PersonName::new(format!("Person {seed}")).unwrap()),
    }
}

fn snapshot(revision: u64, people: &[u8]) -> OrganizationSnapshot {
    OrganizationSnapshot {
        revision,
        people: people
            .iter()
            .map(|seed| registry_person(*seed, *seed == people[0]))
            .collect(),
        teams: vec![RegistryTeam {
            group: GroupId::new("g1").unwrap(),
            name: GroupName::new("Design").unwrap(),
            members: people.iter().take(1).map(|seed| principal(*seed)).collect(),
        }],
        rule: None,
    }
}

struct Registry {
    snapshot: Mutex<OrganizationSnapshot>,
    down: AtomicBool,
    settle_down: AtomicBool,
    leaves: Mutex<Vec<LeaveRequest>>,
    outcomes: Mutex<Vec<LeaveOutcome>>,
    snapshot_takes: Mutex<Option<(Arc<Clocked>, u64)>>,
}

impl Registry {
    fn new(snapshot: OrganizationSnapshot) -> Self {
        Self {
            snapshot: Mutex::new(snapshot),
            down: AtomicBool::new(false),
            settle_down: AtomicBool::new(false),
            leaves: Mutex::new(Vec::new()),
            outcomes: Mutex::new(Vec::new()),
            snapshot_takes: Mutex::new(None),
        }
    }
}

impl Registry {
    fn set(&self, snapshot: OrganizationSnapshot) {
        *self.snapshot.lock().unwrap() = snapshot;
    }
}

impl OrganizationRegistry for Registry {
    fn snapshot<'a>(&'a self, _: &'a OrganizationId) -> PortFuture<'a, OrganizationSnapshot> {
        let snapshot = self.snapshot.lock().unwrap().clone();
        let down = self.down.load(Ordering::SeqCst);
        let takes = self.snapshot_takes.lock().unwrap().clone();
        Box::pin(async move {
            if let Some((clock, ms)) = takes {
                clock.0.fetch_add(ms, Ordering::SeqCst);
            }
            if down {
                Err(AccessError::Unavailable)
            } else {
                Ok(snapshot)
            }
        })
    }

    fn set_rule<'a>(&'a self, _: RuleChangeRequest) -> PortFuture<'a, u64, RuleChangeError> {
        Box::pin(async { Err(RuleChangeError::Unavailable) })
    }

    fn note_leave<'a>(&'a self, request: LeaveRequest) -> PortFuture<'a, u64, RuleChangeError> {
        self.leaves.lock().unwrap().push(request);
        Box::pin(async { Ok(1) })
    }

    fn settle_leave<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: u64,
        outcome: LeaveOutcome,
    ) -> PortFuture<'a, u64, RuleChangeError> {
        if self.settle_down.load(Ordering::SeqCst) {
            return Box::pin(async { Err(RuleChangeError::Unavailable) });
        }
        self.outcomes.lock().unwrap().push(outcome);
        Box::pin(async { Ok(2) })
    }
}

struct Fence(Arc<AtomicBool>);

struct Held(Arc<AtomicBool>);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl RegistryFence for Fence {
    fn steady(&self) -> PortFuture<'_, Box<dyn Send>> {
        let held = self.0.clone();
        Box::pin(async move {
            held.store(true, Ordering::SeqCst);
            Ok::<Box<dyn Send>, AccessError>(Box::new(Held(held)))
        })
    }
}

struct Recorded {
    inner: InProcessApply,
    calls: Mutex<Vec<(String, bool)>>,
    fenced: Arc<AtomicBool>,
    busy_publish: AtomicBool,
    hang_after_leave: AtomicBool,
}

impl Recorded {
    fn calls(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap()
            .iter()
            .map(|(call, _)| call.clone())
            .collect()
    }

    fn all_fenced(&self) -> bool {
        self.calls.lock().unwrap().iter().all(|(_, held)| *held)
    }

    fn forget(&self) {
        self.calls.lock().unwrap().clear();
    }

    fn note(&self, call: String) {
        let held = self.fenced.load(Ordering::SeqCst);
        self.calls.lock().unwrap().push((call, held));
    }
}

#[async_trait]
impl AuthorityApply for Recorded {
    async fn apply(&self, organization: &OrganizationId, change: Change) -> ApplyAnswer {
        let call = match &change {
            Change::Publish { publication } => format!("publish {}", publication.revision()),
            Change::Leave { .. } => "leave".to_owned(),
            other => format!("{other:?}"),
        };
        self.note(call);
        if matches!(change, Change::Publish { .. }) && self.busy_publish.load(Ordering::SeqCst) {
            return ApplyAnswer::Busy;
        }
        let leave = matches!(change, Change::Leave { .. });
        let answer = self.inner.apply(organization, change).await;
        if leave && self.hang_after_leave.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        answer
    }

    async fn bind(
        &self,
        organization: &OrganizationId,
        binding: Binding,
        email: Option<VerifiedEmail>,
        display_name: PersonName,
    ) -> OrgBindAnswer {
        self.note(format!("bind {}", binding.subject.as_str()));
        self.inner
            .bind(organization, binding, email, display_name)
            .await
    }
}

struct Clocked(AtomicU64);

#[derive(Clone)]
struct Stored {
    store: Arc<MemoryAuthority>,
    clock: Arc<Clocked>,
}

impl Clock for Clocked {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct World {
    store: Arc<MemoryAuthority>,
    authority: Authority,
    registry: Registry,
    fence: Fence,
    apply: Arc<Recorded>,
    link: EnterpriseLink,
    clock: Arc<Clocked>,
    signer_key: DeviceKey,
}

fn committed(answer: StoreAnswer) {
    assert!(
        matches!(answer, StoreAnswer::Committed(_)),
        "expected a commit, got {answer:?}"
    );
}

fn authority_over(store: &Arc<MemoryAuthority>) -> Authority {
    Authority::new(
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(RandomIds),
    )
}

fn founder() -> Actor {
    Actor::Person(PersonId::from_random([1; 17]))
}

async fn of_one_world(organization: &OrganizationId) -> Stored {
    let clock = Arc::new(Clocked(AtomicU64::new(10)));
    let store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock.clone()));
    committed(
        store
            .found(
                EnterpriseRecord::of_one(EnterpriseOfOne {
                    id: enterprise("solo-o1"),
                    name: EnterpriseName::new("Solo").unwrap(),
                    identity: identity(),
                    organization: organization.clone(),
                    organization_name: OrgName::new("Solo").unwrap(),
                    keys: keys(OWN_SEED),
                    origin: None,
                }),
                &Actor::Authority,
            )
            .await,
    );
    Stored { store, clock }
}

async fn served_world(organization: &OrganizationId) -> Stored {
    let stored = of_one_world(organization).await;
    let store = stored.store.clone();
    committed(
        store
            .found(
                EnterpriseRecord::served(ServedEnterprise {
                    id: enterprise("ent-e"),
                    name: EnterpriseName::new("Acme").unwrap(),
                    identity: identity(),
                    founder: Founder {
                        person: PersonId::from_random([1; 17]),
                        binding: binding("sub-1"),
                        email: None,
                        display_name: PersonName::new("Founder").unwrap(),
                    },
                }),
                &Actor::Authority,
            )
            .await,
    );
    let authority = authority_over(&store);
    let invite = InviteId::new("invite-1").unwrap();
    committed(
        authority
            .apply_current(
                &enterprise("ent-e"),
                &founder(),
                &Change::Invite {
                    invite: invite.clone(),
                    organization_name: OrgName::new("Org").unwrap(),
                    expires_at_ms: Milliseconds::new(1_000).unwrap(),
                },
            )
            .await,
    );
    committed(
        authority
            .apply_current(
                &enterprise("ent-e"),
                &Actor::Organization(organization.clone()),
                &Change::Join {
                    acceptance: Acceptance {
                        invite,
                        enterprise: enterprise("ent-e"),
                        organization: organization.clone(),
                        current_enterprise: enterprise("solo-o1"),
                        keys: keys(OWN_SEED),
                        origin: None,
                        people: JoiningPeople::new(Vec::new()).unwrap(),
                    },
                },
            )
            .await,
    );
    stored
}

async fn world(stored: Stored, held: &str, people: &[u8]) -> World {
    let mut world = linked(stored, held).await;
    world.registry = Registry::new(snapshot(1, people));
    world
}

async fn linked(stored: Stored, held: &str) -> World {
    let Stored { store, clock } = stored;
    let organization = org("o1");
    let signer = Arc::new(AuthoritySigner::ephemeral("o1").unwrap());
    let calls = Arc::new(AuthorityCalls::in_process(
        store.clone(),
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(RandomIds),
        Arc::new(signer.clone()),
    ));
    let fenced = Arc::new(AtomicBool::new(false));
    let apply = Arc::new(Recorded {
        inner: InProcessApply::new(calls.clone(), clock.clone()),
        calls: Mutex::new(Vec::new()),
        fenced: fenced.clone(),
        busy_publish: AtomicBool::new(false),
        hang_after_leave: AtomicBool::new(false),
    });
    let cache = Arc::new(ViewCache::new(
        PinnedKeys::new(
            enterprise(held),
            organization.clone(),
            [signer.key().unwrap()],
        ),
        Arc::new(Ed25519ViewCheck),
    ));
    let link = EnterpriseLink::new(
        organization,
        LinkPorts {
            feed: Arc::new(InProcessFeed::new(calls, clock.clone())),
            apply: apply.clone(),
        },
        cache,
        OwnFacts {
            keys: keys(OWN_SEED),
            origin: None,
            local_issuer: None,
        },
    );
    let signer_key = signer.key().unwrap();
    World {
        authority: authority_over(&store),
        store,
        registry: Registry::new(snapshot(1, &[5])),
        fence: Fence(fenced),
        apply,
        link,
        clock,
        signer_key,
    }
}

impl World {
    async fn publish(&self) -> Passed {
        self.link.publish(&self.registry).await
    }

    async fn leave(&self) -> Left {
        self.link.leave(&self.registry, &self.fence).await
    }

    fn held(&self) -> EnterpriseView {
        self.link.cache().held().unwrap()
    }

    fn person_of(&self, view: &EnterpriseView, subject: &str) -> Option<PersonId> {
        let wanted = binding(subject);
        view.people()
            .iter()
            .find(|person| person.bindings().any(|bound| *bound == wanted))
            .map(|person| person.id().clone())
    }

    fn member(&self, view: &EnterpriseView, subject: &str) -> bool {
        self.person_of(view, subject)
            .is_some_and(|person| view.is_member(&person, &org("o1")))
    }

    async fn carried(&self, subject: &str) -> bool {
        let wanted = binding(subject);
        let Ok(Some(record)) = self.store.read(&enterprise("next-o1")).await else {
            return false;
        };
        let carried = record
            .people()
            .any(|person| person.bindings().any(|bound| *bound == wanted));
        carried
    }

    async fn finish(&self) -> EnterpriseView {
        self.clock
            .0
            .fetch_add(DEFAULT_MAX_AGE_MS + LEAVE_MARGIN_MS + 1, Ordering::SeqCst);
        committed(
            self.authority
                .apply_current(
                    &enterprise("ent-e"),
                    &Actor::Authority,
                    &Change::FinishLeave {
                        organization: org("o1"),
                        next_of_one: enterprise("next-o1"),
                    },
                )
                .await,
        );
        match self.store.view(&org("o1"), None, 20).await {
            ViewAnswer::View(view) => *view,
            other => panic!("the new enterprise of one serves no view: {other:?}"),
        }
    }
}

#[tokio::test]
async fn spec_entorg_017_publish_at_start() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5, 6]).await;
    assert_eq!(world.publish().await, Passed::Published);
    assert_eq!(
        world.apply.calls(),
        ["bind sub-5", "bind sub-6", "publish 1"],
        "members the view does not list as ours are bound, then the whole membership is published"
    );
    let view = world.held();
    assert!(world.member(&view, "sub-5") && world.member(&view, "sub-6"));
    assert_eq!(view.org(&org("o1")).unwrap().state, OrgState::Joined);
}

#[tokio::test]
async fn spec_entorg_017_listed_not_rebound() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5, 6]).await;
    assert_eq!(world.publish().await, Passed::Published);
    let first = world.person_of(&world.held(), "sub-5");
    world.apply.forget();
    world.registry.set(snapshot(2, &[5, 6, 7]));
    assert_eq!(world.publish().await, Passed::Published);
    assert_eq!(
        world.apply.calls(),
        ["bind sub-7", "publish 2"],
        "a member the view already lists as ours keeps the person id the enterprise gave them"
    );
    let view = world.held();
    assert_eq!(world.person_of(&view, "sub-5"), first);
    assert!(world.member(&view, "sub-7"));
}

#[tokio::test]
async fn spec_entorg_017_unchanged_not_republished() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5, 6]).await;
    assert_eq!(world.publish().await, Passed::Published);
    world.apply.forget();
    assert_eq!(world.publish().await, Passed::Unchanged);
    world.registry.set(snapshot(9, &[5, 6]));
    assert_eq!(
        world.publish().await,
        Passed::Unchanged,
        "a registry write that changes nothing the enterprise sees publishes nothing"
    );
    assert!(world.apply.calls().is_empty());
}

#[tokio::test]
async fn spec_visit_018_an_address_a_late_publication_brought_back_is_replaced() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    assert_eq!(world.publish().await, Passed::Published);
    let earlier = OwnFacts {
        keys: keys(OWN_SEED),
        origin: Some(HttpOrigin::parse("https://earlier.example").unwrap()),
        local_issuer: None,
    };
    let snapshot = snapshot(1, &[5]);
    let member = world.person_of(&world.held(), "sub-5").unwrap();
    let people = BTreeMap::from([(principal(5), member)]);
    let content = content_of(&snapshot, &people, &BTreeSet::new());
    let publication = publication_of(&org("o1"), 1, &content, &earlier).unwrap();
    let late = Change::Publish { publication };
    let landed = world.apply.apply(&org("o1"), late).await;
    assert!(matches!(landed, ApplyAnswer::Committed));
    world.link.refresh().await;
    let address = || world.held().org(&org("o1")).unwrap().origin.clone();
    assert_eq!(address(), earlier.origin);
    assert_eq!(world.publish().await, Passed::Published);
    assert_eq!(address(), None);
    assert_eq!(world.publish().await, Passed::Unchanged);
}

#[tokio::test]
async fn spec_entorg_017_dropped_member_leaves_the_publication() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5, 6]).await;
    assert_eq!(world.publish().await, Passed::Published);
    world.registry.set(snapshot(3, &[5]));
    assert_eq!(world.publish().await, Passed::Published);
    let view = world.held();
    assert!(world.member(&view, "sub-5"));
    assert!(!world.member(&view, "sub-6"));
}

#[tokio::test]
async fn spec_entorg_018_rule_reaches_the_enterprise_by_publication() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    assert_eq!(world.publish().await, Passed::Published);
    let mut hidden = snapshot(2, &[5]);
    hidden.rule = Some(OrganizationRule {
        directory: DirectoryListing::Hidden,
        sharing_out: true,
        sharing_in: true,
    });
    world.registry.set(hidden);
    assert_eq!(world.publish().await, Passed::Published);
    assert_eq!(
        world
            .held()
            .org(&org("o1"))
            .unwrap()
            .effective_policy
            .directory,
        Directory::Hidden
    );
}

#[tokio::test]
async fn spec_entorg_019_leave_publishes_first() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5, 6]).await;
    assert_eq!(world.leave().await, Left::Leaving);
    assert_eq!(
        world.apply.calls(),
        ["bind sub-5", "bind sub-6", "publish 1", "leave"]
    );
    assert!(
        world.apply.all_fenced(),
        "the registry is held still from the snapshot until the leave is answered"
    );
    assert!(!world.fence.0.load(Ordering::SeqCst));
    assert_eq!(world.link.state(), Some(OrgState::Leaving));
    let next = world.finish().await;
    assert!(world.member(&next, "sub-5") && world.member(&next, "sub-6"));
    assert!(world.carried("sub-5").await && world.carried("sub-6").await);
}

#[tokio::test]
async fn spec_entorg_019_binds_while_leaving() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    assert_eq!(world.leave().await, Left::Leaving);
    world.apply.forget();
    world.registry.set(snapshot(2, &[5, 7]));
    assert_eq!(world.publish().await, Passed::Bound);
    assert_eq!(
        world.apply.calls(),
        ["bind sub-7"],
        "a Leaving organization binds its new members and publishes nothing"
    );
    let next = world.finish().await;
    assert!(world.member(&next, "sub-5"));
    assert!(
        world.carried("sub-7").await,
        "the enterprise of one keeps the person bound while leaving, for the next publication to list"
    );
}

#[tokio::test]
async fn spec_entorg_019_leave_again_unchanged() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    assert_eq!(world.leave().await, Left::Leaving);
    world.apply.forget();
    assert_eq!(world.leave().await, Left::Leaving);
    assert!(world.apply.calls().is_empty());
}

#[tokio::test]
async fn spec_entorg_019_no_leave_without_publication() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    world.apply.busy_publish.store(true, Ordering::SeqCst);
    assert_eq!(world.leave().await, Left::Busy);
    assert!(!world.apply.calls().contains(&"leave".to_owned()));
    assert_eq!(world.link.state(), Some(OrgState::Joined));
    assert_eq!(
        world.held().org(&org("o1")).unwrap().state,
        OrgState::Joined
    );
}

#[tokio::test]
async fn spec_entorg_019_of_one_cannot_leave() {
    let world = world(of_one_world(&org("o1")).await, "solo-o1", &[5]).await;
    assert_eq!(world.leave().await, Left::Refused(Refusal::EnterpriseOfOne));
    assert_eq!(world.link.state(), Some(OrgState::Joined));
    assert!(world.member(&world.held(), "sub-5"));
}

#[tokio::test]
async fn spec_entorg_019_leave_again_after_restart() {
    let store = served_world(&org("o1")).await;
    let first = world(store.clone(), "ent-e", &[5]).await;
    assert_eq!(first.leave().await, Left::Leaving);
    let restarted = world(store, "ent-e", &[5]).await;
    assert_eq!(
        restarted.leave().await,
        Left::Leaving,
        "a restarted link reads the leave from the enterprise record, not from memory"
    );
    assert!(restarted.apply.calls().is_empty());
}

#[tokio::test]
async fn spec_entorg_017_member_of_another_issuer_not_bound() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5, 6]).await;
    let mut other = snapshot(1, &[5, 6]);
    other.people[1].sign_in = Some(ExternalSignIn {
        issuer: "https://other.example".to_owned(),
        subject: "sub-6".to_owned(),
    });
    world.registry.set(other);
    assert_eq!(world.publish().await, Passed::Published);
    assert_eq!(
        world.apply.calls(),
        ["bind sub-5", "publish 1"],
        "a member who signed in under another issuer is never bound under the enterprise's"
    );
}

struct Stuck;

impl RegistryFence for Stuck {
    fn steady(&self) -> PortFuture<'_, Box<dyn Send>> {
        Box::pin(std::future::pending())
    }
}

#[tokio::test]
async fn spec_entorg_017_registry_down_publishes_nothing() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    world.registry.down.store(true, Ordering::SeqCst);
    assert_eq!(world.publish().await, Passed::RegistryUnavailable);
    assert_eq!(world.leave().await, Left::RegistryUnavailable);
    assert!(world.apply.calls().is_empty());
}

#[tokio::test]
async fn spec_entorg_017_too_large_binds_nobody() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    let mut large = snapshot(2, &[5]);
    large.people = (0..=MAX_PUBLISHED_PEOPLE)
        .map(|index| RegistryPerson {
            principal: PrincipalId::new(format!("q{index}")).unwrap(),
            admin: false,
            sign_in: Some(ExternalSignIn {
                issuer: ISSUER.to_owned(),
                subject: format!("q-{index}"),
            }),
            name: None,
        })
        .collect();
    world.registry.set(large);
    assert_eq!(world.publish().await, Passed::TooLarge);
    assert_eq!(world.leave().await, Left::NotPublished(Passed::TooLarge));
    assert!(
        world.apply.calls().is_empty(),
        "the bounds are checked before any bind"
    );
}

#[tokio::test]
async fn spec_entorg_017_member_without_sign_in_bound_only_under_the_local_issuer() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5, 6]).await;
    let mut local = snapshot(1, &[5, 6]);
    local.people[1].sign_in = None;
    world.registry.set(local);
    assert_eq!(world.publish().await, Passed::Published);
    assert_eq!(
        world.apply.calls(),
        ["bind sub-5", "publish 1"],
        "a member the enterprise's issuer never signed in is not given a made-up binding"
    );
}

#[tokio::test]
async fn spec_entorg_017_removed_person_left_out() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5, 6]).await;
    assert_eq!(world.publish().await, Passed::Published);
    let removed = world.person_of(&world.held(), "sub-6").unwrap();
    world.registry.set(snapshot(2, &[5]));
    assert_eq!(world.publish().await, Passed::Published);
    committed(
        world
            .authority
            .apply_current(
                &enterprise("ent-e"),
                &founder(),
                &Change::Remove { person: removed },
            )
            .await,
    );
    world.link.refresh().await;
    world.registry.set(snapshot(3, &[5, 6]));
    world.apply.forget();
    assert_eq!(
        world.publish().await,
        Passed::Unchanged,
        "a member the enterprise removed is left out and the rest is as published"
    );
    assert_eq!(world.apply.calls(), ["bind sub-6"]);
    assert!(world.member(&world.held(), "sub-5"));
    assert!(!world.member(&world.held(), "sub-6"));
}

#[tokio::test]
async fn spec_entorg_017_no_view_publishes_nothing() {
    let world = world(of_one_world(&org("o1")).await, "ent-e", &[5]).await;
    assert_eq!(world.publish().await, Passed::NoView);
    assert!(world.apply.calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_entorg_019_leave_timeout_reads_the_state() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    assert_eq!(
        world.link.leave(&world.registry, &Stuck).await,
        Left::Unreachable
    );
    assert_eq!(world.link.state(), Some(OrgState::Joined));
    assert!(world.apply.calls().is_empty());
}

#[tokio::test]
async fn spec_entorg_019_leave_records_who_asked() {
    let store = served_world(&org("o1")).await;
    let world = world(store, "ent-e", &[5]).await;
    let registry = Arc::new(Registry::new(snapshot(1, &[5])));
    let linked = super::application::LinkedOrganization {
        link: Arc::new(world.link),
        registry: registry.clone(),
        fence: Arc::new(Fence(Arc::new(AtomicBool::new(false)))),
        codec: None,
        connector: None,
        admin_relay: std::sync::RwLock::new(None),
        policy: None,
    };
    let asked = linked
        .leave(LeaveRequest {
            organization: org("o1"),
            initiator: principal(5),
            at: 7,
        })
        .await;
    assert_eq!(asked, super::application::Asked::Left(Left::Leaving));
    let leaves = registry.leaves.lock().unwrap().clone();
    assert_eq!(leaves.len(), 1);
    assert_eq!(leaves[0].initiator, principal(5));
    assert_eq!(
        registry.outcomes.lock().unwrap().clone(),
        [LeaveOutcome::Leaving],
        "the request is settled with what came of it"
    );
}

#[tokio::test(start_paused = true)]
async fn spec_entorg_019_leave_committed_then_timed_out_answers_leaving() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    world.apply.hang_after_leave.store(true, Ordering::SeqCst);
    assert_eq!(
        world.leave().await,
        Left::Leaving,
        "a leave that committed before the hold ran out is read back from the view"
    );
    assert_eq!(world.link.state(), Some(OrgState::Leaving));
}

#[tokio::test]
async fn spec_entorg_019_leave_unsettled_is_not_reported_done() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    let registry = Arc::new(Registry::new(snapshot(1, &[5])));
    registry.settle_down.store(true, Ordering::SeqCst);
    let linked = super::application::LinkedOrganization {
        link: Arc::new(world.link),
        registry: registry.clone(),
        fence: Arc::new(Fence(Arc::new(AtomicBool::new(false)))),
        codec: None,
        connector: None,
        admin_relay: std::sync::RwLock::new(None),
        policy: None,
    };
    let request = || LeaveRequest {
        organization: org("o1"),
        initiator: principal(5),
        at: 7,
    };
    assert_eq!(
        linked.leave(request()).await,
        super::application::Asked::NotRecorded,
        "a leave whose outcome was not recorded is not answered as done"
    );
    assert_eq!(linked.link.state(), Some(OrgState::Leaving));
    registry.settle_down.store(false, Ordering::SeqCst);
    assert_eq!(
        linked.leave(request()).await,
        super::application::Asked::Left(Left::Leaving),
        "asking again records the outcome"
    );
    assert_eq!(registry.leaves.lock().unwrap().len(), 2);
    assert_eq!(
        registry.outcomes.lock().unwrap().clone(),
        [LeaveOutcome::Leaving]
    );
}

#[tokio::test]
async fn spec_entdir_008_own_teams_from_registry() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5, 6]).await;
    assert_eq!(world.publish().await, Passed::Published);
    let mut moved = snapshot(2, &[5, 6, 7]);
    moved.teams[0].members = vec![principal(6), principal(7)];
    world.registry.set(moved);
    let teams = world
        .link
        .own_teams(&world.registry, world.clock.as_ref())
        .await
        .unwrap();
    assert_eq!(teams.len(), 1);
    assert_eq!(teams[0].name.as_str(), "Design");
    assert_eq!(
        teams[0].members,
        world.person_of(&world.held(), "sub-6").into_iter().collect(),
        "the registry's members now, by the person ids the view lists; a member not yet bound is left out"
    );
    let left =
        world.held().issued_at_ms() + DEFAULT_MAX_AGE_MS - world.clock.0.load(Ordering::SeqCst);
    *world.registry.snapshot_takes.lock().unwrap() = Some((world.clock.clone(), left + 1));
    assert_eq!(
        world
            .link
            .own_teams(&world.registry, world.clock.as_ref())
            .await,
        Err(OwnTeamsRefused::ViewTooOld),
        "a view that grows too old while the registry answers names nobody"
    );
    *world.registry.snapshot_takes.lock().unwrap() = None;
    world.registry.down.store(true, Ordering::SeqCst);
    assert_eq!(
        world
            .link
            .own_teams(&world.registry, world.clock.as_ref())
            .await,
        Err(OwnTeamsRefused::RegistryUnavailable)
    );
}

struct FakeJoinTarget {
    answer: Mutex<crate::application::JoinAnswer>,
    seen: Mutex<Vec<crate::domain::Acceptance>>,
}

#[async_trait]
impl crate::application::JoinTarget for FakeJoinTarget {
    async fn join(&self, acceptance: crate::domain::Acceptance) -> crate::application::JoinAnswer {
        self.seen.lock().unwrap().push(acceptance);
        self.answer.lock().unwrap().clone()
    }
}

struct FakeAdminRelay {
    origin: Option<nessa_types::http_origin::HttpOrigin>,
    answer: Mutex<crate::application::AdminRelayAnswer>,
}

#[async_trait]
impl crate::application::AuthorityAdmin for FakeAdminRelay {
    async fn relay_admin(
        &self,
        _enterprise: &EnterpriseId,
        _caller: crate::application::AdminCaller<'_>,
        _expected: crate::domain::Revision,
        _change: crate::application::AdminChange,
    ) -> crate::application::AdminRelayAnswer {
        self.answer.lock().unwrap().clone()
    }

    async fn admin_people(
        &self,
        _person: &PersonId,
        _query: Option<&str>,
        _after: Option<&PersonId>,
        _standing: Option<crate::domain::Standing>,
    ) -> crate::application::AdminPeopleAnswer {
        crate::application::AdminPeopleAnswer::Unavailable
    }

    fn authority_origin(&self) -> Option<nessa_types::http_origin::HttpOrigin> {
        self.origin.clone()
    }
}

fn sample_invite_token(
    enterprise_id: &str,
    view_key: DeviceKey,
) -> (crate::domain::InviteToken, String) {
    use crate::application::EnterpriseWireCodec;
    let token = crate::domain::InviteToken {
        enterprise: EnterpriseId::new(enterprise_id).unwrap(),
        enterprise_name: EnterpriseName::new("Acme").unwrap(),
        invite: InviteId::new("inv-join-1").unwrap(),
        organization_name: OrgName::new("Org One").unwrap(),
        expires_at_ms: Milliseconds::new(9_000_000).unwrap(),
        issued_at_ms: Milliseconds::new(1_000).unwrap(),
        authority: crate::domain::AuthorityAddress::new(
            nessa_types::http_origin::HttpOrigin::parse("https://ent.example").unwrap(),
            [0x42; 32],
        ),
        view_key,
    };
    let encoded = crate::infrastructure::caller_proof::StandardWireCodec
        .encode_invite_token(&token)
        .unwrap();
    (token, encoded)
}

#[tokio::test]
async fn spec_entorg_028_inspect_invite_decodes_without_network() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    let signer_key = world.signer_key;
    let linked = super::application::LinkedOrganization {
        link: Arc::new(world.link),
        registry: Arc::new(world.registry),
        fence: Arc::new(Fence(Arc::new(AtomicBool::new(false)))),
        codec: Some(Arc::new(
            crate::infrastructure::caller_proof::StandardWireCodec,
        )),
        connector: None,
        admin_relay: std::sync::RwLock::new(None),
        policy: None,
    };
    let (token, raw) = sample_invite_token("ent-dest", signer_key);
    let inspected = linked.inspect_invite(&raw).unwrap();
    assert_eq!(inspected.enterprise, token.enterprise);
    assert_eq!(inspected.enterprise_name, "Acme");
    assert_eq!(inspected.organization_name, "Org One");
    assert_eq!(inspected.authority_origin, "https://ent.example");
    assert_eq!(inspected.fingerprint, token.fingerprint().as_str());
    assert_eq!(
        linked.inspect_invite("NESSA-INVITE-1.not-valid"),
        Err(super::application::InspectInviteError::InvalidToken)
    );
    let no_codec = super::application::LinkedOrganization {
        link: linked.link.clone(),
        registry: linked.registry.clone(),
        fence: linked.fence.clone(),
        codec: None,
        connector: None,
        admin_relay: std::sync::RwLock::new(None),
        policy: None,
    };
    assert_eq!(
        no_codec.inspect_invite(&raw),
        Err(super::application::InspectInviteError::Unavailable)
    );
}

struct FakeConnector {
    feed: Arc<dyn crate::application::AuthorityFeed>,
    apply: Arc<dyn AuthorityApply>,
    join: Arc<FakeJoinTarget>,
    admin: Arc<dyn crate::application::AuthorityAdmin>,
}

impl super::application::AuthorityConnector for FakeConnector {
    fn connect(
        &self,
        enterprise: EnterpriseId,
        address: crate::domain::AuthorityAddress,
        cache: Arc<ViewCache>,
    ) -> super::application::ConnectedAuthority {
        let initial_root = *address.tls_root_sha256();
        if cache
            .held()
            .as_ref()
            .is_some_and(|view| view.enterprise() != &enterprise)
        {
            assert_eq!(
                cache.tls_roots_for(&enterprise, initial_root),
                crate::domain::AuthorityTlsRoots::single(initial_root),
                "initial join must use the destination token's TLS root, not the previous enterprise's view"
            );
        }
        super::application::ConnectedAuthority {
            feed: self.feed.clone(),
            apply: self.apply.clone(),
            join: self.join.clone(),
            admin: self.admin.clone(),
        }
    }
}

type StandingRead = (bool, nessa_auth::application::ports::PersonStanding);

struct StandingsDuringRead {
    inner: InProcessFeed,
    cache: Arc<ViewCache>,
    people: Vec<nessa_auth::domain::PrincipalId>,
    seen: Arc<Mutex<Vec<StandingRead>>>,
}

#[async_trait]
impl crate::application::AuthorityFeed for StandingsDuringRead {
    async fn view(
        &self,
        organization: &OrganizationId,
        after: Option<crate::domain::HeldMark>,
    ) -> crate::application::FeedAnswer {
        use nessa_auth::application::ports::PersonStandings;

        let standings = super::application::ViewCachePersonStandings::new(self.cache.clone());
        let held = self.cache.held().is_some();
        self.seen.lock().unwrap().extend(
            self.people
                .iter()
                .map(|person| (held, standings.standing(person).0)),
        );
        self.inner.view(organization, after).await
    }
}

#[tokio::test]
async fn spec_entorg_028_join_accepts_repins_and_refreshes() {
    use crate::application::{AdminCaller, AdminChange, AdminRelayAnswer};
    use crate::domain::{OrgPolicy, Revision};

    let solo = world(of_one_world(&org("o1")).await, "solo-o1", &[5]).await;
    solo.link.refresh().await;
    assert_eq!(solo.publish().await, Passed::Published);
    assert_eq!(
        solo.link.cache().held().unwrap().enterprise(),
        &enterprise("solo-o1")
    );

    let dest_stored = served_world(&org("o1")).await;
    let dest_signer = Arc::new(AuthoritySigner::ephemeral("dest").unwrap());
    let dest_key = dest_signer.key().unwrap();
    let dest_calls = Arc::new(AuthorityCalls::in_process(
        dest_stored.store.clone(),
        dest_stored.store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(RandomIds),
        Arc::new(dest_signer),
    ));
    let standings_read = Arc::new(Mutex::new(Vec::new()));
    let own_people: Vec<_> = solo
        .link
        .cache()
        .held()
        .unwrap()
        .people()
        .iter()
        .map(|person| nessa_auth::domain::PrincipalId::new(person.id().as_str()).unwrap())
        .collect();
    assert!(!own_people.is_empty());
    let dest_feed: Arc<dyn crate::application::AuthorityFeed> = Arc::new(StandingsDuringRead {
        inner: InProcessFeed::new(dest_calls.clone(), dest_stored.clock.clone()),
        cache: solo.link.cache().clone(),
        people: own_people
            .iter()
            .cloned()
            .chain([nessa_auth::domain::PrincipalId::new("never-listed").unwrap()])
            .collect(),
        seen: standings_read.clone(),
    });
    let dest_apply: Arc<dyn AuthorityApply> =
        Arc::new(InProcessApply::new(dest_calls, dest_stored.clock));
    let dest_admin = Arc::new(FakeAdminRelay {
        origin: Some(nessa_types::http_origin::HttpOrigin::parse("https://ent.example").unwrap()),
        answer: Mutex::new(AdminRelayAnswer::Committed(Revision::new(11).unwrap())),
    });
    let join_target = Arc::new(FakeJoinTarget {
        answer: Mutex::new(crate::application::JoinAnswer::Joined {
            enterprise: EnterpriseId::new("ent-e").unwrap(),
            revision: Revision::new(10).unwrap(),
        }),
        seen: Mutex::new(Vec::new()),
    });
    let connector = Arc::new(FakeConnector {
        feed: dest_feed,
        apply: dest_apply,
        join: join_target.clone(),
        admin: dest_admin,
    });
    let linked = super::application::LinkedOrganization {
        link: Arc::new(solo.link),
        registry: Arc::new(solo.registry),
        fence: Arc::new(Fence(Arc::new(AtomicBool::new(false)))),
        codec: Some(Arc::new(
            crate::infrastructure::caller_proof::StandardWireCodec,
        )),
        connector: Some(connector),
        admin_relay: std::sync::RwLock::new(None),
        policy: None,
    };
    let (token, raw) = sample_invite_token("ent-e", dest_key);
    assert_eq!(
        linked
            .link
            .cache()
            .tls_roots_for(&token.enterprise, *token.authority.tls_root_sha256()),
        crate::domain::AuthorityTlsRoots::single(*token.authority.tls_root_sha256()),
        "tls_roots_for ignores the old embedded enterprise view"
    );
    let outcome = linked.join(&raw).await;
    assert_eq!(
        outcome,
        super::application::JoinOutcome::Joined {
            enterprise: EnterpriseId::new("ent-e").unwrap(),
            revision: Revision::new(10).unwrap(),
        }
    );
    assert_eq!(join_target.seen.lock().unwrap().len(), 1);
    use nessa_auth::application::ports::PersonStanding;
    let mut kept = vec![(false, PersonStanding::Active); own_people.len()];
    kept.push((false, PersonStanding::Unlisted));
    assert_eq!(
        *standings_read.lock().unwrap(),
        kept,
        "each person keeps their standing between the join and the new enterprise's first view"
    );
    let joined_view = linked.link.cache().held().unwrap();
    for person in own_people {
        use nessa_auth::application::ports::PersonStandings;
        let expected = joined_view
            .person(&PersonId::new(person.as_str()).unwrap())
            .map_or(PersonStanding::Unlisted, |_| PersonStanding::Active);
        assert_eq!(
            super::application::ViewCachePersonStandings::new(linked.link.cache().clone())
                .standing(&person)
                .0,
            expected,
            "once the first view lands it alone decides who is listed"
        );
    }
    assert_eq!(
        joined_view.enterprise(),
        &enterprise("ent-e"),
        "join switches feed to the newly joined authority and populates its view"
    );
    assert_eq!(
        linked
            .link
            .cache()
            .tls_roots_for(&enterprise("ent-e"), [0x00; 32]),
        joined_view.authority_tls_roots().clone(),
        "after join, tls_roots_for follows the newly verified enterprise view"
    );
    let change = AdminChange::SetPolicy {
        policy: OrgPolicy::OPEN,
    };
    let prepared = linked.prepare_admin(&change).unwrap();
    assert!(
        prepared.nonce.is_some(),
        "join switches admin_relay to the newly joined served authority"
    );
    assert_eq!(
        linked
            .relay_admin(
                prepared.expected_revision,
                AdminCaller::Token("tok"),
                change
            )
            .await,
        AdminRelayAnswer::Committed(Revision::new(11).unwrap())
    );
    assert_eq!(
        linked.join("bad-token").await,
        super::application::JoinOutcome::InviteTokenInvalid
    );
    *join_target.answer.lock().unwrap() =
        crate::application::JoinAnswer::Refused(Refusal::InviteExpired);
    assert_eq!(
        linked.join(&raw).await,
        super::application::JoinOutcome::Refused(Refusal::InviteExpired)
    );
}

struct RealJoinTarget {
    calls: Arc<AuthorityCalls>,
    clock: Arc<dyn Clock>,
}

#[async_trait::async_trait]
impl crate::application::JoinTarget for RealJoinTarget {
    async fn join(&self, acceptance: crate::domain::Acceptance) -> crate::application::JoinAnswer {
        let enterprise = acceptance.enterprise.clone();
        let org = acceptance.organization.clone();
        let answer = self
            .calls
            .answer(
                &crate::application::Caller::Organization(org),
                crate::application::Call::Join { acceptance },
                self.clock.unix_milliseconds(),
            )
            .await;
        crate::application::join_answer(enterprise, answer)
    }
}

struct DynConnector {
    feed: Arc<dyn crate::application::AuthorityFeed>,
    apply: Arc<dyn AuthorityApply>,
    join: Arc<dyn crate::application::JoinTarget>,
    admin: Arc<dyn crate::application::AuthorityAdmin>,
}

impl super::application::AuthorityConnector for DynConnector {
    fn connect(
        &self,
        _enterprise: EnterpriseId,
        _address: crate::domain::AuthorityAddress,
        _cache: Arc<ViewCache>,
    ) -> super::application::ConnectedAuthority {
        super::application::ConnectedAuthority {
            feed: self.feed.clone(),
            apply: self.apply.clone(),
            join: self.join.clone(),
            admin: self.admin.clone(),
        }
    }
}

#[tokio::test]
async fn spec_entorg_028_join_reconciles_lost_response_against_destination_feed() {
    use crate::application::{AdminRelayAnswer, JoinAnswer};
    use crate::domain::Revision;

    let solo = world(of_one_world(&org("o1")).await, "solo-o1", &[5]).await;
    solo.link.refresh().await;
    assert_eq!(
        solo.link.cache().held().unwrap().enterprise(),
        &enterprise("solo-o1")
    );

    let dest_stored = served_world(&org("o1")).await;
    let dest_signer = Arc::new(AuthoritySigner::ephemeral("dest-reconcile").unwrap());
    let dest_key = dest_signer.key().unwrap();
    let dest_calls = Arc::new(AuthorityCalls::in_process(
        dest_stored.store.clone(),
        dest_stored.store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(RandomIds),
        Arc::new(dest_signer),
    ));
    let dest_feed: Arc<dyn crate::application::AuthorityFeed> = Arc::new(InProcessFeed::new(
        dest_calls.clone(),
        dest_stored.clock.clone(),
    ));
    let dest_apply: Arc<dyn AuthorityApply> =
        Arc::new(InProcessApply::new(dest_calls, dest_stored.clock));
    let dest_admin = Arc::new(FakeAdminRelay {
        origin: Some(nessa_types::http_origin::HttpOrigin::parse("https://ent.example").unwrap()),
        answer: Mutex::new(AdminRelayAnswer::Committed(Revision::new(11).unwrap())),
    });
    let lost_response_target = Arc::new(FakeJoinTarget {
        answer: Mutex::new(JoinAnswer::Unreachable),
        seen: Mutex::new(Vec::new()),
    });
    let connector = Arc::new(FakeConnector {
        feed: dest_feed,
        apply: dest_apply,
        join: lost_response_target,
        admin: dest_admin,
    });
    let linked = super::application::LinkedOrganization {
        link: Arc::new(solo.link),
        registry: Arc::new(solo.registry),
        fence: Arc::new(Fence(Arc::new(AtomicBool::new(false)))),
        codec: Some(Arc::new(
            crate::infrastructure::caller_proof::StandardWireCodec,
        )),
        connector: Some(connector),
        admin_relay: std::sync::RwLock::new(None),
        policy: None,
    };
    let (_token, raw) = sample_invite_token("ent-e", dest_key);
    let outcome = linked.join(&raw).await;
    assert!(
        matches!(
            outcome,
            super::application::JoinOutcome::Joined { ref enterprise, .. }
            if enterprise == &EnterpriseId::new("ent-e").unwrap()
        ),
        "lost join response after destination commit must reconcile via destination feed"
    );
    assert_eq!(
        linked.link.cache().held().unwrap().enterprise(),
        &enterprise("ent-e")
    );
}

#[tokio::test]
async fn spec_entorg_028_join_through_real_authority_calls_commits_and_switches() {
    use crate::application::{AdminChange, AdminRelayAnswer, Answer};
    use crate::domain::{AuthorityAddress, Revision};

    struct StaticClock(u64);
    impl Clock for StaticClock {
        fn unix_milliseconds(&self) -> u64 {
            self.0
        }
    }

    let solo = world(of_one_world(&org("o1")).await, "solo-o1", &[]).await;
    solo.link.refresh().await;
    assert_eq!(
        solo.link.cache().held().unwrap().enterprise(),
        &enterprise("solo-o1")
    );

    let dest_clock: Arc<dyn Clock> = Arc::new(StaticClock(1_000_000));
    let dest_store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, dest_clock.clone()));
    let identity = IdentitySource {
        issuer: Issuer::new("https://idp.example").unwrap(),
        client: ClientId::new("client-1").unwrap(),
        membership: MembershipSource::Roster,
    };
    let founder_id = crate::application::EnterpriseIdSource::person_id(&RandomIds);
    let served_record = EnterpriseRecord::served(ServedEnterprise {
        id: enterprise("ent-real"),
        name: EnterpriseName::new("Real Ent").unwrap(),
        identity: identity.clone(),
        founder: Founder {
            person: founder_id.clone(),
            binding: Binding {
                issuer: identity.issuer.clone(),
                client: identity.client.clone(),
                subject: Subject::new("founder-sub").unwrap(),
            },
            email: None,
            display_name: PersonName::new("Founder").unwrap(),
        },
    });
    assert!(matches!(
        dest_store.found(served_record, &Actor::Authority).await,
        StoreAnswer::Committed(_)
    ));
    let registered_of_one = EnterpriseRecord::of_one(EnterpriseOfOne {
        id: enterprise("solo-o1"),
        name: EnterpriseName::new("Org One").unwrap(),
        identity,
        organization: org("o1"),
        organization_name: OrgName::new("Org One").unwrap(),
        keys: OrgKeys::new(vec![DeviceKey::new([7; DeviceKey::LENGTH])]).unwrap(),
        origin: None,
    });
    assert!(matches!(
        dest_store.found(registered_of_one, &Actor::Authority).await,
        StoreAnswer::Committed(_)
    ));
    let dest_signer = Arc::new(AuthoritySigner::ephemeral("dest-real").unwrap());
    let dest_address = AuthorityAddress::new(
        nessa_types::http_origin::HttpOrigin::parse("https://ent.example").unwrap(),
        [0x44; 32],
    );
    let dest_calls = Arc::new(AuthorityCalls::new(
        dest_store.clone(),
        dest_store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(RandomIds),
        Arc::new(dest_signer),
        dest_address,
    ));
    let invited = dest_calls
        .answer(
            &crate::application::Caller::Admin {
                person: founder_id,
                via: org("o1"),
                enterprise: enterprise("ent-real"),
            },
            crate::application::Call::Admin {
                expected: Revision::FIRST,
                change: AdminChange::Invite {
                    organization_name: OrgName::new("Org One").unwrap(),
                    expires_at_ms: Milliseconds::new(2_000_000).unwrap(),
                },
                session: String::new(),
            },
            dest_clock.unix_milliseconds(),
        )
        .await;
    let Answer::Invited { token, .. } = invited else {
        panic!("expected Invited answer, got {invited:?}");
    };
    let raw = crate::infrastructure::wire::encode_invite_token(&token).unwrap();

    let connector = Arc::new(DynConnector {
        feed: Arc::new(InProcessFeed::new(dest_calls.clone(), dest_clock.clone())),
        apply: Arc::new(InProcessApply::new(dest_calls.clone(), dest_clock.clone())),
        join: Arc::new(RealJoinTarget {
            calls: dest_calls,
            clock: dest_clock,
        }),
        admin: Arc::new(FakeAdminRelay {
            origin: Some(
                nessa_types::http_origin::HttpOrigin::parse("https://ent.example").unwrap(),
            ),
            answer: Mutex::new(AdminRelayAnswer::Committed(Revision::new(11).unwrap())),
        }),
    });
    let linked = super::application::LinkedOrganization {
        link: Arc::new(solo.link),
        registry: Arc::new(solo.registry),
        fence: Arc::new(Fence(Arc::new(AtomicBool::new(false)))),
        codec: Some(Arc::new(
            crate::infrastructure::caller_proof::StandardWireCodec,
        )),
        connector: Some(connector),
        admin_relay: std::sync::RwLock::new(None),
        policy: None,
    };
    let outcome = linked.join(&raw).await;
    assert!(
        matches!(
            outcome,
            super::application::JoinOutcome::Joined { ref enterprise, .. }
            if enterprise == &EnterpriseId::new("ent-real").unwrap()
        ),
        "empty org with registered of-one joins real served authority: got {outcome:?}"
    );
    assert_eq!(
        linked.link.cache().held().unwrap().enterprise(),
        &enterprise("ent-real")
    );
    assert_eq!(
        dest_store.holder_of(&org("o1")).await.unwrap(),
        Some(enterprise("ent-real")),
        "join retires solo-o1 and moves holder to ent-real"
    );
}

#[tokio::test]
async fn spec_entorg_028_repin_updates_pins_for_same_enterprise() {
    let world = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    world.link.refresh().await;
    let signer_key = world.signer_key;
    let linked = super::application::LinkedOrganization {
        link: Arc::new(world.link),
        registry: Arc::new(world.registry),
        fence: Arc::new(Fence(Arc::new(AtomicBool::new(false)))),
        codec: Some(Arc::new(
            crate::infrastructure::caller_proof::StandardWireCodec,
        )),
        connector: None,
        admin_relay: std::sync::RwLock::new(None),
        policy: None,
    };
    let (_other, raw_other) = sample_invite_token("ent-other", signer_key);
    assert_eq!(
        linked.repin(&raw_other).await,
        super::application::RepinOutcome::Unavailable
    );
    assert_eq!(
        linked.repin("invalid").await,
        super::application::RepinOutcome::InviteTokenInvalid
    );
    let (_wrong_key, raw_wrong_key) =
        sample_invite_token("ent-e", DeviceKey::new([0x99; DeviceKey::LENGTH]));
    assert_eq!(
        linked.repin(&raw_wrong_key).await,
        super::application::RepinOutcome::Unavailable
    );
    assert!(
        linked.link.cache().held().is_some(),
        "failed repin restores the previous held view"
    );
    let (_same, raw_same) = sample_invite_token("ent-e", signer_key);
    assert!(matches!(
        linked.repin(&raw_same).await,
        super::application::RepinOutcome::Repinned { .. }
    ));
    let saved = linked
        .link
        .swap_pins(
            PinnedKeys::new(enterprise("ent-e"), org("o1"), [signer_key]),
            Some([0x11; 32]),
        )
        .unwrap();
    assert!(linked.link.cache().held().is_none());
    assert_eq!(
        linked.link.cache().tls_roots([0x00; 32]),
        crate::domain::AuthorityTlsRoots::single([0x11; 32])
    );
    assert!(matches!(
        linked.repin(&raw_same).await,
        super::application::RepinOutcome::Repinned { .. }
    ));
    drop(saved);
}

#[tokio::test]
async fn spec_entorg_028_prepare_admin_nonce_for_served_and_null_for_of_one() {
    use crate::application::{AdminCaller, AdminChange, AdminRelayAnswer, AuthorityAdmin};
    use crate::domain::{OrgPolicy, Revision};
    let of_one = world(of_one_world(&org("o1")).await, "solo-o1", &[5]).await;
    of_one.link.refresh().await;
    assert_eq!(of_one.publish().await, Passed::Published);
    let admin_person = of_one
        .person_of(&of_one.held(), "sub-5")
        .expect("bound founder");
    let calls = Arc::new(AuthorityCalls::in_process(
        of_one.store.clone(),
        of_one.store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(RandomIds),
        Arc::new(Arc::new(AuthoritySigner::ephemeral("o1").unwrap())),
    ));
    let in_process_admin =
        super::infrastructure::InProcessAdmin::new(calls, org("o1"), of_one.clock.clone());
    assert!(in_process_admin.authority_origin().is_none());
    let change = AdminChange::SetPolicy {
        policy: OrgPolicy::OPEN,
    };
    let rev = of_one.held().revision();
    assert_eq!(
        in_process_admin
            .relay_admin(
                &enterprise("solo-o1"),
                AdminCaller::Token("tok"),
                rev,
                change.clone()
            )
            .await,
        AdminRelayAnswer::SessionInvalid
    );
    assert_eq!(
        in_process_admin
            .relay_admin(
                &enterprise("solo-o1"),
                AdminCaller::Local(admin_person.clone()),
                rev,
                change.clone()
            )
            .await,
        AdminRelayAnswer::Refused(Refusal::EnterpriseOfOne)
    );
    assert!(matches!(
        in_process_admin
            .relay_admin(
                &enterprise("solo-o1"),
                AdminCaller::Local(admin_person.clone()),
                rev,
                AdminChange::Rename {
                    person: admin_person,
                    display_name: nessa_auth::domain::PersonName::new("Founder").unwrap(),
                },
            )
            .await,
        AdminRelayAnswer::Committed(_)
    ));

    let linked_of_one = super::application::LinkedOrganization {
        link: Arc::new(of_one.link),
        registry: Arc::new(of_one.registry),
        fence: Arc::new(Fence(Arc::new(AtomicBool::new(false)))),
        codec: Some(Arc::new(
            crate::infrastructure::caller_proof::StandardWireCodec,
        )),
        connector: None,
        admin_relay: std::sync::RwLock::new(Some(Arc::new(in_process_admin))),
        policy: None,
    };
    let prepared_solo = linked_of_one.prepare_admin(&change).unwrap();
    assert!(prepared_solo.nonce.is_none());

    let served = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    served.link.refresh().await;
    let relay = Arc::new(FakeAdminRelay {
        origin: Some(nessa_types::http_origin::HttpOrigin::parse("https://ent.example").unwrap()),
        answer: Mutex::new(AdminRelayAnswer::Committed(Revision::new(2).unwrap())),
    });
    let linked_served = super::application::LinkedOrganization {
        link: Arc::new(served.link),
        registry: Arc::new(served.registry),
        fence: Arc::new(Fence(Arc::new(AtomicBool::new(false)))),
        codec: Some(Arc::new(
            crate::infrastructure::caller_proof::StandardWireCodec,
        )),
        connector: None,
        admin_relay: std::sync::RwLock::new(Some(relay)),
        policy: None,
    };
    let prepared_served = linked_served.prepare_admin(&change).unwrap();
    assert!(prepared_served.nonce.is_some());
    assert_eq!(
        linked_served
            .relay_admin(
                prepared_served.expected_revision,
                AdminCaller::Token("tok-1"),
                change,
            )
            .await,
        AdminRelayAnswer::Committed(Revision::new(2).unwrap())
    );
    assert!(linked_served.invites().is_some());
}

#[tokio::test]
async fn repin_same_enterprise_preserves_held_revision_floor() {
    let setup = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    assert_eq!(
        setup.link.refresh().await,
        super::application::Refreshed::Applied
    );
    let rev1_view = setup.held();
    let rev1 = rev1_view.revision();
    assert_eq!(setup.link.publish(&setup.registry).await, Passed::Published);
    let _ = setup.link.refresh().await;
    let rev2 = setup.held().revision();
    assert!(rev2 > rev1);

    let rotated_signer = AuthoritySigner::ephemeral("ent-e").unwrap();
    let delayed_old_signed = rotated_signer.sign_view(rev1_view).unwrap();
    let replacement_root = [0x42; 32];
    let new_pins = PinnedKeys::new(
        enterprise("ent-e"),
        org("o1"),
        [rotated_signer.key().unwrap()],
    );
    let saved = setup
        .link
        .repin_same_enterprise(new_pins, Some(replacement_root));
    assert_eq!(setup.link.cache().held().unwrap().revision(), rev2);
    assert_eq!(
        setup.link.cache().tls_roots([0x00; 32]),
        crate::domain::AuthorityTlsRoots::single(replacement_root)
    );
    assert_eq!(
        setup
            .link
            .cache()
            .tls_roots_for(&enterprise("ent-e"), [0x00; 32]),
        crate::domain::AuthorityTlsRoots::single(replacement_root)
    );
    assert_eq!(
        setup.link.cache().offer(&delayed_old_signed),
        super::application::Offered::Dropped(crate::domain::Dropped::Older)
    );
    let rev2_view = setup.held();
    let rev2_under_new_key = rotated_signer.sign_view(rev2_view.clone()).unwrap();
    assert_eq!(
        setup.link.cache().offer(&rev2_under_new_key),
        super::application::Offered::Dropped(crate::domain::Dropped::NotNewer)
    );
    assert_eq!(
        setup
            .link
            .cache()
            .tls_roots_for(&enterprise("ent-e"), [0x00; 32]),
        rev2_view.authority_tls_roots().clone()
    );
    setup.link.restore_pins(saved);
    assert_eq!(setup.link.cache().held().unwrap().revision(), rev2);
}

#[tokio::test]
async fn repin_rollback_preserves_concurrently_refreshed_newer_view() {
    let setup = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    assert_eq!(
        setup.link.refresh().await,
        super::application::Refreshed::Applied
    );
    let rev1 = setup.held().revision();
    let new_pins = PinnedKeys::new(enterprise("ent-e"), org("o1"), [setup.signer_key]);
    let saved = setup.link.repin_same_enterprise(new_pins, Some([0x55; 32]));
    assert_eq!(setup.link.publish(&setup.registry).await, Passed::Published);
    let _ = setup.link.refresh().await;
    let rev2 = setup.held().revision();
    assert!(rev2 > rev1);
    setup.link.restore_pins(saved);
    assert_eq!(
        setup.link.cache().held().unwrap().revision(),
        rev2,
        "rolling back a failed repin must not overwrite a concurrently applied newer view"
    );
}

#[tokio::test]
async fn provisional_repin_is_not_persisted_until_matching_view_arrives() {
    use super::application::{LinkStateStore, Offered, PersistedLinkState};

    struct MemStore(Mutex<Option<PersistedLinkState>>);
    impl LinkStateStore for MemStore {
        fn load(&self) -> Result<Option<PersistedLinkState>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn save(&self, state: &PersistedLinkState) -> Result<(), String> {
            *self.0.lock().unwrap() = Some(state.clone());
            Ok(())
        }
    }

    let setup = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    assert_eq!(
        setup.link.refresh().await,
        super::application::Refreshed::Applied
    );
    let initial_signer = AuthoritySigner::ephemeral("ent-e").unwrap();
    let initial_view = initial_signer.sign_view(setup.held()).unwrap();
    let store = Arc::new(MemStore(Mutex::new(None)));
    let initial_pins = PinnedKeys::new(
        enterprise("ent-e"),
        org("o1"),
        [initial_signer.key().unwrap()],
    );
    let cache = ViewCache::with_store(
        initial_pins.clone(),
        None,
        None,
        Some(initial_view.clone()),
        Arc::new(Ed25519ViewCheck),
        store.clone(),
    )
    .unwrap();
    let replacement_signer = AuthoritySigner::ephemeral("ent-e").unwrap();
    let replacement_pins = PinnedKeys::new(
        enterprise("ent-e"),
        org("o1"),
        [replacement_signer.key().unwrap()],
    );
    let _saved = cache.repin_same_enterprise(replacement_pins.clone(), Some([0x99; 32]));
    let persisted = store.load().unwrap().unwrap();
    assert_eq!(persisted.pinned, initial_pins);
    assert_eq!(persisted.last_view, Some(initial_view.clone()));

    let reopened = ViewCache::with_store(
        persisted.pinned,
        persisted.tls_root,
        persisted.authority_origin,
        persisted.last_view,
        Arc::new(Ed25519ViewCheck),
        store.clone(),
    );
    assert!(reopened.is_ok());

    let signed_under_new = replacement_signer.sign_view(cache.held().unwrap()).unwrap();
    assert_eq!(
        cache.offer(&signed_under_new),
        Offered::Dropped(crate::domain::Dropped::NotNewer)
    );
    let persisted_after = store.load().unwrap().unwrap();
    assert_eq!(persisted_after.pinned, replacement_pins);
    assert_eq!(persisted_after.last_view, Some(signed_under_new));
    let reopened_after = ViewCache::with_store(
        persisted_after.pinned,
        persisted_after.tls_root,
        persisted_after.authority_origin,
        persisted_after.last_view,
        Arc::new(Ed25519ViewCheck),
        store,
    );
    assert!(reopened_after.is_ok());
}

#[tokio::test]
async fn link_state_save_failure_propagates_and_keeps_previous_state() {
    use super::application::{LinkStateStore, Offered, PersistedLinkState};

    struct ToggleStore(AtomicBool);
    impl LinkStateStore for ToggleStore {
        fn load(&self) -> Result<Option<PersistedLinkState>, String> {
            Ok(None)
        }
        fn save(&self, _state: &PersistedLinkState) -> Result<(), String> {
            if self.0.load(Ordering::SeqCst) {
                Err("disk full".to_owned())
            } else {
                Ok(())
            }
        }
    }

    let setup = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    assert_eq!(
        setup.link.refresh().await,
        super::application::Refreshed::Applied
    );
    let initial_signer = AuthoritySigner::ephemeral("ent-e").unwrap();
    let initial_view = initial_signer.sign_view(setup.held()).unwrap();
    let store = Arc::new(ToggleStore(AtomicBool::new(false)));
    let initial_pins = PinnedKeys::new(
        enterprise("ent-e"),
        org("o1"),
        [initial_signer.key().unwrap()],
    );
    let cache = ViewCache::with_store(
        initial_pins,
        None,
        None,
        None,
        Arc::new(Ed25519ViewCheck),
        store.clone(),
    )
    .unwrap();
    store.0.store(true, Ordering::SeqCst);
    assert_eq!(cache.offer(&initial_view), Offered::PersistFailed);
    assert!(cache.held().is_none());

    let new_signer = AuthoritySigner::ephemeral("ent-other").unwrap();
    let new_pins = PinnedKeys::new(
        enterprise("ent-other"),
        org("o1"),
        [new_signer.key().unwrap()],
    );
    assert!(cache
        .swap_pins_with_origin(
            new_pins,
            Some([0x22; 32]),
            Some("https://auth.example".to_owned()),
        )
        .is_err());
    assert_eq!(cache.enterprise(), enterprise("ent-e"));
}

#[tokio::test]
async fn spec_entid_005_first_sign_in_binds_and_second_org_same_person() {
    use super::application::{EnterpriseLinkSignIn, ViewCachePersonStandings};
    use nessa_auth::application::identity_verifier::{
        EnterpriseSignIn, EnterpriseSignInOutcome, ExternalIdentity, ExternalProfile, ExternalRole,
    };
    use nessa_auth::application::ports::{PersonStanding, PersonStandings};

    let setup = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    let link = Arc::new(setup.link);
    assert_eq!(link.refresh().await, super::application::Refreshed::Applied);
    let sign_in = EnterpriseLinkSignIn::new(link.clone());
    let standings = ViewCachePersonStandings::new(link.cache().clone());
    let ext = ExternalIdentity {
        issuer: ISSUER.to_owned(),
        subject: "alice-sub".to_owned(),
        organization: "o1".to_owned(),
        role: ExternalRole::Member,
        issued_at: 100,
        expires_at: 1_000,
        profile: ExternalProfile {
            display_name: Some("Alice".to_owned()),
            email: None,
        },
    };
    let first = match sign_in.sign_in(&ext, "nessa").await.unwrap() {
        EnterpriseSignInOutcome::Admitted(person) => person,
        other => panic!("expected Admitted, got {other:?}"),
    };
    assert!(first.person_id.as_str().starts_with("pe_"));
    assert_eq!(first.display_name.as_str(), "Alice");
    assert_eq!(
        standings.standing(&first.person_id).0,
        PersonStanding::Active
    );

    let second = match sign_in.sign_in(&ext, "nessa").await.unwrap() {
        EnterpriseSignInOutcome::Admitted(person) => person,
        other => panic!("expected Admitted, got {other:?}"),
    };
    assert_eq!(second.person_id, first.person_id);
}

#[tokio::test]
async fn spec_entid_012_a_sign_in_without_a_name_is_never_named_by_its_id() {
    use super::application::EnterpriseLinkSignIn;
    use nessa_auth::application::identity_verifier::{
        EnterpriseSignIn, EnterpriseSignInOutcome, ExternalIdentity, ExternalProfile, ExternalRole,
    };

    let setup = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    let link = Arc::new(setup.link);
    assert_eq!(link.refresh().await, super::application::Refreshed::Applied);
    let sign_in = EnterpriseLinkSignIn::new(link.clone());
    let presented = |name: Option<&str>, email: &str| ExternalIdentity {
        issuer: ISSUER.to_owned(),
        subject: "user_2xK9".to_owned(),
        organization: "o1".to_owned(),
        role: ExternalRole::Member,
        issued_at: 100,
        expires_at: 1_000,
        profile: ExternalProfile {
            display_name: name.map(str::to_owned),
            email: Some(email.to_owned()),
        },
    };
    for (name, email, shown) in [
        (None, "dana@acme.example", "Unnamed person"),
        (Some("Dana"), "dana@acme.example", "Dana"),
        (None, "dana.new@acme.example", "Dana"),
    ] {
        let person = match sign_in
            .sign_in(&presented(name, email), "nessa")
            .await
            .unwrap()
        {
            EnterpriseSignInOutcome::Admitted(person) => person,
            other => panic!("expected Admitted, got {other:?}"),
        };
        assert_eq!(person.display_name.as_str(), shown);
    }
}

#[tokio::test]
async fn spec_entid_012_a_listing_without_a_name_keeps_the_held_one() {
    let setup = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    let feed = IdentitySource {
        membership: MembershipSource::Feed,
        ..identity()
    };
    committed(
        setup
            .authority
            .apply_current(
                &enterprise("ent-e"),
                &founder(),
                &Change::SetIdentity { identity: feed },
            )
            .await,
    );
    for (listed, given, shown) in [
        (true, PersonName::unnamed(), "Unnamed person"),
        (true, PersonName::new("Carol").unwrap(), "Carol"),
        (false, PersonName::unnamed(), "Carol"),
    ] {
        let fact = Change::SyncPerson {
            binding: binding("carol-sub"),
            listed,
            provider_role: None,
            email: None,
            display_name: given,
            cursor: None,
            minted: PersonId::from_random([9; 17]),
        };
        committed(
            setup
                .authority
                .apply_current(&enterprise("ent-e"), &Actor::Authority, &fact)
                .await,
        );
        let record = setup
            .store
            .read(&enterprise("ent-e"))
            .await
            .unwrap()
            .unwrap();
        let carol = record
            .people()
            .find(|person| person.bindings().any(|each| each == &binding("carol-sub")))
            .unwrap();
        assert_eq!(carol.display_name().as_str(), shown);
    }
}

#[tokio::test]
async fn spec_entid_009_sign_in_waits_for_a_first_listing_and_refuses_a_delisted_or_suspended_person(
) {
    use super::application::EnterpriseLinkSignIn;
    use nessa_auth::application::identity_verifier::{
        EnterpriseSignIn, EnterpriseSignInOutcome, ExternalIdentity, ExternalProfile, ExternalRole,
    };

    let setup = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    let change = |actor: Actor, change: Change| {
        let authority = &setup.authority;
        async move {
            committed(
                authority
                    .apply_current(&enterprise("ent-e"), &actor, &change)
                    .await,
            );
        }
    };
    let feed = IdentitySource {
        membership: MembershipSource::Feed,
        ..identity()
    };
    change(founder(), Change::SetIdentity { identity: feed }).await;

    let link = Arc::new(setup.link);
    assert_eq!(link.refresh().await, super::application::Refreshed::Applied);
    let sign_in = EnterpriseLinkSignIn::new(link.clone());
    let carol = ExternalIdentity {
        issuer: ISSUER.to_owned(),
        subject: "carol-sub".to_owned(),
        organization: "o1".to_owned(),
        role: ExternalRole::Member,
        issued_at: 100,
        expires_at: 1_000,
        profile: ExternalProfile {
            display_name: Some("Carol".to_owned()),
            email: None,
        },
    };
    let fact = |listed: bool| Change::SyncPerson {
        binding: binding("carol-sub"),
        listed,
        provider_role: None,
        email: None,
        display_name: PersonName::new("Carol").unwrap(),
        cursor: None,
        minted: PersonId::from_random([9; 17]),
    };

    for _ in 0..2 {
        assert_eq!(
            sign_in.sign_in(&carol, "nessa").await.unwrap(),
            EnterpriseSignInOutcome::Unlisted
        );
    }

    change(Actor::Authority, fact(false)).await;
    assert_eq!(
        sign_in.sign_in(&carol, "nessa").await.unwrap(),
        EnterpriseSignInOutcome::Unlisted
    );

    let carol_id = link
        .cache()
        .held()
        .unwrap()
        .people()
        .iter()
        .find(|person| person.bindings().any(|each| each == &binding("carol-sub")))
        .unwrap()
        .id()
        .clone();
    let suspend_awaited = Change::Suspend {
        person: carol_id.clone(),
    };
    change(founder(), suspend_awaited).await;
    assert_eq!(
        sign_in.sign_in(&carol, "nessa").await.unwrap(),
        EnterpriseSignInOutcome::Refused
    );
    change(founder(), Change::Restore { person: carol_id }).await;

    change(Actor::Authority, fact(true)).await;
    let person = match sign_in.sign_in(&carol, "nessa").await.unwrap() {
        EnterpriseSignInOutcome::Admitted(person) => person,
        other => panic!("expected Admitted, got {other:?}"),
    };

    change(Actor::Authority, fact(false)).await;
    assert_eq!(
        sign_in.sign_in(&carol, "nessa").await.unwrap(),
        EnterpriseSignInOutcome::Refused
    );

    change(Actor::Authority, fact(true)).await;
    let resync = Change::Resync {
        listed: vec![ListedPerson {
            binding: binding("sub-1"),
            provider_role: None,
            email: None,
            display_name: PersonName::new("Founder").unwrap(),
            minted: PersonId::from_random([8; 17]),
        }],
        cursor: None,
        taken_at_ms: Milliseconds::new(1_000).unwrap(),
    };
    change(Actor::Authority, resync).await;
    assert_eq!(
        sign_in.sign_in(&carol, "nessa").await.unwrap(),
        EnterpriseSignInOutcome::Refused
    );

    change(Actor::Authority, fact(true)).await;
    let suspend = Change::Suspend {
        person: PersonId::new(person.person_id.as_str()).unwrap(),
    };
    change(founder(), suspend).await;
    assert_eq!(
        sign_in.sign_in(&carol, "nessa").await.unwrap(),
        EnterpriseSignInOutcome::Refused
    );
}

#[tokio::test]
async fn spec_entid_006_remove_and_suspend_restore_notify_view_subscribers() {
    use super::application::{EnterpriseLinkSignIn, ViewCachePersonStandings};
    use nessa_auth::application::identity_verifier::{
        EnterpriseSignIn, EnterpriseSignInOutcome, ExternalIdentity, ExternalProfile, ExternalRole,
    };
    use nessa_auth::application::ports::{PersonStanding, PersonStandings};

    let setup = world(served_world(&org("o1")).await, "ent-e", &[5]).await;
    let link = Arc::new(setup.link);
    assert_eq!(link.refresh().await, super::application::Refreshed::Applied);
    let sign_in = EnterpriseLinkSignIn::new(link.clone());
    let standings = ViewCachePersonStandings::new(link.cache().clone());
    let mut rx = link.cache().subscribe_views();
    let ext = ExternalIdentity {
        issuer: ISSUER.to_owned(),
        subject: "bob-sub".to_owned(),
        organization: "o1".to_owned(),
        role: ExternalRole::Member,
        issued_at: 100,
        expires_at: 1_000,
        profile: ExternalProfile {
            display_name: Some("Bob".to_owned()),
            email: None,
        },
    };
    let bob = match sign_in.sign_in(&ext, "nessa").await.unwrap() {
        EnterpriseSignInOutcome::Admitted(person) => person,
        other => panic!("expected Admitted, got {other:?}"),
    };
    let bob_id = PersonId::new(bob.person_id.as_str()).unwrap();
    let founder = link
        .cache()
        .held()
        .unwrap()
        .admins()
        .iter()
        .next()
        .unwrap()
        .clone();

    assert!(matches!(
        setup
            .authority
            .apply_current(
                &enterprise("ent-e"),
                &Actor::Person(founder.clone()),
                &Change::Suspend {
                    person: bob_id.clone()
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));
    assert_eq!(link.refresh().await, super::application::Refreshed::Applied);
    assert!(rx.has_changed().unwrap());
    let _ = *rx.borrow_and_update();
    assert_eq!(
        standings.standing(&bob.person_id).0,
        PersonStanding::Suspended
    );
    assert_eq!(
        sign_in.sign_in(&ext, "nessa").await.unwrap(),
        EnterpriseSignInOutcome::Refused
    );

    assert!(matches!(
        setup
            .authority
            .apply_current(
                &enterprise("ent-e"),
                &Actor::Person(founder.clone()),
                &Change::Restore {
                    person: bob_id.clone()
                },
            )
            .await,
        StoreAnswer::Committed(_)
    ));
    assert_eq!(link.refresh().await, super::application::Refreshed::Applied);
    assert_eq!(standings.standing(&bob.person_id).0, PersonStanding::Active);

    assert!(matches!(
        setup
            .authority
            .apply_current(
                &enterprise("ent-e"),
                &Actor::Person(founder),
                &Change::Remove { person: bob_id },
            )
            .await,
        StoreAnswer::Committed(_)
    ));
    assert_eq!(link.refresh().await, super::application::Refreshed::Applied);
    assert!(rx.has_changed().unwrap());
    assert_eq!(
        standings.standing(&bob.person_id).0,
        PersonStanding::Removed
    );
    assert_eq!(
        sign_in.sign_in(&ext, "nessa").await.unwrap(),
        EnterpriseSignInOutcome::Refused
    );
}

#[tokio::test]
async fn spec_entid_003_suspend_remove_restore_and_last_admin_refused() {
    use super::application::Refreshed;
    use super::infrastructure::{InProcessAdmin, RandomIds};
    use crate::application::{
        AdminCaller, AdminChange, AdminRelayAnswer, AuthorityAdmin, AuthorityCalls,
    };
    use crate::domain::{Refusal, Standing};
    use crate::infrastructure::signer::AuthoritySigner;

    let setup = world(served_world(&org("o1")).await, "ent-e", &[5, 6]).await;
    assert_eq!(setup.publish().await, Passed::Published);
    let view = setup.held();
    let founder = view.admins().iter().next().unwrap().clone();
    let other = setup.person_of(&view, "sub-6").unwrap();

    let calls = Arc::new(AuthorityCalls::in_process(
        setup.store.clone(),
        setup.store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(RandomIds),
        Arc::new(Arc::new(AuthoritySigner::ephemeral("o1").unwrap())),
    ));
    let admin = InProcessAdmin::new(calls, org("o1"), setup.clock.clone());

    assert_eq!(
        admin
            .relay_admin(
                &enterprise("ent-e"),
                AdminCaller::Local(founder.clone()),
                view.revision(),
                AdminChange::Suspend {
                    person: founder.clone()
                },
            )
            .await,
        AdminRelayAnswer::Refused(Refusal::LastEnterpriseAdmin)
    );
    assert_eq!(
        admin
            .relay_admin(
                &enterprise("ent-e"),
                AdminCaller::Local(founder.clone()),
                view.revision(),
                AdminChange::Remove {
                    person: founder.clone()
                },
            )
            .await,
        AdminRelayAnswer::Refused(Refusal::LastEnterpriseAdmin)
    );

    let rev1 = match admin
        .relay_admin(
            &enterprise("ent-e"),
            AdminCaller::Local(founder.clone()),
            view.revision(),
            AdminChange::Suspend {
                person: other.clone(),
            },
        )
        .await
    {
        AdminRelayAnswer::Committed(rev) => rev,
        other => panic!("expected Committed, got {other:?}"),
    };
    assert_eq!(setup.link.refresh().await, Refreshed::Applied);
    assert_eq!(
        setup.held().person(&other).unwrap().standing(),
        Standing::Suspended
    );

    let rev2 = match admin
        .relay_admin(
            &enterprise("ent-e"),
            AdminCaller::Local(founder.clone()),
            rev1,
            AdminChange::Restore {
                person: other.clone(),
            },
        )
        .await
    {
        AdminRelayAnswer::Committed(rev) => rev,
        other => panic!("expected Committed, got {other:?}"),
    };
    assert_eq!(setup.link.refresh().await, Refreshed::Applied);
    assert_eq!(
        setup.held().person(&other).unwrap().standing(),
        Standing::Active
    );

    assert!(matches!(
        admin
            .relay_admin(
                &enterprise("ent-e"),
                AdminCaller::Local(founder),
                rev2,
                AdminChange::Remove {
                    person: other.clone(),
                },
            )
            .await,
        AdminRelayAnswer::Committed(_)
    ));
    assert_eq!(setup.link.refresh().await, Refreshed::Applied);
    assert_eq!(
        setup.held().person(&other).unwrap().standing(),
        Standing::Removed
    );
}

#[tokio::test]
async fn spec_entid_007_admin_people_lists_all_standings_and_refuses_non_admin() {
    use super::infrastructure::{InProcessAdmin, RandomIds};
    use crate::application::{
        AdminCaller, AdminChange, AdminPeopleAnswer, AdminRelayAnswer, AuthorityAdmin,
        AuthorityCalls,
    };
    use crate::domain::{Refusal, Standing};
    use crate::infrastructure::signer::AuthoritySigner;

    let setup = world(served_world(&org("o1")).await, "ent-e", &[5, 6, 7]).await;
    assert_eq!(setup.publish().await, Passed::Published);
    let view = setup.held();
    let founder = view.admins().iter().next().unwrap().clone();
    let p5 = setup.person_of(&view, "sub-5").unwrap();
    let p6 = setup.person_of(&view, "sub-6").unwrap();
    let p7 = setup.person_of(&view, "sub-7").unwrap();

    let calls = Arc::new(AuthorityCalls::in_process(
        setup.store.clone(),
        setup.store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(RandomIds),
        Arc::new(Arc::new(AuthoritySigner::ephemeral("o1").unwrap())),
    ));
    let admin = InProcessAdmin::new(calls, org("o1"), setup.clock.clone());

    assert_eq!(
        admin
            .relay_admin(
                &enterprise("ent-e"),
                AdminCaller::Local(p5.clone()),
                view.revision(),
                AdminChange::Suspend { person: p6.clone() },
            )
            .await,
        AdminRelayAnswer::Refused(Refusal::NotPermitted)
    );
    assert_eq!(
        admin.admin_people(&p5, None, None, None).await,
        AdminPeopleAnswer::Refused(Refusal::NotPermitted)
    );

    let rev1 = match admin
        .relay_admin(
            &enterprise("ent-e"),
            AdminCaller::Local(founder.clone()),
            view.revision(),
            AdminChange::Suspend { person: p6.clone() },
        )
        .await
    {
        AdminRelayAnswer::Committed(rev) => rev,
        other => panic!("expected Committed, got {other:?}"),
    };
    let rev2 = match admin
        .relay_admin(
            &enterprise("ent-e"),
            AdminCaller::Local(founder.clone()),
            rev1,
            AdminChange::Remove { person: p7.clone() },
        )
        .await
    {
        AdminRelayAnswer::Committed(rev) => rev,
        other => panic!("expected Committed, got {other:?}"),
    };

    assert_eq!(
        admin.admin_people(&founder, None, None, None).await,
        AdminPeopleAnswer::Refused(Refusal::NotPermitted)
    );

    let admins = crate::domain::AdminSet::new(std::collections::BTreeSet::from([
        founder.clone(),
        p5.clone(),
    ]))
    .unwrap();
    assert!(matches!(
        admin
            .relay_admin(
                &enterprise("ent-e"),
                AdminCaller::Local(founder),
                rev2,
                AdminChange::SetAdmins { admins },
            )
            .await,
        AdminRelayAnswer::Committed(_)
    ));

    let all = match admin.admin_people(&p5, None, None, None).await {
        AdminPeopleAnswer::Page(page) => page,
        other => panic!("expected Page, got {other:?}"),
    };
    assert!(all
        .people
        .iter()
        .any(|p| p.person == p6 && p.standing == Standing::Suspended));
    assert!(all
        .people
        .iter()
        .any(|p| p.person == p7 && p.standing == Standing::Removed));
    assert!(all.after.is_none());

    let suspended = match admin
        .admin_people(&p5, None, None, Some(Standing::Suspended))
        .await
    {
        AdminPeopleAnswer::Page(page) => page,
        other => panic!("expected Page, got {other:?}"),
    };
    assert_eq!(suspended.people.len(), 1);
    assert_eq!(suspended.people[0].person, p6);

    let by_query = match admin.admin_people(&p5, Some("Person 7"), None, None).await {
        AdminPeopleAnswer::Page(page) => page,
        other => panic!("expected Page, got {other:?}"),
    };
    assert_eq!(by_query.people.len(), 1);
    assert_eq!(by_query.people[0].person, p7);
}
