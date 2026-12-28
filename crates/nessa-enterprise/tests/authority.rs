mod common;

use common::*;
use nessa_auth::domain::{OrganizationId, PersonName};
use nessa_data::{PostgresTarget, SqlStore};
use nessa_enterprise::application::{
    Authority, BindAnswer, EnterpriseFeed, EnterpriseIdSource, EnterpriseStore, StoreAnswer,
    StoreFacts, StoreRead, ViewAnswer,
};
use nessa_enterprise::domain::{
    Acceptance, Action, Actor, AdminSet, AuditCause, AuditEntry, AuditOutcome, Change, Directory,
    EnterpriseId, EnterpriseRecord, HeldMark, InviteId, JoiningPeople, Milliseconds, OrgName,
    OrgPolicy, OrgState, PersonId, Refusal, Revision, DEFAULT_MAX_AGE_MS, LEAVE_MARGIN_MS,
    MAX_REVISION,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use nessa_enterprise::infrastructure::sql::{SqlEnterpriseStore, SCHEMA};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::sync::Arc;

const PAST_DUE: u64 = DEFAULT_MAX_AGE_MS + LEAVE_MARGIN_MS + 64;

struct Counter(AtomicU8);

impl EnterpriseIdSource for Counter {
    fn person_id(&self) -> PersonId {
        person(100 + self.0.fetch_add(1, Ordering::SeqCst))
    }

    fn enterprise_id(&self) -> EnterpriseId {
        enterprise(&format!("solo-{}", self.0.fetch_add(1, Ordering::SeqCst)))
    }

    fn invite_id(&self) -> InviteId {
        invite(&format!("invite-{}", self.0.fetch_add(1, Ordering::SeqCst)))
    }
}

trait Stores: EnterpriseStore + EnterpriseFeed {}

impl<T: EnterpriseStore + EnterpriseFeed> Stores for T {}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Memory,
    Sqlite,
    Postgres,
}

enum Place {
    Memory,
    Sqlite(Arc<tempfile::TempDir>),
    Postgres(PostgresTarget),
}

static OPENED: AtomicUsize = AtomicUsize::new(0);

impl Place {
    fn new(kind: Kind) -> Option<Self> {
        match kind {
            Kind::Memory => Some(Self::Memory),
            Kind::Sqlite => Some(Self::Sqlite(Arc::new(tempfile::tempdir().unwrap()))),
            Kind::Postgres => {
                let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
                    eprintln!(
                        "NESSA_POSTGRES_URL is not set; the Postgres enterprise store did not run"
                    );
                    return None;
                };
                let database = nessa_postgres::BlockingDatabase::open(
                    &url,
                    nessa_postgres::PoolOptions::default(),
                )
                .unwrap();
                let n = OPENED.fetch_add(1, Ordering::SeqCst);
                Some(Self::Postgres(PostgresTarget {
                    database,
                    schema: format!("enterprise_test_{}_{n}", std::process::id()),
                }))
            }
        }
    }

    fn sql(&self, epoch: u64) -> SqlStore {
        let epoch = nessa_deployment_core::Epoch::new(epoch).unwrap();
        match self {
            Self::Memory => panic!("the memory store has no SQL"),
            Self::Sqlite(directory) => {
                let path = directory.path().join("enterprise").join("authority.sqlite");
                nessa_local_storage::create_directory(path.parent().unwrap()).unwrap();
                SqlStore::sqlite(&path, SCHEMA, epoch).unwrap()
            }
            Self::Postgres(target) => SqlStore::postgres(target, SCHEMA, epoch).unwrap(),
        }
    }

    fn open(&self, clock: &Arc<TestClock>) -> Arc<dyn Stores> {
        match self {
            Self::Memory => Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS, clock.clone())),
            Self::Sqlite(_) | Self::Postgres(_) => Arc::new(SqlEnterpriseStore::new(
                self.sql(1),
                DEFAULT_MAX_AGE_MS,
                clock.clone(),
            )),
        }
    }
}

#[derive(Clone)]
struct Probe(Arc<dyn Stores>);

impl Probe {
    async fn read(&self, enterprise: &EnterpriseId) -> Option<EnterpriseRecord> {
        self.0.read(enterprise).await.unwrap()
    }

    async fn holder_of(&self, organization: &OrganizationId) -> Option<EnterpriseId> {
        self.0.holder_of(organization).await.unwrap()
    }

    async fn audit(&self, enterprise: &EnterpriseId) -> Vec<AuditEntry> {
        self.0.audit(enterprise).await.unwrap()
    }

    async fn record_at(
        &self,
        enterprise: &EnterpriseId,
        revision: Revision,
    ) -> Option<EnterpriseRecord> {
        self.0.record_at(enterprise, revision).await.unwrap()
    }

    async fn view(
        &self,
        organization: &OrganizationId,
        after: Option<HeldMark>,
        now_ms: u64,
    ) -> ViewAnswer {
        self.0.view(organization, after, now_ms).await
    }

    async fn create(&self, record: EnterpriseRecord) {
        let revision = record.revision();
        assert_eq!(
            self.0.found(record, &Actor::Authority).await,
            StoreAnswer::Committed(revision)
        );
    }
}

struct World {
    place: Place,
    raw: Arc<dyn Stores>,
    store: Probe,
    authority: Timed,
    clock: Arc<TestClock>,
    e: EnterpriseId,
}

struct Timed {
    authority: Authority,
    clock: Arc<TestClock>,
}

impl Timed {
    fn ids(&self) -> &dyn EnterpriseIdSource {
        self.authority.ids()
    }

    async fn apply(
        &self,
        enterprise: &EnterpriseId,
        expected: Revision,
        actor: &Actor,
        change: &Change,
        now_ms: u64,
    ) -> StoreAnswer {
        self.clock.set(now_ms);
        self.authority
            .apply(enterprise, expected, actor, change)
            .await
    }

    async fn apply_current(
        &self,
        enterprise: &EnterpriseId,
        actor: &Actor,
        change: &Change,
        now_ms: u64,
    ) -> StoreAnswer {
        self.clock.set(now_ms);
        self.authority
            .apply_current(enterprise, actor, change)
            .await
    }

    async fn bind(
        &self,
        enterprise: &EnterpriseId,
        actor: &Actor,
        binding: nessa_enterprise::domain::Binding,
        email: Option<nessa_enterprise::domain::VerifiedEmail>,
        display_name: PersonName,
        now_ms: u64,
    ) -> Result<PersonId, BindAnswer> {
        self.clock.set(now_ms);
        self.authority
            .bind(enterprise, actor, binding, email, display_name)
            .await
            .map(|(person, _)| person)
    }
}

fn admin() -> Actor {
    Actor::Person(person(1))
}

fn authority_over(store: Arc<dyn Stores>, clock: &Arc<TestClock>, first: u8) -> Timed {
    Timed {
        authority: Authority::new(
            store,
            Arc::new(CedarEnterprisePolicy::new().unwrap()),
            Arc::new(Counter(AtomicU8::new(first))),
        ),
        clock: clock.clone(),
    }
}

