#[allow(dead_code)]
#[path = "support/world.rs"]
mod world;

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth::{
    application::group_admin::GroupAdmin, application::group_admin::GroupAdminError,
    application::group_admin::GroupChangeOutcome, application::group_admin::GroupChangeRequest,
    application::group_admin::GroupsView, application::group_admin::OwnerReach,
    application::group_admin::OwnerWorkStores, application::group_admin::ReachedGroup,
};
use nessa_auth::{application::ports::AccessError, application::ports::PortFuture};
use nessa_auth::{
    domain::org_statement::OrgStatement, domain::org_statement::StatementBody,
    domain::org_statement::MAX_SESSION_LIFE_MS,
};
use nessa_auth::{
    domain::AudienceId, domain::GroupId, domain::GroupName, domain::OrganizationId,
    domain::PersonName, domain::PrincipalId,
};
use nessa_auth_pairing::adapters::pairing::NativeIdentity;
use nessa_auth_pairing::application::pairing::PrivateKeyMaterial;
use nessa_auth_pairing::{adapters::org_statement::open, adapters::org_statement::seal};
use nessa_contract_people::methods::{SharesGetCandidates, SharesRevoke, SharesSet};
use nessa_conversation::application::{
    ConversationCaller, ConversationService, RequestedConversation,
};
use nessa_conversation_stores::conversation_test_support::{access_policy, fixture_with_policy};
use nessa_conversation_stores::infrastructure::LocalConversationStore;
use nessa_enterprise::application::{
    ApplyAnswer, AuthorityApply, AuthorityFeed, FeedAnswer, OrgBindAnswer,
};
use nessa_enterprise::domain::{
    Binding, Change, Directory, EnterpriseId, EnterpriseView, HeldMark, Membership, OrgKeys,
    OrgPolicy, OrgState, PinnedKeys, ShareSubject, Sharing, VerifiedEmail, ViewOffer, ViewParts,
};
use nessa_enterprise::infrastructure::cedar::CedarVisitorPolicy;
use nessa_enterprise::infrastructure::signer::{AuthoritySigner, Ed25519ViewCheck};
use nessa_enterprise::link::application::{
    EnterpriseLink, LinkPorts, LinkedOrganization, Offered, ViewCache,
};
use nessa_enterprise::link::publication::OwnFacts;
use nessa_enterprise::link::visitor::{
    OfferEntry, OfferLedger, VisitorAdmitError, VisitorRoster, VisitorRosterConfig,
};
use nessa_gateway_frame::testing::ask;
use nessa_gateway_frame::testing::{owner, person as signed_in};
use nessa_gateway_people::{EnterpriseOffers, SharingArea};
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};
use world::{org, person, view, At, Registry, Steady};
use zeroize::Zeroizing;

const KAI: u8 = 7;
const NOW: u64 = 1_000_000;

#[derive(Default)]
struct Authority {
    away: AtomicBool,
    offers: Mutex<Vec<u64>>,
    withdrawals: Mutex<Vec<u64>>,
    slow: tokio::sync::Mutex<()>,
}

impl Authority {
    fn told(&self) -> (Vec<u64>, Vec<u64>) {
        let (offers, withdrawals) = (
            self.offers.lock().unwrap(),
            self.withdrawals.lock().unwrap(),
        );
        (offers.clone(), withdrawals.clone())
    }

    fn goes_away(&self) {
        self.away.store(true, Ordering::SeqCst);
    }

    fn comes_back(&self) {
        self.away.store(false, Ordering::SeqCst);
    }
}

