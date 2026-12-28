mod common;

use common::*;
use nessa_auth::domain::OrganizationId;
use nessa_enterprise::domain::{
    decide, Acceptance, Actor, AdminSet, Admins, Change, ChangeFacts, Commit, Decision,
    EnterpriseName, EnterpriseRecord, IdentitySource, InviteStatus, JoiningPeople, JoiningPerson,
    MembershipSource, Milliseconds, OrgHolder, OrgName, OrgPolicy, OrgState, Permission, PersonId,
    PersonRecord, ProviderListing, Refusal, Revision, ServedEnterprise, ShareSubject, Standing,
    LEAVE_MARGIN_MS,
};
use nessa_types::http_origin::HttpOrigin;
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};

const EXPIRES: u64 = 1_000;
const BEFORE: u64 = 0;
const AFTER: u64 = 2_000;
const MAX_AGES: [u64; 2] = [1_000, 7_000];
const MAX_DEPTH: usize = 5;
const FOUNDING_DEPTH: usize = 2;

fn provider_listing(before: Option<&PersonRecord>, listed: bool) -> ProviderListing {
    if listed {
        ProviderListing::Listed
    } else if before.is_none_or(|person| person.provider_listing() == ProviderListing::Awaited) {
        ProviderListing::Awaited
    } else {
        ProviderListing::Delisted
    }
}

fn pa() -> PersonId {
    person(1)
}
fn pb() -> PersonId {
    person(2)
}
fn pc() -> PersonId {
    person(3)
}
fn o1() -> OrganizationId {
    org("o1")
}
fn o2() -> OrganizationId {
    org("o2")
}

fn solo(organization: &OrganizationId) -> nessa_enterprise::domain::EnterpriseId {
    enterprise(&format!("solo-{}", organization.as_str()))
}

fn acceptance(
    invite_name: &str,
    organization: &OrganizationId,
    people: Vec<JoiningPerson>,
) -> Acceptance {
    Acceptance {
        invite: invite(invite_name),
        enterprise: enterprise("ent-e"),
        organization: organization.clone(),
        current_enterprise: solo(organization),
        keys: keys(9),
        origin: None,
        people: JoiningPeople::new(people).unwrap(),
        accepted_by: person(1),
    }
}

fn alphabet() -> Vec<(Actor, Change)> {
    let admin = Actor::Person(pa());
    let by = |organization: OrganizationId| Actor::Organization(organization);
    let mut changes = vec![
        (
            admin.clone(),
            Change::Invite {
                invite: invite("i1"),
                organization_name: OrgName::new("Org One").unwrap(),
                expires_at_ms: Milliseconds::new(EXPIRES).unwrap(),
            },
        ),
        (
            admin.clone(),
            Change::Invite {
                invite: invite("i2"),
                organization_name: OrgName::new("Org Two").unwrap(),
                expires_at_ms: Milliseconds::new(EXPIRES).unwrap(),
            },
        ),
        (
            admin.clone(),
            Change::WithdrawInvite {
                invite: invite("i1"),
            },
        ),
        (admin.clone(), Change::RemoveOrg { organization: o1() }),
        (
            admin.clone(),
            Change::SetAdmins {
                admins: AdminSet::new(BTreeSet::from([pa(), pb()])).unwrap(),
            },
        ),
        (
            admin.clone(),
            Change::SetAdmins {
                admins: AdminSet::new(BTreeSet::from([pb()])).unwrap(),
            },
        ),
        (
            admin.clone(),
            Change::SetAdmins {
                admins: AdminSet::default(),
            },
        ),
        (admin.clone(), Change::Suspend { person: pa() }),
        (admin.clone(), Change::Suspend { person: pb() }),
        (admin.clone(), Change::Restore { person: pb() }),
        (admin.clone(), Change::Remove { person: pb() }),
        (admin.clone(), Change::Remove { person: pa() }),
        (
            admin.clone(),
            Change::Rename {
                person: pb(),
                display_name: named("Bee"),
            },
        ),
        (
            admin.clone(),
            Change::RecoverAdmin {
                organization: o1(),
                person: pb(),
            },
        ),
        (
            admin.clone(),
            Change::SetPolicy {
                policy: OrgPolicy {
                    directory: nessa_enterprise::domain::Directory::Hidden,
                    ..OrgPolicy::OPEN
                },
            },
        ),
        (
            by(o1()),
            Change::Join {
                acceptance: acceptance("i1", &o1(), vec![]),
            },
        ),
        (
            by(o2()),
            Change::Join {
                acceptance: acceptance("i2", &o2(), vec![]),
            },
        ),
        (
            by(o2()),
            Change::Join {
                acceptance: acceptance(
                    "i2",
                    &o2(),
                    vec![JoiningPerson {
                        person: pb(),
                        binding: binding("sub-b"),
                        standing: Standing::Active,
                    }],
                ),
            },
        ),
        (
            by(o2()),
            Change::Join {
                acceptance: acceptance(
                    "i2",
                    &o2(),
                    vec![JoiningPerson {
                        person: pc(),
                        binding: binding("sub-b"),
                        standing: Standing::Active,
                    }],
                ),
            },
        ),
        (
            by(o1()),
            Change::Join {
                acceptance: Acceptance {
                    enterprise: enterprise("ent-x"),
                    ..acceptance("i1", &o1(), vec![])
                },
            },
        ),
        (by(o1()), Change::Leave { organization: o1() }),
        (
            by(o1()),
            Change::Publish {
                publication: Published {
                    members: vec![pc()],
                    admins: vec![pc()],
                    needs: vec![ShareSubject::Person(pc())],
                    ..Published::new(4)
                }
                .build(&o1(), 9),
            },
        ),
        (
            by(o2()),
            Change::Bind {
                binding: binding("sub-b"),
                email: None,
                display_name: named("B"),
                minted: pc(),
            },
        ),
        (
            Actor::Authority,
            Change::FinishLeave {
                organization: o1(),
                next_of_one: solo(&o1()),
            },
        ),
        (
            by(o1()),
            Change::Bind {
                binding: binding("sub-b"),
                email: None,
                display_name: named("B"),
                minted: pb(),
            },
        ),
        (
            by(o1()),
            Change::Bind {
                binding: binding("sub-c"),
                email: None,
                display_name: named("C"),
                minted: pc(),
            },
        ),
        (
            by(o1()),
            Change::Bind {
                binding: binding("sub-x"),
                email: None,
                display_name: named("X"),
                minted: pb(),
            },
        ),
        (
            by(o1()),
            Change::Bind {
                binding: foreign_binding("sub-y"),
                email: None,
                display_name: named("Y"),
                minted: person(4),
            },
        ),
        (
            by(o1()),
            Change::Publish {
                publication: Published {
                    members: vec![pb()],
                    admins: vec![pb()],
                    needs: vec![ShareSubject::Person(pc())],
                    ..Published::new(1)
                }
                .build(&o1(), 9),
            },
        ),
        (
            by(o1()),
            Change::Publish {
                publication: Published::new(2).build(&o1(), 9),
            },
        ),
        (
            by(o1()),
            Change::Publish {
                publication: Published::new(3).build(&o1(), 8),
            },
        ),
        (
            Actor::Authority,
            Change::FinishLeave {
                organization: o1(),
                next_of_one: enterprise("ent-e"),
            },
        ),
        (
            admin.clone(),
            Change::SetIdentity {
                identity: foreign_identity(),
            },
        ),
        (
            admin.clone(),
            Change::SetPolicy {
                policy: OrgPolicy::OPEN,
            },
        ),
        (
            by(o1()),
            Change::Offer {
                resource_org: o1(),
                subject: ShareSubject::Person(pc()),
                offer_revision: Revision::new(1).unwrap(),
            },
        ),
        (
            by(o1()),
            Change::WithdrawOffer {
                resource_org: o1(),
                subject: ShareSubject::Person(pc()),
                offer_revision: Revision::new(1).unwrap(),
            },
        ),
        (
            by(o1()),
            Change::WithdrawOffer {
                resource_org: o1(),
                subject: ShareSubject::Person(pc()),
                offer_revision: Revision::new(2).unwrap(),
            },
        ),
        (
            by(o1()),
            Change::Offer {
                resource_org: o1(),
                subject: ShareSubject::Person(pc()),
                offer_revision: Revision::new(3).unwrap(),
            },
        ),
        (
            by(o2()),
            Change::WithdrawOffer {
                resource_org: o2(),
                subject: ShareSubject::Team {
                    organization: o1(),
                    group: group("t1"),
                },
                offer_revision: Revision::new(1).unwrap(),
            },
        ),
        (
            by(o2()),
            Change::Offer {
                resource_org: o2(),
                subject: ShareSubject::Team {
                    organization: o1(),
                    group: group("t1"),
                },
                offer_revision: Revision::new(1).unwrap(),
            },
        ),
    ];
    changes.shrink_to_fit();
    changes
}