async fn world_on(kind: Kind) -> Option<World> {
    let place = Place::new(kind)?;
    let clock = Arc::new(TestClock::default());
    let raw = place.open(&clock);
    let store = Probe(raw.clone());
    store.create(served("ent-e", person(1), "sub-1")).await;
    store.create(of_one("solo-o1", &org("o1"), 11)).await;
    store.create(of_one("solo-o2", &org("o2"), 12)).await;
    Some(World {
        place,
        authority: authority_over(raw.clone(), &clock, 0),
        clock,
        raw,
        store,
        e: enterprise("ent-e"),
    })
}

macro_rules! on_every_store {
    ($($case:ident),* $(,)?) => {
        mod memory {
            $(
                #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
                async fn $case() {
                    if let Some(world) = super::world_on(super::Kind::Memory).await {
                        super::$case(world).await;
                    }
                }
            )*
        }
        mod sqlite {
            $(
                #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
                async fn $case() {
                    if let Some(world) = super::world_on(super::Kind::Sqlite).await {
                        super::$case(world).await;
                    }
                }
            )*
        }
        mod postgres {
            $(
                #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
                async fn $case() {
                    if let Some(world) = super::world_on(super::Kind::Postgres).await {
                        super::$case(world).await;
                    }
                }
            )*
        }
    };
}

fn acceptance(invite: InviteId, organization: &OrganizationId, current: &str) -> Acceptance {
    Acceptance {
        invite,
        enterprise: enterprise("ent-e"),
        organization: organization.clone(),
        current_enterprise: enterprise(current),
        keys: keys(20),
        origin: None,
        people: JoiningPeople::default(),
    }
}

impl World {
    async fn invite(&self) -> InviteId {
        let id = self.authority.ids().invite_id();
        let change = Change::Invite {
            invite: id.clone(),
            organization_name: OrgName::new("Org").unwrap(),
            expires_at_ms: Milliseconds::new(1_000).unwrap(),
        };
        assert!(matches!(
            self.authority
                .apply_current(&self.e, &admin(), &change, 0)
                .await,
            StoreAnswer::Committed(_)
        ));
        id
    }

    async fn join(&self, organization: &OrganizationId, current: &str) -> StoreAnswer {
        let invite = self.invite().await;
        let change = Change::Join {
            acceptance: acceptance(invite, organization, current),
        };
        self.authority
            .apply_current(
                &self.e,
                &Actor::Organization(organization.clone()),
                &change,
                0,
            )
            .await
    }
}

async fn two_orgs_join_and_leave_their_enterprises_of_one(world: World) {
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        world.join(&org("o2"), "solo-o2").await,
        StoreAnswer::Committed(_)
    ));
    assert_eq!(
        world.store.holder_of(&org("o1")).await,
        Some(world.e.clone())
    );
    assert!(world.store.read(&enterprise("solo-o1")).await.is_none());
    let record = world.store.read(&world.e).await.unwrap();
    assert!(record.is_joined(&org("o1")) && record.is_joined(&org("o2")));
}

async fn an_acceptance_naming_an_old_enterprise_of_one_is_refused(world: World) {
    let answer = world.join(&org("o1"), "solo-stale").await;
    assert_eq!(answer, StoreAnswer::Refused(Refusal::AcceptanceStale));
}

async fn a_finished_leave_makes_a_new_enterprise_of_one(world: World) {
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    let leave = Change::Leave {
        organization: org("o1"),
    };
    assert!(matches!(
        world
            .authority
            .apply_current(&world.e, &Actor::Organization(org("o1")), &leave, 0)
            .await,
        StoreAnswer::Committed(_)
    ));
    let next = world.authority.ids().enterprise_id();
    let finish = Change::FinishLeave {
        organization: org("o1"),
        next_of_one: next.clone(),
    };
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &Actor::Organization(org("o1")), &finish, 0)
            .await,
        StoreAnswer::Refused(Refusal::NotPermitted)
    );
    let onto_another = Change::FinishLeave {
        organization: org("o1"),
        next_of_one: enterprise("solo-o2"),
    };
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &Actor::Authority, &onto_another, PAST_DUE)
            .await,
        StoreAnswer::Refused(Refusal::EnterpriseIdTaken)
    );
    assert!(matches!(
        world
            .authority
            .apply_current(&world.e, &Actor::Authority, &finish, PAST_DUE)
            .await,
        StoreAnswer::Committed(_)
    ));
    assert_eq!(world.store.holder_of(&org("o1")).await, Some(next.clone()));
    let alone = world.store.read(&next).await.unwrap();
    assert!(alone.is_of_one() && alone.is_joined(&org("o1")));
    assert_eq!(
        world
            .store
            .read(&world.e)
            .await
            .unwrap()
            .org_state(&org("o1")),
        Some(OrgState::Left)
    );
    assert_eq!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Refused(Refusal::AcceptanceStale)
    );
    assert!(matches!(
        world.join(&org("o1"), next.as_str()).await,
        StoreAnswer::Committed(_)
    ));
}

async fn a_join_is_refused_while_another_enterprise_holds_the_org(world: World) {
    world
        .store
        .create(served("ent-f", person(5), "sub-5"))
        .await;
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    let other = authority_over(world.raw.clone(), &world.clock, 50);
    let f = enterprise("ent-f");
    let id = invite("f-invite");
    let change = Change::Invite {
        invite: id.clone(),
        organization_name: OrgName::new("Org").unwrap(),
        expires_at_ms: Milliseconds::new(1_000).unwrap(),
    };
    assert!(matches!(
        other
            .apply_current(&f, &Actor::Person(person(5)), &change, 0)
            .await,
        StoreAnswer::Committed(_)
    ));
    let join = Change::Join {
        acceptance: Acceptance {
            enterprise: f.clone(),
            ..acceptance(id, &org("o1"), "solo-o1")
        },
    };
    assert_eq!(
        other
            .apply_current(&f, &Actor::Organization(org("o1")), &join, 0)
            .await,
        StoreAnswer::Refused(Refusal::OrganizationNotFree)
    );
}

async fn a_join_on_an_expired_invite_is_refused(world: World) {
    let id = world.invite().await;
    let change = Change::Join {
        acceptance: acceptance(id, &org("o1"), "solo-o1"),
    };
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &Actor::Organization(org("o1")), &change, 1_000)
            .await,
        StoreAnswer::Refused(Refusal::InviteExpired)
    );
}

async fn contract(world: World) {
    let change = Change::Invite {
        invite: invite("x"),
        organization_name: OrgName::new("Org").unwrap(),
        expires_at_ms: Milliseconds::new(1_000).unwrap(),
    };
    let stale = Revision::new(7).unwrap();
    assert_eq!(
        world
            .authority
            .apply(&world.e, stale, &admin(), &change, 0)
            .await,
        StoreAnswer::Conflict
    );
    assert_eq!(
        world
            .authority
            .apply(
                &world.e,
                Revision::FIRST,
                &Actor::Person(person(9)),
                &change,
                0
            )
            .await,
        StoreAnswer::Refused(Refusal::NotPermitted)
    );
    assert_eq!(
        world
            .authority
            .apply(&world.e, Revision::FIRST, &admin(), &change, 0)
            .await,
        StoreAnswer::Committed(Revision::new(2).unwrap())
    );
    assert_eq!(
        world
            .authority
            .apply(
                &enterprise("nowhere"),
                Revision::FIRST,
                &admin(),
                &change,
                0
            )
            .await,
        StoreAnswer::UnknownEnterprise
    );
}

