mod common;

use common::*;
use nessa_auth::domain::OrganizationId;
use nessa_enterprise::domain::{
    apply_view, decide, fresh, not_modified, share_path, view_for, visitor_facts, vouch_facts,
    Acceptance, Actor, Change, ChangeFacts, Decision, Directory, Dropped, EnterpriseId,
    EnterpriseRecord, EnterpriseView, HeldMark, HeldStatements, JoiningPeople, Milliseconds,
    OrgHolder, OrgKeys, OrgName, OrgPolicy, OrgState, Permission, PersonId, PinnedKeys, Recovery,
    Revision, ShareSubject, Sharing, ViewApplied, VisitorClaim, DEFAULT_MAX_AGE_MS,
};
use nessa_types::http_origin::HttpOrigin;
use std::collections::BTreeSet;

const NOW: u64 = 10_000;

fn p(seed: u8) -> PersonId {
    person(seed)
}

fn commit(record: EnterpriseRecord, actor: Actor, change: Change) -> EnterpriseRecord {
    let permission = Permission {
        allowed: true,
        checked_at: record.revision(),
    };
    let solo = |organization: &OrganizationId| OrgHolder::Alone {
        of_one: enterprise(&format!("solo-{}", organization.as_str())),
        people: std::collections::BTreeMap::new(),
    };
    let facts = ChangeFacts {
        actor: &actor,
        permission,
        now_ms: 0,
        holder: &solo,
    };
    match decide(&record, record.revision(), &change, &facts) {
        Decision::Committed(next) => next.record,
        other => panic!("{change:?} answered {other:?}"),
    }
}

fn joined(names: &[&str]) -> EnterpriseRecord {
    let mut record = served("ent-e", p(1), "sub-1");
    let admin = Actor::Person(p(1));
    for name in names {
        let invite_name = format!("i-{name}");
        record = commit(
            record,
            admin.clone(),
            Change::Invite {
                invite: invite(&invite_name),
                organization_name: OrgName::new(*name).unwrap(),
                expires_at_ms: Milliseconds::new(1_000).unwrap(),
            },
        );
        record = commit(
            record,
            Actor::Organization(org(name)),
            Change::Join {
                acceptance: Acceptance {
                    invite: invite(&invite_name),
                    enterprise: enterprise("ent-e"),
                    organization: org(name),
                    current_enterprise: enterprise(&format!("solo-{name}")),
                    keys: keys(seed_of(name)),
                    origin: None,
                    people: JoiningPeople::default(),
                },
            },
        );
    }
    for seed in 2..=4 {
        record = commit(
            record,
            Actor::Organization(org(names[0])),
            Change::Bind {
                binding: binding(&format!("sub-{seed}")),
                email: None,
                display_name: named("P"),
                minted: p(seed),
            },
        );
    }
    record
}

fn seed_of(name: &str) -> u8 {
    match name {
        "o1" => 21,
        "o2" => 22,
        _ => 23,
    }
}

fn origin_of(name: &str) -> Option<HttpOrigin> {
    (name == "o2").then(|| HttpOrigin::parse("https://o2.example:8443").unwrap())
}

fn offer_revision_of(subject: &ShareSubject) -> u64 {
    subjects()
        .iter()
        .position(|known| known == subject)
        .map_or(1, |index| 3 + 2 * index as u64)
}

fn policy(directory: Directory) -> Option<OrgPolicy> {
    Some(OrgPolicy {
        directory,
        ..OrgPolicy::OPEN
    })
}

struct Case {
    o2: Directory,
    o3: Directory,
    o3_leaving: bool,
    offers: Vec<ShareSubject>,
    needs: Vec<ShareSubject>,
}

fn subjects() -> Vec<ShareSubject> {
    vec![
        ShareSubject::Person(p(2)),
        ShareSubject::Person(p(3)),
        ShareSubject::Team {
            organization: org("o2"),
            group: group("t2"),
        },
        ShareSubject::Team {
            organization: org("o3"),
            group: group("t3"),
        },
    ]
}