fn true_holder(record: &EnterpriseRecord, organization: &OrganizationId) -> OrgHolder {
    if record.holds(organization) && record.is_of_one() {
        OrgHolder::Alone {
            of_one: record.id().clone(),
            people: record
                .people()
                .map(|person| (person.id().clone(), person.standing()))
                .collect(),
        }
    } else if record.holds(organization) {
        OrgHolder::Held {
            by: record.id().clone(),
        }
    } else {
        OrgHolder::Alone {
            of_one: solo(organization),
            people: BTreeMap::new(),
        }
    }
}

fn run(
    record: &EnterpriseRecord,
    expected: Revision,
    actor: &Actor,
    change: &Change,
    permission: Permission,
    (now_ms, max_age_ms): (u64, u64),
    holder: &dyn Fn(&OrganizationId) -> OrgHolder,
) -> Decision {
    decide(
        record,
        expected,
        change,
        &ChangeFacts {
            actor,
            permission,
            now_ms,
            max_age_ms,
            holder,
        },
    )
}

fn instants(record: &EnterpriseRecord) -> Vec<u64> {
    let mut instants = vec![BEFORE, AFTER];
    for row in record.orgs() {
        if let Some(due) = row.leave_due_at_ms() {
            instants.extend([due.get(), due.get() + 1]);
        }
    }
    instants
}

fn after_steps(mut record: EnterpriseRecord, steps: Vec<(Actor, Change)>) -> EnterpriseRecord {
    for (actor, change) in steps {
        let permission = Permission {
            allowed: true,
            checked_at: record.revision(),
        };
        let holder = |organization: &OrganizationId| true_holder(&record, organization);
        match run(
            &record,
            record.revision(),
            &actor,
            &change,
            permission,
            (BEFORE, MAX_AGES[0]),
            &holder,
        ) {
            Decision::Committed(commit) => record = commit.record,
            other => panic!("{change:?} answered {other:?}"),
        }
    }
    record
}

fn two_joined() -> EnterpriseRecord {
    let admin = Actor::Person(pa());
    let invite_one = |name: &str| {
        (
            admin.clone(),
            Change::Invite {
                invite: invite(name),
                organization_name: OrgName::new("Org").unwrap(),
                expires_at_ms: Milliseconds::new(EXPIRES).unwrap(),
            },
        )
    };
    let bind = |subject: &str, minted: PersonId, name: &str| {
        (
            Actor::Organization(o1()),
            Change::Bind {
                binding: binding(subject),
                email: None,
                display_name: named(name),
                minted,
            },
        )
    };
    after_steps(
        served("ent-e", pa(), "sub-a"),
        vec![
            invite_one("i1"),
            invite_one("i2"),
            (
                Actor::Organization(o1()),
                Change::Join {
                    acceptance: acceptance("i1", &o1(), vec![]),
                },
            ),
            (
                Actor::Organization(o2()),
                Change::Join {
                    acceptance: acceptance("i2", &o2(), vec![]),
                },
            ),
            bind("sub-b", pb(), "B"),
            bind("sub-c", pc(), "C"),
        ],
    )
}

fn founding_join() -> (Actor, Change) {
    let people = vec![joining(pa(), "sub-a")];
    let acceptance = Acceptance {
        accepted_by: pa(),
        ..acceptance("i1", &o1(), people)
    };
    (Actor::Organization(o1()), Change::Join { acceptance })
}

fn awaiting_first_join() -> EnterpriseRecord {
    awaiting_first_join_with(identity().membership)
}

fn awaiting_first_join_with(membership: MembershipSource) -> EnterpriseRecord {
    EnterpriseRecord::served(ServedEnterprise {
        id: enterprise("ent-e"),
        name: EnterpriseName::new("Acme").unwrap(),
        identity: IdentitySource {
            membership,
            ..identity()
        },
        founder: None,
    })
}

fn awaits_founder(record: &EnterpriseRecord) -> bool {
    !record.is_of_one() && record.admins().is_empty()
}

fn reachable() -> Vec<EnterpriseRecord> {
    let starts = [
        served("ent-e", pa(), "sub-a"),
        two_joined(),
        awaiting_first_join(),
    ];
    let mut seen: HashSet<String> = starts.iter().map(|start| format!("{start:?}")).collect();
    let mut queue: VecDeque<_> = starts
        .iter()
        .map(|start| {
            (
                start.clone(),
                if awaits_founder(start) {
                    FOUNDING_DEPTH
                } else {
                    0
                },
            )
        })
        .collect();
    let mut found = starts.to_vec();
    let changes = alphabet();
    let founding = founding_join();
    while let Some((record, depth)) = queue.pop_front() {
        if depth == MAX_DEPTH {
            continue;
        }
        for (actor, change) in changes
            .iter()
            .chain(awaits_founder(&record).then_some(&founding))
        {
            let permission = Permission {
                allowed: true,
                checked_at: record.revision(),
            };
            let holder = |organization: &OrganizationId| true_holder(&record, organization);
            let now_ms = match change {
                Change::FinishLeave { .. } => instants(&record).into_iter().max().unwrap_or(BEFORE),
                _ => BEFORE,
            };
            if let Decision::Committed(commit) = run(
                &record,
                record.revision(),
                actor,
                change,
                permission,
                (now_ms, MAX_AGES[0]),
                &holder,
            ) {
                let Commit {
                    record: next,
                    create,
                    ..
                } = *commit;
                for next in [Some(next), create].into_iter().flatten() {
                    if seen.insert(format!("{next:?}")) {
                        queue.push_back((next.clone(), depth + 1));
                        found.push(next);
                    }
                }
            }
        }
    }
    found
}

enum Expect {
    Commit,
    Unchanged,
    Refused(Refusal),
}

impl Expect {
    fn or_unchanged(self, unchanged: bool) -> Self {
        match self {
            Self::Commit if unchanged => Self::Unchanged,
            other => other,
        }
    }