async fn racing_changes(world: World) {
    let actor = admin();
    let change = |index: usize| Change::Invite {
        invite: invite(&format!("race-{index}")),
        organization_name: OrgName::new("Org").unwrap(),
        expires_at_ms: Milliseconds::new(1_000).unwrap(),
    };
    let (one, two, three, four) = (change(0), change(1), change(2), change(3));
    let race = |change| {
        world
            .authority
            .apply(&world.e, Revision::FIRST, &actor, change, 0)
    };
    let answers = tokio::join!(race(&one), race(&two), race(&three), race(&four));
    let answers = [answers.0, answers.1, answers.2, answers.3];
    let committed = answers
        .iter()
        .filter(|answer| matches!(answer, StoreAnswer::Committed(_)))
        .count();
    assert_eq!(committed, 1, "{answers:?}");
    assert!(answers
        .iter()
        .all(|answer| matches!(answer, StoreAnswer::Committed(_) | StoreAnswer::Conflict)));
    assert_eq!(
        world.store.read(&world.e).await.unwrap().revision().get(),
        2
    );
}

async fn bind_goes_through_a_joined_organization_and_gives_one_person(world: World) {
    let o1 = Actor::Organization(org("o1"));
    let o2 = Actor::Organization(org("o2"));
    let bind = |actor: &'static str| {
        let actor = if actor == "o1" { &o1 } else { &o2 };
        world
            .authority
            .bind(&world.e, actor, binding("sub-b"), None, named("B"), 0)
    };
    assert_eq!(
        bind("o1").await,
        Err(BindAnswer::Refused(Refusal::NotPermitted))
    );
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        world.join(&org("o2"), "solo-o2").await,
        StoreAnswer::Committed(_)
    ));
    let first = bind("o1").await.unwrap();
    let second = bind("o2").await.unwrap();
    assert_eq!(first, second);
}

async fn a_suspended_admin_manages_nothing_and_an_org_publishes_only_its_own(world: World) {
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        world.join(&org("o2"), "solo-o2").await,
        StoreAnswer::Committed(_)
    ));
    let publication = Published::new(1).build(&org("o1"), 20);
    let change = Change::Publish { publication };
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &Actor::Organization(org("o2")), &change, 0)
            .await,
        StoreAnswer::Refused(Refusal::NotPermitted)
    );
    assert!(matches!(
        world
            .authority
            .apply_current(&world.e, &Actor::Organization(org("o1")), &change, 0)
            .await,
        StoreAnswer::Committed(_)
    ));
    let second = world
        .authority
        .bind(
            &world.e,
            &Actor::Organization(org("o1")),
            binding("sub-2"),
            None,
            named("Two"),
            0,
        )
        .await
        .unwrap();
    let admins = Change::SetAdmins {
        admins: AdminSet::new([person(1), second.clone()].into()).unwrap(),
    };
    assert!(matches!(
        world
            .authority
            .apply_current(&world.e, &admin(), &admins, 0)
            .await,
        StoreAnswer::Committed(_)
    ));
    let suspend = Change::Suspend { person: person(1) };
    assert!(matches!(
        world
            .authority
            .apply_current(&world.e, &Actor::Person(second.clone()), &suspend, 0)
            .await,
        StoreAnswer::Committed(_)
    ));
    let rename = Change::Rename {
        person: second.clone(),
        display_name: named("Renamed"),
    };
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &admin(), &rename, 0)
            .await,
        StoreAnswer::Refused(Refusal::NotPermitted)
    );
    let last = Change::Suspend {
        person: second.clone(),
    };
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &Actor::Person(second), &last, 0)
            .await,
        StoreAnswer::Refused(Refusal::LastEnterpriseAdmin)
    );
}

async fn the_feed_answers_not_modified_only_for_a_recent_view_of_the_current_revision(
    world: World,
) {
    assert_eq!(
        world.store.view(&org("o9"), None, 0).await,
        ViewAnswer::NotHeld
    );
    let ViewAnswer::View(view) = world.store.view(&org("o1"), None, 5).await else {
        panic!("no view")
    };
    assert_eq!(*view.enterprise(), enterprise("solo-o1"));
    let held = HeldMark {
        enterprise: view.enterprise().clone(),
        revision: view.revision(),
        issued_at_ms: view.issued_at_ms(),
    };
    assert_eq!(
        world.store.view(&org("o1"), Some(held.clone()), 6).await,
        ViewAnswer::NotModified
    );
    let ViewAnswer::View(resigned) = world
        .store
        .view(&org("o1"), Some(held.clone()), 5 + DEFAULT_MAX_AGE_MS / 2)
        .await
    else {
        panic!("a quiet enterprise re-signs its view by half its maximum age")
    };
    assert_eq!(resigned.revision(), view.revision());
    assert_eq!(resigned.issued_at_ms(), 5 + DEFAULT_MAX_AGE_MS / 2);
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    let ViewAnswer::View(joined) = world.store.view(&org("o1"), Some(held.clone()), 7).await else {
        panic!("no view")
    };
    assert_eq!(*joined.enterprise(), world.e);
    assert_eq!(joined.issued_at_ms(), 7);
}

