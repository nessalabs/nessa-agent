mod common;

use common::*;
use nessa_auth::domain::OrganizationId;
use nessa_enterprise::application::{
    Authority, BindAnswer, EnterpriseFeed, EnterpriseIdSource, EnterpriseStore, StoreAnswer,
    StoreFacts, ViewAnswer,
};
use nessa_enterprise::domain::{
    Acceptance, Actor, AdminSet, AuditCause, AuditEntry, AuditOutcome, Change, Directory,
    EnterpriseId, EnterpriseRecord, HeldMark, InviteId, OrgName, OrgPolicy, OrgState, PersonId,
    Refusal, Revision, DEFAULT_MAX_AGE_MS,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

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

struct World {
    store: Arc<MemoryAuthority>,
    authority: Authority,
    e: EnterpriseId,
}

fn admin() -> Actor {
    Actor::Person(person(1))
}

async fn world() -> World {
    let store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS));
    store
        .create(served("ent-e", person(1), "sub-1"), Actor::Authority, 0)
        .await
        .unwrap();
    store
        .create(of_one("solo-o1", &org("o1"), 11), Actor::Authority, 0)
        .await
        .unwrap();
    store
        .create(of_one("solo-o2", &org("o2"), 12), Actor::Authority, 0)
        .await
        .unwrap();
    let authority = Authority::new(
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(0))),
    );
    World {
        store,
        authority,
        e: enterprise("ent-e"),
    }
}

fn acceptance(invite: InviteId, organization: &OrganizationId, current: &str) -> Acceptance {
    Acceptance {
        invite,
        enterprise: enterprise("ent-e"),
        organization: organization.clone(),
        current_enterprise: enterprise(current),
        keys: keys(20),
        origin: None,
        people: vec![],
    }
}

impl World {
    async fn invite(&self) -> InviteId {
        let id = self.authority.ids().invite_id();
        let change = Change::Invite {
            invite: id.clone(),
            organization_name: OrgName::new("Org").unwrap(),
            expires_at_ms: 1_000,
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

#[tokio::test]
async fn two_orgs_join_and_leave_their_enterprises_of_one() {
    let world = world().await;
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

#[tokio::test]
async fn an_acceptance_naming_an_old_enterprise_of_one_is_refused() {
    let world = world().await;
    let answer = world.join(&org("o1"), "solo-stale").await;
    assert_eq!(answer, StoreAnswer::Refused(Refusal::AcceptanceStale));
}

#[tokio::test]
async fn a_finished_leave_makes_a_new_enterprise_of_one() {
    let world = world().await;
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    let leave = Change::Leave {
        organization: org("o1"),
        publication: None,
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
            .apply_current(&world.e, &Actor::Authority, &onto_another, 0)
            .await,
        StoreAnswer::Refused(Refusal::EnterpriseIdTaken)
    );
    assert!(matches!(
        world
            .authority
            .apply_current(&world.e, &Actor::Authority, &finish, 0)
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

#[tokio::test]
async fn a_join_is_refused_while_another_enterprise_holds_the_org() {
    let world = world().await;
    let store = world.store.clone();
    store
        .create(served("ent-f", person(5), "sub-5"), Actor::Authority, 0)
        .await
        .unwrap();
    assert!(matches!(
        world.join(&org("o1"), "solo-o1").await,
        StoreAnswer::Committed(_)
    ));
    let other = Authority::new(
        store.clone(),
        Arc::new(CedarEnterprisePolicy::new().unwrap()),
        Arc::new(Counter(AtomicU8::new(50))),
    );
    let f = enterprise("ent-f");
    let id = invite("f-invite");
    let change = Change::Invite {
        invite: id.clone(),
        organization_name: OrgName::new("Org").unwrap(),
        expires_at_ms: 1_000,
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

#[tokio::test]
async fn a_join_on_an_expired_invite_is_refused() {
    let world = world().await;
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

#[tokio::test]
async fn spec_entorg_007_contract_memory() {
    let world = world().await;
    let change = Change::Invite {
        invite: invite("x"),
        organization_name: OrgName::new("Org").unwrap(),
        expires_at_ms: 1_000,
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

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_entorg_007_racing_changes_memory() {
    let world = world().await;
    let actor = admin();
    let change = |index: usize| Change::Invite {
        invite: invite(&format!("race-{index}")),
        organization_name: OrgName::new("Org").unwrap(),
        expires_at_ms: 1_000,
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

#[tokio::test]
async fn bind_goes_through_a_joined_organization_and_gives_one_person() {
    let world = world().await;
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

#[tokio::test]
async fn a_suspended_admin_manages_nothing_and_an_org_publishes_only_its_own() {
    let world = world().await;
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

#[tokio::test]
async fn the_feed_answers_not_modified_only_for_a_recent_view_of_the_current_revision() {
    let world = world().await;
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

#[tokio::test]
async fn every_commit_and_refusal_leaves_one_audit_entry_with_its_cause_and_actor() {
    let world = world().await;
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
        publication: None,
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
            .apply_current(&world.e, &Actor::Authority, &onto_retired, 11)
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
        .apply_current(&world.e, &Actor::Authority, &finish, 12)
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

struct WithoutAudit(Arc<MemoryAuthority>);

#[async_trait::async_trait]
impl EnterpriseStore for WithoutAudit {
    async fn read(&self, enterprise: &EnterpriseId) -> Option<EnterpriseRecord> {
        self.0.read(enterprise).await
    }

    async fn holder_of(&self, organization: &OrganizationId) -> Option<EnterpriseId> {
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

    async fn audit(&self, enterprise: &EnterpriseId) -> Vec<AuditEntry> {
        self.0.audit(enterprise).await
    }

    async fn record_at(
        &self,
        enterprise: &EnterpriseId,
        revision: Revision,
    ) -> Option<EnterpriseRecord> {
        self.0.record_at(enterprise, revision).await
    }
}

#[tokio::test]
async fn a_store_that_cannot_write_its_audit_reports_unavailable_and_nothing_commits() {
    let w = world().await;
    let authority = Authority::new(
        Arc::new(WithoutAudit(w.store.clone())),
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
        authority.apply_current(&w.e, &admin(), &change, 5).await,
        StoreAnswer::Unavailable
    );
    assert_eq!(
        authority
            .bind(&w.e, &admin(), binding("sub-9"), None, named("P"), 5)
            .await,
        Err(BindAnswer::Unavailable)
    );
    assert_eq!(w.store.read(&w.e).await.unwrap(), before);
    assert_eq!(w.store.audit(&w.e).await.len(), logged);
}

#[tokio::test]
async fn every_audited_commit_names_a_before_revision_the_store_still_holds() {
    let w = world().await;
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
