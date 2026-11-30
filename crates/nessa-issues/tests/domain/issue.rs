use super::*;
use crate::domain::Labels;

fn thread(name: &str) -> ThreadId {
    ThreadId::new(name).unwrap()
}

fn fresh() -> Issue {
    Issue {
        id: IssueId::new("iss_1").unwrap(),
        number: IssueNumber::new(1).unwrap(),
        project: ProjectId::new("default").unwrap(),
        title: Title::new("Fix the gateway").unwrap(),
        description: Description::default(),
        status: Status::Todo,
        priority: Priority::None,
        labels: Labels::default(),
        parent: None,
        external: Vec::new(),
        mirror_of: None,
        created_by: Actor::Person(nessa_auth::domain::PrincipalId::new("p").unwrap()),
        created_at: 0,
        updated_at: 0,
        version: 0,
        lead: None,
        helpers: Vec::new(),
        change_seq: 0,
        description_source_bytes: None,
        tally: crate::domain::Tally::default(),
    }
}

#[test]
fn handing_from_todo_starts_the_work_and_moves_the_version() {
    let issue = fresh();
    let change = issue.hand_to(0, thread("t1"), 5).unwrap();
    assert_eq!(change.issue.status, Status::Working);
    assert_eq!(change.issue.version, 1);
    assert_eq!(change.issue.role_of(&thread("t1")), Some(Role::Lead));
    assert!(change.ended.is_empty());
}

#[test]
fn handing_on_ends_the_old_lead_and_a_helper_handed_the_lead_stops_helping() {
    let issue = fresh().hand_to(0, thread("t1"), 1).unwrap().issue;
    let issue = issue.add_helper(1, thread("t2"), 2).unwrap().issue;
    let change = issue.hand_to(2, thread("t2"), 3).unwrap();
    assert_eq!(change.issue.role_of(&thread("t2")), Some(Role::Lead));
    assert_eq!(change.issue.role_of(&thread("t1")), None);
    assert!(change.issue.helpers.is_empty());
    let ended: Vec<_> = change
        .ended
        .iter()
        .map(|(a, why)| (a.thread.as_str().to_owned(), *why))
        .collect();
    assert_eq!(
        ended,
        vec![
            ("t1".to_owned(), EndReason::HandedOff),
            ("t2".to_owned(), EndReason::HandedOff)
        ]
    );
}

#[test]
fn a_write_based_on_an_old_version_is_refused() {
    let issue = fresh().hand_to(0, thread("t1"), 1).unwrap().issue;
    assert_eq!(
        issue.agent_move(0, AgentMove::Submit, 2),
        Err(IssueRefusal::Stale)
    );
    assert_eq!(
        issue.add_helper(0, thread("t2"), 2),
        Err(IssueRefusal::Stale)
    );
}

#[test]
fn closing_ends_every_assignment_and_a_closed_issue_takes_no_work() {
    let issue = fresh().hand_to(0, thread("t1"), 1).unwrap().issue;
    let issue = issue.add_helper(1, thread("t2"), 2).unwrap().issue;
    let change = issue.person_move(2, PersonMove::Close, 3).unwrap();
    assert_eq!(change.issue.status, Status::Done);
    assert!(change.issue.assigned().next().is_none());
    assert_eq!(change.ended.len(), 2);
    assert!(change
        .ended
        .iter()
        .all(|(_, why)| *why == EndReason::Closed));
    let closed = change.issue;
    assert_eq!(
        closed.hand_to(3, thread("t1"), 4),
        Err(IssueRefusal::Closed)
    );
    assert_eq!(
        closed.agent_move(3, AgentMove::Submit, 4),
        Err(IssueRefusal::Closed)
    );
    let reopened = closed.person_move(3, PersonMove::Reopen, 4).unwrap().issue;
    assert_eq!(reopened.status, Status::Todo);
}

#[test]
fn moves_that_do_not_exist_from_where_the_issue_stands_are_refused() {
    let issue = fresh();
    assert_eq!(
        issue.person_move(0, PersonMove::Reopen, 1),
        Err(IssueRefusal::StatusMove)
    );
    assert_eq!(
        issue.person_move(0, PersonMove::Unpark, 1),
        Err(IssueRefusal::StatusMove)
    );
    let working = issue.hand_to(0, thread("t1"), 1).unwrap().issue;
    assert_eq!(
        working.agent_move(1, AgentMove::Rework, 2),
        Err(IssueRefusal::StatusMove)
    );
    assert_eq!(
        working.person_move(1, PersonMove::Park, 2),
        Err(IssueRefusal::StatusMove)
    );
}