async fn every_commit_and_refusal_leaves_one_audit_entry_with_its_cause_and_actor(world: World) {
    let founded = world.store.audit(&world.e).await;
    assert_eq!(founded.len(), 1);
    assert_eq!(*founded[0].actor(), Actor::Authority);
    assert_eq!(founded[0].cause(), &AuditCause::Founding);
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    let joined = world.store.audit(&world.e).await;
    assert_eq!(joined.len(), 3);
    let AuditOutcome::Committed {
        revision: join_revision,
        retired: Some(retired),
        created: None,
    } = joined[2].outcome().clone()
    else {
        panic!("the join names the enterprise of one it retires")
    };
    assert_eq!(retired, enterprise("solo-o1"));
    let retired_log = world.store.audit(&retired).await;
    assert_eq!(retired_log.len(), 2);
    assert_eq!(
        retired_log[1].outcome(),
        &AuditOutcome::RetiredInto {
            enterprise: world.e.clone(),
            revision: join_revision,
        }
    );
    assert_eq!(retired_log[1].cause(), joined[2].cause());

    let before = world.store.read(&world.e).await.unwrap().revision();
    let change = Change::Suspend { person: person(1) };
    let outsider = Actor::Person(person(9));
    assert_eq!(
        world
            .authority
            .apply(&world.e, before, &outsider, &change, 7)
            .await,
        StoreAnswer::Refused(Refusal::NotPermitted)
    );
    let refused = world.store.audit(&world.e).await;
    assert_eq!(refused.len(), 4);
    let entry = &refused[3];
    assert_eq!(*entry.actor(), outsider);
    assert_eq!(entry.at_ms(), 7);
    assert_eq!(
        entry.outcome(),
        &AuditOutcome::Refused(Refusal::NotPermitted)
    );
    let AuditCause::Request {
        enterprise: asked_of,
        before: checked,
        change: asked,
        permission,
    } = entry.cause()
    else {
        panic!("a refusal names its request")
    };
    assert_eq!(*asked_of, world.e);
    assert_eq!(*checked, before);
    assert_eq!(**asked, change);
    assert!(!permission.allowed);

    assert_eq!(
        world
            .authority
            .apply(&world.e, before, &admin(), &change, 8)
            .await,
        StoreAnswer::Refused(Refusal::LastEnterpriseAdmin)
    );
    let allowed_but_refused = world.store.audit(&world.e).await;
    assert_eq!(allowed_but_refused.len(), 5);
    assert_eq!(
        allowed_but_refused[4].outcome(),
        &AuditOutcome::Refused(Refusal::LastEnterpriseAdmin)
    );
    assert!(matches!(
        allowed_but_refused[4].cause(),
        AuditCause::Request { permission, .. } if permission.allowed
    ));

    let policy = Change::SetPolicy {
        policy: world.store.read(&world.e).await.unwrap().default_policy(),
    };
    assert_eq!(
        world
            .authority
            .apply(&world.e, before, &admin(), &policy, 8)
            .await,
        StoreAnswer::Unchanged
    );
    assert_eq!(
        world
            .authority
            .apply(&world.e, Revision::new(1).unwrap(), &admin(), &change, 9)
            .await,
        StoreAnswer::Conflict
    );
    assert_eq!(world.store.audit(&world.e).await.len(), 5);

    let leave = Change::Leave {
        organization: org("o1"),
    };
    assert!(matches!(
        world
            .authority
            .apply_current(&world.e, &Actor::Organization(org("o1")), &leave, 10)
            .await,
        StoreAnswer::Committed(_)
    ));
    let onto_retired = Change::FinishLeave {
        organization: org("o1"),
        next_of_one: retired.clone(),
    };
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &Actor::Authority, &onto_retired, 11 + PAST_DUE)
            .await,
        StoreAnswer::Refused(Refusal::EnterpriseIdTaken)
    );
    let taken = world.store.audit(&world.e).await;
    assert_eq!(
        taken.last().unwrap().outcome(),
        &AuditOutcome::Refused(Refusal::EnterpriseIdTaken)
    );
    assert_eq!(world.store.audit(&retired).await.len(), 2);

    let next = enterprise("solo-next");
    let finish = Change::FinishLeave {
        organization: org("o1"),
        next_of_one: next.clone(),
    };
    let StoreAnswer::Committed(finished_at) = world
        .authority
        .apply_current(&world.e, &Actor::Authority, &finish, 12 + PAST_DUE)
        .await
    else {
        panic!("the leave finishes")
    };
    let finished = world.store.audit(&world.e).await;
    assert_eq!(
        finished.last().unwrap().outcome(),
        &AuditOutcome::Committed {
            revision: finished_at,
            retired: None,
            created: Some(next.clone()),
        }
    );
    let created_log = world.store.audit(&next).await;
    assert_eq!(created_log.len(), 1);
    assert_eq!(
        created_log[0].outcome(),
        &AuditOutcome::SplitFrom {
            enterprise: world.e.clone(),
            revision: world.store.read(&next).await.unwrap().revision(),
        }
    );
    assert_eq!(created_log[0].cause(), finished.last().unwrap().cause());
    assert_eq!(*created_log[0].actor(), Actor::Authority);
}

struct WithoutAudit(Arc<dyn Stores>);

#[async_trait::async_trait]
impl EnterpriseStore for WithoutAudit {
    async fn found(&self, _record: EnterpriseRecord, _actor: &Actor) -> StoreAnswer {
        StoreAnswer::Unavailable
    }

    async fn read(&self, enterprise: &EnterpriseId) -> StoreRead<Option<EnterpriseRecord>> {
        self.0.read(enterprise).await
    }

    async fn holder_of(&self, organization: &OrganizationId) -> StoreRead<Option<EnterpriseId>> {
        self.0.holder_of(organization).await
    }

    async fn apply(
        &self,
        _enterprise: &EnterpriseId,
        _expected: Revision,
        _change: &Change,
        _facts: StoreFacts<'_>,
    ) -> StoreAnswer {
        StoreAnswer::Unavailable
    }

    async fn audit(&self, enterprise: &EnterpriseId) -> StoreRead<Vec<AuditEntry>> {
        self.0.audit(enterprise).await
    }

    async fn record_at(
        &self,
        enterprise: &EnterpriseId,
        revision: Revision,
    ) -> StoreRead<Option<EnterpriseRecord>> {
        self.0.record_at(enterprise, revision).await
    }

    async fn leaving(&self) -> StoreRead<Vec<(EnterpriseId, OrganizationId, Milliseconds)>> {
        self.0.leaving().await
    }
}

async fn a_store_that_cannot_write_its_audit_reports_unavailable_and_nothing_commits(w: World) {
    let authority = Authority::new(
        Arc::new(WithoutAudit(w.raw.clone())),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(0))),
    );
    let before = w.store.read(&w.e).await.unwrap();
    let logged = w.store.audit(&w.e).await.len();
    let change = Change::SetPolicy {
        policy: OrgPolicy {
            directory: Directory::Hidden,
            ..OrgPolicy::OPEN
        },
    };
    assert_eq!(
        authority.apply_current(&w.e, &admin(), &change).await,
        StoreAnswer::Unavailable
    );
    assert_eq!(
        authority
            .bind(&w.e, &admin(), binding("sub-9"), None, named("P"))
            .await,
        Err(BindAnswer::Unavailable)
    );
    assert_eq!(w.store.read(&w.e).await.unwrap(), before);
    assert_eq!(w.store.audit(&w.e).await.len(), logged);
}

async fn every_audited_commit_names_a_before_revision_the_store_still_holds(w: World) {
    let old = w.store.read(&w.e).await.unwrap().default_policy();
    let new = OrgPolicy {
        directory: match old.directory {
            Directory::Listed => Directory::Hidden,
            Directory::Hidden => Directory::Listed,
        },
        ..old
    };
    let StoreAnswer::Committed(after) = w
        .authority
        .apply_current(&w.e, &admin(), &Change::SetPolicy { policy: new }, 5)
        .await
    else {
        panic!("the policy change commits");
    };
    let entry = w.store.audit(&w.e).await.pop().unwrap();
    let AuditCause::Request { before, .. } = entry.cause() else {
        panic!("a request is audited");
    };
    assert_eq!(
        w.store
            .record_at(&w.e, *before)
            .await
            .unwrap()
            .default_policy(),
        old
    );
    assert_eq!(
        w.store
            .record_at(&w.e, after)
            .await
            .unwrap()
            .default_policy(),
        new
    );
}