fn subsets(items: &[ShareSubject]) -> Vec<Vec<ShareSubject>> {
    (0..1u32 << items.len())
        .map(|mask| {
            items
                .iter()
                .enumerate()
                .filter(|(index, _)| mask & (1 << index) != 0)
                .map(|(_, item)| item.clone())
                .collect()
        })
        .collect()
}

fn build(case: &Case) -> EnterpriseRecord {
    let mut record = joined(&["o1", "o2", "o3"]);
    let publish = |record: EnterpriseRecord, name: &str, published: Published| {
        commit(
            record,
            Actor::Organization(org(name)),
            Change::Publish {
                publication: Published {
                    origin: origin_of(name),
                    ..published
                }
                .build(&org(name), seed_of(name)),
            },
        )
    };
    record = publish(
        record,
        "o2",
        Published {
            policy: policy(case.o2),
            members: vec![p(2), p(4)],
            teams: vec![(group("t2"), vec![p(4)])],
            ..Published::new(1)
        },
    );
    record = publish(
        record,
        "o3",
        Published {
            policy: policy(case.o3),
            members: vec![p(1), p(3), p(4)],
            teams: vec![(group("t3"), vec![p(3), p(4)])],
            ..Published::new(1)
        },
    );
    for subject in &case.offers {
        record = commit(
            record,
            Actor::Organization(org("o1")),
            Change::Offer {
                resource_org: org("o1"),
                subject: subject.clone(),
                offer_revision: Revision::new(offer_revision_of(subject)).unwrap(),
            },
        );
    }
    record = publish(
        record,
        "o1",
        Published {
            members: vec![p(1)],
            needs: case.needs.clone(),
            teams: vec![(group("t1"), vec![p(1)])],
            ..Published::new(1)
        },
    );
    if !case.o3_leaving {
        record = commit(
            record,
            Actor::Person(p(1)),
            Change::RecoverAdmin {
                organization: org("o3"),
                person: p(3),
            },
        );
    }
    if case.o3_leaving {
        record = commit(
            record,
            Actor::Organization(org("o3")),
            Change::Leave {
                organization: org("o3"),
            },
        );
    }
    record
}

#[derive(Debug, Eq, PartialEq)]
struct OrgSeen {
    organization: OrganizationId,
    name: String,
    keys: OrgKeys,
    origin: Option<HttpOrigin>,
    state: OrgState,
    policy: OrgPolicy,
}

#[derive(Debug, Eq, PartialEq)]
struct Sent {
    people: BTreeSet<PersonId>,
    memberships: BTreeSet<(PersonId, OrganizationId)>,
    teams: BTreeSet<(OrganizationId, String, String)>,
    team_members: BTreeSet<(OrganizationId, String, BTreeSet<PersonId>)>,
    offers: BTreeSet<(OrganizationId, ShareSubject, u64)>,
    orgs: Vec<OrgSeen>,
    recovery: Option<Recovery>,
}