#[test]
fn taking_the_lead_back_leaves_work_waiting_in_todo() {
    let issue = fresh().hand_to(0, thread("t1"), 1).unwrap().issue;
    let issue = issue.agent_move(1, AgentMove::Submit, 2).unwrap().issue;
    let change = issue.remove_lead(2, 3).unwrap();
    assert_eq!(change.issue.status, Status::Todo);
    assert!(change.issue.lead.is_none());
    assert_eq!(change.ended[0].1, EndReason::Removed);
}

#[test]
fn an_edit_that_changes_nothing_or_names_itself_as_parent_is_refused() {
    let issue = fresh();
    assert_eq!(
        issue.edit(
            0,
            IssueEdit {
                title: Some(issue.title.clone()),
                ..IssueEdit::default()
            },
            1
        ),
        Err(IssueRefusal::Unchanged)
    );
    assert_eq!(
        issue.edit(
            0,
            IssueEdit {
                parent: Some(Some(issue.id.clone())),
                ..IssueEdit::default()
            },
            1
        ),
        Err(IssueRefusal::OwnParent)
    );
    let change = issue
        .edit(
            0,
            IssueEdit {
                priority: Some(Priority::High),
                ..IssueEdit::default()
            },
            1,
        )
        .unwrap();
    assert_eq!(
        change.events,
        vec![IssueEvent::PriorityChanged {
            from: Priority::None,
            to: Priority::High
        }]
    );
}

#[test]
fn links_are_kept_once_and_bounded() {
    let issue = fresh();
    let link = ExternalIssue::parse("github", "a/b#1").unwrap();
    let linked = issue.link(0, link.clone(), 1).unwrap().issue;
    assert_eq!(
        linked.link(1, link.clone(), 2),
        Err(IssueRefusal::AlreadyThere)
    );
    let unlinked = linked.unlink(1, &link, 2).unwrap().issue;
    assert!(unlinked.external.is_empty());
    assert_eq!(unlinked.unlink(2, &link, 3), Err(IssueRefusal::NotThere));
}

/// A small seeded generator (mulberry32), so a failing order can be replayed.
struct Seeded(u32);

impl Seeded {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }

    fn pick(&mut self, n: u32) -> u32 {
        self.next() % n
    }
}

/// Replays `IssueLifecycle.tla`'s rules in random order against this code: a
/// thread reads, the person and the threads act, and every agent write is
/// decided as the store does (the version it read, and its place on the
/// issue). After every step the model's invariants hold.
#[test]
fn transitions_follow_the_model() {
    let threads = [thread("t1"), thread("t2")];
    for seed in 1..=400u32 {
        let mut random = Seeded(seed);
        let mut issue = fresh();
        let mut seen: [Option<u64>; 2] = [None, None];
        for _ in 0..40 {
            let t = random.pick(2) as usize;
            let who = threads[t].clone();
            let now = issue.updated_at + 1;
            let base = issue.version;
            let next = match random.pick(11) {
                0 => issue.hand_to(base, who, now).ok(),
                1 => issue.add_helper(base, who, now).ok(),
                2 => issue.remove_helper(base, &who, now).ok(),
                3 => issue.remove_lead(base, now).ok(),
                4 => issue.person_move(base, PersonMove::Close, now).ok(),
                5 => issue.person_move(base, PersonMove::Cancel, now).ok(),
                6 => issue.person_move(base, PersonMove::Reopen, now).ok(),
                7 => issue
                    .person_move(
                        base,
                        if random.pick(2) == 0 {
                            PersonMove::Park
                        } else {
                            PersonMove::Unpark
                        },
                        now,
                    )
                    .ok(),
                8 | 9 => {
                    seen[t] = Some(issue.version);
                    None
                }
                _ => {
                    let read = seen[t].take();
                    let to = [AgentMove::Submit, AgentMove::Rework, AgentMove::Finish]
                        [random.pick(3) as usize];
                    // The store's decision: only the lead moves status, on
                    // the version it read.
                    match read {
                        Some(read) if issue.role_of(&threads[t]) == Some(Role::Lead) => {
                            let taken = issue.agent_move(read, to, now).ok();
                            if taken.is_some() {
                                assert_eq!(read, base, "seed {seed}: a stale write was taken");
                            }
                            taken
                        }
                        _ => None,
                    }
                }
            };
            if let Some(change) = next {
                assert_eq!(change.issue.version, base + 1, "seed {seed}");
                issue = change.issue;
            }
            assert!(
                issue.lead.as_ref().is_none_or(|lead| issue
                    .helpers
                    .iter()
                    .all(|helper| helper.thread != lead.thread)),
                "seed {seed}: the lead is also a helper"
            );
            assert!(
                !matches!(issue.status, Status::Working | Status::Review) || issue.lead.is_some(),
                "seed {seed}: work in progress has no lead"
            );
            assert!(
                !issue.status.is_closed() || issue.assigned().next().is_none(),
                "seed {seed}: a closed issue has someone on it"
            );
        }
    }
}