on_every_store!(
    two_orgs_join_and_leave_their_enterprises_of_one,
    an_acceptance_naming_an_old_enterprise_of_one_is_refused,
    a_finished_leave_makes_a_new_enterprise_of_one,
    a_join_is_refused_while_another_enterprise_holds_the_org,
    a_join_on_an_expired_invite_is_refused,
    bind_goes_through_a_joined_organization_and_gives_one_person,
    a_suspended_admin_manages_nothing_and_an_org_publishes_only_its_own,
    the_feed_answers_not_modified_only_for_a_recent_view_of_the_current_revision,
    every_commit_and_refusal_leaves_one_audit_entry_with_its_cause_and_actor,
    a_store_that_cannot_write_its_audit_reports_unavailable_and_nothing_commits,
    every_audited_commit_names_a_before_revision_the_store_still_holds,
);

async fn leave_due(world: &World) -> u64 {
    world
        .store
        .read(&world.e)
        .await
        .unwrap()
        .org(&org("o1"))
        .and_then(|row| row.leave_due_at_ms())
        .unwrap()
        .get()
}

async fn joined_then_leaving(world: &World, leave: &Change, at: u64) -> Revision {
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    let StoreAnswer::Committed(revision) = world
        .authority
        .apply_current(&world.e, &Actor::Organization(org("o1")), leave, at)
        .await
    else {
        panic!("the leave commits")
    };
    revision
}

async fn a_second_leave_while_leaving_changes_nothing(world: World, second: Change) {
    let leave = Change::Leave {
        organization: org("o1"),
    };
    let revision = joined_then_leaving(&world, &leave, 10).await;
    let due = leave_due(&world).await;
    assert_eq!(due, 10 + DEFAULT_MAX_AGE_MS + LEAVE_MARGIN_MS);
    let actor = match second {
        Change::RemoveOrg { .. } => admin(),
        _ => Actor::Organization(org("o1")),
    };
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &actor, &second, 500)
            .await,
        StoreAnswer::Unchanged
    );
    let record = world.store.read(&world.e).await.unwrap();
    assert_eq!(record.revision(), revision);
    assert_eq!(leave_due(&world).await, due);
}

async fn repeat_leave_unchanged(world: World) {
    a_second_leave_while_leaving_changes_nothing(
        world,
        Change::Leave {
            organization: org("o1"),
        },
    )
    .await;
}

async fn remove_while_leaving_unchanged(world: World) {
    a_second_leave_while_leaving_changes_nothing(
        world,
        Change::RemoveOrg {
            organization: org("o1"),
        },
    )
    .await;
}

fn finish(next: &str) -> Change {
    Change::FinishLeave {
        organization: org("o1"),
        next_of_one: enterprise(next),
    }
}

async fn finish_before_due_refused(world: World) {
    let leave = Change::Leave {
        organization: org("o1"),
    };
    joined_then_leaving(&world, &leave, 10).await;
    let due = leave_due(&world).await;
    for at in [10, due - 1, due] {
        assert_eq!(
            world
                .authority
                .apply_current(&world.e, &Actor::Authority, &finish("solo-next"), at)
                .await,
            StoreAnswer::Refused(Refusal::LeaveNotDue),
            "at {at}, due {due}"
        );
    }
    let record = world.store.read(&world.e).await.unwrap();
    assert_eq!(record.org_state(&org("o1")), Some(OrgState::Leaving));
}

async fn finish_past_due_commits(world: World) {
    let leave = Change::RemoveOrg {
        organization: org("o1"),
    };
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    assert!(matches!(
        world
            .authority
            .apply_current(&world.e, &admin(), &leave, 10)
            .await,
        StoreAnswer::Committed(_)
    ));
    let due = leave_due(&world).await;
    assert!(matches!(
        world
            .authority
            .apply_current(&world.e, &Actor::Authority, &finish("solo-next"), due + 1)
            .await,
        StoreAnswer::Committed(_)
    ));
    let record = world.store.read(&world.e).await.unwrap();
    assert_eq!(record.org_state(&org("o1")), Some(OrgState::Left));
    assert_eq!(record.org(&org("o1")).unwrap().leave_due_at_ms(), None);
}

async fn due_kept_when_max_age_changes(world: World) {
    let leave = Change::Leave {
        organization: org("o1"),
    };
    joined_then_leaving(&world, &leave, 10).await;
    let due = leave_due(&world).await;
    let shorter = authority_over(
        Arc::new(SqlEnterpriseStore::new(
            world.place.sql(1),
            1_000,
            world.clock.clone(),
        )),
        &world.clock,
        60,
    );
    assert_eq!(
        shorter
            .apply_current(
                &world.e,
                &Actor::Authority,
                &finish("solo-next"),
                10 + 1_000 + LEAVE_MARGIN_MS + 1
            )
            .await,
        StoreAnswer::Refused(Refusal::LeaveNotDue),
        "the due time stamped at the leave holds under a smaller maximum age"
    );
    assert!(matches!(
        shorter
            .apply_current(&world.e, &Actor::Authority, &finish("solo-next"), due + 1)
            .await,
        StoreAnswer::Committed(_)
    ));
}

struct Delayed {
    inner: Arc<dyn Stores>,
    clock: Arc<TestClock>,
    committed_at: u64,
}

#[async_trait::async_trait]
impl EnterpriseStore for Delayed {
    async fn found(&self, record: EnterpriseRecord, actor: &Actor) -> StoreAnswer {
        self.inner.found(record, actor).await
    }

    async fn read(&self, enterprise: &EnterpriseId) -> StoreRead<Option<EnterpriseRecord>> {
        self.inner.read(enterprise).await
    }

    async fn holder_of(&self, organization: &OrganizationId) -> StoreRead<Option<EnterpriseId>> {
        self.inner.holder_of(organization).await
    }

    async fn apply(
        &self,
        enterprise: &EnterpriseId,
        expected: Revision,
        change: &Change,
        facts: StoreFacts<'_>,
    ) -> StoreAnswer {
        self.clock.set(self.committed_at);
        self.inner.apply(enterprise, expected, change, facts).await
    }

    async fn audit(&self, enterprise: &EnterpriseId) -> StoreRead<Vec<AuditEntry>> {
        self.inner.audit(enterprise).await
    }

    async fn record_at(
        &self,
        enterprise: &EnterpriseId,
        revision: Revision,
    ) -> StoreRead<Option<EnterpriseRecord>> {
        self.inner.record_at(enterprise, revision).await
    }

    async fn leaving(&self) -> StoreRead<Vec<(EnterpriseId, OrganizationId, Milliseconds)>> {
        self.inner.leaving().await
    }
}

async fn due_counts_from_the_commit(world: World) {
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    let committed_at = 120_000;
    let delayed = Authority::new(
        Arc::new(Delayed {
            inner: world.raw.clone(),
            clock: world.clock.clone(),
            committed_at,
        }),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(40))),
    );
    world.clock.set(10);
    let leave = Change::Leave {
        organization: org("o1"),
    };
    assert!(matches!(
        delayed
            .apply_current(&world.e, &Actor::Organization(org("o1")), &leave)
            .await,
        StoreAnswer::Committed(_)
    ));
    assert_eq!(
        leave_due(&world).await,
        committed_at + DEFAULT_MAX_AGE_MS + LEAVE_MARGIN_MS,
        "a leave asked at 10 and committed at {committed_at} counts from the commit"
    );
}

