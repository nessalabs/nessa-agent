use super::application::{
    of_one_start, status_of, EnterpriseLink, Freshness, LinkPorts, OfOneSettings, Offered,
    Refreshed, SiblingTrust, SignInSource, ViewCache, Vouch,
};
use super::infrastructure::{InProcessFeed, RandomIds};
use super::publication::OwnFacts;
use crate::application::{
    ApplyAnswer, AuthorityApply, AuthorityCalls, AuthorityFeed, EnterpriseStore, FeedAnswer,
    OrgBindAnswer, SignedView, StoreAnswer,
};
use crate::domain::{
    Actor, Binding, Change, ClientId, Dropped, EnterpriseId, EnterpriseName, EnterpriseOfOne,
    EnterpriseRecord, EnterpriseView, HeldMark, IdentitySource, Issuer, Membership,
    MembershipSource, OrgEntry, OrgKeys, OrgName, OrgPolicy, OrgState, PersonId, PinnedKeys,
    Revision, Standing, Subject, VerifiedEmail, ViewParts,
};
use crate::infrastructure::cedar::CedarEnterprisePolicy;
use crate::infrastructure::memory::MemoryAuthority;
use crate::infrastructure::signer::{AuthoritySigner, Ed25519ViewCheck};
use async_trait::async_trait;
use nessa_auth::application::ports::Clock;
use nessa_auth::{domain::OrganizationId, domain::PersonName};
use nessa_auth_pairing::domain::pairing::DeviceKey;
use std::collections::{BTreeSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const MAX_AGE_MS: u64 = 600_000;

struct Unreachable;

#[async_trait]
impl AuthorityApply for Unreachable {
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

fn read_only(
    organization: OrganizationId,
    feed: Arc<dyn AuthorityFeed>,
    cache: Arc<ViewCache>,
) -> EnterpriseLink {
    EnterpriseLink::new(
        organization,
        LinkPorts {
            feed,
            apply: Arc::new(Unreachable),
        },
        cache,
        OwnFacts {
            keys: OrgKeys::new(vec![key(1)]).unwrap(),
            origin: None,
            local_issuer: None,
        },
    )
}

fn org(name: &str) -> OrganizationId {
    OrganizationId::new(name).unwrap()
}

fn enterprise(name: &str) -> EnterpriseId {
    EnterpriseId::new(name).unwrap()
}

fn person(seed: u8) -> PersonId {
    PersonId::from_bytes([seed; 17])
}

fn key(seed: u8) -> DeviceKey {
    DeviceKey::new([seed; DeviceKey::LENGTH])
}

fn identity() -> IdentitySource {
    IdentitySource {
        issuer: Issuer::new("https://sign-in.example").unwrap(),
        client: ClientId::new("nessa").unwrap(),
        membership: MembershipSource::TokenClaim,
    }
}

fn entry(name: &str, seed: u8, state: OrgState) -> OrgEntry {
    OrgEntry {
        organization: org(name),
        name: OrgName::new(name).unwrap(),
        keys: OrgKeys::new(vec![key(seed)]).unwrap(),
        origin: None,
        state,
        effective_policy: OrgPolicy::OPEN,
    }
}

fn record(seed: u8, standing: Standing) -> crate::domain::ViewPerson {
    crate::domain::ViewPerson::from_parts(
        person(seed),
        BTreeSet::from([Binding {
            issuer: Issuer::new("https://sign-in.example").unwrap(),
            client: ClientId::new("nessa").unwrap(),
            subject: Subject::new(format!("sub-{seed}")).unwrap(),
        }]),
        None,
        PersonName::new("Someone").unwrap(),
        standing,
        None,
        Revision::FIRST,
    )
}

fn member(seed: u8, organization: &str) -> Membership {
    Membership {
        person: person(seed),
        organization: org(organization),
    }
}

fn view(revision: u64, issued_at_ms: u64) -> EnterpriseView {
    EnterpriseView::new(ViewParts {
        enterprise: enterprise("ent-e"),
        name: EnterpriseName::new("Acme").unwrap(),
        of_one: false,
        organization: org("o1"),
        revision: Revision::new(revision).unwrap(),
        issued_at_ms,
        max_age_ms: MAX_AGE_MS,
        identity: identity(),
        directory_caught_up: true,
        policy: OrgPolicy::OPEN,
        orgs: vec![
            entry("o1", 1, OrgState::Joined),
            entry("o2", 2, OrgState::Joined),
            entry("o3", 3, OrgState::Leaving),
        ],
        people: vec![
            record(5, Standing::Active),
            record(6, Standing::Suspended),
            record(7, Standing::Active),
        ],
        memberships: BTreeSet::from([
            member(5, "o2"),
            member(6, "o2"),
            member(7, "o1"),
            member(7, "o3"),
        ]),
        carried: BTreeSet::new(),
        admins: BTreeSet::new(),
        teams: Vec::new(),
        team_members: Vec::new(),
        offers: BTreeSet::new(),
        recovery: None,
        authority_tls_roots: crate::domain::AuthorityTlsRoots::single(
            [0u8; crate::domain::DIGEST_BYTES],
        ),
        invites: Vec::new(),
    })
}

fn authority() -> &'static Arc<AuthoritySigner> {
    static SIGNER: OnceLock<Arc<AuthoritySigner>> = OnceLock::new();
    SIGNER.get_or_init(|| Arc::new(AuthoritySigner::ephemeral("o1").unwrap()))
}

fn stranger() -> &'static Arc<AuthoritySigner> {
    static SIGNER: OnceLock<Arc<AuthoritySigner>> = OnceLock::new();
    SIGNER.get_or_init(|| Arc::new(AuthoritySigner::ephemeral("o1").unwrap()))
}