#[async_trait]
impl AuthorityApply for Authority {
    async fn apply(&self, _: &OrganizationId, change: Change) -> ApplyAnswer {
        let (told, revision) = match change {
            Change::Offer { offer_revision, .. } => (&self.offers, offer_revision),
            Change::WithdrawOffer { offer_revision, .. } => (&self.withdrawals, offer_revision),
            other => panic!("only offers are told: {other:?}"),
        };
        told.lock().unwrap().push(revision.get());
        let _ = self.slow.lock().await;
        if self.away.load(Ordering::SeqCst) {
            ApplyAnswer::Unreachable
        } else {
            ApplyAnswer::Committed
        }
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
impl AuthorityFeed for Authority {
    async fn view(&self, _: &OrganizationId, _: Option<HeldMark>) -> FeedAnswer {
        FeedAnswer::Unreachable
    }
}

struct NoTeams;

impl GroupAdmin for NoTeams {
    fn owners<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a PrincipalId,
    ) -> PortFuture<'a, OwnerReach, AccessError> {
        unreachable!("no owners are asked for")
    }

    fn groups<'a>(&'a self, _: &'a OrganizationId) -> PortFuture<'a, GroupsView, GroupAdminError> {
        unreachable!("a sibling is judged by the enterprise view")
    }

    fn change<'a>(
        &'a self,
        _: GroupChangeRequest,
        _: &'a OwnerWorkStores,
    ) -> PortFuture<'a, GroupChangeOutcome, GroupAdminError> {
        unreachable!("no groups are changed")
    }
}

fn kai() -> ShareSubject {
    ShareSubject::Person(person(KAI))
}

fn identity(seed: u8) -> NativeIdentity {
    NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([seed; 32]))).unwrap()
}

fn chat(number: u128) -> String {
    uuid::Uuid::from_u128(number).to_string()
}

struct Organization {
    _folder: tempfile::TempDir,
    signer: AuthoritySigner,
    cache: Arc<ViewCache>,
    service: Arc<ConversationService>,
    authority: Arc<Authority>,
}

struct Running {
    sharing: SharingArea,
    offers: Arc<EnterpriseOffers>,
    ledger: Arc<OfferLedger>,
    visitors: VisitorRoster,
    service: Arc<ConversationService>,
}

impl Organization {
    async fn with_no_view() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("conversations");
        nessa_local_storage::create_directory(&place).unwrap();
        let shares = LocalConversationStore::open(&place.join("metadata.sqlite3")).unwrap();
        let shares = Arc::new(shares.with_access_policy(access_policy()));
        let (service, _) = fixture_with_policy(access_policy());
        service.bind_org_links(shares.clone());
        service.bind_resource_shares(shares);
        for number in 1..=3 {
            let by = ConversationCaller {
                organization_id: org("o1"),
                principal_id: PrincipalId::new("owner").unwrap(),
                surface_id: "panel".into(),
                action_id: format!("create-{number}"),
                person: None,
            };
            let id = ConversationId::new(&chat(number)).unwrap();
            let made = service.create(id, by, RequestedConversation::default());
            made.await.unwrap();
        }
        let signer = AuthoritySigner::ephemeral("o1").unwrap();
        let cache = Arc::new(ViewCache::new(
            PinnedKeys::new(
                EnterpriseId::new("ent-e").unwrap(),
                org("o1"),
                [signer.key().unwrap()],
            ),
            Arc::new(Ed25519ViewCheck),
        ));
        Self {
            _folder: folder,
            signer,
            cache,
            service: Arc::new(service),
            authority: Arc::default(),
        }
    }

    async fn in_an_enterprise() -> Self {
        let here = Self::with_no_view().await;
        here.hears(1, |_| {});
        here
    }

    fn hears(&self, revision: u64, changed: impl FnOnce(&mut ViewParts)) {
        let mut parts = view(false, revision);
        parts.issued_at_ms = NOW;
        parts
            .people
            .push(nessa_enterprise::domain::ViewPerson::from_parts(
                person(KAI),
                BTreeSet::new(),
                None,
                PersonName::new("Kai").unwrap(),
                nessa_enterprise::domain::Standing::Active,
                None,
                nessa_enterprise::domain::Revision::FIRST,
            ));
        parts.memberships.insert(Membership {
            person: person(KAI),
            organization: org("o2"),
        });
        parts.orgs[1].keys = OrgKeys::new(vec![identity(2).device_key()]).unwrap();
        changed(&mut parts);
        let signed = self.signer.sign_view(EnterpriseView::new(parts)).unwrap();
        assert_eq!(self.cache.offer(&signed), Offered::Applied);
    }

    fn starts(&self) -> Running {
        let link = EnterpriseLink::new(
            org("o1"),
            LinkPorts {
                feed: self.authority.clone(),
                apply: self.authority.clone(),
            },
            self.cache.clone(),
            OwnFacts {
                keys: OrgKeys::new(vec![identity(1).device_key()]).unwrap(),
                origin: None,
                local_issuer: None,
            },
        );
        let linked = Arc::new(LinkedOrganization {
            link: Arc::new(link),
            registry: Arc::new(Registry::default()),
            fence: Arc::new(Steady),
            codec: None,
            connector: None,
            admin_relay: RwLock::new(None),
            policy: None,
        });
        let ledger = Arc::new(OfferLedger::new());
        let policy = Arc::new(CedarVisitorPolicy::new().unwrap());
        let offers = Arc::new(EnterpriseOffers::new(
            linked,
            ledger.clone(),
            policy.clone(),
        ));
        let visitors = VisitorRoster::new(VisitorRosterConfig {
            view_cache: self.cache.clone(),
            offers: ledger.clone(),
            policy,
            journal: None,
            clock: Arc::new(At(NOW)),
            audience: AudienceId::new("gateway").unwrap(),
            organization: org("o1"),
            started_at_ms: 0,
        });
        let sharing = SharingArea {
            shares: Some(self.service.clone()),
            chats: None,
            groups: Arc::new(NoTeams),
            admission: None,
            offers: Some(offers.clone()),
            clock: Arc::new(At(NOW)),
        };
        Running {
            sharing,
            offers,
            ledger,
            visitors,
            service: self.service.clone(),
        }
    }
}