struct HeldRow {
    release: std::sync::mpsc::Sender<()>,
    holder: std::thread::JoinHandle<()>,
}

impl HeldRow {
    fn take(world: &World, shared: bool) -> Self {
        let statement = match (shared, &world.place) {
            (true, Place::Postgres(_)) => {
                "SELECT writes FROM enterprise_writes WHERE singleton = 1 FOR SHARE"
            }
            _ => "UPDATE enterprise_writes SET writes = writes + 1 WHERE singleton = 1",
        };
        let (release, hold) = std::sync::mpsc::channel::<()>();
        let (taken, take) = std::sync::mpsc::channel::<()>();
        let sql = world.place.sql(1);
        let holder = std::thread::spawn(move || {
            sql.read(|tx| {
                tx.query(statement, nessa_data::params![]).map(|_| ())?;
                taken.send(()).unwrap();
                hold.recv().unwrap();
                Ok::<_, nessa_data::SqlError>(())
            })
            .unwrap();
        });
        take.recv().unwrap();
        Self { release, holder }
    }

    fn release(self) {
        self.release.send(()).unwrap();
        self.holder.join().unwrap();
    }
}

async fn view_waits_for_the_write_row(world: World) {
    let held = HeldRow::take(&world, false);
    let store = world.store.clone();
    let view = tokio::spawn(async move { store.view(&org("o1"), None, 9).await });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(
        !view.is_finished(),
        "a view read waits while a write holds the write row"
    );
    held.release();
    assert!(matches!(view.await.unwrap(), ViewAnswer::View(_)));
}

async fn a_leave_queued_behind(world: World, shared: bool) {
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    let leave = Change::Leave {
        organization: org("o1"),
    };
    let held = HeldRow::take(&world, shared);
    let released_at = 120_000;
    let leaver = Actor::Organization(org("o1"));
    let asked = world.authority.apply_current(&world.e, &leaver, &leave, 10);
    let release = async {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        world.clock.set(released_at);
        tokio::task::block_in_place(|| held.release());
    };
    let (answer, ()) = tokio::join!(asked, release);
    assert!(matches!(answer, StoreAnswer::Committed(_)));
    assert_eq!(
        leave_due(&world).await,
        released_at + DEFAULT_MAX_AGE_MS + LEAVE_MARGIN_MS,
        "the due time counts from a reading taken once the row is free"
    );
}

async fn due_read_once_the_row_is_held(world: World) {
    a_leave_queued_behind(world, false).await;
}