fn signed(view: EnterpriseView, by: &AuthoritySigner) -> SignedView {
    by.sign_view(view).unwrap()
}

fn cache() -> Arc<ViewCache> {
    Arc::new(ViewCache::new(
        PinnedKeys::new(enterprise("ent-e"), org("o1"), [authority().key().unwrap()]),
        Arc::new(Ed25519ViewCheck),
    ))
}

#[test]
fn the_cache_follows_a_rotation_even_from_a_view_it_drops() {
    let signer = AuthoritySigner::ephemeral("o1").unwrap();
    let first = signer.key().unwrap();
    let cache = Arc::new(ViewCache::new(
        PinnedKeys::new(enterprise("ent-e"), org("o1"), [first]),
        Arc::new(Ed25519ViewCheck),
    ));
    assert_eq!(cache.offer(&signed(view(2, 20), &signer)), Offered::Applied);
    let old_key_view = signed(view(3, 30), &signer);
    let rotated = signer
        .rotate(nessa_deployment::Epoch::FIRST, &first)
        .unwrap()
        .unwrap();
    assert_eq!(rotated.rotation.from, first);
    assert_eq!(
        cache.offer(&signed(view(1, 10), &signer)),
        Offered::Dropped(Dropped::Older),
        "an older view is dropped, but the rotation it carries is followed"
    );
    assert_eq!(
        cache.offer(&old_key_view),
        Offered::Dropped(Dropped::UnknownKey),
        "the replaced key is no longer pinned"
    );
    assert_eq!(cache.offer(&signed(view(4, 40), &signer)), Offered::Applied);
}

#[test]
fn a_view_signed_by_another_key_is_dropped() {
    let cache = cache();
    assert_eq!(
        cache.offer(&signed(view(1, 10), stranger())),
        Offered::Dropped(Dropped::UnknownKey)
    );
    assert!(cache.held().is_none());
}

#[test]
fn only_a_newer_view_replaces_the_held_one() {
    let cache = cache();
    assert_eq!(
        cache.offer(&signed(view(2, 20), authority())),
        Offered::Applied
    );
    assert_eq!(
        cache.offer(&signed(view(1, 30), authority())),
        Offered::Dropped(Dropped::Older)
    );
    assert_eq!(
        cache.offer(&signed(view(2, 20), authority())),
        Offered::Dropped(Dropped::NotNewer)
    );
    assert_eq!(
        cache.offer(&signed(view(2, 40), authority())),
        Offered::Applied
    );
    assert_eq!(
        cache.mark(),
        Some(HeldMark {
            enterprise: enterprise("ent-e"),
            revision: Revision::new(2).unwrap(),
            issued_at_ms: 40,
        })
    );
}

fn orders(items: &[SignedView]) -> Vec<Vec<SignedView>> {
    if items.is_empty() {
        return vec![Vec::new()];
    }
    let mut all = Vec::new();
    for index in 0..items.len() {
        let mut rest = items.to_vec();
        let first = rest.remove(index);
        for mut tail in orders(&rest) {
            tail.insert(0, first.clone());
            all.push(tail);
        }
    }
    all
}

#[test]
fn every_delivery_order_ends_on_the_newest_view_and_never_goes_back() {
    let deliveries = [
        signed(view(1, 10), authority()),
        signed(view(2, 20), authority()),
        signed(view(2, 30), authority()),
        signed(view(9, 99), stranger()),
        signed(view(1, 10), authority()),
    ];
    for order in orders(&deliveries) {
        let cache = cache();
        let mut peak = (0, 0);
        for delivered in &order {
            cache.offer(delivered);
            let held = cache
                .held()
                .map(|view| (view.revision().get(), view.issued_at_ms()));
            if let Some(held) = held {
                assert!(held >= peak, "the held view went back in {order:?}");
                peak = held;
            }
        }
        assert_eq!(peak, (2, 30), "order {order:?}");
    }
}