impl Running {
    async fn shares(&self, request: &str, number: u128) -> Value {
        let mut params = naming(request, number);
        params["access"] = "use".into();
        let by = owner(signed_in("owner", "o1"));
        let shared = ask::<SharesSet>(&self.sharing, &by, params).await;
        shared.expect("shared")
    }

    async fn unshares(&self, request: &str, number: u128) -> Value {
        let by = owner(signed_in("owner", "o1"));
        let revoked = ask::<SharesRevoke>(&self.sharing, &by, naming(request, number)).await;
        revoked.expect("revoked")
    }

    async fn restores(&self) -> bool {
        let shares = self.service.as_ref();
        self.offers.restore(shares, &org("o1"), NOW).await
    }

    fn offered(&self) -> OfferEntry {
        self.ledger.get(&kai()).expect("an offer to Kai")
    }

    async fn lets_kai_in(&self, offer_revision: u64) -> Result<(), String> {
        let window = identity(3).device_key();
        let statement = OrgStatement::new(
            org("o2"),
            identity(2).device_key(),
            NOW,
            NOW + MAX_SESSION_LIFE_MS,
            StatementBody::VisitorSession {
                person: PrincipalId::new(person(KAI).as_str()).unwrap(),
                window_key: window,
                toward: org("o1"),
                enterprise: "ent-e".to_owned(),
                view_revision: 3,
                registry_revision: 1,
                groups: Vec::new(),
            },
        );
        let sealed = seal(&statement.unwrap(), &identity(2)).unwrap();
        let verified = open(&sealed).unwrap();
        let admitted = self
            .visitors
            .admit(&verified, &window, kai(), offer_revision, true);
        match admitted.await {
            Ok(_) => Ok(()),
            Err(VisitorAdmitError::Refused(code)) => Err(code.to_string()),
            Err(VisitorAdmitError::Unavailable) => Err("unavailable".to_owned()),
            Err(VisitorAdmitError::Statement(refusal)) => Err(refusal.as_str().to_owned()),
        }
    }
}