    fn then_refused(self, fails: bool, refusal: Refusal) -> Self {
        match self {
            Self::Commit if fails => Self::Refused(refusal),
            other => other,
        }
    }
}

fn first(steps: &[(bool, Refusal)]) -> Option<Refusal> {
    steps
        .iter()
        .find(|(fails, _)| *fails)
        .map(|(_, refusal)| *refusal)
}

fn active_admins_after(record: &EnterpriseRecord, person: &PersonId, standing: Standing) -> bool {
    record.admins().iter().any(|admin| {
        let next = if admin == person {
            standing
        } else {
            record.standing(admin).unwrap_or(Standing::Removed)
        };
        next == Standing::Active
    })
}

fn invite_refusal(
    record: &EnterpriseRecord,
    name: &nessa_enterprise::domain::InviteId,
    now_ms: u64,
) -> Option<Refusal> {
    match record.invite(name).map(|found| found.status(now_ms)) {
        None => Some(Refusal::UnknownInvite),
        Some(InviteStatus::Used | InviteStatus::Withdrawn) => Some(Refusal::InviteSpent),
        Some(InviteStatus::Expired) => Some(Refusal::InviteExpired),
        Some(InviteStatus::Open) => None,
    }
}

fn subject_refusal(record: &EnterpriseRecord, subject: &ShareSubject) -> Option<Refusal> {
    match subject {
        ShareSubject::Person(person) => match record.standing(person) {
            None => Some(Refusal::UnknownPerson),
            Some(Standing::Removed) => Some(Refusal::PersonRemoved),
            Some(_) => None,
        },
        ShareSubject::Team { organization, .. } => {
            (!record.is_joined(organization)).then_some(Refusal::NotJoined)
        }
    }
}

fn standing_expect(record: &EnterpriseRecord, person: &PersonId, standing: Standing) -> Expect {
    match record.standing(person) {
        None => Expect::Refused(Refusal::UnknownPerson),
        Some(Standing::Removed) => Expect::Refused(Refusal::PersonRemoved),
        Some(current) if current == standing => Expect::Unchanged,
        Some(_)
            if (!record.is_of_one() && !awaits_founder(record)
                || !record.active_admins().is_empty())
                && !active_admins_after(record, person, standing) =>
        {
            Expect::Refused(Refusal::LastEnterpriseAdmin)
        }
        Some(_) => Expect::Commit,
    }
}

