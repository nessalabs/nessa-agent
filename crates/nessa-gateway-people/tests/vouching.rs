#[path = "support/asking.rs"]
mod asking;
#[path = "support/world.rs"]
mod world;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use asking::{ask, Happened, Said};
use nessa_auth::adapters::org_statement::open;
use nessa_auth::adapters::pairing::NativeIdentity;
use nessa_auth::application::org_publication::{
    LeaveOutcome, LeaveRequest, OrganizationRegistry, OrganizationSnapshot, RuleChangeError,
    RuleChangeRequest,
};
use nessa_auth::application::pairing::PrivateKeyMaterial;
use nessa_auth::application::ports::{AccessError, Clock, PortFuture};
use nessa_auth::application::session::{SessionEvent, SessionJournal, SessionRecord};
use nessa_auth::domain::org_statement::{StatementBody, MAX_SESSION_LIFE_MS};
use nessa_auth::domain::pairing::DeviceKey;
use nessa_auth::domain::{DirectoryListing, OrganizationId, OrganizationRule};
use nessa_enterprise::application::{VisitorDecision, VisitorPolicyEvaluator};
use nessa_enterprise::domain::{
    Revision, Sharing, ViewParts, VisitorAdmitFacts, VisitorCallFacts, VisitorShareGrantFacts,
    VisitorVouchFacts,
};
use nessa_enterprise::infrastructure::cedar::CedarVisitorPolicy;
use nessa_enterprise::link::application::EnterpriseLink;
use nessa_gateway_frame::testing::{owner, person as signed_in};
use nessa_gateway_frame::Caller;
use nessa_gateway_people::{SignerSeal, Voucher, VouchingArea};
use nessa_protocol::product::methods::VisitorStatement;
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
    let said = ask::<VisitorStatement>(&area, by, to(toward)).await;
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
    assert_eq!(record.method.as_deref(), Some("visitor.statement"));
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
    let said = ask::<VisitorStatement>(&area, &caller(), to("o2")).await;
    assert_eq!(said, nothing("not_active_member"));

    let world = World::holding(Some(view()));
    let reads = world.registry.reads.clone();
    let mut area = vouching(world, Arc::default());
    area.clock = Arc::new(LateOnceRead(reads));
    let said = ask::<VisitorStatement>(&area, &caller(), to("o2")).await;
    assert_eq!(said, nothing("view_too_old"));
}

#[tokio::test]
async fn a_vouch_that_cannot_be_written_down_is_not_given() {
    let journal = Arc::new(Journal {
        broken: true,
        ..Journal::default()
    });
    let area = vouching(World::holding(Some(view())), journal.clone());
    let said = ask::<VisitorStatement>(&area, &caller(), to("o2")).await;
    assert_eq!(said, nothing("temporarily_unavailable"));
    let said = ask::<VisitorStatement>(&area, &caller(), to("o3")).await;
    assert_eq!(said, nothing("target_not_joined"));
    assert_eq!(journal.kept.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_visit_that_is_not_named_well_is_refused_and_one_nobody_vouches_for_too() {
    let mut area = vouching(World::holding(Some(view())), Arc::default());
    let short = json!({ "toward": "o2", "windowKey": "07" });
    for params in [to(""), short] {
        let said = ask::<VisitorStatement>(&area, &caller(), params).await;
        assert_eq!(said, nothing("invalid_request"));
    }
    let mut unread = World::holding(Some(view()));
    unread.registry.held = Err(AccessError::Unavailable);
    let (said, journal) = vouch(unread, &caller(), "o2").await;
    assert_eq!(said, nothing("temporarily_unavailable"));
    assert!(journal.kept.lock().unwrap().is_empty());
    area.voucher = None;
    let said = ask::<VisitorStatement>(&area, &caller(), to("o2")).await;
    assert_eq!(said, nothing("temporarily_unavailable"));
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
        ("a_new_rule", "forbidden", "denied"),
        (
            "not_person_session",
            "not_person_session",
            "not_person_session",
        ),
    ] {
        let journal = Arc::new(Journal::default());
        let mut area = vouching(World::holding(Some(view())), journal.clone());
        area.voucher.as_mut().unwrap().policy = Arc::new(Refuses(rule));
        let said = ask::<VisitorStatement>(&area, &caller(), to("o2")).await;
        assert_eq!(said, nothing(told));
        let kept = journal.kept.lock().unwrap();
        assert_eq!(kept[0].event, SessionEvent::VouchRefused(written));
    }
}