fn naming(request: &str, number: u128) -> Value {
    json!({
        "requestId": request,
        "resource": {"kind": "session", "id": chat(number)},
        "subject": {"kind": "person", "id": person(KAI).as_str(), "organizationId": "o2"},
    })
}

fn offered_to_kai(revision: u64) -> impl FnOnce(&mut ViewParts) {
    move |parts| {
        parts.offers = BTreeSet::from([ViewOffer {
            resource_org: org("o1"),
            subject: kai(),
            offer_revision: revision,
        }]);
    }
}

#[tokio::test]
async fn a_replayed_grant_does_not_bring_back_a_withdrawn_offer() {
    let here = Organization::in_an_enterprise().await;
    let gateway = here.starts();
    let first = gateway.shares("r1", 1).await;
    assert_eq!(here.authority.told(), (vec![1], vec![]));
    gateway.unshares("r2", 1).await;
    assert_eq!(here.authority.told(), (vec![1], vec![1]));
    assert_eq!(gateway.shares("r1", 1).await, first);
    assert!(!gateway.offered().live);
    assert_eq!(here.authority.told(), (vec![1], vec![1]));
}

#[tokio::test]
async fn the_offer_stays_while_another_chat_is_shared() {
    let here = Organization::in_an_enterprise().await;
    let gateway = here.starts();
    gateway.shares("r1", 1).await;
    gateway.shares("r2", 2).await;
    gateway.unshares("r3", 1).await;
    assert!(gateway.offered().live);
    assert_eq!(here.authority.told().1, Vec::<u64>::new());
    gateway.unshares("r4", 2).await;
    assert!(!gateway.offered().live);
}

#[tokio::test]
async fn a_share_waits_until_the_withdrawal_before_it_is_told() {
    let here = Organization::in_an_enterprise().await;
    let gateway = here.starts();
    gateway.shares("r1", 1).await;
    let slow = here.authority.slow.lock().await;
    let withdrawn = async {
        while here.authority.told().1.is_empty() {
            tokio::task::yield_now().await;
        }
    };
    let shares = async {
        withdrawn.await;
        let answered = async {
            tokio::time::sleep(Duration::from_millis(200)).await;
            assert_eq!(here.authority.told(), (vec![1], vec![1]));
            drop(slow);
        };
        tokio::join!(gateway.shares("r2", 2), answered);
    };
    tokio::join!(gateway.unshares("r3", 1), shares);
    let offer = gateway.offered();
    assert!(offer.live, "{offer:?}");
    assert_eq!(here.authority.told(), (vec![1, offer.revision], vec![1]));
}

#[tokio::test]
async fn a_team_of_a_sibling_is_offered_what_a_person_is() {
    let here = Organization::with_no_view().await;
    here.hears(1, |parts| parts.teams.push(world::team("o2", "Design")));
    let gateway = here.starts();
    let by = owner(signed_in("owner", "o1"));
    let with = |id: &str| {
        let mut params = naming("r1", 1);
        params["subject"] = json!({"kind": "group", "id": id, "organizationId": "o2"});
        params
    };
    let mut unknown = with("group-Sales");
    unknown["access"] = "read".into();
    let refused = ask::<SharesSet>(&gateway.sharing, &by, unknown).await;
    let gone = (
        nessa_gateway_frame::testing::Happened::Nothing,
        "share_subject_not_found",
        None,
    );
    assert_eq!(refused, Err(gone));
    let mut design = with("group-Design");
    design["access"] = "read".into();
    let shared = ask::<SharesSet>(&gateway.sharing, &by, design).await;
    assert!(shared.is_ok(), "{shared:?}");
    let team = ShareSubject::Team {
        organization: org("o2"),
        group: nessa_auth::domain::GroupId::new("group-Design").unwrap(),
    };
    assert!(gateway.ledger.get(&team).is_some_and(|offer| offer.live));
    let mut design = with("group-Design");
    design["requestId"] = "r2".into();
    let revoked = ask::<SharesRevoke>(&gateway.sharing, &by, design).await;
    assert!(revoked.is_ok(), "{revoked:?}");
    assert!(gateway.ledger.get(&team).is_some_and(|offer| !offer.live));
}

