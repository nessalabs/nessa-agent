use nessa_auth_ports::{domain::OrganizationId, domain::Owner, domain::PrincipalId};
use nessa_issues::domain::ThreadId;
use nessa_model_egress::domain::CostMicros;

use super::*;

const ORGANIZATION: &str = "organization";

fn organization() -> OrganizationId {
    OrganizationId::new(ORGANIZATION).unwrap()
}

fn person(name: &str) -> PrincipalId {
    PrincipalId::new(name).unwrap()
}

fn team(id: &str) -> Owner {
    Owner::new(organization(), OwnerRef::parse("group", id).unwrap())
}

fn own(name: &str) -> Owner {
    Owner::person(organization(), person(name))
}

fn made(owner: &Owner, creator: &str, count: u32) -> CreationCount {
    CreationCount {
        owner: owner.clone(),
        creator: person(creator),
        count,
    }
}

fn spent(key: &str, cost: i64) -> UsageTotal {
    UsageTotal {
        key: key.into(),
        cost: CostMicros::new(cost).unwrap(),
        requests: 1,
        turns: 1,
        conversations: 1,
    }
}

fn worked(owner: &Owner, actor: Actor, created: u32, closed: u32) -> IssueActivity {
    IssueActivity {
        owner: owner.clone(),
        actor,
        created,
        closed,
    }
}

#[test]
fn spec_usesum_004_every_count_lands_once_and_pages_split_the_rows() {
    let (red, blue, mine) = (team("grp_red"), team("grp_blue"), own("alice"));
    let alice = || Actor::Person(person("alice"));
    let agent = || Actor::Thread(ThreadId::new("t1").unwrap());
    let creations = [
        made(&red, "alice", 1),
        made(&red, "bob", 2),
        made(&blue, "alice", 4),
        made(&mine, "alice", 8),
    ];
    let activity = [
        worked(&red, alice(), 1, 16),
        worked(&red, agent(), 2, 32),
        worked(&blue, Actor::Person(person("bob")), 4, 64),
        worked(&mine, alice(), 8, 128),
    ];
    let groupings = [
        UsageGrouping::Organization,
        UsageGrouping::Team,
        UsageGrouping::Person { team: None },
        UsageGrouping::Person {
            team: Some("grp_red".into()),
        },
    ];
    for mask in 0u32..256 {
        let picked = |at: u32| mask & (1 << at) != 0;
        let chosen_creations: Vec<_> = (0..4)
            .filter(|at| picked(*at))
            .map(|at| creations[at as usize].clone())
            .collect();
        let chosen_activity: Vec<_> = (0..4)
            .filter(|at| picked(at + 4))
            .map(|at| activity[at as usize].clone())
            .collect();
        for by in &groupings {
            let in_scope = |owner: &Owner| match by {
                UsageGrouping::Person { team: Some(team) } => {
                    *owner.subject() == OwnerRef::parse("group", team).unwrap()
                }
                _ => true,
            };
            let ledger_rows = match by {
                UsageGrouping::Organization => vec![spent(ORGANIZATION, 9)],
                UsageGrouping::Team => vec![spent("grp_green", 4), spent("grp_red", 5)],
                UsageGrouping::Person { .. } => vec![spent("alice", 2), spent("zed", 7)],
            };
            let sources = Sources {
                rows: ledger_rows.clone(),
                total: spent("", 9),
                activity: chosen_activity.clone(),
                creations: chosen_creations.clone(),
            };
            let summary = summarize(ORGANIZATION, None, by, &sources);
            let rooted = summarize(ORGANIZATION, Some("grp_red"), by, &sources);
            assert_eq!(rooted.total, summary.total);
            let mut kept = summary.rows.clone();
            if *by == UsageGrouping::Team {
                kept.remove("grp_red");
            }
            assert_eq!(rooted.rows, kept, "{by:?} {mask}");
            let chats: u64 = chosen_creations
                .iter()
                .filter(|each| in_scope(&each.owner))
                .map(|each| u64::from(each.count))
                .sum();
            let (created, closed) = chosen_activity
                .iter()
                .filter(|each| in_scope(&each.owner))
                .fold((0, 0), |(created, closed), each| {
                    (
                        created + u64::from(each.created),
                        closed + u64::from(each.closed),
                    )
                });
            assert_eq!(
                (
                    summary.total.chats_created,
                    summary.total.issues_created,
                    summary.total.issues_closed
                ),
                (chats, created, closed),
                "{by:?} {mask}"
            );
            assert_eq!(summary.total.cost, 9);
            let sum = |pick: fn(&Counts) -> u64| summary.rows.values().map(pick).sum::<u64>();
            let row_chats = sum(|row| row.chats_created);
            let row_closed = sum(|row| row.issues_closed);
            match by {
                UsageGrouping::Organization => {
                    assert_eq!(summary.rows.len(), 1);
                    assert_eq!(summary.rows[ORGANIZATION], summary.total);
                }
                UsageGrouping::Team => {
                    let grouped: u64 = chosen_creations
                        .iter()
                        .filter(|each| matches!(each.owner.subject(), OwnerRef::Group(_)))
                        .map(|each| u64::from(each.count))
                        .sum();
                    assert_eq!(row_chats, grouped);
                    assert!(!summary.rows.contains_key("alice"));
                }
                UsageGrouping::Person { .. } => {
                    assert_eq!(row_chats, chats);
                    let by_people: u64 = chosen_activity
                        .iter()
                        .filter(|each| {
                            in_scope(&each.owner) && matches!(each.actor, Actor::Person(_))
                        })
                        .map(|each| u64::from(each.closed))
                        .sum();
                    assert_eq!(row_closed, by_people);
                    assert!(!summary.rows.contains_key("t1"));
                }
            }
            assert_eq!(
                sum(|row| row.cost),
                ledger_rows
                    .iter()
                    .map(|row| row.cost.get() as u64)
                    .sum::<u64>()
            );
            for size in 1..=summary.rows.len() + 1 {
                let mut seen = BTreeMap::new();
                let mut cursor: Option<String> = None;
                let wire_rows: Vec<(String, serde_json::Value)> = summary
                    .rows
                    .iter()
                    .map(|(key, counts)| {
                        let row = wire(
                            BudgetScopeRef {
                                kind: "person".into(),
                                id: Some(key.clone()),
                            },
                            counts,
                        )
                        .unwrap();
                        (key.clone(), serde_json::to_value(row).unwrap())
                    })
                    .collect();
                loop {
                    let (found, next) = nessa_gateway_frame::page(
                        wire_rows.clone(),
                        cursor.as_deref(),
                        size,
                        usize::MAX / 2,
                    )
                    .unwrap();
                    assert!(found.len() <= size);
                    for row in found {
                        let key = row["subject"]["id"].as_str().unwrap().to_owned();
                        assert!(seen.insert(key, row).is_none());
                    }
                    match next {
                        Some(next) => cursor = Some(next),
                        None => break,
                    }
                }
                let expected: BTreeMap<String, serde_json::Value> = wire_rows.into_iter().collect();
                assert_eq!(seen, expected, "{by:?} {mask} pages of {size}");
            }
        }
    }
}