fn oracle(
    record: &EnterpriseRecord,
    actor: &Actor,
    change: &Change,
    holder: &OrgHolder,
    now_ms: u64,
) -> Expect {
    let refused =
        |refusal: Option<Refusal>, otherwise: Expect| refusal.map_or(otherwise, Expect::Refused);
    let not_person = !matches!(actor, Actor::Person(_));
    match change {
        Change::Invite {
            invite: name,
            expires_at_ms,
            ..
        } => refused(
            first(&[
                (not_person, Refusal::NotPermitted),
                (record.is_of_one(), Refusal::EnterpriseOfOne),
                (record.invite(name).is_some(), Refusal::InviteSpent),
                (expires_at_ms.get() <= now_ms, Refusal::InviteExpired),
            ]),
            Expect::Commit,
        ),
        Change::WithdrawInvite { invite: name } => refused(
            first(&[(record.is_of_one(), Refusal::EnterpriseOfOne)])
                .or(invite_refusal(record, name, now_ms)),
            Expect::Commit,
        ),
        Change::Join { acceptance } => {
            let organization = &acceptance.organization;
            let (of_one, held_people) = match holder {
                OrgHolder::Alone { of_one, people } => (Some(of_one), people.clone()),
                _ => (None, BTreeMap::new()),
            };
            let mut seen_bindings = BTreeSet::new();
            let resolves_here = |joining: &JoiningPerson| {
                if !record.identity().holds(&joining.binding)
                    || !seen_bindings.insert(joining.binding.clone())
                {
                    return false;
                }
                match record.resolve(&joining.binding) {
                    Some(found) => found.id() == &joining.person,
                    None => record.person(&joining.person).is_none(),
                }
            };
            let everyone_listed = held_people.keys().all(|person| {
                acceptance
                    .people
                    .iter()
                    .any(|joining| joining.person == *person)
            });
            let mismatch = !acceptance.people.iter().all(resolves_here) || !everyone_listed;
            let founder = &acceptance.accepted_by;
            let founds = acceptance
                .people
                .iter()
                .any(|joining| joining.person == *founder)
                && record
                    .standing(founder)
                    .or(held_people.get(founder).copied())
                    .is_none_or(|standing| standing == Standing::Active)
                && acceptance.people.iter().all(|joining| {
                    joining.person != *founder
                        || record.standing(founder).is_some()
                        || held_people.contains_key(founder)
                        || joining.standing == Standing::Active
                });
            let relaxed = acceptance.people.iter().any(|joining| {
                let brought = if joining.standing == Standing::Active {
                    Standing::Active
                } else {
                    Standing::Suspended
                };
                let held = held_people.get(&joining.person).unwrap_or(&brought);
                record
                    .standing(&joining.person)
                    .is_some_and(|here| here < *held)
            });
            refused(
                first(&[
                    (
                        matches!(holder, OrgHolder::Held { .. }) || record.holds(organization),
                        Refusal::OrganizationNotFree,
                    ),
                    (
                        invite_refusal(record, &acceptance.invite, now_ms).is_some(),
                        invite_refusal(record, &acceptance.invite, now_ms)
                            .unwrap_or(Refusal::UnknownInvite),
                    ),
                    (
                        acceptance.enterprise != *record.id()
                            || of_one.is_some_and(|held| *held != acceptance.current_enterprise),
                        Refusal::AcceptanceStale,
                    ),
                    (mismatch, Refusal::IdentitySourceMismatch),
                    (relaxed, Refusal::StandingRelaxed),
                    (awaits_founder(record) && !founds, Refusal::AcceptanceStale),
                ]),
                Expect::Commit,
            )
        }
        Change::Leave { organization } | Change::RemoveOrg { organization } => refused(
            first(&[(record.is_of_one(), Refusal::EnterpriseOfOne)]),
            Expect::Commit,
        )
        .or_unchanged(record.org_state(organization) == Some(OrgState::Leaving))
        .then_refused(!record.is_joined(organization), Refusal::NotJoined),
        Change::FinishLeave {
            organization,
            next_of_one,
        } => refused(
            first(&[
                (
                    record.org_state(organization) != Some(OrgState::Leaving),
                    Refusal::NotLeaving,
                ),
                (
                    record
                        .org(organization)
                        .and_then(|row| row.leave_due_at_ms())
                        .is_none_or(|due| now_ms <= due.get()),
                    Refusal::LeaveNotDue,
                ),
                (next_of_one == record.id(), Refusal::EnterpriseIdTaken),
            ]),
            Expect::Commit,
        ),
        Change::SetPolicy { policy } => refused(
            first(&[(record.is_of_one(), Refusal::EnterpriseOfOne)]),
            if record.default_policy() == *policy {
                Expect::Unchanged
            } else {
                Expect::Commit
            },
        ),
        Change::SetIdentity { identity } => refused(
            first(&[(record.is_of_one(), Refusal::EnterpriseOfOne)]),
            if record.identity() == identity {
                Expect::Unchanged
            } else {
                Expect::Commit
            },
        ),
        Change::SetOwnIdentity { identity } => refused(
            first(&[(!record.is_of_one(), Refusal::NotPermitted)]),
            if record.identity() == identity {
                Expect::Unchanged
            } else {
                Expect::Commit
            },
        ),
        Change::SyncPerson {
            binding,
            listed,
            provider_role,
            email,
            display_name,
            cursor,
            minted,
        } => {
            if !record.identity().membership.has_follower() || !record.identity().holds(binding) {
                return Expect::Refused(Refusal::IdentitySourceMismatch);
            }
            if let Some(found) = record.resolve(binding) {
                let person_changed = found.provider_listing()
                    != provider_listing(Some(found), *listed)
                    || found.provider_role() != *provider_role
                    || found.provider_email() != email.as_ref()
                    || found.provider_name() != display_name;
                let cursor_changed = cursor.is_some() && record.directory().cursor != *cursor;
                if person_changed || cursor_changed {
                    Expect::Commit
                } else {
                    Expect::Unchanged
                }
            } else if record.person(minted).is_some() {
                Expect::Refused(Refusal::PersonIdTaken)
            } else {
                Expect::Commit
            }
        }
        Change::Resync { listed, .. } => {
            if !record.identity().membership.has_follower()
                || listed
                    .iter()
                    .any(|entry| !record.identity().holds(&entry.binding))
            {
                return Expect::Refused(Refusal::IdentitySourceMismatch);
            }
            if listed.iter().any(|entry| {
                record.resolve(&entry.binding).is_none() && record.person(&entry.minted).is_some()
            }) {
                return Expect::Refused(Refusal::PersonIdTaken);
            }
            Expect::Commit
        }
        Change::SetDirectoryCaughtUp { caught_up } => refused(
            first(&[(
                !record.identity().membership.has_follower(),
                Refusal::IdentitySourceMismatch,
            )]),
            if record.directory().caught_up == *caught_up {
                Expect::Unchanged
            } else {
                Expect::Commit
            },
        ),
        Change::SetAdmins { admins } => {
            let admins = admins.people();
            let unknown = admins.iter().any(|admin| record.standing(admin).is_none());
            let removed = admins
                .iter()
                .any(|admin| record.standing(admin) == Some(Standing::Removed));
            let none_active = !admins
                .iter()
                .any(|admin| record.standing(admin) == Some(Standing::Active));
            if record.is_of_one() {
                Expect::Refused(Refusal::EnterpriseOfOne)
            } else if let Some(refusal) = first(&[
                (unknown, Refusal::UnknownPerson),
                (removed, Refusal::PersonRemoved),
            ]) {
                Expect::Refused(refusal)
            } else if !awaits_founder(record) && record.admins() == *admins {
                Expect::Unchanged
            } else if none_active {
                Expect::Refused(Refusal::LastEnterpriseAdmin)
            } else {
                Expect::Commit
            }
        }
        Change::Bind {
            binding,
            email,
            display_name,
            minted,
        } => {
            if !record.identity().holds(binding) {
                Expect::Refused(Refusal::IdentitySourceMismatch)
            } else if let Some(found) = record.resolve(binding) {
                let newly_carried = match actor {
                    Actor::Organization(organization) if !record.is_of_one() => {
                        !record.carry_of(organization).contains(found.id())
                    }
                    Actor::Organization(_) | Actor::Person(_) | Actor::Authority => false,
                };
                let email_update = email
                    .as_ref()
                    .is_some_and(|next| found.provider_email() != Some(next));
                let name_update = found.provider_name() != display_name
                    && (email.is_some() || found.provider_email().is_none());
                let profile_changed =
                    !record.identity().membership.has_follower() && (email_update || name_update);
                if found.standing() == Standing::Removed {
                    Expect::Refused(Refusal::PersonRemoved)
                } else if newly_carried || profile_changed {
                    Expect::Commit
                } else {
                    Expect::Unchanged
                }
            } else if record.person(minted).is_some() {
                Expect::Refused(Refusal::PersonIdTaken)
            } else {
                Expect::Commit
            }
        }
        Change::Rename {
            person,
            display_name,
        } => match record.person(person) {
            None => Expect::Refused(Refusal::UnknownPerson),
            Some(found) if found.standing() == Standing::Removed => {
                Expect::Refused(Refusal::PersonRemoved)
            }
            Some(found) if found.admin_name() == Some(display_name) => Expect::Unchanged,
            Some(_) => Expect::Commit,
        },
        Change::Suspend { person } => standing_expect(record, person, Standing::Suspended),
        Change::Restore { person } => standing_expect(record, person, Standing::Active),
        Change::Remove { person } => standing_expect(record, person, Standing::Removed),
        Change::RecoverAdmin {
            organization,
            person,
        } => refused(
            first(&[
                (not_person, Refusal::NotPermitted),
                (record.is_of_one(), Refusal::EnterpriseOfOne),
                (!record.is_joined(organization), Refusal::NotJoined),
                (record.standing(person).is_none(), Refusal::UnknownPerson),
                (
                    record.standing(person) == Some(Standing::Removed),
                    Refusal::PersonRemoved,
                ),
                (
                    record.standing(person) != Some(Standing::Active)
                        || !record.members_of(organization).contains(person),
                    Refusal::NotMember,
                ),
            ]),
            Expect::Commit,
        ),
        Change::Offer {
            resource_org,
            subject,
            offer_revision,
        } => {
            let subject_refusal = subject_refusal(record, subject);
            match first(&[(!record.is_joined(resource_org), Refusal::NotJoined)])
                .or(subject_refusal)
            {
                Some(refusal) => Expect::Refused(refusal),
                None if record
                    .offer(resource_org, subject)
                    .max(record.withdrawn(resource_org, subject))
                    .is_some_and(|held| held >= offer_revision.get()) =>
                {
                    Expect::Unchanged
                }
                None => Expect::Commit,
            }
        }
        Change::WithdrawOffer {
            resource_org,
            subject,
            offer_revision,
        } => {
            let ends_live = record
                .offer(resource_org, subject)
                .is_some_and(|live| live <= offer_revision.get());
            let raises_mark = record.offer(resource_org, subject).is_none()
                && record
                    .withdrawn(resource_org, subject)
                    .is_none_or(|mark| mark < offer_revision.get())
                && record.holds(resource_org)
                && subject_refusal(record, subject).is_none();
            if ends_live || raises_mark {
                Expect::Commit
            } else {
                Expect::Unchanged
            }
        }
        Change::Publish { publication } => {
            if !record.is_joined(publication.organization()) {
                Expect::Refused(Refusal::NotJoined)
            } else if record
                .publication(publication.organization())
                .is_some_and(|kept| {
                    (kept.revision(), kept.origin() == publication.origin())
                        >= (publication.revision(), true)
                })
            {
                Expect::Unchanged
            } else if record
                .org(publication.organization())
                .is_some_and(|row| row.keys() != publication.keys())
            {
                Expect::Refused(Refusal::OrgKeysNotRotated)
            } else {
                Expect::Commit
            }
        }
    }
}

fn bindings_unique(record: &EnterpriseRecord) -> bool {
    let mut seen = HashSet::new();
    record
        .people()
        .flat_map(|person| person.bindings())
        .all(|binding| seen.insert(format!("{binding:?}")))
}