#[tokio::test]
async fn a_restart_brings_back_each_live_offer_at_the_revision_the_authority_holds() {
    let here = Organization::with_no_view().await;
    here.hears(3, offered_to_kai(5));
    here.starts().shares("r1", 1).await;
    let told = here.authority.told();
    let gateway = here.starts();
    assert!(!gateway.restores().await);
    let offer = gateway.offered();
    assert_eq!((offer.live, offer.revision, offer.mark), (true, 5, 4));
    assert_eq!(here.authority.told(), told);
    for older in 1..=4 {
        let refused = gateway.lets_kai_in(older).await;
        assert_eq!(refused, Err("withdrawn_since_dial".to_owned()), "{older}");
    }
    assert_eq!(gateway.lets_kai_in(5).await, Ok(()));
}

#[tokio::test]
async fn a_restart_offers_nothing_before_the_first_view() {
    let here = Organization::in_an_enterprise().await;
    here.starts().shares("r1", 1).await;
    let later = Organization {
        cache: Arc::new(ViewCache::new(
            PinnedKeys::new(
                EnterpriseId::new("ent-e").unwrap(),
                org("o1"),
                [here.signer.key().unwrap()],
            ),
            Arc::new(Ed25519ViewCheck),
        )),
        authority: Arc::default(),
        ..here
    };
    let gateway = later.starts();
    assert!(!gateway.restores().await);
    assert!(gateway.ledger.get(&kai()).is_none());
    later.hears(3, offered_to_kai(5));
    assert!(!gateway.restores().await);
    let offer = gateway.offered();
    assert_eq!((offer.live, offer.revision, offer.mark), (true, 5, 4));
    assert_eq!(later.authority.told(), (vec![], vec![]));
}

#[tokio::test]
async fn many_shares_with_one_person_do_not_move_the_offer_the_authority_holds() {
    let here = Organization::with_no_view().await;
    here.hears(2, offered_to_kai(1));
    let before = here.starts();
    for number in 1..=3 {
        before.shares(&format!("r{number}"), number).await;
    }
    let told = here.authority.told();
    let gateway = here.starts();
    assert!(!gateway.restores().await);
    let offer = gateway.offered();
    assert_eq!((offer.live, offer.revision, offer.mark), (true, 1, 0));
    assert_eq!(here.authority.told(), told);
    assert_eq!(gateway.lets_kai_in(1).await, Ok(()));
}

#[tokio::test]
async fn sharing_again_after_a_restart_passes_the_withdrawn_revision() {
    let here = Organization::in_an_enterprise().await;
    let before = here.starts();
    before.shares("r1", 1).await;
    before.unshares("r2", 1).await;
    let gateway = here.starts();
    gateway.restores().await;
    gateway.shares("r3", 1).await;
    let offer = gateway.offered();
    assert!(offer.live && offer.revision > 1, "{offer:?}");
    assert_eq!(here.authority.told().0.last(), Some(&offer.revision));
    assert!(!offer.admits(1) && offer.admits(offer.revision));
}

#[tokio::test]
async fn an_offer_the_authority_did_not_hear_is_told_again_until_it_does() {
    let here = Organization::in_an_enterprise().await;
    here.authority.goes_away();
    here.starts().shares("r1", 1).await;
    let gateway = here.starts();
    assert!(gateway.restores().await);
    let first = gateway.offered();
    assert_eq!((first.live, first.revision, first.mark), (true, 1, 0));
    here.authority.comes_back();
    assert!(!gateway.restores().await);
    assert_eq!(gateway.offered(), first);
    assert_eq!(here.authority.told(), (vec![1, 1, 1], vec![]));
    here.hears(2, offered_to_kai(1));
    assert!(!gateway.restores().await);
    assert_eq!(here.authority.told(), (vec![1, 1, 1], vec![]));
}

