#[path = "support/world.rs"]
mod world;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use nessa_auth::{
    application::org_publication::LeaveOutcome, application::org_publication::LeaveRequest,
    application::org_publication::OrganizationRegistry,
    application::org_publication::OrganizationSnapshot,
    application::org_publication::RuleChangeError, application::org_publication::RuleChangeRequest,
};
use nessa_auth::{
    application::people_admin::PersonAdmin, application::people_admin::PersonAdminError,
    application::people_admin::PersonRenameRequest,
};
use nessa_auth::{
    application::ports::AccessError, application::ports::Clock, application::ports::PortFuture,
};
use nessa_auth::{
    application::session::SessionEvent, application::session::SessionJournal,
    application::session::SessionRecord,
};
use nessa_auth::{
    domain::org_statement::StatementBody, domain::org_statement::MAX_SESSION_LIFE_MS,
};
use nessa_auth::{
    domain::DirectoryListing, domain::OrganizationId, domain::OrganizationRule, domain::PersonName,
    domain::PrincipalId,
};
use nessa_auth_pairing::adapters::org_statement::open;
use nessa_auth_pairing::adapters::pairing::NativeIdentity;
use nessa_auth_pairing::application::pairing::PrivateKeyMaterial;
use nessa_auth_pairing::domain::pairing::DeviceKey;
use nessa_contract_people::methods::{VisitorsAttest, VisitorsListOffers};
use nessa_enterprise::application::{VisitorDecision, VisitorPolicyEvaluator};
use nessa_enterprise::domain::{
    Membership, OrgName, Revision, ShareSubject, Sharing, Standing, ViewOffer, ViewParts,
    ViewPerson, VisitorAdmitFacts, VisitorCallFacts, VisitorShareGrantFacts, VisitorVouchFacts,
};
use nessa_enterprise::infrastructure::cedar::CedarVisitorPolicy;
use nessa_enterprise::link::application::{EnterpriseLink, ViewCachePersonNames};
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::testing::{owner, person as signed_in};
use nessa_gateway_frame::Caller;
use nessa_gateway_people::{SignerSeal, Voucher, VouchingArea};
use nessa_types::http_origin::HttpOrigin;
use serde_json::{json, Value};
use world::{caller, org, person, team, At, World, NOW_MS};
use zeroize::Zeroizing;

const WINDOW: [u8; 32] = [7; 32];

#[derive(Default)]
struct Journal {
    broken: bool,
    kept: Mutex<Vec<SessionRecord>>,
}

impl SessionJournal for Journal {
    fn record(&self, record: SessionRecord) -> PortFuture<'_, ()> {
        Box::pin(async move {
            self.kept.lock().unwrap().push(record);
            match self.broken {
                true => Err(AccessError::Unavailable),
                false => Ok(()),
            }
        })
    }
}

fn view() -> ViewParts {
    let mut view = world::view(false, 2);
    view.orgs[1].origin = Some(HttpOrigin::parse("https://o2.example").unwrap());
    view
}

fn vouching(world: World, journal: Arc<Journal>) -> VouchingArea {
    let now = world.now_ms;
    let signer = NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([1; 32])));
    VouchingArea {
        voucher: Some(Voucher {
            linked: world.area().linked.unwrap(),
            policy: Arc::new(CedarVisitorPolicy::new().unwrap()),
            seal: Arc::new(SignerSeal(Arc::new(signer.unwrap()))),
            journal,
        }),
        clock: Arc::new(At(now)),
    }
}

struct Overtaken {
    registry: Arc<dyn OrganizationRegistry>,
    link: Arc<EnterpriseLink>,
}