#[test]
fn past_the_maximum_age_cross_organization_work_closes() {
    let cache = cache();
    assert_eq!(cache.freshness(0), Freshness::NoView);
    assert!(!cache.cross_org_open(0));
    cache.offer(&signed(view(1, 1_000), authority()));
    assert_eq!(cache.freshness(1_000 + MAX_AGE_MS), Freshness::Fresh);
    assert!(cache.cross_org_open(1_000 + MAX_AGE_MS));
    assert_eq!(cache.freshness(1_001 + MAX_AGE_MS), Freshness::TooOld);
    assert!(!cache.cross_org_open(1_001 + MAX_AGE_MS));
    assert!(
        cache.held().is_some(),
        "an old view is kept, so members keep working"
    );
}

#[test]
fn sibling_trust_answers_in_order() {
    let cache = cache();
    let trust = SiblingTrust::new(cache.clone());
    assert_eq!(trust.vouches(&org("o2"), &person(5), 0), Vouch::ViewTooOld);
    cache.offer(&signed(view(1, 1_000), authority()));
    let now = 2_000;
    assert_eq!(
        trust.vouches(&org("o2"), &person(5), now),
        Vouch::Keys(OrgKeys::new(vec![key(2)]).unwrap())
    );
    assert_eq!(trust.vouches(&org("o2"), &person(6), now), Vouch::NotMember);
    assert_eq!(trust.vouches(&org("o2"), &person(7), now), Vouch::NotMember);
    assert_eq!(
        trust.vouches(&org("o1"), &person(7), now),
        Vouch::NotSibling
    );
    assert_eq!(
        trust.vouches(&org("o3"), &person(7), now),
        Vouch::NotSibling
    );
    assert_eq!(
        trust.vouches(&org("o9"), &person(5), now),
        Vouch::NotSibling
    );
    let late = 1_001 + MAX_AGE_MS;
    assert_eq!(
        trust.vouches(&org("o2"), &person(5), late),
        Vouch::ViewTooOld
    );
    assert_eq!(
        trust.vouches(&org("o9"), &person(9), late),
        Vouch::ViewTooOld
    );
}

struct ManualClock(AtomicU64);

impl Clock for ManualClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct Scripted {
    answers: Mutex<VecDeque<FeedAnswer>>,
    asked: Mutex<Vec<Option<HeldMark>>>,
}

#[async_trait]
impl AuthorityFeed for Scripted {
    async fn view(&self, _: &OrganizationId, after: Option<HeldMark>) -> FeedAnswer {
        self.asked.lock().unwrap().push(after);
        self.answers
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(FeedAnswer::Unreachable)
    }
}

#[tokio::test]
async fn an_unreachable_authority_keeps_the_held_view_until_it_ages() {
    let feed = Arc::new(Scripted {
        answers: Mutex::new(VecDeque::from([
            FeedAnswer::View(Box::new(signed(view(1, 1_000), authority()))),
            FeedAnswer::NotModified,
            FeedAnswer::Unreachable,
        ])),
        asked: Mutex::new(Vec::new()),
    });
    let link = read_only(org("o1"), feed.clone(), cache());
    assert_eq!(link.refresh().await, Refreshed::Applied);
    assert_eq!(link.refresh().await, Refreshed::Kept);
    assert_eq!(link.refresh().await, Refreshed::Unreachable);
    let asked = feed.asked.lock().unwrap().clone();
    assert_eq!(asked[0], None);
    assert_eq!(asked[1], link.cache().mark());
    let late = 1_001 + MAX_AGE_MS;
    assert!(!link.cache().cross_org_open(late));
    assert!(link.cache().held().is_some());
    assert_eq!(
        link.trust().vouches(&org("o2"), &person(5), late),
        Vouch::ViewTooOld
    );
}