#[tokio::test]
async fn a_withdrawal_the_authority_did_not_hear_is_told_again_until_it_does() {
    let here = Organization::in_an_enterprise().await;
    let gateway = here.starts();
    gateway.shares("r1", 1).await;
    here.authority.goes_away();
    gateway.unshares("r2", 1).await;
    assert!(!gateway.offered().live);
    assert_eq!(here.authority.told().1.len(), 1);
    assert!(gateway.restores().await);
    assert_eq!(here.authority.told().1.len(), 2);
    here.authority.comes_back();
    assert!(!gateway.restores().await);
    assert_eq!(here.authority.told().1.len(), 3);
    assert!(!gateway.restores().await);
    assert_eq!(here.authority.told().1.len(), 3);
    assert_eq!(here.authority.told().0, [1]);
}

#[tokio::test]
async fn a_restart_goes_on_telling_the_withdrawal() {
    let here = Organization::in_an_enterprise().await;
    let before = here.starts();
    before.shares("r1", 1).await;
    here.authority.goes_away();
    before.unshares("r2", 1).await;
    let gateway = here.starts();
    assert!(gateway.restores().await);
    assert_eq!(here.authority.told().1.len(), 2);
    assert!(gateway.ledger.get(&kai()).is_none_or(|offer| !offer.live));
    here.authority.comes_back();
    assert!(!gateway.restores().await);
    assert!(!gateway.restores().await);
    assert_eq!(here.authority.told().1.len(), 3);
    assert_eq!(here.authority.told().0, [1]);
}

#[tokio::test]
async fn joining_again_offers_past_what_leaving_ended() {
    let here = Organization::in_an_enterprise().await;
    let gateway = here.starts();
    gateway.shares("r1", 1).await;
    assert!(!gateway.restores().await);
    assert_eq!(gateway.offered().revision, 1);
    here.hears(2, |parts| parts.orgs[0].state = OrgState::Left);
    assert!(!gateway.restores().await);
    assert_eq!(here.authority.told(), (vec![1], vec![]));
    here.hears(3, |_| {});
    assert!(!gateway.restores().await);
    assert!(gateway.offered().live);
    assert_eq!(gateway.offered().revision, 2);
    assert!(!gateway.restores().await);
    assert_eq!(here.authority.told(), (vec![1, 2], vec![]));
}

#[tokio::test]
async fn a_sibling_that_takes_nothing_in_cannot_be_shared_with() {
    let here = Organization::with_no_view().await;
    here.hears(1, |parts| {
        parts.orgs[1].effective_policy = OrgPolicy {
            sharing_in: Sharing::Off,
            ..OrgPolicy::OPEN
        };
    });
    let gateway = here.starts();
    let mut params = naming("r1", 1);
    params["access"] = "use".into();
    let by = owner(signed_in("owner", "o1"));
    let refused = ask::<SharesSet>(&gateway.sharing, &by, params).await;
    let gone = (
        nessa_gateway_frame::testing::Happened::Nothing,
        "share_subject_not_found",
        None,
    );
    assert_eq!(refused, Err(gone));
    assert_eq!(here.authority.told(), (vec![], vec![]));
}

#[tokio::test(start_paused = true)]
async fn the_gateway_follows_new_views_and_tries_again_by_itself() {
    let here = Organization::in_an_enterprise().await;
    here.authority.goes_away();
    let gateway = here.starts();
    gateway.shares("r1", 1).await;
    let shares = gateway.service.clone();
    let clock = Arc::new(At(NOW));
    let following = gateway.offers.clone();
    let following = following.restore_and_follow(shares, org("o1"), clock).await;
    let following = tokio::spawn(following);
    tokio::time::sleep(Duration::from_secs(1)).await;
    let unheard = here.authority.told().0.len();
    here.authority.comes_back();
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert_eq!(here.authority.told().0, vec![1; unheard + 1]);
    let settled = here.authority.told();
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(here.authority.told(), settled);
    here.hears(2, |parts| parts.orgs[0].state = OrgState::Left);
    tokio::time::sleep(Duration::from_secs(1)).await;
    here.hears(3, |_| {});
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(here.authority.told().0.last(), Some(&2));
    following.abort();
}