fn holds_after_commit(
    before: &EnterpriseRecord,
    commit: &Commit,
    change: &Change,
    holder: &OrgHolder,
) {
    let after = &commit.record;
    assert_eq!(
        after.revision().get(),
        before.revision().get() + 1,
        "{change:?}"
    );
    if let Admins::Named(_) = before_admins(after) {
        assert!(
            !after.active_admins().is_empty(),
            "no active enterprise admin after {change:?}"
        );
    }
    if let (true, Change::Join { acceptance }) = (awaits_founder(before), change) {
        assert_eq!(
            after.admins(),
            BTreeSet::from([acceptance.accepted_by.clone()]),
            "the first join makes the person who accepted the only admin"
        );
    }
    if !before.active_admins().is_empty() && !matches!(change, Change::Publish { .. }) {
        assert!(
            !after.active_admins().is_empty(),
            "the last active enterprise admin is gone after {change:?}"
        );
    }
    assert!(
        bindings_unique(after),
        "a binding resolves to two people after {change:?}"
    );
    for (resource_org, subject, mark) in before.withdrawals() {
        assert!(
            after
                .withdrawn(resource_org, subject)
                .is_some_and(|kept| kept >= mark),
            "a withdrawal mark went down after {change:?}"
        );
    }
    for (resource_org, subject, live) in before.offers() {
        assert!(
            after
                .offer(resource_org, subject)
                .max(after.withdrawn(resource_org, subject))
                .is_some_and(|seen| seen >= live),
            "an offer went back after {change:?}"
        );
    }
    for person in before.people() {
        if person.standing() == Standing::Removed {
            assert_eq!(
                after.standing(person.id()),
                Some(Standing::Removed),
                "removal undone by {change:?}"
            );
        }
    }
    for row in before.orgs() {
        let next = after.org_state(row.organization());
        let allowed = match (row.state(), next) {
            (state, Some(next)) if state == next => true,
            (OrgState::Joined, Some(OrgState::Leaving))
            | (OrgState::Leaving, Some(OrgState::Left)) => true,
            (OrgState::Left, Some(OrgState::Joined)) => matches!(change, Change::Join { .. }),
            _ => false,
        };
        assert!(allowed, "{:?} -> {next:?} by {change:?}", row.state());
    }
    for invite_name in ["i1", "i2"] {
        if let Some(found) = before.invite(&invite(invite_name)) {
            if found.status(BEFORE) == InviteStatus::Used {
                assert_eq!(
                    after
                        .invite(&invite(invite_name))
                        .map(|found| found.status(BEFORE)),
                    Some(InviteStatus::Used)
                );
            }
        }
    }
    holds_what_a_record_may_keep(after, change);
    holds_its_own_effect(before, after, change);
    match change {
        Change::Join { acceptance } => {
            assert_eq!(
                after
                    .invite(&acceptance.invite)
                    .map(|found| found.status(BEFORE)),
                Some(InviteStatus::Used),
                "an acceptance is never reused"
            );
            let retired = match holder {
                OrgHolder::Alone { of_one, .. } => Some(of_one.clone()),
                _ => None,
            };
            assert_eq!(commit.retire, retired, "the enterprise of one it left ends");
            assert!(commit.create.is_none());
        }
        Change::FinishLeave {
            organization,
            next_of_one,
        } => {
            assert!(commit.retire.is_none());
            let alone = commit
                .create
                .as_ref()
                .expect("a finished leave makes an enterprise of one in the same commit");
            assert!(alone.is_of_one() && alone.is_joined(organization));
            assert_eq!(alone.id(), next_of_one);
            assert_eq!(alone.revision(), Revision::FIRST);
            assert_eq!(alone.identity(), before.identity());
            assert_eq!(
                alone.name().as_str(),
                before.org(organization).unwrap().name().as_str()
            );
            assert_eq!(alone.offers().count(), 0);
            let carried = before.carry_of(organization);
            let facts = |person: &nessa_enterprise::domain::PersonRecord| {
                (
                    person.id().clone(),
                    person.bindings().cloned().collect::<Vec<_>>(),
                    person.email().cloned(),
                    person.display_name().clone(),
                    person.standing(),
                )
            };
            for member in &carried {
                assert_eq!(
                    alone.person(member).map(facts),
                    before.person(member).map(facts),
                    "person ids are never remapped"
                );
                assert_eq!(
                    alone.person(member).map(|person| person.changed_at()),
                    before.person(member).map(|_| Revision::FIRST),
                    "the new record's history starts at its first revision"
                );
            }
            assert!(
                alone.people().all(|person| carried.contains(person.id())),
                "a finished leave carries only the people the organization bound or handed over"
            );
            assert!(
                after.carry_of(organization).is_empty(),
                "the old enterprise forgets who a left organization carried"
            );
            holds_what_a_record_may_keep(alone, change);
        }
        _ => assert!(commit.retire.is_none() && commit.create.is_none()),
    }
}

fn holds_its_own_effect(before: &EnterpriseRecord, after: &EnterpriseRecord, change: &Change) {
    match change {
        Change::Invite {
            invite: name,
            organization_name,
            expires_at_ms,
        } => {
            let made = after.invite(name).expect("the invite is kept");
            assert_eq!(made.status(BEFORE), InviteStatus::Open);
            assert_eq!(made.organization_name(), organization_name);
            assert_eq!(made.expires_at_ms(), expires_at_ms.get());
        }
        Change::WithdrawInvite { invite: name } => assert_eq!(
            after.invite(name).map(|found| found.status(BEFORE)),
            Some(InviteStatus::Withdrawn)
        ),
        Change::Join { acceptance } => {
            assert!(after.is_joined(&acceptance.organization));
            let listed: BTreeSet<PersonId> = acceptance
                .people
                .iter()
                .map(|joining| joining.person.clone())
                .collect();
            assert_eq!(
                after.carry_of(&acceptance.organization),
                listed,
                "a join carries exactly the people it listed"
            );
            assert_eq!(
                after.org(&acceptance.organization).unwrap().keys(),
                &acceptance.keys
            );
        }
        Change::Leave { organization } | Change::RemoveOrg { organization } => {
            assert_eq!(after.org_state(organization), Some(OrgState::Leaving));
            assert!(
                before
                    .members_of(organization)
                    .is_subset(&after.carry_of(organization)),
                "the membership published before the leave is carried"
            );
        }
        Change::FinishLeave { organization, .. } => {
            assert_eq!(after.org_state(organization), Some(OrgState::Left));
            for (resource_org, subject, offer_revision) in before.offers() {
                if resource_org == organization || subject.is_team_of(organization) {
                    assert_eq!(
                        after.withdrawn(resource_org, subject),
                        Some(offer_revision),
                        "an ended offer can be replayed after {change:?}"
                    );
                }
            }
        }
        Change::SetPolicy { policy } => assert_eq!(after.default_policy(), *policy),
        Change::SetIdentity { identity } | Change::SetOwnIdentity { identity } => {
            assert_eq!(after.identity(), identity)
        }
        Change::SyncPerson {
            binding,
            listed,
            provider_role,
            ..
        } => {
            let found = after.resolve(binding).expect("synced person exists");
            assert_eq!(
                found.provider_listing(),
                provider_listing(before.resolve(binding), *listed)
            );
            assert_eq!(found.provider_role(), *provider_role);
        }
        Change::Resync {
            cursor,
            taken_at_ms,
            ..
        } => {
            assert_eq!(after.directory().caught_up, before.directory().caught_up);
            assert_eq!(after.directory().cursor, *cursor);
            assert_eq!(after.directory().resynced_at_ms, Some(*taken_at_ms));
        }
        Change::SetDirectoryCaughtUp { caught_up } => {
            assert_eq!(after.directory().caught_up, *caught_up);
        }
        Change::SetAdmins { admins } => assert_eq!(&after.admins(), admins.people()),
        Change::Bind {
            binding,
            display_name,
            minted,
            ..
        } => {
            let bound = after.resolve(binding).expect("the binding resolves");
            if before.resolve(binding).is_none() {
                assert_eq!(bound.id(), minted);
                assert_eq!(bound.display_name(), display_name);
                assert_eq!(bound.standing(), Standing::Active);
            }
        }
        Change::Rename {
            person,
            display_name,
        } => assert_eq!(after.person(person).unwrap().display_name(), display_name),
        Change::Suspend { person } => assert_eq!(after.standing(person), Some(Standing::Suspended)),
        Change::Restore { person } => assert_eq!(after.standing(person), Some(Standing::Active)),
        Change::Remove { person } => assert_eq!(after.standing(person), Some(Standing::Removed)),
        Change::RecoverAdmin {
            organization,
            person,
        } => {
            let recovery = after.recovery(organization).expect("the request is kept");
            assert_eq!(recovery.person(), person);
            assert_eq!(recovery.at_revision(), before.revision());
        }
        Change::Offer {
            resource_org,
            subject,
            offer_revision,
        } => assert_eq!(
            after.offer(resource_org, subject),
            Some(offer_revision.get())
        ),
        Change::WithdrawOffer {
            resource_org,
            subject,
            offer_revision,
        } => {
            assert_eq!(after.offer(resource_org, subject), None);
            assert_eq!(
                after.withdrawn(resource_org, subject),
                Some(offer_revision.get())
            );
            assert!(after
                .publication(resource_org)
                .is_none_or(|kept| !kept.needs().contains(subject)));
        }
        Change::Publish { publication } => {
            let organization = publication.organization();
            let kept = after
                .publication(organization)
                .expect("the publication is kept");
            assert_eq!(kept.revision(), publication.revision());
            assert_eq!(kept.members(), publication.members());
            let live: BTreeSet<ShareSubject> = publication
                .needs()
                .iter()
                .filter(|need| before.offer(organization, need).is_some())
                .cloned()
                .collect();
            assert_eq!(kept.needs(), &live);
            assert_eq!(
                after.org(organization).unwrap().origin(),
                publication.origin()
            );
        }
    }
}