async fn leave_waits_for_a_view_holding_the_row(world: World) {
    a_leave_queued_behind(world, true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_repeat_leave_unchanged_memory() {
    on(Kind::Memory, |world| {
        Box::pin(repeat_leave_unchanged(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_repeat_leave_unchanged_sqlite() {
    on(Kind::Sqlite, |world| {
        Box::pin(repeat_leave_unchanged(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_repeat_leave_unchanged_postgres() {
    on(Kind::Postgres, |world| {
        Box::pin(repeat_leave_unchanged(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_remove_while_leaving_unchanged_memory() {
    on(Kind::Memory, |world| {
        Box::pin(remove_while_leaving_unchanged(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_remove_while_leaving_unchanged_sqlite() {
    on(Kind::Sqlite, |world| {
        Box::pin(remove_while_leaving_unchanged(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_remove_while_leaving_unchanged_postgres() {
    on(Kind::Postgres, |world| {
        Box::pin(remove_while_leaving_unchanged(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_finish_before_due_refused_memory() {
    on(Kind::Memory, |world| {
        Box::pin(finish_before_due_refused(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_finish_before_due_refused_sqlite() {
    on(Kind::Sqlite, |world| {
        Box::pin(finish_before_due_refused(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_finish_before_due_refused_postgres() {
    on(Kind::Postgres, |world| {
        Box::pin(finish_before_due_refused(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_finish_past_due_commits_memory() {
    on(Kind::Memory, |world| {
        Box::pin(finish_past_due_commits(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_finish_past_due_commits_sqlite() {
    on(Kind::Sqlite, |world| {
        Box::pin(finish_past_due_commits(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_finish_past_due_commits_postgres() {
    on(Kind::Postgres, |world| {
        Box::pin(finish_past_due_commits(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_due_kept_when_max_age_changes_sqlite() {
    on(Kind::Sqlite, |world| {
        Box::pin(due_kept_when_max_age_changes(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_due_kept_when_max_age_changes_postgres() {
    on(Kind::Postgres, |world| {
        Box::pin(due_kept_when_max_age_changes(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_due_counts_from_the_commit_memory() {
    on(Kind::Memory, |world| {
        Box::pin(due_counts_from_the_commit(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_due_counts_from_the_commit_sqlite() {
    on(Kind::Sqlite, |world| {
        Box::pin(due_counts_from_the_commit(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_due_counts_from_the_commit_postgres() {
    on(Kind::Postgres, |world| {
        Box::pin(due_counts_from_the_commit(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_view_waits_for_the_write_row_sqlite() {
    on(Kind::Sqlite, |world| {
        Box::pin(view_waits_for_the_write_row(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_view_waits_for_the_write_row_postgres() {
    on(Kind::Postgres, |world| {
        Box::pin(view_waits_for_the_write_row(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_due_read_once_the_row_is_held_sqlite() {
    on(Kind::Sqlite, |world| {
        Box::pin(due_read_once_the_row_is_held(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_due_read_once_the_row_is_held_postgres() {
    on(Kind::Postgres, |world| {
        Box::pin(due_read_once_the_row_is_held(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_leave_waits_for_a_view_holding_the_row_sqlite() {
    on(Kind::Sqlite, |world| {
        Box::pin(leave_waits_for_a_view_holding_the_row(world))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_leave_waits_for_a_view_holding_the_row_postgres() {
    on(Kind::Postgres, |world| {
        Box::pin(leave_waits_for_a_view_holding_the_row(world))
    })
    .await;
}

async fn leave_at_the_last_instant(world: World) {
    let last = (1u64 << 53) - 1;
    let leave = Change::Leave {
        organization: org("o1"),
    };
    let o1 = Actor::Organization(org("o1"));
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &o1, &leave, last)
            .await,
        StoreAnswer::Refused(Refusal::NotJoined),
        "an organization that is not joined is told so before any due time is worked out"
    );
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &o1, &leave, last)
            .await,
        StoreAnswer::Refused(Refusal::RevisionExhausted)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_020_leave_at_the_last_instant_memory() {
    on(Kind::Memory, |world| {
        Box::pin(leave_at_the_last_instant(world))
    })
    .await;
}

async fn on(
    kind: Kind,
    case: fn(World) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>>,
) {
    if let Some(world) = world_on(kind).await {
        case(world).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_007_contract_memory() {
    on(Kind::Memory, |world| Box::pin(contract(world))).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_007_contract_sqlite() {
    on(Kind::Sqlite, |world| Box::pin(contract(world))).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_007_contract_postgres() {
    on(Kind::Postgres, |world| Box::pin(contract(world))).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_007_racing_changes_memory() {
    on(Kind::Memory, |world| Box::pin(racing_changes(world))).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_007_racing_changes_sqlite() {
    on(Kind::Sqlite, |world| Box::pin(racing_changes(world))).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_007_racing_changes_postgres() {
    on(Kind::Postgres, |world| Box::pin(racing_changes(world))).await;
}

macro_rules! on_sql_stores {
    ($($case:ident),* $(,)?) => {
        mod sql_sqlite {
            $(
                #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
                async fn $case() {
                    if let Some(world) = super::world_on(super::Kind::Sqlite).await {
                        super::$case(world).await;
                    }
                }
            )*
        }
        mod sql_postgres {
            $(
                #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
                async fn $case() {
                    if let Some(world) = super::world_on(super::Kind::Postgres).await {
                        super::$case(world).await;
                    }
                }
            )*
        }
    };
}

fn hide() -> Change {
    Change::SetPolicy {
        policy: OrgPolicy {
            directory: Directory::Hidden,
            ..OrgPolicy::OPEN
        },
    }
}

async fn a_deposed_replica_commits_nothing_and_answers_unavailable(world: World) {
    let before = world.store.read(&world.e).await.unwrap();
    let logged = world.store.audit(&world.e).await.len();
    let newer =
        SqlEnterpriseStore::new(world.place.sql(2), DEFAULT_MAX_AGE_MS, world.clock.clone());
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &admin(), &hide(), 5)
            .await,
        StoreAnswer::Unavailable
    );
    assert_eq!(
        world
            .raw
            .found(served("ent-late", person(7), "sub-7"), &Actor::Authority)
            .await,
        StoreAnswer::Unavailable
    );
    assert_eq!(world.store.read(&world.e).await.unwrap(), before);
    assert_eq!(world.store.audit(&world.e).await.len(), logged);
    let leader = authority_over(Arc::new(newer), &world.clock, 60);
    assert!(matches!(
        leader.apply_current(&world.e, &admin(), &hide(), 6).await,
        StoreAnswer::Committed(_)
    ));
}

async fn a_failed_audit_write_rolls_the_whole_change_back(world: World) {
    let refuse = match world.place {
        Place::Sqlite(_) => {
            "CREATE TRIGGER refuse_audit BEFORE INSERT ON enterprise_audit \
             BEGIN SELECT RAISE(ABORT, 'audit refused'); END;"
        }
        Place::Postgres(_) => {
            "CREATE FUNCTION refuse_audit() RETURNS trigger AS $$ \
             BEGIN RAISE EXCEPTION 'audit refused'; END $$ LANGUAGE plpgsql; \
             CREATE TRIGGER refuse_audit BEFORE INSERT ON enterprise_audit \
             FOR EACH ROW EXECUTE FUNCTION refuse_audit();"
        }
        Place::Memory => unreachable!(),
    };
    world
        .place
        .sql(1)
        .write(|tx| tx.execute_batch(refuse))
        .unwrap();
    let before = world.store.read(&world.e).await.unwrap();
    assert_eq!(
        world
            .authority
            .apply_current(&world.e, &admin(), &hide(), 5)
            .await,
        StoreAnswer::Unavailable
    );
    assert_eq!(
        world
            .raw
            .found(served("ent-g", person(8), "sub-8"), &Actor::Authority)
            .await,
        StoreAnswer::Unavailable
    );
    assert_eq!(world.store.read(&world.e).await.unwrap(), before);
    assert_eq!(
        world
            .store
            .record_at(&world.e, before.revision().next().unwrap())
            .await,
        None
    );
    assert_eq!(world.store.read(&enterprise("ent-g")).await, None);
    let retry =
        SqlEnterpriseStore::new(world.place.sql(1), DEFAULT_MAX_AGE_MS, world.clock.clone());
    assert_eq!(
        retry
            .found(served("ent-g", person(8), "sub-8"), &Actor::Authority)
            .await,
        StoreAnswer::Unavailable
    );
}

async fn an_audit_entry_that_would_not_read_back_is_never_written(world: World) {
    let before = world.store.read(&world.e).await.unwrap();
    let logged = world.store.audit(&world.e).await;
    assert_eq!(
        world
            .authority
            .apply_current(
                &world.e,
                &Actor::Person(person(9)),
                &hide(),
                MAX_REVISION + 1
            )
            .await,
        StoreAnswer::Unavailable
    );
    assert_eq!(world.store.read(&world.e).await.unwrap(), before);
    assert_eq!(world.store.audit(&world.e).await, logged);
    assert!(matches!(
        world
            .authority
            .apply_current(&world.e, &Actor::Person(person(9)), &hide(), 7)
            .await,
        StoreAnswer::Refused(Refusal::NotPermitted)
    ));
    assert_eq!(world.store.audit(&world.e).await.len(), logged.len() + 1);
}

async fn records_versions_and_audit_survive_a_restart(world: World) {
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    let reopened = Probe(world.place.open(&world.clock));
    for id in [&world.e, &enterprise("solo-o1"), &enterprise("solo-o2")] {
        assert_eq!(reopened.read(id).await, world.store.read(id).await);
        assert_eq!(reopened.audit(id).await, world.store.audit(id).await);
    }
    assert_eq!(
        reopened
            .record_at(&enterprise("solo-o1"), Revision::FIRST)
            .await,
        Some(of_one("solo-o1", &org("o1"), 11))
    );
    assert_eq!(reopened.holder_of(&org("o1")).await, Some(world.e.clone()));
    assert_eq!(
        reopened.view(&org("o1"), None, 9).await,
        world.store.view(&org("o1"), None, 9).await
    );
}

async fn racing_join_and_bind_lose_nobody(world: World) -> bool {
    let invite = world.invite().await;
    let join = Change::Join {
        acceptance: acceptance(invite, &org("o1"), "solo-o1"),
    };
    let solo = enterprise("solo-o1");
    let o1 = Actor::Organization(org("o1"));
    let bind = world
        .authority
        .bind(&solo, &o1, binding("sub-race"), None, named("Racer"), 0);
    let joined = world.authority.apply_current(&world.e, &o1, &join, 0);
    let (bound, joined) = tokio::join!(bind, joined);
    let Ok(person) = bound else {
        assert_eq!(bound, Err(BindAnswer::UnknownEnterprise), "join {joined:?}");
        assert!(matches!(joined, StoreAnswer::Committed(_)));
        return false;
    };
    let home = match joined {
        StoreAnswer::Committed(_) => world.e.clone(),
        _ => solo,
    };
    let held = world.store.read(&home).await.unwrap();
    assert!(
        held.person(&person).is_some(),
        "{person:?} lost; join {joined:?}"
    );
    true
}

on_sql_stores!(
    a_deposed_replica_commits_nothing_and_answers_unavailable,
    a_failed_audit_write_rolls_the_whole_change_back,
    an_audit_entry_that_would_not_read_back_is_never_written,
    records_versions_and_audit_survive_a_restart,
);

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn racing_join_and_bind_lose_nobody_on_every_store() {
    for kind in [Kind::Memory, Kind::Sqlite, Kind::Postgres] {
        let mut bound = 0;
        for _ in 0..12 {
            let Some(world) = world_on(kind).await else {
                break;
            };
            if racing_join_and_bind_lose_nobody(world).await {
                bound += 1;
            }
        }
        if Place::new(kind).is_some() {
            assert!(
                bound > 0,
                "{kind:?}: the bind never committed, so nothing was checked"
            );
        }
    }
}

struct Lcg(u64);

impl Lcg {
    fn pick(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % bound as u64) as usize
    }
}

fn step(
    random: &mut Lcg,
    index: usize,
    ids: &mut Vec<InviteId>,
    holders: &[Option<EnterpriseId>; 2],
) -> (EnterpriseId, Actor, Change) {
    let which = random.pick(2);
    let organization = [org("o1"), org("o2")][which].clone();
    let home = holders[which]
        .clone()
        .unwrap_or_else(|| enterprise("solo-o1"));
    let wild = random.pick(4) == 0;
    let target = if wild {
        [enterprise("ent-e"), home.clone(), enterprise("solo-o2")][random.pick(3)].clone()
    } else {
        enterprise("ent-e")
    };
    let actor = if wild {
        [
            admin(),
            Actor::Organization(organization.clone()),
            Actor::Authority,
            Actor::Person(person(100 + random.pick(4) as u8)),
        ][random.pick(4)]
        .clone()
    } else {
        Actor::Organization(organization.clone())
    };
    let someone = person(100 + random.pick(4) as u8);
    let at_home = |change: Change| {
        if wild {
            (target.clone(), actor.clone(), change)
        } else {
            (
                home.clone(),
                Actor::Organization(organization.clone()),
                change,
            )
        }
    };
    match random.pick(12) {
        0 => {
            let id = invite(&format!("p-{index}"));
            ids.push(id.clone());
            let change = Change::Invite {
                invite: id,
                organization_name: OrgName::new("Org").unwrap(),
                expires_at_ms: Milliseconds::new(40 + random.pick(100) as u64).unwrap(),
            };
            (target, if wild { actor } else { admin() }, change)
        }
        1 => (
            target,
            if wild { actor } else { admin() },
            Change::WithdrawInvite {
                invite: ids.last().cloned().unwrap_or_else(|| invite("none")),
            },
        ),
        2 | 3 => (
            target,
            actor,
            Change::Join {
                acceptance: acceptance(
                    ids.last().cloned().unwrap_or_else(|| invite("none")),
                    &organization,
                    home.as_str(),
                ),
            },
        ),
        4 => (target, actor, Change::Leave { organization }),
        5 => (
            target,
            if wild { actor } else { Actor::Authority },
            Change::FinishLeave {
                organization,
                next_of_one: enterprise(&format!("solo-{}", random.pick(4))),
            },
        ),
        6 => at_home(Change::Bind {
            binding: binding(&format!("sub-p{}", random.pick(4))),
            email: None,
            display_name: named("P"),
            minted: person(100 + random.pick(4) as u8),
        }),
        7 => (
            target,
            if wild { actor } else { admin() },
            [
                Change::Suspend {
                    person: someone.clone(),
                },
                Change::Restore {
                    person: someone.clone(),
                },
                Change::Remove {
                    person: someone.clone(),
                },
            ][random.pick(3)]
            .clone(),
        ),
        8 => (target, if wild { actor } else { admin() }, hide()),
        9 => at_home(Change::Offer {
            resource_org: organization.clone(),
            subject: nessa_enterprise::domain::ShareSubject::Person(someone),
            offer_revision: Revision::new(1 + random.pick(3) as u64).unwrap(),
        }),
        10 => at_home(Change::WithdrawOffer {
            resource_org: organization.clone(),
            subject: nessa_enterprise::domain::ShareSubject::Person(someone),
            offer_revision: Revision::new(1 + random.pick(3) as u64).unwrap(),
        }),
        _ => at_home(Change::Publish {
            publication: Published {
                members: vec![someone],
                ..Published::new(1 + random.pick(3) as u64)
            }
            .build(&organization, 11 + which as u8),
        }),
    }
}

async fn answers_as_memory(kind: Kind, seed: u64) -> BTreeSet<Action> {
    let mut committed = BTreeSet::new();
    let Some(sql) = world_on(kind).await else {
        return committed;
    };
    let memory = world_on(Kind::Memory).await.unwrap();
    let mut random = Lcg(seed);
    let mut ids = Vec::new();
    for index in 0..60 {
        let holders = [
            memory.store.holder_of(&org("o1")).await,
            memory.store.holder_of(&org("o2")).await,
        ];
        let (target, actor, change) = step(&mut random, index, &mut ids, &holders);
        let at = index as u64
            + match change {
                Change::FinishLeave { .. } => PAST_DUE,
                _ => 0,
            };
        let expected = memory
            .authority
            .apply_current(&target, &actor, &change, at)
            .await;
        let answered = sql
            .authority
            .apply_current(&target, &actor, &change, at)
            .await;
        assert_eq!(answered, expected, "seed {seed} step {index}: {change:?}");
        if matches!(answered, StoreAnswer::Committed(_)) {
            committed.insert(change.action());
        }
    }
    let known = [
        "ent-e", "solo-o1", "solo-o2", "solo-0", "solo-1", "solo-2", "solo-3",
    ];
    for id in known.map(enterprise) {
        assert_eq!(
            sql.store.read(&id).await,
            memory.store.read(&id).await,
            "seed {seed}"
        );
        assert_eq!(
            sql.store.audit(&id).await,
            memory.store.audit(&id).await,
            "seed {seed}"
        );
        for revision in 1..=8 {
            let revision = Revision::new(revision).unwrap();
            assert_eq!(
                sql.store.record_at(&id, revision).await,
                memory.store.record_at(&id, revision).await,
                "seed {seed}"
            );
        }
    }
    for organization in [org("o1"), org("o2")] {
        assert_eq!(
            sql.store.holder_of(&organization).await,
            memory.store.holder_of(&organization).await
        );
        assert_eq!(
            sql.store.view(&organization, None, 99).await,
            memory.store.view(&organization, None, 99).await
        );
    }
    committed
}

fn reaches_every_kind_of_commit(committed: &BTreeSet<Action>) {
    for action in [
        Action::Invite,
        Action::Join,
        Action::Leave,
        Action::FinishLeave,
        Action::Bind,
        Action::Publish,
        Action::Offer,
    ] {
        assert!(
            committed.contains(&action),
            "no {action:?} committed: {committed:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn prop_entorg_007_sql_answers_as_memory_sqlite() {
    let mut committed = BTreeSet::new();
    for seed in 0..24 {
        committed.extend(answers_as_memory(Kind::Sqlite, seed).await);
    }
    reaches_every_kind_of_commit(&committed);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn prop_entorg_007_sql_answers_as_memory_postgres() {
    if Place::new(Kind::Postgres).is_none() {
        return;
    }
    let mut committed = BTreeSet::new();
    for seed in 0..24 {
        committed.extend(answers_as_memory(Kind::Postgres, seed).await);
    }
    reaches_every_kind_of_commit(&committed);
}