fn contract_view(record: &EnterpriseRecord, x: &OrganizationId) -> Sent {
    let orgs: Vec<OrganizationId> = ["o1", "o2", "o3"].iter().map(|name| org(name)).collect();
    let people: Vec<PersonId> = (1..=4).map(p).collect();
    let joined = |o: &OrganizationId| record.org_state(o) == Some(OrgState::Joined);
    let listed = |o: &OrganizationId| record.policy_of(o).directory == Directory::Listed;
    let member = |o: &OrganizationId, person: &PersonId| record.members_of(o).contains(person);
    let needs: Vec<ShareSubject> = record
        .publication(x)
        .map(|kept| kept.needs().iter().cloned().collect())
        .unwrap_or_default();
    let team_of = |o: &OrganizationId, team: &nessa_auth::domain::GroupId| {
        record
            .publication(o)
            .and_then(|kept| kept.team_members().get(team).cloned())
    };
    let needed = |person: &PersonId| {
        needs.iter().any(|need| match need {
            ShareSubject::Person(named) => named == person,
            ShareSubject::Team {
                organization,
                group: team,
            } => {
                joined(organization)
                    && team_of(organization, team).is_some_and(|members| members.contains(person))
            }
        })
    };
    let sibling = |o: &OrganizationId| o != x && joined(o);
    let row_sent = |person: &PersonId, o: &OrganizationId| {
        (o == x && member(o, person))
            || (sibling(o) && member(o, person) && (listed(o) || needed(person)))
    };
    let mut sent = Sent {
        people: BTreeSet::new(),
        memberships: BTreeSet::new(),
        teams: BTreeSet::new(),
        team_members: BTreeSet::new(),
        offers: BTreeSet::new(),
        orgs: Vec::new(),
        recovery: record.recovery(x).cloned(),
    };
    for person in &people {
        for o in &orgs {
            if row_sent(person, o) {
                sent.memberships.insert((person.clone(), o.clone()));
                sent.people.insert(person.clone());
            }
        }
    }
    for o in &orgs {
        if let Some(row) = record.org(o).filter(|row| row.state() != OrgState::Left) {
            sent.orgs.push(OrgSeen {
                organization: o.clone(),
                name: row.name().as_str().to_owned(),
                keys: row.keys().clone(),
                origin: row.origin().cloned(),
                state: row.state(),
                policy: record.policy_of(o),
            });
        }
        if o == x || (joined(o) && listed(o)) {
            for (team, name) in record
                .publication(o)
                .iter()
                .flat_map(|kept| kept.teams().iter())
            {
                sent.teams.insert((
                    o.clone(),
                    team.as_str().to_owned(),
                    name.as_str().to_owned(),
                ));
            }
        }
    }
    for need in &needs {
        if let ShareSubject::Team {
            organization,
            group: team,
        } = need
        {
            if let Some(members) = team_of(organization, team).filter(|_| joined(organization)) {
                sent.team_members
                    .insert((organization.clone(), team.as_str().to_owned(), members));
            }
        }
    }
    for (resource_org, subject, revision) in record.offers() {
        let to_x = match subject {
            ShareSubject::Person(person) => member(x, person),
            ShareSubject::Team { organization, .. } => organization == x,
        };
        if to_x {
            sent.offers
                .insert((resource_org.clone(), subject.clone(), revision));
        }
    }
    sent
}

fn sent_by(view: &EnterpriseView) -> Sent {
    Sent {
        people: view
            .people()
            .iter()
            .map(|record| record.id().clone())
            .collect(),
        memberships: view
            .memberships()
            .iter()
            .map(|row| (row.person.clone(), row.organization.clone()))
            .collect(),
        teams: view
            .teams()
            .iter()
            .map(|team| {
                (
                    team.organization.clone(),
                    team.group.as_str().to_owned(),
                    team.name.as_str().to_owned(),
                )
            })
            .collect(),
        team_members: view
            .team_members()
            .iter()
            .map(|team| {
                (
                    team.organization.clone(),
                    team.group.as_str().to_owned(),
                    team.members.clone(),
                )
            })
            .collect(),
        offers: view
            .offers()
            .iter()
            .map(|offer| {
                (
                    offer.resource_org.clone(),
                    offer.subject.clone(),
                    offer.offer_revision,
                )
            })
            .collect(),
        orgs: view
            .orgs()
            .iter()
            .map(|entry| OrgSeen {
                organization: entry.organization.clone(),
                name: entry.name.as_str().to_owned(),
                keys: entry.keys.clone(),
                origin: entry.origin.clone(),
                state: entry.state,
                policy: entry.effective_policy,
            })
            .collect(),
        recovery: view.recovery().cloned(),
    }
}