impl OrganizationRegistry for Overtaken {
    fn snapshot<'a>(
        &'a self,
        organization: &'a OrganizationId,
    ) -> PortFuture<'a, OrganizationSnapshot> {
        Box::pin(async move {
            self.link.refresh().await;
            self.registry.snapshot(organization).await
        })
    }

    fn set_rule<'a>(&'a self, request: RuleChangeRequest) -> PortFuture<'a, u64, RuleChangeError> {
        self.registry.set_rule(request)
    }

    fn note_leave<'a>(&'a self, request: LeaveRequest) -> PortFuture<'a, u64, RuleChangeError> {
        self.registry.note_leave(request)
    }

    fn settle_leave<'a>(
        &'a self,
        organization: &'a OrganizationId,
        noted: u64,
        outcome: LeaveOutcome,
    ) -> PortFuture<'a, u64, RuleChangeError> {
        self.registry.settle_leave(organization, noted, outcome)
    }
}

struct LateOnceRead(Arc<AtomicU32>);

impl Clock for LateOnceRead {
    fn unix_milliseconds(&self) -> u64 {
        match self.0.load(Ordering::SeqCst) {
            0 => NOW_MS,
            _ => NOW_MS + 60_001,
        }
    }
}

fn to(organization: &str) -> Value {
    json!({ "toward": organization, "windowKey": DeviceKey::new(WINDOW).hex() })
}

