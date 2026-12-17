mod common;

use common::*;
use nessa_auth::domain::OrganizationId;
use nessa_enterprise::application::{Authority, EnterpriseIdSource, EnterpriseStore, StoreAnswer};
use nessa_enterprise::domain::{
    Acceptance, Actor, Change, EnterpriseId, InviteId, JoiningPerson, OrgName, OrgPublication,
    PersonId, Refusal, Standing, DEFAULT_MAX_AGE_MS,
};
use nessa_enterprise::infrastructure::cedar::CedarEnterprisePolicy;
use nessa_enterprise::infrastructure::memory::MemoryAuthority;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

const SEED_ONE: u8 = 11;
const SEED_TWO: u8 = 12;

struct Counter(AtomicU8);

impl EnterpriseIdSource for Counter {
    fn person_id(&self) -> PersonId {
        person(100 + self.0.fetch_add(1, Ordering::SeqCst))
    }

    fn enterprise_id(&self) -> EnterpriseId {
        enterprise(&format!("next-{}", self.0.fetch_add(1, Ordering::SeqCst)))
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

fn by(organization: &OrganizationId) -> Actor {
    Actor::Organization(organization.clone())
}

fn subject_of(seed: u8) -> String {
    format!("sub-{seed}")
}

fn committed(answer: StoreAnswer) {
    assert!(
        matches!(answer, StoreAnswer::Committed(_)),
        "expected a commit, got {answer:?}"
    );
}

async fn world() -> World {
    let store = Arc::new(MemoryAuthority::new(DEFAULT_MAX_AGE_MS));
    store
        .create(served("ent-e", person(1), "sub-1"), Actor::Authority, 0)
        .await
        .unwrap();
    store
        .create(of_one("solo-o1", &org("o1"), SEED_ONE), Actor::Authority, 0)
        .await
        .unwrap();
    store
        .create(of_one("solo-o2", &org("o2"), SEED_TWO), Actor::Authority, 0)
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

impl World {
    async fn apply(&self, enterprise: &EnterpriseId, actor: &Actor, change: Change) -> StoreAnswer {
        self.authority
            .apply_current(enterprise, actor, &change, 0)
            .await
    }

    async fn bind_as(
        &self,
        enterprise: &EnterpriseId,
        organization: &OrganizationId,
        seed: u8,
    ) -> StoreAnswer {
        let change = Change::Bind {
            binding: binding(&subject_of(seed)),
            email: None,
            display_name: named("Someone"),
            minted: person(seed),
        };
        self.apply(enterprise, &by(organization), change).await
    }

    async fn join(
        &self,
        organization: &OrganizationId,
        current: &str,
        seed: u8,
        people: &[u8],
    ) -> StoreAnswer {
        let invite = self.authority.ids().invite_id();
        committed(
            self.apply(
                &self.e,
                &admin(),
                Change::Invite {
                    invite: invite.clone(),
                    organization_name: OrgName::new("Org").unwrap(),
                    expires_at_ms: 1_000,
                },
            )
            .await,
        );
        let acceptance = Acceptance {
            invite,
            enterprise: self.e.clone(),
            organization: organization.clone(),
            current_enterprise: enterprise(current),
            keys: keys(seed),
            origin: None,
            people: people
                .iter()
                .map(|seed| JoiningPerson {
                    person: person(*seed),
                    binding: binding(&subject_of(*seed)),
                })
                .collect(),
        };
        self.apply(&self.e, &by(organization), Change::Join { acceptance })
            .await
    }

    async fn leave_after_publishing(
        &self,
        organization: &OrganizationId,
        revision: u64,
        members: &[u8],
    ) -> StoreAnswer {
        committed(
            self.apply(
                &self.e,
                &by(organization),
                Change::Publish {
                    publication: publication(organization, revision, members),
                },
            )
            .await,
        );
        self.apply(
            &self.e,
            &by(organization),
            Change::Leave {
                organization: organization.clone(),
            },
        )
        .await
    }

    async fn finish(&self, organization: &OrganizationId) -> EnterpriseId {
        let next = self.authority.ids().enterprise_id();
        committed(
            self.apply(
                &self.e,
                &Actor::Authority,
                Change::FinishLeave {
                    organization: organization.clone(),
                    next_of_one: next.clone(),
                },
            )
            .await,
        );
        next
    }

    async fn holds(&self, enterprise: &EnterpriseId, seed: u8) -> bool {
        let record = self.store.read(enterprise).await.unwrap();
        let ours = self.store.read(&self.e).await.unwrap();
        record.person(&person(seed)).is_some()
            && record.person(&person(seed)).map(|found| found.id())
                == ours.person(&person(seed)).map(|found| found.id())
    }
}

fn publication(organization: &OrganizationId, revision: u64, members: &[u8]) -> OrgPublication {
    let members: Vec<PersonId> = members.iter().map(|seed| person(*seed)).collect();
    Published {
        admins: members.first().cloned().into_iter().collect(),
        members,
        ..Published::new(revision)
    }
    .build(organization, SEED_ONE)
}

async fn two_joined() -> World {
    let world = world().await;
    committed(world.join(&org("o1"), "solo-o1", SEED_ONE, &[]).await);
    committed(world.join(&org("o2"), "solo-o2", SEED_TWO, &[]).await);
    world
}

#[tokio::test]
async fn spec_entorg_011_bound_while_leaving() {
    let world = two_joined().await;
    committed(
        world
            .apply(
                &world.e,
                &by(&org("o1")),
                Change::Leave {
                    organization: org("o1"),
                },
            )
            .await,
    );
    committed(world.bind_as(&world.e.clone(), &org("o1"), 5).await);
    let next = world.finish(&org("o1")).await;
    assert!(
        world.holds(&next, 5).await,
        "a person bound while Leaving keeps their id in the enterprise of one"
    );
}

#[tokio::test]
async fn spec_entorg_011_leave_hands_over() {
    let world = two_joined().await;
    committed(world.bind_as(&world.e.clone(), &org("o2"), 6).await);
    committed(world.leave_after_publishing(&org("o1"), 1, &[6]).await);
    let next = world.finish(&org("o1")).await;
    assert!(
        world.holds(&next, 6).await,
        "a member added from the directory is carried by the leave"
    );
    let alone = world.store.read(&next).await.unwrap();
    assert!(alone.admins().contains(&person(6)));
}

#[tokio::test]
async fn spec_entorg_011_removed_org_hands_over() {
    let world = two_joined().await;
    committed(world.bind_as(&world.e.clone(), &org("o2"), 6).await);
    committed(
        world
            .apply(
                &world.e,
                &admin(),
                Change::RemoveOrg {
                    organization: org("o1"),
                },
            )
            .await,
    );
    committed(
        world
            .apply(
                &world.e,
                &by(&org("o1")),
                Change::Publish {
                    publication: publication(&org("o1"), 1, &[6]),
                },
            )
            .await,
    );
    let next = world.finish(&org("o1")).await;
    assert!(world.holds(&next, 6).await);
}

#[tokio::test]
async fn spec_entorg_011_later_publication_adds() {
    let world = two_joined().await;
    committed(world.bind_as(&world.e.clone(), &org("o2"), 6).await);
    committed(
        world
            .apply(
                &world.e,
                &admin(),
                Change::RemoveOrg {
                    organization: org("o1"),
                },
            )
            .await,
    );
    for (revision, members) in [(1, vec![6]), (2, vec![])] {
        committed(
            world
                .apply(
                    &world.e,
                    &by(&org("o1")),
                    Change::Publish {
                        publication: publication(&org("o1"), revision, &members),
                    },
                )
                .await,
        );
    }
    let next = world.finish(&org("o1")).await;
    assert!(
        world.holds(&next, 6).await,
        "a later publication never takes back a handed-over member"
    );
}

#[tokio::test]
async fn spec_entorg_011_last_publication_kept() {
    let world = two_joined().await;
    committed(world.bind_as(&world.e.clone(), &org("o2"), 6).await);
    committed(
        world
            .apply(
                &world.e,
                &by(&org("o1")),
                Change::Publish {
                    publication: publication(&org("o1"), 1, &[6]),
                },
            )
            .await,
    );
    committed(
        world
            .apply(
                &world.e,
                &admin(),
                Change::RemoveOrg {
                    organization: org("o1"),
                },
            )
            .await,
    );
    let next = world.finish(&org("o1")).await;
    assert!(
        world.holds(&next, 6).await,
        "a member of the last publication made while Joined is carried"
    );
}

#[tokio::test]
async fn spec_entorg_011_join_listed_kept() {
    let world = standing_world().await;
    committed(world.join(&org("o1"), "solo-o1", SEED_ONE, &[2, 3]).await);
    committed(
        world
            .apply(
                &world.e,
                &admin(),
                Change::RemoveOrg {
                    organization: org("o1"),
                },
            )
            .await,
    );
    let next = world.finish(&org("o1")).await;
    assert!(world.holds(&next, 2).await && world.holds(&next, 3).await);
}

#[tokio::test]
async fn a_stale_publication_while_leaving_adds_nothing() {
    let world = two_joined().await;
    committed(world.bind_as(&world.e.clone(), &org("o2"), 6).await);
    committed(world.leave_after_publishing(&org("o1"), 3, &[]).await);
    let answer = world
        .apply(
            &world.e,
            &by(&org("o1")),
            Change::Publish {
                publication: publication(&org("o1"), 2, &[6]),
            },
        )
        .await;
    assert_eq!(answer, StoreAnswer::Unchanged);
    let record = world.store.read(&world.e).await.unwrap();
    assert!(!record.carry_of(&org("o1")).contains(&person(6)));
}

async fn standing_world() -> World {
    let world = world().await;
    committed(world.join(&org("o2"), "solo-o2", SEED_TWO, &[]).await);
    for seed in [2, 3] {
        committed(world.bind_as(&world.e.clone(), &org("o2"), seed).await);
        committed(
            world
                .bind_as(&enterprise("solo-o1"), &org("o1"), seed)
                .await,
        );
    }
    committed(
        world
            .apply(
                &enterprise("solo-o1"),
                &by(&org("o1")),
                Change::Publish {
                    publication: Published {
                        members: vec![person(2), person(3)],
                        admins: vec![person(3)],
                        ..Published::new(1)
                    }
                    .build(&org("o1"), SEED_ONE),
                },
            )
            .await,
    );
    world
}

async fn set_in_one(world: &World, change: Change) {
    committed(
        world
            .apply(&enterprise("solo-o1"), &Actor::Person(person(3)), change)
            .await,
    );
}

#[tokio::test]
async fn spec_entorg_012_suspended_after_acceptance() {
    let world = standing_world().await;
    set_in_one(&world, Change::Suspend { person: person(2) }).await;
    assert_eq!(
        world.join(&org("o1"), "solo-o1", SEED_ONE, &[2, 3]).await,
        StoreAnswer::Refused(Refusal::StandingRelaxed)
    );
    committed(
        world
            .apply(&world.e, &admin(), Change::Suspend { person: person(2) })
            .await,
    );
    committed(world.join(&org("o1"), "solo-o1", SEED_ONE, &[2, 3]).await);
    let record = world.store.read(&world.e).await.unwrap();
    assert_eq!(record.standing(&person(2)), Some(Standing::Suspended));
}

#[tokio::test]
async fn spec_entorg_012_removed_after_acceptance() {
    let world = standing_world().await;
    set_in_one(&world, Change::Remove { person: person(2) }).await;
    committed(
        world
            .apply(&world.e, &admin(), Change::Suspend { person: person(2) })
            .await,
    );
    assert_eq!(
        world.join(&org("o1"), "solo-o1", SEED_ONE, &[2, 3]).await,
        StoreAnswer::Refused(Refusal::StandingRelaxed),
        "suspended is still less restricted than removed"
    );
    committed(
        world
            .apply(&world.e, &admin(), Change::Remove { person: person(2) })
            .await,
    );
    committed(world.join(&org("o1"), "solo-o1", SEED_ONE, &[2, 3]).await);
}

#[tokio::test]
async fn spec_entorg_012_stricter_destination_joins() {
    let world = standing_world().await;
    committed(
        world
            .apply(&world.e, &admin(), Change::Suspend { person: person(2) })
            .await,
    );
    committed(world.join(&org("o1"), "solo-o1", SEED_ONE, &[2, 3]).await);
    let record = world.store.read(&world.e).await.unwrap();
    assert_eq!(record.standing(&person(2)), Some(Standing::Suspended));
    assert!(record.carry_of(&org("o1")).contains(&person(2)));
}