struct Alone;

impl GroupAdmin for Alone {
    fn owners<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a PrincipalId,
    ) -> PortFuture<'a, OwnerReach, AccessError> {
        let everyone = ReachedGroup {
            id: GroupId::new("everyone").unwrap(),
            name: GroupName::new("o1").unwrap(),
            depth: 0,
            people: Vec::new(),
        };
        let reach = OwnerReach {
            revision: 1,
            groups: vec![everyone],
        };
        Box::pin(async { Ok(reach) })
    }

    fn groups<'a>(&'a self, _: &'a OrganizationId) -> PortFuture<'a, GroupsView, GroupAdminError> {
        let view = GroupsView {
            revision: 1,
            groups: Vec::new(),
            members: Vec::new(),
        };
        Box::pin(async { Ok(view) })
    }

    fn change<'a>(
        &'a self,
        _: GroupChangeRequest,
        _: &'a OwnerWorkStores,
    ) -> PortFuture<'a, GroupChangeOutcome, GroupAdminError> {
        unreachable!("no groups are changed")
    }
}

async fn elsewhere(here: &Organization, query: Value) -> Value {
    let mut sharing = here.starts().sharing;
    sharing.groups = Arc::new(Alone);
    let by = owner(signed_in("owner", "o1"));
    let found = ask::<SharesGetCandidates>(&sharing, &by, query).await;
    let found = found.unwrap();
    assert_eq!(found["complete"], true, "{found}");
    found["elsewhere"].clone()
}

#[tokio::test]
async fn spec_xshare_006_a_sibling_s_people_and_teams_may_be_shared_with() {
    let here = Organization::with_no_view().await;
    assert_eq!(elsewhere(&here, json!({})).await, Value::Null);
    here.hears(1, |parts| {
        parts.teams = vec![world::team("o1", "Design"), world::team("o2", "Research")];
        parts.memberships.insert(Membership {
            person: person(5),
            organization: org("o2"),
        });
    });
    let kai = json!({ "id": person(KAI).as_str(), "name": "Kai" });
    let research = json!({ "id": "group-Research", "name": "Research" });
    let at_o2 = |people: &[&Value], teams: &[&Value]| {
        let organization = json!({ "organization": "o2", "name": "o2" });
        json!([{ "organization": organization, "people": people, "teams": teams }])
    };
    for (query, found) in [
        (json!({}), at_o2(&[&kai], &[&research])),
        (json!({ "query": "KA" }), at_o2(&[&kai], &[])),
        (json!({ "query": "search" }), at_o2(&[], &[&research])),
        (json!({ "query": "o2" }), at_o2(&[&kai], &[&research])),
        (json!({ "query": "ada" }), Value::Null),
    ] {
        assert_eq!(elsewhere(&here, query.clone()).await, found, "{query}");
    }
}

#[tokio::test]
async fn spec_xshare_006_who_cannot_be_shared_with_is_not_listed() {
    for changed in [
        |parts: &mut ViewParts| {
            parts.orgs[1].effective_policy.directory = Directory::Hidden;
        },
        |parts: &mut ViewParts| {
            parts.orgs[1].effective_policy.sharing_in = Sharing::Off;
        },
        |parts: &mut ViewParts| parts.policy.sharing_out = Sharing::Off,
        |parts: &mut ViewParts| parts.orgs[1].state = OrgState::Leaving,
        |parts: &mut ViewParts| parts.issued_at_ms = NOW - 60_001,
    ] {
        let here = Organization::with_no_view().await;
        here.hears(1, changed);
        assert_eq!(elsewhere(&here, json!({})).await, Value::Null);
    }
}