async fn vouch(world: World, by: &Caller, toward: &str) -> (Result<Value, Said>, Arc<Journal>) {
    let journal = Arc::new(Journal::default());
    let area = vouching(world, journal.clone());
    let said = ask::<VisitorsAttest>(&area, by, to(toward)).await;
    (said, journal)
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

#[tokio::test]
async fn a_member_is_vouched_for_and_it_is_written_down() {
    let mut world = World::holding(Some(view()));
    let known = world.registry.held.as_mut().unwrap();
    let mut theirs = known.teams[0].clone();
    theirs.group = team("o1", "Writing").group;
    theirs.members = vec![caller().principal().clone()];
    known.teams.push(theirs);
    let (said, journal) = vouch(world, &caller(), "o2").await;
    let said = said.unwrap();
    let until = NOW_MS + MAX_SESSION_LIFE_MS;
    assert_eq!(said["untilMs"], until);
    assert_eq!(said["origin"], "https://o2.example");
    assert_eq!(said["serverNowMs"], NOW_MS);

    let sealed = open(said["statement"].as_str().unwrap()).unwrap();
    let statement = sealed.statement();
    assert_eq!(statement.organization(), &org("o1"));
    let StatementBody::VisitorSession {
        person: who,
        window_key,
        toward,
        enterprise,
        view_revision,
        registry_revision,
        groups,
    } = statement.body()
    else {
        panic!("not a visit: {:?}", statement.body());
    };
    assert_eq!(who.as_str(), person(5).as_str());
    assert_eq!((window_key.bytes(), toward), (&WINDOW, &org("o2")));
    assert_eq!(enterprise, "ent-e");
    assert_eq!((*view_revision, *registry_revision), (2, 4));
    assert_eq!(groups, &[team("o1", "Writing").group]);

    let kept = journal.kept.lock().unwrap();
    let [record] = kept.as_slice() else {
        panic!("one record, not {}", kept.len());
    };
    assert_eq!(record.event, SessionEvent::Vouched);
    assert_eq!(record.initiator.as_ref(), Some(caller().principal()));
    assert_eq!(record.principal.as_ref(), Some(caller().principal()));
    assert_eq!(record.organization, Some(org("o1")));
    assert_eq!(record.method.as_deref(), Some("visitors.attest"));
    let visit = record.visitor.as_ref().unwrap();
    assert_eq!((visit.subject.as_str(), visit.until_ms), ("org:o2", until));
    assert_eq!(
        (visit.statement_view_revision, visit.registry_revision),
        (2, 4)
    );
    assert_eq!(visit.rule, None);
}

#[tokio::test]
async fn a_refused_vouch_names_the_rule_and_is_written_down() {
    let mut late = World::holding(Some(view()));
    late.now_ms = NOW_MS + 60_001;
    let mut closed = World::holding(Some(view()));
    closed.registry.held.as_mut().unwrap().rule = Some(OrganizationRule {
        directory: DirectoryListing::Listed,
        sharing_out: true,
        sharing_in: false,
    });
    let mut shut = view();
    shut.policy.sharing_in = Sharing::Off;
    let stranger = owner(signed_in("stranger", "o1"));
    for (world, by, toward, rule) in [
        (World::holding(None), caller(), "o2", "view_too_old"),
        (late, caller(), "o2", "view_too_old"),
        (
            World::holding(Some(view())),
            caller(),
            "o3",
            "target_not_joined",
        ),
        (
            World::holding(Some(view())),
            caller(),
            "o1",
            "target_not_joined",
        ),
        (
            World::holding(Some(view())),
            stranger,
            "o2",
            "not_active_member",
        ),
        (closed, caller(), "o2", "sharing_in_off"),
        (World::holding(Some(shut)), caller(), "o2", "sharing_in_off"),
        (World::served(), caller(), "o2", "target_has_no_origin"),
    ] {
        let (said, journal) = vouch(world, &by, toward).await;
        assert_eq!(said, nothing(rule));
        let kept = journal.kept.lock().unwrap();
        let [record] = kept.as_slice() else {
            panic!("one record, not {}", kept.len());
        };
        assert_eq!(record.event, SessionEvent::VouchRefused(rule));
        assert_eq!(record.initiator.as_ref(), Some(by.principal()));
        let visit = record.visitor.as_ref().unwrap();
        assert_eq!((visit.rule, visit.until_ms), (Some(rule), 0));
        assert_eq!(visit.subject, format!("org:{toward}"));
    }
}

#[tokio::test]
async fn what_changed_while_the_registry_was_read_counts() {
    let mut suspended = view();
    suspended.revision = Revision::new(3).unwrap();
    let mut people = std::mem::take(&mut suspended.people);
    people.retain(|listed| listed.id() != &person(5));
    suspended.people = people;
    suspended
        .memberships
        .retain(|member| member.person != person(5));
    let mut world = World::holding(Some(view()));
    world.next = Some(suspended);
    let mut area = vouching(world, Arc::default());
    let voucher = area.voucher.as_mut().unwrap();
    let linked = Arc::get_mut(&mut voucher.linked).unwrap();
    linked.registry = Arc::new(Overtaken {
        registry: linked.registry.clone(),
        link: linked.link.clone(),
    });
    let said = ask::<VisitorsAttest>(&area, &caller(), to("o2")).await;
    assert_eq!(said, nothing("not_active_member"));

    let world = World::holding(Some(view()));
    let reads = world.registry.reads.clone();
    let mut area = vouching(world, Arc::default());
    area.clock = Arc::new(LateOnceRead(reads));
    let said = ask::<VisitorsAttest>(&area, &caller(), to("o2")).await;
    assert_eq!(said, nothing("view_too_old"));
}

#[tokio::test]
async fn a_vouch_that_cannot_be_written_down_is_not_given() {
    let journal = Arc::new(Journal {
        broken: true,
        ..Journal::default()
    });
    let area = vouching(World::holding(Some(view())), journal.clone());
    let said = ask::<VisitorsAttest>(&area, &caller(), to("o2")).await;
    assert_eq!(said, nothing("unavailable"));
    let said = ask::<VisitorsAttest>(&area, &caller(), to("o3")).await;
    assert_eq!(said, nothing("target_not_joined"));
    assert_eq!(journal.kept.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_visit_that_is_not_named_well_is_refused_and_one_nobody_vouches_for_too() {
    let mut area = vouching(World::holding(Some(view())), Arc::default());
    let short = json!({ "toward": "o2", "windowKey": "07" });
    for params in [to(""), short] {
        let said = ask::<VisitorsAttest>(&area, &caller(), params).await;
        assert_eq!(said, nothing("invalid_request"));
    }
    let mut unread = World::holding(Some(view()));
    unread.registry.held = Err(AccessError::Unavailable);
    let (said, journal) = vouch(unread, &caller(), "o2").await;
    assert_eq!(said, nothing("unavailable"));
    assert!(journal.kept.lock().unwrap().is_empty());
    area.voucher = None;
    let said = ask::<VisitorsAttest>(&area, &caller(), to("o2")).await;
    assert_eq!(said, nothing("unavailable"));
    let offered = ask::<VisitorsListOffers>(&area, &caller(), json!({})).await;
    let offered = offered.unwrap();
    assert_eq!(
        (&offered["items"], &offered["complete"]),
        (&json!([]), &json!(true))
    );
}

struct Refuses(&'static str);

impl VisitorPolicyEvaluator for Refuses {
    fn evaluate_vouch(&self, _: &VisitorVouchFacts) -> VisitorDecision {
        VisitorDecision::Deny(self.0.to_owned())
    }

    fn evaluate_admit(&self, _: &VisitorAdmitFacts) -> VisitorDecision {
        VisitorDecision::Allow
    }

    fn evaluate_refresh(&self, _: &VisitorAdmitFacts) -> VisitorDecision {
        VisitorDecision::Allow
    }

    fn evaluate_share_grant(&self, _: &VisitorShareGrantFacts) -> VisitorDecision {
        VisitorDecision::Allow
    }

    fn evaluate_call(&self, _: &VisitorCallFacts) -> VisitorDecision {
        VisitorDecision::Allow
    }
}

#[tokio::test]
async fn a_rule_without_a_code_of_its_own_only_says_no() {
    for (rule, told, written) in [
        ("a_new_rule", "not_allowed", "denied"),
        ("not_person_session", "not_a_person", "not_a_person"),
    ] {
        let journal = Arc::new(Journal::default());
        let mut area = vouching(World::holding(Some(view())), journal.clone());
        area.voucher.as_mut().unwrap().policy = Arc::new(Refuses(rule));
        let said = ask::<VisitorsAttest>(&area, &caller(), to("o2")).await;
        assert_eq!(said, nothing(told));
        let kept = journal.kept.lock().unwrap();
        assert_eq!(kept[0].event, SessionEvent::VouchRefused(written));
    }
}

struct NobodyElse;

impl PersonAdmin for NobodyElse {
    fn rename<'a>(&'a self, _: PersonRenameRequest) -> PortFuture<'a, u64, PersonAdminError> {
        Box::pin(async { Err(PersonAdminError::Unavailable) })
    }

    fn names<'a>(
        &'a self,
        _: &'a OrganizationId,
        _: &'a [PrincipalId],
    ) -> PortFuture<'a, BTreeMap<PrincipalId, PersonName>, PersonAdminError> {
        Box::pin(async { Ok(BTreeMap::new()) })
    }
}

