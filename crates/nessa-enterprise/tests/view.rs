mod common;

use common::*;
use nessa_auth::domain::OrganizationId;
use nessa_enterprise::domain::{
    decide, directory_page, directory_teams, fresh, not_modified, share_path, view_for,
    visitor_facts, vouch_facts, Acceptance, Actor, Change, ChangeFacts, Decision, Directory,
    DirectoryCursor, DirectoryQuery, DirectoryRefused, EnterpriseId, EnterpriseRecord,
    EnterpriseView, HeldMark, HeldStatements, JoiningPeople, Milliseconds, OrgHolder, OrgKeys,
    OrgName, OrgPolicy, OrgState, Permission, PersonId, Recovery, Revision, ShareSubject, Sharing,
    Standing, VisitorClaim, DEFAULT_MAX_AGE_MS, DIRECTORY_PAGE,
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
        max_age_ms: DEFAULT_MAX_AGE_MS,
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
                    accepted_by: person(1),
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
    if record.is_of_one() {
        for person in record.people() {
            sent.people.insert(person.id().clone());
        }
    } else {
        for person in record.carry_of(x) {
            if record.person(&person).is_some() {
                sent.people.insert(person);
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
                                assert_eq!(
                                    Some(person.clone()),
                                    record
                                        .person(person.id())
                                        .map(nessa_enterprise::domain::ViewPerson::from_record)
                                );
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
        window_key: key(9),
        toward: org("o2"),
        enterprise: enterprise("ent-e"),
        view_revision: Revision::FIRST,
        registry_revision: 7,
        groups: Vec::new(),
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

fn everyone(view: &EnterpriseView, query: &str) -> Vec<(PersonId, Vec<OrganizationId>)> {
    let query = DirectoryQuery::new(query).unwrap();
    let mut found = Vec::new();
    let mut after: Option<DirectoryCursor> = None;
    loop {
        let page = directory_page(view, &query, after.as_ref(), NOW).unwrap();
        assert!(page.people.len() <= DIRECTORY_PAGE);
        for row in &page.people {
            found.push((
                row.person.id().clone(),
                row.organizations
                    .iter()
                    .map(|entry| entry.organization.clone())
                    .collect(),
            ));
        }
        match page.after {
            Some(next) => {
                assert_eq!(page.people.len(), DIRECTORY_PAGE);
                after = Some(DirectoryCursor::parse(&next.encode()).unwrap());
            }
            None => return found,
        }
    }
}

fn found_ids(view: &EnterpriseView, query: &str) -> BTreeSet<PersonId> {
    everyone(view, query)
        .into_iter()
        .map(|(id, _)| id)
        .collect()
}

fn organizations_of(view: &EnterpriseView, person: &PersonId) -> Option<Vec<OrganizationId>> {
    everyone(view, "")
        .into_iter()
        .find(|(id, _)| id == person)
        .map(|(_, organizations)| organizations)
}

fn contract_search(view: &EnterpriseView) -> Vec<(PersonId, Vec<OrganizationId>)> {
    let own = view.organization().clone();
    let mut rows: Vec<(String, PersonId, Vec<OrganizationId>)> = view
        .people()
        .iter()
        .filter(|person| {
            person.standing() != Standing::Removed
                && view
                    .memberships()
                    .iter()
                    .any(|row| row.person == *person.id())
        })
        .map(|person| {
            let mut organizations: Vec<OrganizationId> = view
                .memberships()
                .iter()
                .filter(|row| row.person == *person.id())
                .map(|row| row.organization.clone())
                .filter(|organization| {
                    *organization == own
                        || view.org(organization).is_some_and(|entry| {
                            entry.state == OrgState::Joined
                                && entry.effective_policy.directory == Directory::Listed
                        })
                })
                .collect();
            organizations.sort_by_key(|organization| {
                (
                    *organization != own,
                    view.orgs()
                        .iter()
                        .position(|entry| entry.organization == *organization),
                )
            });
            (
                person.display_name().as_str().to_lowercase(),
                person.id().clone(),
                organizations,
            )
        })
        .collect();
    rows.sort();
    rows.into_iter()
        .map(|(_, person, organizations)| (person, organizations))
        .collect()
}

#[test]
fn prop_entdir_004() {
    let mut checked = 0;
    for o2 in [Directory::Listed, Directory::Hidden] {
        for o3 in [Directory::Listed, Directory::Hidden] {
            for o3_leaving in [false, true] {
                for offers in subsets(&subjects()) {
                    let case = Case {
                        o2,
                        o3,
                        o3_leaving,
                        offers: offers.clone(),
                        needs: offers.clone(),
                    };
                    let record = build(&case);
                    for x in ["o1", "o2", "o3"] {
                        let view = view_for(&record, &org(x), NOW, DEFAULT_MAX_AGE_MS).unwrap();
                        let found = everyone(&view, "");
                        assert_eq!(found, contract_search(&view), "search for {x}");
                        for (person, _) in &found {
                            assert!(view.person(person).is_some(), "only people the view holds");
                        }
                        checked += 1;
                    }
                }
            }
        }
    }
    assert_eq!(checked, 2 * 2 * 2 * 16 * 3);
}

fn listed_case(o2: Directory) -> Case {
    Case {
        o2,
        o3: Directory::Listed,
        o3_leaving: false,
        offers: Vec::new(),
        needs: Vec::new(),
    }
}

#[test]
fn spec_entdir_004_finds_sibling_person() {
    let view = view_for(
        &build(&listed_case(Directory::Listed)),
        &org("o1"),
        NOW,
        DEFAULT_MAX_AGE_MS,
    )
    .unwrap();
    assert_eq!(organizations_of(&view, &p(2)), Some(vec![org("o2")]));
    assert_eq!(
        organizations_of(&view, &p(4)),
        Some(vec![org("o2"), org("o3")])
    );
    assert_eq!(
        organizations_of(&view, &p(1)).unwrap().first(),
        Some(&org("o1")),
        "the caller's own organization comes first"
    );
}

#[test]
fn spec_entdir_004_hidden_org_not_found() {
    let view = view_for(
        &build(&listed_case(Directory::Hidden)),
        &org("o1"),
        NOW,
        DEFAULT_MAX_AGE_MS,
    )
    .unwrap();
    assert_eq!(organizations_of(&view, &p(2)), None);
    assert_eq!(
        organizations_of(&view, &p(4)),
        Some(vec![org("o3")]),
        "a person of a Hidden and a Listed organization shows only the Listed one"
    );
}

#[test]
fn spec_entdir_004_needed_person_still_shown() {
    let subject = ShareSubject::Person(p(2));
    let case = Case {
        offers: vec![subject.clone()],
        needs: vec![subject],
        ..listed_case(Directory::Hidden)
    };
    let view = view_for(&build(&case), &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert_eq!(
        organizations_of(&view, &p(2)),
        Some(Vec::new()),
        "a person the organization shares with stays findable, without their Hidden organization"
    );
}

fn crowd(count: u8, seed: u64) -> EnterpriseRecord {
    let mut record = joined(&["o1"]);
    let mut state = seed;
    let mut members = vec![p(1)];
    for n in 0..count {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let id = PersonId::from_bytes({
            let mut bytes = [0u8; 17];
            bytes[..8].copy_from_slice(&state.to_le_bytes());
            bytes[16] = n;
            bytes
        });
        let name = if n % 7 == 0 {
            "Same Name".to_owned()
        } else {
            format!("Person {:04}", state % 10_000)
        };
        record = commit(
            record,
            Actor::Organization(org("o1")),
            Change::Bind {
                binding: binding(&format!("crowd-{seed}-{n}")),
                email: None,
                display_name: named(&name),
                minted: id.clone(),
            },
        );
        members.push(id);
    }
    commit(
        record,
        Actor::Organization(org("o1")),
        Change::Publish {
            publication: Published {
                members,
                ..Published::new(1)
            }
            .build(&org("o1"), seed_of("o1")),
        },
    )
}

#[test]
fn spec_entdir_004_pages_of_32() {
    for seed in [1, 7, 42] {
        let view = view_for(&crowd(70, seed), &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
        let found = everyone(&view, "");
        assert_eq!(found, contract_search(&view));
        let unique: BTreeSet<_> = found.iter().map(|(id, _)| id.clone()).collect();
        assert_eq!(
            unique.len(),
            found.len(),
            "nobody comes back on a later page"
        );
        assert!(found.len() > 2 * DIRECTORY_PAGE);
        assert_eq!(found_ids(&view, "same name").len(), 10);
    }
}

#[test]
fn spec_entdir_004_stale_view_refused() {
    let view = view_for(
        &build(&listed_case(Directory::Listed)),
        &org("o1"),
        NOW,
        DEFAULT_MAX_AGE_MS,
    )
    .unwrap();
    let query = DirectoryQuery::new("").unwrap();
    assert!(directory_page(&view, &query, None, NOW + DEFAULT_MAX_AGE_MS).is_ok());
    assert_eq!(
        directory_page(&view, &query, None, NOW + DEFAULT_MAX_AGE_MS + 1).err(),
        Some(DirectoryRefused::ViewTooOld)
    );
    assert_eq!(
        directory_teams(&view, &org("o2"), NOW + DEFAULT_MAX_AGE_MS + 1).err(),
        Some(DirectoryRefused::ViewTooOld)
    );
}

#[test]
fn spec_entdir_004_query_matches_name_or_email() {
    let view = view_for(&crowd(10, 3), &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert_eq!(
        found_ids(&view, "  SAME name "),
        found_ids(&view, "same name")
    );
    assert!(found_ids(&view, "nobody-has-this").is_empty());
    let accented = commit(
        crowd(10, 3),
        Actor::Organization(org("o1")),
        Change::Bind {
            binding: binding("accented"),
            email: Some(
                nessa_enterprise::domain::VerifiedEmail::parse("JÉRÔME@Example.com").unwrap(),
            ),
            display_name: named("Someone Else"),
            minted: PersonId::from_bytes([7; 17]),
        },
    );
    let mut members: Vec<PersonId> = view
        .people()
        .iter()
        .map(|person| person.id().clone())
        .collect();
    members.push(PersonId::from_bytes([7; 17]));
    let accented = commit(
        accented,
        Actor::Organization(org("o1")),
        Change::Publish {
            publication: Published {
                members,
                ..Published::new(2)
            }
            .build(&org("o1"), seed_of("o1")),
        },
    );
    let view = view_for(&accented, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(
        found_ids(&view, "jérôme@example").contains(&PersonId::from_bytes([7; 17])),
        "an email is matched with the same case folding as the query"
    );
    assert!(DirectoryQuery::new(&"a".repeat(129)).is_err());
    assert!(DirectoryQuery::new("a\u{7}").is_err());
    assert!(DirectoryCursor::parse("zz.pe_x").is_err());
    assert!(DirectoryCursor::parse("no-dot").is_err());
    assert!(DirectoryCursor::parse("0.61.pe_x").is_err());
    assert!(DirectoryCursor::parse("+1.61.pe_x").is_err());
    assert!(DirectoryCursor::parse("1.zz.pe_x").is_err());
}

fn republish(
    record: EnterpriseRecord,
    name: &str,
    revision: u64,
    directory: Directory,
) -> EnterpriseRecord {
    let members = if name == "o2" {
        vec![p(2), p(4)]
    } else {
        vec![p(1), p(3), p(4)]
    };
    let team = if name == "o2" {
        (group("t2"), vec![p(4)])
    } else {
        (group("t3"), vec![p(3), p(4)])
    };
    commit(
        record,
        Actor::Organization(org(name)),
        Change::Publish {
            publication: Published {
                policy: policy(directory),
                members,
                teams: vec![team],
                origin: origin_of(name),
                ..Published::new(revision)
            }
            .build(&org(name), seed_of(name)),
        },
    )
}

#[test]
fn spec_entdir_005_hide_removes_from_search() {
    let record = build(&listed_case(Directory::Listed));
    let before = view_for(&record, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(found_ids(&before, "").contains(&p(2)));
    assert!(!directory_teams(&before, &org("o2"), NOW)
        .unwrap()
        .is_empty());
    let hidden = republish(record, "o2", 2, Directory::Hidden);
    let after = view_for(&hidden, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(!found_ids(&after, "").contains(&p(2)));
    assert!(directory_teams(&after, &org("o2"), NOW).unwrap().is_empty());
}

#[test]
fn spec_entdir_005_hide_keeps_shares() {
    let subject = ShareSubject::Person(p(2));
    let case = Case {
        offers: vec![subject.clone()],
        needs: vec![subject.clone()],
        ..listed_case(Directory::Listed)
    };
    let hidden = republish(build(&case), "o2", 2, Directory::Hidden);
    assert!(
        hidden.offer(&org("o1"), &subject).is_some(),
        "hiding ends no offer"
    );
    assert!(hidden
        .publication(&org("o1"))
        .unwrap()
        .needs()
        .contains(&subject));
    let view = view_for(&hidden, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(found_ids(&view, "").contains(&p(2)));
}

#[test]
fn spec_entdir_005_list_again() {
    let record = republish(
        build(&listed_case(Directory::Listed)),
        "o2",
        2,
        Directory::Hidden,
    );
    let again = republish(record, "o2", 3, Directory::Listed);
    let view = view_for(&again, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert_eq!(organizations_of(&view, &p(2)), Some(vec![org("o2")]));
    assert_eq!(directory_teams(&view, &org("o2"), NOW).unwrap().len(), 1);
}

#[test]
fn spec_entdir_007_view_changes_between_pages() {
    for seed in [5, 11] {
        let record = crowd(70, seed);
        let first = view_for(&record, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
        let query = DirectoryQuery::new("").unwrap();
        let page = directory_page(&first, &query, None, NOW).unwrap();
        let sent: BTreeSet<PersonId> = page
            .people
            .iter()
            .map(|row| row.person.id().clone())
            .collect();
        let cursor = page.after.clone().unwrap();
        let mut members: Vec<PersonId> = first
            .people()
            .iter()
            .map(|person| person.id().clone())
            .filter(|id| !sent.contains(id) || seed % 2 == 0)
            .collect();
        members.retain(|id| *id != page.people[3].person.id().clone() || seed % 2 == 1);
        let moved = commit(
            record,
            Actor::Organization(org("o1")),
            Change::Publish {
                publication: Published {
                    members,
                    ..Published::new(2)
                }
                .build(&org("o1"), seed_of("o1")),
            },
        );
        let second = view_for(&moved, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
        let mut rest = Vec::new();
        let mut after = Some(cursor);
        while let Some(at) = after {
            let next = directory_page(&second, &query, Some(&at), NOW).unwrap();
            rest.extend(next.people.iter().map(|row| row.person.id().clone()));
            after = next.after;
        }
        for person in &rest {
            assert!(!sent.contains(person), "nobody comes back on a later page");
            assert!(
                second.person(person).is_some(),
                "a later page reads only the held view"
            );
        }
        let stable: BTreeSet<PersonId> = first
            .people()
            .iter()
            .filter(|person| {
                first
                    .memberships()
                    .iter()
                    .any(|row| row.person == *person.id())
                    && second
                        .memberships()
                        .iter()
                        .any(|row| row.person == *person.id())
            })
            .map(|person| person.id().clone())
            .collect();
        let all: BTreeSet<PersonId> = sent.iter().chain(rest.iter()).cloned().collect();
        assert!(stable.is_subset(&all), "everyone both views held is found");
    }
}

#[test]
fn spec_entdir_008_sibling_teams_only_while_listed() {
    let team = ShareSubject::Team {
        organization: org("o3"),
        group: group("t3"),
    };
    let case = Case {
        offers: vec![team.clone()],
        needs: vec![team],
        ..listed_case(Directory::Listed)
    };
    let view = view_for(&build(&case), &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    let o3 = directory_teams(&view, &org("o3"), NOW).unwrap();
    assert_eq!(o3.len(), 1);
    assert_eq!(
        o3[0].members.cloned(),
        Some([p(3), p(4)].into_iter().collect()),
        "members of a team the organization shares with"
    );
    let o2 = directory_teams(&view, &org("o2"), NOW).unwrap();
    assert_eq!(o2.len(), 1);
    assert_eq!(
        o2[0].members, None,
        "a Listed team's name, but not its members"
    );
    let leaving = Case {
        o3_leaving: true,
        ..listed_case(Directory::Listed)
    };
    let view = view_for(&build(&leaving), &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(directory_teams(&view, &org("o3"), NOW).unwrap().is_empty());
    assert!(directory_teams(&view, &org("nowhere"), NOW)
        .unwrap()
        .is_empty());
}

#[test]
fn spec_entdir_004_removed_never_listed() {
    let record = build(&listed_case(Directory::Listed));
    let suspended = commit(
        record,
        Actor::Person(p(1)),
        Change::Suspend { person: p(3) },
    );
    let removed = commit(
        suspended,
        Actor::Person(p(1)),
        Change::Remove { person: p(2) },
    );
    let view = view_for(&removed, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    assert!(
        view.person(&p(2)).is_some(),
        "the view still holds the removed person"
    );
    let found = found_ids(&view, "");
    assert!(!found.contains(&p(2)), "a removed person is never listed");
    assert!(
        found.contains(&p(3)),
        "a suspended person is listed with their standing"
    );
}

#[test]
fn spec_entdir_007_rename_between_pages() {
    let query = DirectoryQuery::new("").unwrap();
    for (seed, to_front) in [(5, false), (11, true)] {
        let record = crowd(70, seed);
        let first = view_for(&record, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
        let page = directory_page(&first, &query, None, NOW).unwrap();
        let cursor = page.after.clone().unwrap();
        let renamed = if to_front {
            first
                .people()
                .iter()
                .rev()
                .find(|person| person.standing() != Standing::Removed)
                .map(|person| person.id().clone())
                .unwrap()
        } else {
            page.people[0].person.id().clone()
        };
        let name = if to_front { "aaa first" } else { "zzz last" };
        let moved = commit(
            record,
            Actor::Person(p(1)),
            Change::Rename {
                person: renamed.clone(),
                display_name: named(name),
            },
        );
        let second = view_for(&moved, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
        assert_eq!(
            directory_page(&second, &query, Some(&cursor), NOW).map(|_| ()),
            Err(DirectoryRefused::CursorStale),
            "a rename can move a person past the cursor or before it, so the old cursor is refused"
        );
        let mut seen: Vec<PersonId> = Vec::new();
        let mut after: Option<DirectoryCursor> = None;
        loop {
            let next = directory_page(&second, &query, after.as_ref(), NOW).unwrap();
            seen.extend(next.people.iter().map(|row| row.person.id().clone()));
            match next.after {
                Some(at) => after = Some(at),
                None => break,
            }
        }
        let unique: BTreeSet<PersonId> = seen.iter().cloned().collect();
        assert_eq!(
            unique.len(),
            seen.len(),
            "a search started again sends nobody twice"
        );
        assert!(unique.contains(&renamed), "and finds the renamed person");
    }
}

#[test]
fn spec_entdir_007_change_outside_the_query_keeps_the_cursor() {
    let record = crowd(100, 5);
    let first = view_for(&record, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    let query = DirectoryQuery::new("person").unwrap();
    let page = directory_page(&first, &query, None, NOW).unwrap();
    let cursor = page.after.clone().unwrap();
    let outside = first
        .people()
        .iter()
        .find(|person| person.display_name().as_str() == "Same Name")
        .map(|person| person.id().clone())
        .unwrap();
    let moved = commit(
        record,
        Actor::Person(p(1)),
        Change::Rename {
            person: outside,
            display_name: named("Other Name"),
        },
    );
    let second = view_for(&moved, &org("o1"), NOW, DEFAULT_MAX_AGE_MS).unwrap();
    let next = directory_page(&second, &query, Some(&cursor), NOW)
        .expect("a change to someone the query does not match cannot repeat or skip anyone");
    assert!(second.revision() > first.revision());
    assert!(
        next.after
            .unwrap()
            .encode()
            .starts_with(&format!("{}.", first.revision().get())),
        "every cursor of one search keeps the revision its first page was read from, so someone changed while out of view is caught when they come back"
    );
}