fn holds_what_a_record_may_keep(record: &EnterpriseRecord, change: &Change) {
    let present = |organization: &OrganizationId| {
        matches!(
            record.org_state(organization),
            Some(OrgState::Joined | OrgState::Leaving)
        )
    };
    for row in record.orgs() {
        let organization = row.organization();
        if !present(organization) {
            assert!(
                record.publication(organization).is_none(),
                "a left organization's publication is kept after {change:?}"
            );
            assert!(
                record.recovery(organization).is_none(),
                "a left organization's recovery is kept after {change:?}"
            );
        }
        if row.state() == OrgState::Leaving {
            assert!(
                record
                    .members_of(organization)
                    .is_subset(&record.carry_of(organization)),
                "a Leaving organization's published members are not all carried after {change:?}"
            );
        }
        if let Some(publication) = record.publication(organization) {
            for need in publication.needs() {
                assert!(
                    record.offer(organization, need).is_some(),
                    "a need without a live offer is kept after {change:?}"
                );
            }
        }
    }
    for (resource_org, subject, offer_revision) in record.offers() {
        assert!(
            record
                .withdrawn(resource_org, subject)
                .is_none_or(|withdrawn| withdrawn < offer_revision),
            "a withdrawn offer is live again after {change:?}"
        );
        assert!(
            present(resource_org),
            "an offer from a left organization is kept after {change:?}"
        );
        if let ShareSubject::Team { organization, .. } = subject {
            assert!(
                present(organization),
                "an offer to a left organization's team is kept after {change:?}"
            );
        }
    }
}

fn expected_carry(
    before: &EnterpriseRecord,
    after: &EnterpriseRecord,
    actor: &Actor,
    change: &Change,
    organization: &OrganizationId,
) -> BTreeSet<PersonId> {
    let mut carried = before.carry_of(organization);
    match (change, actor) {
        (Change::Join { acceptance }, _) if acceptance.organization == *organization => acceptance
            .people
            .iter()
            .map(|joining| joining.person.clone())
            .collect(),
        (Change::Leave { organization: left } | Change::RemoveOrg { organization: left }, _)
            if left == organization =>
        {
            carried.extend(before.members_of(organization));
            carried
        }
        (
            Change::FinishLeave {
                organization: left, ..
            },
            _,
        ) if left == organization => BTreeSet::new(),
        (Change::Bind { binding, .. }, Actor::Organization(binder))
            if binder == organization && !before.is_of_one() =>
        {
            carried.extend(after.resolve(binding).map(|found| found.id().clone()));
            carried
        }
        _ => carried,
    }
}

fn holds_carry_exactly(
    before: &EnterpriseRecord,
    after: &EnterpriseRecord,
    actor: &Actor,
    change: &Change,
) {
    let organizations: BTreeSet<OrganizationId> = before
        .orgs()
        .chain(after.orgs())
        .map(|row| row.organization().clone())
        .chain(change.target_org().cloned())
        .chain(match actor {
            Actor::Organization(binder) => Some(binder.clone()),
            Actor::Person(_) | Actor::Authority => None,
        })
        .collect();
    for organization in &organizations {
        assert_eq!(
            after.carry_of(organization),
            expected_carry(before, after, actor, change, organization),
            "what {organization:?} carries after {change:?} by {actor:?}"
        );
    }
}

fn before_admins(record: &EnterpriseRecord) -> Admins {
    if record.is_of_one() {
        Admins::OfOrganization(org("unused"))
    } else if awaits_founder(record) && record.orgs().next().is_none() {
        Admins::FirstToJoin
    } else {
        Admins::Named(record.admins())
    }
}

fn holders(record: &EnterpriseRecord, change: &Change) -> Vec<OrgHolder> {
    match change {
        Change::Join { acceptance } => vec![
            true_holder(record, &acceptance.organization),
            OrgHolder::Alone {
                of_one: enterprise("solo-stale"),
                people: BTreeMap::new(),
            },
            OrgHolder::Alone {
                of_one: solo(&acceptance.organization),
                people: BTreeMap::from([(pb(), Standing::Active)]),
            },
            OrgHolder::Alone {
                of_one: solo(&acceptance.organization),
                people: BTreeMap::from([(pb(), Standing::Suspended)]),
            },
            OrgHolder::Alone {
                of_one: solo(&acceptance.organization),
                people: BTreeMap::from([(pb(), Standing::Removed)]),
            },
            OrgHolder::Held {
                by: enterprise("ent-f"),
            },
            OrgHolder::Unknown,
        ],
        _ => vec![OrgHolder::Unknown],
    }
}