#[tokio::test]
async fn spec_visit_015_a_visitor_is_named_as_the_enterprise_knows_them() {
    let mut view = view();
    view.memberships.insert(Membership {
        person: person(6),
        organization: org("o2"),
    });
    let linked = World::holding(Some(view)).area().linked.unwrap();
    let names = ViewCachePersonNames::new(linked, Arc::new(NobodyElse));
    let from = |organization: &str, seed| {
        let id = format!("org:{organization}/{}", person(seed).as_str());
        PrincipalId::new(id).unwrap()
    };
    let asked = [from("o2", 6), from("o2", 5), from("elsewhere", 6)];
    let named = names.names(&org("o1"), &asked).await.unwrap();
    let grace = PersonName::new("Grace").unwrap();
    assert_eq!(named, BTreeMap::from([(from("o2", 6), grace)]));
}

fn offered(from: &str, subject: ShareSubject, offer_revision: u64) -> ViewOffer {
    ViewOffer {
        resource_org: org(from),
        subject,
        offer_revision,
    }
}

async fn offers(world: World, by: &Caller) -> Result<Value, Said> {
    let area = vouching(world, Arc::default());
    ask::<VisitorsListOffers>(&area, by, json!({})).await
}

fn told(from: &str, kind: &str, id: &str, revision: u64) -> Value {
    json!({
        "organization": { "organization": from, "name": from },
        "subject": { "kind": kind, "id": id, "organizationId": "o1" },
        "offerRevision": revision,
    })
}