#[test]
fn prop_entorg_006() {
    let mut checked = 0;
    for o2 in [Directory::Listed, Directory::Hidden] {
        for o3 in [Directory::Listed, Directory::Hidden] {
            for o3_leaving in [false, true] {
                for offers in subsets(&subjects()) {
                    for needs in subsets(&subjects()) {
                        let case = Case {
                            o2,
                            o3,
                            o3_leaving,
                            offers: offers.clone(),
                            needs: needs.clone(),
                        };
                        let record = build(&case);
                        let kept: BTreeSet<_> =
                            record.publication(&org("o1")).unwrap().needs().clone();
                        let want: BTreeSet<_> = needs
                            .iter()
                            .filter(|need| offers.contains(need))
                            .cloned()
                            .collect();
                        assert_eq!(kept, want, "needs are kept only with a live offer");
                        for x in ["o1", "o2", "o3"] {
                            let x = org(x);
                            let view = view_for(&record, &x, NOW, DEFAULT_MAX_AGE_MS).unwrap();
                            assert_eq!(
                                sent_by(&view),
                                contract_view(&record, &x),
                                "view for {x:?}"
                            );
                            for person in view.people() {
                                assert_eq!(Some(person), record.person(person.id()));
                            }
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(checked, 2 * 2 * 2 * 16 * 16 * 3);
}

#[test]
fn a_needed_person_of_a_hidden_org_keeps_their_row() {
    let case = Case {
        o2: Directory::Hidden,
        o3: Directory::Listed,
        o3_leaving: false,
        offers: vec![ShareSubject::Team {
            organization: org("o2"),
            group: group("t2"),
        }],
        needs: vec![ShareSubject::Team {
            organization: org("o2"),
            group: group("t2"),
        }],
    };
    let view = view_for(&build(&case), &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(view.is_member(&p(4), &org("o2")));
    assert!(!view.is_member(&p(2), &org("o2")));
    assert!(view
        .teams()
        .iter()
        .all(|team| team.organization != org("o2")));
    assert_eq!(view.team_members().len(), 1);
}

#[test]
fn withdrawing_an_offer_drops_its_need_in_the_same_commit() {
    let subject = ShareSubject::Person(p(2));
    let case = Case {
        o2: Directory::Hidden,
        o3: Directory::Listed,
        o3_leaving: false,
        offers: vec![subject.clone()],
        needs: vec![subject.clone()],
    };
    let record = build(&case);
    let record = commit(
        record,
        Actor::Organization(org("o1")),
        Change::WithdrawOffer {
            resource_org: org("o1"),
            subject: subject.clone(),
            offer_revision: Revision::new(offer_revision_of(&subject)).unwrap(),
        },
    );
    assert!(record.publication(&org("o1")).unwrap().needs().is_empty());
    let view = view_for(&record, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(!view.is_member(&p(2), &org("o2")));
}

fn view_at(revision: u64, issued_at_ms: u64) -> EnterpriseView {
    let record = joined(&["o1", "o2"]);
    let mut parts = view_for(&record, &org("o1"), issued_at_ms, DEFAULT_MAX_AGE_MS)
        .unwrap()
        .into_parts();
    parts.revision = Revision::new(revision).unwrap();
    EnterpriseView::new(parts)
}

fn of_enterprise(view: EnterpriseView, enterprise: EnterpriseId) -> EnterpriseView {
    let mut parts = view.into_parts();
    parts.enterprise = enterprise;
    EnterpriseView::new(parts)
}

#[test]
fn an_organization_applies_only_a_newer_view_under_a_pinned_key() {
    let pinned = PinnedKeys::new(enterprise("ent-e"), org("o1"), [key(1)]);
    let held = view_at(5, 100);
    let applied = |incoming: &EnterpriseView, signer: u8| {
        apply_view(Some(&held), incoming, &key(signer), &pinned)
    };
    assert_eq!(
        applied(&view_at(6, 50), 2),
        ViewApplied::Dropped(Dropped::UnknownKey)
    );
    assert_eq!(
        applied(&view_at(4, 500), 1),
        ViewApplied::Dropped(Dropped::Older)
    );
    assert_eq!(
        applied(&view_at(5, 100), 1),
        ViewApplied::Dropped(Dropped::NotNewer)
    );
    assert!(matches!(
        applied(&view_at(5, 101), 1),
        ViewApplied::Applied(_)
    ));
    assert!(matches!(
        applied(&view_at(6, 1), 1),
        ViewApplied::Applied(_)
    ));
    let other = of_enterprise(view_at(6, 200), enterprise("ent-other"));
    assert_eq!(
        applied(&other, 1),
        ViewApplied::Dropped(Dropped::OtherEnterprise)
    );
    assert!(matches!(
        apply_view(None, &view_at(1, 1), &key(1), &pinned),
        ViewApplied::Applied(_)
    ));
    let first_of_other_enterprise = of_enterprise(view_at(1, 1), enterprise("ent-other"));
    assert_eq!(
        apply_view(None, &first_of_other_enterprise, &key(1), &pinned),
        ViewApplied::Dropped(Dropped::OtherEnterprise)
    );
    let record = joined(&["o1", "o2"]);
    let sibling = view_for(&record, &org("o2"), 1, DEFAULT_MAX_AGE_MS).unwrap();
    assert_eq!(
        apply_view(None, &sibling, &key(1), &pinned),
        ViewApplied::Dropped(Dropped::OtherOrganization)
    );
}

#[test]
fn a_view_is_fresh_up_to_its_maximum_age() {
    let view = view_at(1, NOW);
    assert!(fresh(&view, NOW + DEFAULT_MAX_AGE_MS));
    assert!(!fresh(&view, NOW + DEFAULT_MAX_AGE_MS + 1));
    assert!(fresh(&view, NOW - 1));
}

fn visitor_view(o1_sharing_in: Sharing) -> (EnterpriseRecord, EnterpriseView) {
    let mut record = joined(&["o1", "o2"]);
    record = commit(
        record,
        Actor::Organization(org("o1")),
        Change::Publish {
            publication: Published {
                members: vec![p(2)],
                policy: Some(OrgPolicy {
                    sharing_in: o1_sharing_in,
                    ..OrgPolicy::OPEN
                }),
                ..Published::new(1)
            }
            .build(&org("o1"), seed_of("o1")),
        },
    );
    record = commit(
        record,
        Actor::Organization(org("o2")),
        Change::Publish {
            publication: Published {
                members: vec![p(3)],
                ..Published::new(1)
            }
            .build(&org("o2"), seed_of("o2")),
        },
    );
    let view = view_for(&record, &org("o2"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    (record, view)
}

fn claim() -> VisitorClaim {
    VisitorClaim {
        signer: org("o1"),
        person: p(2),
        toward: org("o2"),
        enterprise: enterprise("ent-e"),
        view_revision: Revision::FIRST,
        registry_revision: 7,
        issued_at_ms: NOW,
        until_ms: NOW + 300_000,
    }
}

#[test]
fn visitor_facts_name_each_condition_of_admission() {
    let (_, view) = visitor_view(Sharing::On);
    let held = HeldStatements::default();
    let facts = visitor_facts(&view, &held, &claim(), NOW + 1);
    assert!(facts.same_enterprise && facts.signer_joined && facts.active_member_of_signer);
    assert!(
        facts.toward_here
            && facts.current
            && facts.newest
            && facts.view_fresh
            && facts.signer_sharing_in
    );
    assert!(
        !visitor_facts(
            &view,
            &held,
            &VisitorClaim {
                toward: org("o1"),
                ..claim()
            },
            NOW
        )
        .toward_here
    );
    assert!(
        !visitor_facts(
            &view,
            &held,
            &VisitorClaim {
                person: p(3),
                ..claim()
            },
            NOW
        )
        .active_member_of_signer
    );
    assert!(
        !visitor_facts(
            &view,
            &held,
            &VisitorClaim {
                signer: org("o2"),
                person: p(3),
                ..claim()
            },
            NOW
        )
        .signer_joined
    );
    assert!(!visitor_facts(&view, &held, &claim(), NOW + 300_000).current);
    assert!(!visitor_facts(&view, &held, &claim(), NOW + DEFAULT_MAX_AGE_MS + 1).view_fresh);
    let newer = held.keep(&VisitorClaim {
        registry_revision: 8,
        ..claim()
    });
    assert!(!visitor_facts(&view, &newer, &claim(), NOW).newest);
    assert!(
        !visitor_facts(
            &view,
            &held,
            &VisitorClaim {
                enterprise: enterprise("ent-x"),
                ..claim()
            },
            NOW
        )
        .same_enterprise
    );
    let (_, closed) = visitor_view(Sharing::Off);
    assert!(!visitor_facts(&closed, &held, &claim(), NOW).signer_sharing_in);
}

#[test]
fn vouch_facts_need_a_joined_target_an_active_member_and_a_fresh_view() {
    let (record, _) = visitor_view(Sharing::On);
    let home = view_for(&record, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    let facts = vouch_facts(&home, &p(2), &org("o2"), NOW);
    assert!(facts.target_joined && facts.active_member_here && facts.view_fresh);
    assert!(!vouch_facts(&home, &p(3), &org("o2"), NOW).active_member_here);
    assert!(!vouch_facts(&home, &p(2), &org("o1"), NOW).target_joined);
    let suspended = commit(
        record,
        Actor::Person(p(1)),
        Change::Suspend { person: p(2) },
    );
    let home = view_for(&suspended, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(!vouch_facts(&home, &p(2), &org("o2"), NOW).active_member_here);
}

#[test]
fn a_person_share_keeps_its_path_only_through_a_joined_sibling_with_sharing_in() {
    let (record, view) = visitor_view(Sharing::On);
    assert!(share_path(&view, &ShareSubject::Person(p(2))));
    assert!(share_path(&view, &ShareSubject::Person(p(3))));
    assert!(share_path(
        &view,
        &ShareSubject::Team {
            organization: org("o1"),
            group: group("t")
        }
    ));
    let (_, closed) = visitor_view(Sharing::Off);
    assert!(!share_path(&closed, &ShareSubject::Person(p(2))));
    let leaving = commit(
        record,
        Actor::Organization(org("o1")),
        Change::Leave {
            organization: org("o1"),
        },
    );
    let view = view_for(&leaving, &org("o2"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(!share_path(&view, &ShareSubject::Person(p(2))));
    assert!(!share_path(
        &view,
        &ShareSubject::Team {
            organization: org("o1"),
            group: group("t")
        }
    ));
}

#[test]
fn a_refresh_mark_from_another_enterprise_never_answers_not_modified() {
    let record = joined(&["o1", "o2"]);
    let mark = |enterprise: EnterpriseId| HeldMark {
        enterprise,
        revision: record.revision(),
        issued_at_ms: NOW,
    };
    let own = mark(record.id().clone());
    assert!(not_modified(
        Some(&own),
        &record,
        NOW + 1,
        DEFAULT_MAX_AGE_MS
    ));
    let other = mark(enterprise("ent-other"));
    assert!(!not_modified(
        Some(&other),
        &record,
        NOW + 1,
        DEFAULT_MAX_AGE_MS
    ));
}

#[test]
fn a_view_names_its_enterprise_and_says_whether_it_is_of_one() {
    let solo = of_one("solo-o1", &org("o1"), 1);
    let view = view_for(&solo, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(view.of_one());
    assert_eq!(view.name().as_str(), "o1");
    let served = joined(&["o1", "o2"]);
    let view = view_for(&served, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(!view.of_one());
    assert_eq!(view.name().as_str(), "Acme");
}