#[tokio::test]
async fn the_in_process_authority_serves_the_enterprise_of_one() {
    let clock = Arc::new(ManualClock(AtomicU64::new(5_000)));
    let authority = Arc::new(MemoryAuthority::new(MAX_AGE_MS, clock.clone()));
    let organization = org("solo");
    let founded = authority
        .found(
            EnterpriseRecord::of_one(EnterpriseOfOne {
                id: enterprise("solo-e"),
                name: EnterpriseName::new("solo").unwrap(),
                identity: identity(),
                organization: organization.clone(),
                organization_name: OrgName::new("solo").unwrap(),
                keys: OrgKeys::new(vec![key(1)]).unwrap(),
                origin: None,
            }),
            &Actor::Authority,
        )
        .await;
    assert!(matches!(founded, StoreAnswer::Committed(_)));
    let calls = Arc::new(AuthorityCalls::in_process(
        authority.clone(),
        authority,
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(RandomIds),
        Arc::new(self::authority().clone()),
    ));
    let feed = Arc::new(InProcessFeed::new(calls, clock.clone()));
    let cache = Arc::new(ViewCache::new(
        PinnedKeys::new(
            enterprise("solo-e"),
            organization.clone(),
            [self::authority().key().unwrap()],
        ),
        Arc::new(Ed25519ViewCheck),
    ));
    let link = read_only(organization, feed, cache);
    assert_eq!(link.refresh().await, Refreshed::Applied);
    let status = status_of(&link.cache().held().unwrap(), Some(true), 5_000);
    assert_eq!(
        (status.of_one, status.admin),
        (true, Some(true)),
        "an enterprise of one's admins are its organization's admins"
    );
    assert_eq!(status.name, "solo");
    assert_eq!(link.refresh().await, Refreshed::Kept);
    clock.0.store(5_000 + MAX_AGE_MS, Ordering::SeqCst);
    assert_eq!(
        link.refresh().await,
        Refreshed::Applied,
        "a quiet enterprise signs its revision again before the view ages out"
    );
    assert_eq!(link.cache().freshness(5_000 + MAX_AGE_MS), Freshness::Fresh);
}

#[tokio::test]
async fn status_lists_this_organization_first_and_reports_the_view_age() {
    let feed = Arc::new(Scripted {
        answers: Mutex::new(VecDeque::from([FeedAnswer::View(Box::new(signed(
            view(3, 1_000),
            authority(),
        )))])),
        asked: Mutex::new(Vec::new()),
    });
    let link = read_only(org("o1"), feed, cache());
    assert_eq!(link.cache().held(), None);
    link.refresh().await;
    let status = status_of(&link.cache().held().unwrap(), Some(true), 4_000);
    assert_eq!(status.name, "Acme");
    assert!(!status.of_one);
    assert_eq!(status.organizations[0].organization, org("o1"));
    assert!(status.organizations[0].yours);
    assert_eq!(status.organizations.len(), 3);
    assert_eq!(
        (status.revision, status.age_ms, status.fresh),
        (3, 3_000, true)
    );
    let late = status_of(
        &link.cache().held().unwrap(),
        Some(true),
        1_001 + MAX_AGE_MS,
    );
    assert!(!late.fresh);
}

fn settings<'a>(
    organization: &'a OrganizationId,
    name: Option<&'a str>,
    gateway: &'a str,
) -> OfOneSettings<'a> {
    OfOneSettings {
        organization,
        organization_name: name,
        key: key(1),
        sign_in: None,
        gateway,
        origin: None,
    }
}

#[test]
fn any_organization_id_and_name_found_an_enterprise_of_one() {
    let odd = OrganizationId::new("acme corp/eu team").unwrap();
    let long = OrganizationId::new("o".repeat(256)).unwrap();
    let gateway = "g".repeat(400);
    for (organization, name) in [
        (&odd, None),
        (&odd, Some("   ")),
        (&long, Some("Acme \u{7} Corp")),
        (&long, None),
    ] {
        let start = of_one_start(&settings(organization, name, &gateway)).unwrap();
        assert_eq!(start.organization, *organization);
        assert!(start.id.as_str().starts_with("of-one-"));
    }
    let named = of_one_start(&settings(&odd, Some("  Acme  "), "gw")).unwrap();
    assert_eq!(named.name.as_str(), "Acme");
    let blank = of_one_start(&settings(&odd, Some("   "), "gw")).unwrap();
    assert_eq!(blank.name.as_str(), "Organization");
    assert_eq!(blank.identity.issuer.as_str(), "nessa-local:gw");
    assert_eq!(blank.identity.membership, MembershipSource::Roster);
    let origin = nessa_types::http_origin::HttpOrigin::parse("https://acme.example");
    let served = OfOneSettings {
        origin: origin.clone(),
        ..settings(&odd, None, "gw")
    };
    assert_eq!(of_one_start(&served).unwrap().origin, origin);
}

#[test]
fn a_hosted_gateway_keeps_its_sign_in_source() {
    let organization = org("acme");
    let start = of_one_start(&OfOneSettings {
        sign_in: Some(SignInSource {
            issuer: "https://sign-in.example".to_owned(),
            client: "nessa".to_owned(),
            membership: MembershipSource::TokenClaim,
        }),
        ..settings(&organization, Some("Acme"), "gw")
    })
    .unwrap();
    assert_eq!(start.identity, identity());
}