#[tokio::test]
async fn spec_visit_016_each_organization_that_shares_with_me_is_listed_once() {
    let mut view = view();
    let mut third = view.orgs[1].clone();
    third.organization = org("o3");
    third.name = OrgName::new("o3").unwrap();
    view.orgs.push(third);
    let mut quiet = view.orgs[0].clone();
    quiet.organization = org("o4");
    view.orgs.push(quiet);
    let design = ShareSubject::Team {
        organization: org("o1"),
        group: team("o1", "Design").group,
    };
    let me = || ShareSubject::Person(person(6));
    view.offers = BTreeSet::from([
        offered("o2", design.clone(), 9),
        offered("o2", me(), 3),
        offered("o3", design, 4),
        offered("o4", me(), 1),
        offered("gone", me(), 1),
        offered("o3", ShareSubject::Person(person(5)), 7),
    ]);
    let design = team("o1", "Design").group;
    for (seed, items) in [
        (
            6,
            json!([
                told("o2", "person", person(6).as_str(), 3),
                told("o3", "group", design.as_str(), 4)
            ]),
        ),
        (5, json!([told("o3", "person", person(5).as_str(), 7)])),
    ] {
        let by = owner(signed_in(person(seed).as_str(), "o1"));
        let said = offers(World::holding(Some(view.clone())), &by).await;
        let told = json!({ "items": items, "serverNowMs": NOW_MS, "complete": true });
        assert_eq!(said, Ok(told));
    }
}

#[tokio::test]
async fn spec_visit_016_a_new_offer_is_told_at_once() {
    let mut newer = view();
    newer.revision = Revision::new(3).unwrap();
    let me = ShareSubject::Person(person(5));
    newer.offers = BTreeSet::from([offered("o2", me, 1)]);
    let mut world = World::holding(Some(view()));
    world.next = Some(newer);
    let said = offers(world, &caller()).await.unwrap();
    let mine = told("o2", "person", person(5).as_str(), 1);
    assert_eq!(said["items"], json!([mine]));
}

#[tokio::test]
async fn spec_visit_016_offers_are_told_from_a_fresh_view_while_sharing_in_is_on() {
    let mut late = World::holding(Some(view()));
    late.now_ms = NOW_MS + 60_001;
    let mut shut = view();
    shut.policy.sharing_in = Sharing::Off;
    shut.offers = BTreeSet::from([offered("o2", ShareSubject::Person(person(5)), 1)]);
    for (world, rule) in [
        (World::holding(None), "view_too_old"),
        (late, "view_too_old"),
        (World::holding(Some(shut)), "sharing_in_off"),
    ] {
        assert_eq!(offers(world, &caller()).await, nothing(rule));
    }
}

#[tokio::test]
async fn spec_visit_016_only_what_the_caller_may_be_vouched_for_is_listed() {
    let mut shared = view();
    shared.offers = BTreeSet::from([offered("o2", ShareSubject::Person(person(5)), 1)]);
    let mut suspended = shared.clone();
    for held in &mut suspended.people {
        *held = ViewPerson::from_parts(
            held.id().clone(),
            held.bindings().cloned().collect(),
            None,
            PersonName::new("Suspended").unwrap(),
            Standing::Suspended,
            None,
            Revision::FIRST,
        );
    }
    let mut kept_in = shared.clone();
    kept_in.orgs[1].effective_policy.sharing_out = Sharing::Off;
    for (view, listed) in [(shared, 1), (suspended, 0), (kept_in, 0)] {
        let said = offers(World::holding(Some(view)), &caller()).await.unwrap();
        assert_eq!(said["items"].as_array().unwrap().len(), listed, "{said}");
    }
}