fn holds_leave_due(
    before: &EnterpriseRecord,
    after: &EnterpriseRecord,
    change: &Change,
    now_ms: u64,
    max_age_ms: u64,
) {
    for row in after.orgs() {
        let due = row.leave_due_at_ms();
        assert_eq!(
            due.is_some(),
            row.state() == OrgState::Leaving,
            "a leave due time is kept exactly while Leaving after {change:?}"
        );
        let started_here = matches!(
            change,
            Change::Leave { organization } | Change::RemoveOrg { organization }
                if organization == row.organization()
        );
        let was = before
            .org(row.organization())
            .and_then(|kept| kept.leave_due_at_ms());
        if started_here {
            assert_eq!(
                due.map(|due| due.get()),
                Some(now_ms + max_age_ms + LEAVE_MARGIN_MS),
                "a leave's due time is its commit time plus the maximum age then in force plus the margin"
            );
        } else if due.is_some() {
            assert_eq!(
                due, was,
                "only the commit that starts a leave stamps its due time"
            );
        }
    }
}

fn check_all(records: &[EnterpriseRecord], person_rule: bool) -> usize {
    let mut checked = 0;
    for record in records {
        let previous = Revision::new(record.revision().get().saturating_sub(1).max(1)).unwrap();
        for (actor, change) in alphabet().into_iter().chain([founding_join()]) {
            let is_person_rule = matches!(
                change,
                Change::Bind { .. }
                    | Change::Rename { .. }
                    | Change::Suspend { .. }
                    | Change::Restore { .. }
                    | Change::Remove { .. }
                    | Change::RecoverAdmin { .. }
                    | Change::SetAdmins { .. }
            );
            if is_person_rule != person_rule {
                continue;
            }
            for holder in holders(record, &change) {
                let lookup = |_: &OrganizationId| holder.clone();
                for (now_ms, max_age_ms) in instants(record)
                    .into_iter()
                    .flat_map(|now_ms| MAX_AGES.map(|max_age_ms| (now_ms, max_age_ms)))
                {
                    let fresh = record.revision();
                    let cases = [
                        (previous, fresh, true),
                        (fresh, previous, true),
                        (fresh, fresh, false),
                        (fresh, fresh, true),
                    ];
                    for (expected, checked_at, allowed) in cases {
                        let permission = Permission {
                            allowed,
                            checked_at,
                        };
                        let decision = run(
                            record,
                            expected,
                            &actor,
                            &change,
                            permission,
                            (now_ms, max_age_ms),
                            &lookup,
                        );
                        checked += 1;
                        if expected != fresh || checked_at != fresh {
                            if fresh != previous {
                                assert_eq!(decision, Decision::Conflict, "{change:?}");
                            }
                            continue;
                        }
                        if !allowed {
                            assert_eq!(
                                decision,
                                Decision::Refused(Refusal::NotPermitted),
                                "{change:?}"
                            );
                            continue;
                        }
                        match (oracle(record, &actor, &change, &holder, now_ms), &decision) {
                            (Expect::Commit, Decision::Committed(after)) => {
                                holds_after_commit(record, after, &change, &holder);
                                holds_leave_due(record, &after.record, &change, now_ms, max_age_ms);
                                holds_carry_exactly(record, &after.record, &actor, &change);
                            }
                            (Expect::Unchanged, Decision::Unchanged) => {}
                            (Expect::Refused(want), Decision::Refused(got)) => assert_eq!(want, *got, "{change:?} on {record:?}"),
                            (_, got) => panic!("decide answered {got:?} for {change:?} with holder {holder:?} at {now_ms} on {record:?}"),
                        }
                    }
                }
            }
        }
    }
    checked
}

#[test]
fn prop_entorg_003() {
    let records = reachable();
    assert!(
        records.len() > 100,
        "only {} records reached",
        records.len()
    );
    assert!(records
        .iter()
        .any(|record| record.orgs().any(|row| row.state() == OrgState::Left)));
    assert!(records.iter().any(|record| record
        .orgs()
        .filter(|row| row.state() == OrgState::Joined)
        .count()
        == 2));
    assert!(records.iter().any(EnterpriseRecord::is_of_one));
    assert!(records
        .iter()
        .any(|record| record.is_of_one() && !record.active_admins().is_empty()));
    let person_offer = ShareSubject::Person(pc());
    assert!(records.iter().any(|record| {
        record.offer(&o1(), &person_offer) == Some(3)
            && record.withdrawn(&o1(), &person_offer).is_some()
    }));
    assert!(records.iter().any(|record| {
        record.offer(&o1(), &person_offer).is_none()
            && record.withdrawn(&o1(), &person_offer) == Some(2)
    }));
    assert!(check_all(&records, false) > 10_000);
}

#[test]
fn prop_entid_004() {
    let records = reachable();
    assert!(records
        .iter()
        .any(|record| record.standing(&pb()) == Some(Standing::Removed)));
    assert!(records
        .iter()
        .any(|record| record.recovery(&o1()).is_some()));
    assert!(check_all(&records, true) > 10_000);
}

#[test]
fn spec_visit_018_an_organization_that_moves_is_dialed_at_its_new_address() {
    let at = |origin: &str| HttpOrigin::parse(origin);
    let publish = |record: &EnterpriseRecord, revision: u64, origin: &str| {
        let publication = Published {
            origin: at(origin),
            ..Published::new(revision)
        };
        let publication = publication.build(&o1(), 9);
        let permission = Permission {
            allowed: true,
            checked_at: record.revision(),
        };
        let holder = |organization: &OrganizationId| true_holder(record, organization);
        let actor = Actor::Organization(o1());
        let change = Change::Publish { publication };
        let when = (BEFORE, MAX_AGES[0]);
        match run(
            record,
            record.revision(),
            &actor,
            &change,
            permission,
            when,
            &holder,
        ) {
            Decision::Committed(after) => Some(after.record),
            Decision::Unchanged => None,
            other => panic!("{other:?}"),
        }
    };
    let address = |record: &EnterpriseRecord| record.org(&o1()).unwrap().origin().cloned();
    let first = publish(&two_joined(), 7, "https://a.example").unwrap();
    assert_eq!(address(&first), at("https://a.example"));
    let moved = publish(&first, 7, "https://moved.example").unwrap();
    assert_eq!(address(&moved), at("https://moved.example"));
    assert!(publish(&moved, 7, "https://moved.example").is_none());
    assert!(publish(&moved, 6, "https://a.example").is_none());
}

#[test]
fn an_org_joins_only_while_no_other_enterprise_holds_it() {
    let record = served("ent-e", pa(), "sub-a");
    let admin = Actor::Person(pa());
    let mut current = record;
    for (actor, change) in [
        (
            admin.clone(),
            Change::Invite {
                invite: invite("i1"),
                organization_name: OrgName::new("One").unwrap(),
                expires_at_ms: Milliseconds::new(EXPIRES).unwrap(),
            },
        ),
        (
            admin.clone(),
            Change::Invite {
                invite: invite("i2"),
                organization_name: OrgName::new("Two").unwrap(),
                expires_at_ms: Milliseconds::new(EXPIRES).unwrap(),
            },
        ),
        (
            Actor::Organization(o1()),
            Change::Join {
                acceptance: acceptance("i1", &o1(), vec![]),
            },
        ),
        (
            Actor::Organization(o2()),
            Change::Join {
                acceptance: acceptance("i2", &o2(), vec![]),
            },
        ),
    ] {
        let permission = Permission {
            allowed: true,
            checked_at: current.revision(),
        };
        let holder = |organization: &OrganizationId| true_holder(&current, organization);
        match run(
            &current,
            current.revision(),
            &actor,
            &change,
            permission,
            (BEFORE, MAX_AGES[0]),
            &holder,
        ) {
            Decision::Committed(next) => current = next.record,
            other => panic!("{change:?} answered {other:?}"),
        }
    }
    assert!(current.is_joined(&o1()) && current.is_joined(&o2()));
    assert_eq!(current.revision().get(), 5);
    let again = Change::Join {
        acceptance: acceptance("i1", &o1(), vec![]),
    };
    let permission = Permission {
        allowed: true,
        checked_at: current.revision(),
    };
    let alone = |_: &OrganizationId| OrgHolder::Alone {
        of_one: solo(&o1()),
        people: BTreeMap::new(),
    };
    assert_eq!(
        run(
            &current,
            current.revision(),
            &Actor::Organization(o1()),
            &again,
            permission,
            (BEFORE, MAX_AGES[0]),
            &alone
        ),
        Decision::Refused(Refusal::OrganizationNotFree)
    );
}

#[test]
fn spec_entdir_007_person_stamps_never_pass_the_record() {
    let records = reachable();
    assert!(records
        .iter()
        .any(|record| record.is_of_one() && record.people().count() > 1));
    for record in &records {
        for person in record.people() {
            assert!(
                person.changed_at() <= record.revision(),
                "a person changed after the record's own revision would refuse every later directory page"
            );
        }
    }
}

fn joining(person: PersonId, subject: &str) -> JoiningPerson {
    joining_as(person, subject, Standing::Active)
}

fn joining_as(person: PersonId, subject: &str, standing: Standing) -> JoiningPerson {
    JoiningPerson {
        person,
        binding: binding(subject),
        standing,
    }
}

fn invited(record: &EnterpriseRecord, name: &str) -> EnterpriseRecord {
    let change = Change::Invite {
        invite: invite(name),
        organization_name: OrgName::new("Org").unwrap(),
        expires_at_ms: Milliseconds::new(EXPIRES).unwrap(),
    };
    let actor = Actor::Person(pa());
    committed(applied(record, &actor, &change))
}

fn applied(record: &EnterpriseRecord, actor: &Actor, change: &Change) -> Decision {
    let permission = Permission {
        allowed: true,
        checked_at: record.revision(),
    };
    let when = (BEFORE, MAX_AGES[0]);
    let nobody = |_: &OrganizationId| OrgHolder::Unknown;
    run(
        record,
        record.revision(),
        actor,
        change,
        permission,
        when,
        &nobody,
    )
}

fn joined_by(record: &EnterpriseRecord, acceptance: Acceptance) -> Decision {
    let actor = Actor::Organization(acceptance.organization.clone());
    applied(record, &actor, &Change::Join { acceptance })
}

fn committed(decision: Decision) -> EnterpriseRecord {
    match decision {
        Decision::Committed(commit) => commit.record,
        other => panic!("{other:?}"),
    }
}

#[test]
fn spec_entorg_034_first_join_names_the_admin_and_later_joins_do_not() {
    let waiting = invited(&invited(&awaiting_first_join(), "i1"), "i2");
    assert!(waiting.admins().is_empty());
    let first = Acceptance {
        accepted_by: pb(),
        ..acceptance(
            "i1",
            &o1(),
            vec![joining(pa(), "sub-a"), joining(pb(), "sub-b")],
        )
    };
    let founded = committed(joined_by(&waiting, first));
    assert_eq!(founded.admins(), BTreeSet::from([pb()]));
    let second = Acceptance {
        accepted_by: pc(),
        ..acceptance("i2", &o2(), vec![joining(pc(), "sub-c")])
    };
    let both = committed(joined_by(&founded, second));
    assert!(both.is_joined(&o1()) && both.is_joined(&o2()));
    assert_eq!(both.admins(), BTreeSet::from([pb()]));
}

#[test]
fn spec_entorg_034_first_join_needs_a_listed_active_person() {
    let waiting = invited(&awaiting_first_join(), "i1");
    let by_a_stranger = Acceptance {
        accepted_by: pb(),
        ..acceptance("i1", &o1(), vec![joining(pa(), "sub-a")])
    };
    assert!(matches!(
        joined_by(&waiting, by_a_stranger),
        Decision::Refused(Refusal::AcceptanceStale)
    ));
    let suspended = Acceptance {
        accepted_by: pa(),
        ..acceptance(
            "i1",
            &o1(),
            vec![joining_as(pa(), "sub-a", Standing::Suspended)],
        )
    };
    assert!(matches!(
        joined_by(&waiting, suspended),
        Decision::Refused(Refusal::AcceptanceStale)
    ));
}

#[test]
fn spec_entorg_034_first_admin_can_act_before_a_directory_lists_anyone() {
    for membership in [MembershipSource::Feed, MembershipSource::Listing] {
        let waiting = invited(&awaiting_first_join_with(membership), "i1");
        let first = Acceptance {
            accepted_by: pa(),
            ..acceptance(
                "i1",
                &o1(),
                vec![joining(pa(), "sub-a"), joining(pb(), "sub-b")],
            )
        };
        let founded = committed(joined_by(&waiting, first));
        assert_eq!(founded.active_admins(), BTreeSet::from([pa()]));
        assert_eq!(founded.standing(&pb()), Some(Standing::Suspended));
    }
}

#[test]
fn spec_entorg_034_unknown_organization_keeps_the_standings_it_brings() {
    let waiting = invited(&invited(&awaiting_first_join(), "i1"), "i2");
    let first = Acceptance {
        accepted_by: pa(),
        ..acceptance(
            "i1",
            &o1(),
            vec![
                joining(pa(), "sub-a"),
                joining_as(pb(), "sub-b", Standing::Suspended),
            ],
        )
    };
    let founded = committed(joined_by(&waiting, first));
    assert_eq!(founded.standing(&pb()), Some(Standing::Suspended));
    let stricter = acceptance(
        "i2",
        &o2(),
        vec![joining_as(pa(), "sub-a", Standing::Suspended)],
    );
    assert!(matches!(
        joined_by(&founded, stricter),
        Decision::Refused(Refusal::StandingRelaxed)
    ));
}

#[test]
fn spec_entorg_034_removed_by_the_organization_joins_suspended() {
    let waiting = invited(&awaiting_first_join(), "i1");
    let first = Acceptance {
        accepted_by: pa(),
        ..acceptance(
            "i1",
            &o1(),
            vec![
                joining(pa(), "sub-a"),
                joining_as(pb(), "sub-b", Standing::Removed),
            ],
        )
    };
    let founded = committed(joined_by(&waiting, first));
    assert_eq!(founded.standing(&pb()), Some(Standing::Suspended));
}

#[test]
fn spec_entid_013_second_organization_joins_with_a_shared_person() {
    let shared = PersonId::of(&binding("sub-both"));
    let with_shared = |name: &str, organization: &OrganizationId| Acceptance {
        accepted_by: shared.clone(),
        ..acceptance(
            name,
            organization,
            vec![joining(PersonId::of(&binding("sub-both")), "sub-both")],
        )
    };
    let waiting = invited(&invited(&awaiting_first_join(), "i1"), "i2");
    let first = committed(joined_by(&waiting, with_shared("i1", &o1())));
    let both = committed(joined_by(&first, with_shared("i2", &o2())));
    assert_eq!(both.people().count(), 1);
    assert!(both.carry_of(&o1()).contains(&shared) && both.carry_of(&o2()).contains(&shared));
}
