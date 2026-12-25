use super::*;
use crate::application::IssueStore;
use crate::domain::PersonMove;

#[test]
fn an_oversized_stored_link_list_is_refused_instead_of_showing_a_prefix() {
    let mut links: Vec<_> = (1..=Issue::MAX_EXTERNAL)
        .map(|n| json!({"source":"github","reference":format!("a/b#{n}")}))
        .collect();
    assert_eq!(
        external_from(&json!(links)).unwrap().len(),
        Issue::MAX_EXTERNAL
    );
    links.push(json!({"source":"github","reference":"a/b#999"}));
    assert!(external_from(&json!(links)).is_none());
}

fn owner(name: &str) -> Owner {
    Owner::person(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new(name).unwrap(),
    )
}

fn thread(name: &str) -> ThreadId {
    ThreadId::new(name).unwrap()
}

fn draft(title: &str) -> NewIssue {
    let id = IssueId::mint();
    let author = Actor::Person(PrincipalId::new("p").unwrap());
    let issue = Issue {
        id: id.clone(),
        number: IssueNumber::new(1).unwrap(),
        project: ProjectId::new("default").unwrap(),
        title: Title::new(title).unwrap(),
        description: Description::new("Make it so").unwrap(),
        status: Status::Todo,
        priority: Priority::High,
        labels: Labels::new(vec![Label::new("gateway").unwrap()]).unwrap(),
        parent: None,
        external: vec![ExternalIssue::parse("github", "a/b#1").unwrap()],
        mirror_of: None,
        created_by: author.clone(),
        created_at: 10,
        updated_at: 10,
        version: 0,
        lead: None,
        helpers: Vec::new(),
        change_seq: 0,
        description_source_bytes: None,
        tally: crate::domain::Tally::default(),
    };
    let opened = IssueEvent::Opened(Box::new(issue.opened()));
    NewIssue {
        issue,
        opened: Entry {
            id: EntryId::mint(),
            issue: id,
            at: 10,
            author,
            kind: EntryKind::Event(opened),
        },
        only_if: crate::application::Opening::InNessaProject,
        asked: None,
    }
}

fn store() -> (tempfile::TempDir, LocalIssueStore) {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap();
    (directory, store)
}

#[tokio::test]
async fn numbers_count_per_owner_and_an_issue_reads_back_whole() {
    let (_directory, store) = store();
    let first = store
        .create(owner("a"), draft("One"))
        .await
        .unwrap()
        .unwrap();
    let second = store
        .create(owner("a"), draft("Two"))
        .await
        .unwrap()
        .unwrap();
    let other = store
        .create(owner("b"), draft("Theirs"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (first.number.get(), second.number.get(), other.number.get()),
        (1, 2, 1)
    );
    let read = store
        .read(owner("a"), first.id.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read, first);
    assert_eq!(
        store
            .read_number(owner("a"), IssueNumber::new(2).unwrap())
            .await
            .unwrap()
            .map(|i| i.id),
        Some(second.id)
    );
    assert!(store
        .read(owner("b"), first.id.clone())
        .await
        .unwrap()
        .is_none());
    let entries = store.entries(owner("a"), first.id, None, 10).await.unwrap();
    assert_eq!(entries.len(), 1);
    assert!(matches!(
        &entries[0].kind,
        EntryKind::Event(IssueEvent::Opened(values)) if values.title.as_str() == "One"
    ));
}

#[tokio::test]
async fn every_owner_kind_keeps_its_own_numbers_counter_and_issues() {
    use nessa_auth::domain::{GroupId, OwnerRef};
    let (_directory, store) = store();
    let in_org = |organization: &str, subject: OwnerRef| {
        Owner::new(OrganizationId::new(organization).unwrap(), subject)
    };
    let owners = [
        in_org("org", OwnerRef::Person(PrincipalId::new("x").unwrap())),
        in_org("org", OwnerRef::Group(GroupId::new("x").unwrap())),
        in_org("org", OwnerRef::Person(PrincipalId::new("y").unwrap())),
        in_org("two", OwnerRef::Group(GroupId::new("x").unwrap())),
    ];
    let mut made = Vec::new();
    for round in 0..3_u32 {
        for (at, owner) in owners
            .iter()
            .enumerate()
            .skip(usize::try_from(round).unwrap())
        {
            let issue = store
                .create(owner.clone(), draft(&format!("{at}-{round}")))
                .await
                .unwrap()
                .unwrap();
            let thread = thread(&format!("t{at}-{round}"));
            store
                .commit(
                    owner.clone(),
                    0,
                    issue.hand_to(0, thread.clone(), 20).unwrap(),
                    Vec::new(),
                )
                .await
                .unwrap()
                .unwrap();
            made.push((owner.clone(), issue, thread));
        }
    }
    for owner in &owners {
        let own: Vec<_> = made
            .iter()
            .filter(|(made_by, ..)| made_by == owner)
            .collect();
        let numbers: Vec<u32> = own.iter().map(|(_, issue, _)| issue.number.get()).collect();
        assert_eq!(
            numbers,
            (1..=u32::try_from(own.len()).unwrap()).collect::<Vec<_>>()
        );
        assert_eq!(
            store.head(owner.clone()).await.unwrap().change_seq,
            2 * u64::try_from(own.len()).unwrap()
        );
        let listed = store
            .list(
                owner.clone(),
                IssueFilter {
                    project: None,
                    include_closed: true,
                    status: None,
                },
                None,
                64,
            )
            .await
            .unwrap();
        assert_eq!(listed.issues.len(), own.len());
        for (made_by, issue, thread) in &made {
            let read = store.read(owner.clone(), issue.id.clone()).await.unwrap();
            assert_eq!(read.is_some(), made_by == owner);
            let assigned = store.assigned_to(thread.clone()).await.unwrap();
            assert_eq!(assigned.len(), 1);
            assert_eq!(&assigned[0].0, made_by);
        }
    }
}

#[tokio::test]
async fn a_commit_from_an_old_version_writes_nothing() {
    let (_directory, store) = store();
    let issue = store
        .create(owner("a"), draft("One"))
        .await
        .unwrap()
        .unwrap();
    let handed = issue.hand_to(0, thread("t1"), 20).unwrap();
    let stored = store
        .commit(owner("a"), 0, handed.clone(), Vec::new())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.version, 1);
    assert_eq!(
        store
            .commit(owner("a"), 0, handed, Vec::new())
            .await
            .unwrap(),
        Err(CommitRefusal::Stale)
    );
    let read = store
        .read(owner("a"), issue.id.clone())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(read.lead.map(|lead| lead.thread), Some(thread("t1")));
    assert_eq!(read.status, Status::Working);
}

#[tokio::test]
async fn closing_ends_assignments_and_the_thread_no_longer_finds_the_issue() {
    let (_directory, store) = store();
    let issue = store
        .create(owner("a"), draft("One"))
        .await
        .unwrap()
        .unwrap();
    let issue = store
        .commit(
            owner("a"),
            0,
            issue.hand_to(0, thread("t1"), 20).unwrap(),
            Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
    let issue = store
        .commit(
            owner("a"),
            1,
            issue.add_helper(1, thread("t2"), 21).unwrap(),
            Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(store.assigned_to(thread("t2")).await.unwrap().len(), 1);
    let closed = issue.person_move(2, PersonMove::Close, 22).unwrap();
    store
        .commit(owner("a"), 2, closed, Vec::new())
        .await
        .unwrap()
        .unwrap();
    assert!(store.assigned_to(thread("t1")).await.unwrap().is_empty());
    let history = store
        .assignments(owner("a"), issue.id.clone())
        .await
        .unwrap();
    assert_eq!(history.len(), 2);
    assert!(history
        .iter()
        .all(|record| record.ended.map(|(_, why)| why) == Some(crate::domain::EndReason::Closed)));
}

#[tokio::test]
async fn a_thread_appends_only_while_it_holds_the_place_it_was_permitted_on() {
    let (_directory, store) = store();
    let issue = store
        .create(owner("a"), draft("One"))
        .await
        .unwrap()
        .unwrap();
    let post = |by: &str| Entry {
        id: EntryId::mint(),
        issue: issue.id.clone(),
        at: 30,
        author: Actor::Thread(thread(by)),
        kind: EntryKind::Comment {
            body: CommentBody::new("Done the first half").unwrap(),
            intent: Intent::Update,
            decision: Some(DecisionRef {
                thread: thread(by),
                decision: "dec_1".into(),
            }),
        },
    };
    assert_eq!(
        store
            .append(
                owner("a"),
                post("t1"),
                crate::application::Appender::Thread(lead_post("t1")),
                None
            )
            .await
            .unwrap(),
        Err(CommitRefusal::Stale)
    );
    store
        .commit(
            owner("a"),
            0,
            issue.hand_to(0, thread("t1"), 20).unwrap(),
            Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
    store
        .append(
            owner("a"),
            post("t1"),
            crate::application::Appender::Thread(lead_post("t1")),
            None,
        )
        .await
        .unwrap()
        .unwrap();
    let entries = store
        .entries(owner("a"), issue.id.clone(), None, 10)
        .await
        .unwrap();
    assert_eq!(entries.last().unwrap(), &{
        let mut written = post("t1");
        written.id = entries.last().unwrap().id.clone();
        written
    });
    assert_eq!(
        store
            .entries(
                owner("a"),
                issue.id.clone(),
                Some(entries[1].id.clone()),
                10
            )
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn every_event_reads_back_as_written() {
    let (_directory, store) = store();
    let issue = store
        .create(owner("a"), draft("One"))
        .await
        .unwrap()
        .unwrap();
    let t = thread("t1");
    let link = ExternalIssue::parse("github", "a/b#2").unwrap();
    let events = vec![
        IssueEvent::StatusChanged {
            from: Status::Todo,
            to: Status::Working,
        },
        IssueEvent::PriorityChanged {
            from: Priority::None,
            to: Priority::Low,
        },
        IssueEvent::TitleChanged {
            from: Title::new("a").unwrap(),
            to: Title::new("b").unwrap(),
        },
        IssueEvent::DescriptionChanged {
            from: Description::default(),
            to: Description::new("Ship it").unwrap(),
        },
        IssueEvent::LabelsChanged {
            from: Labels::default(),
            to: Labels::new(vec![Label::new("ui").unwrap()]).unwrap(),
        },
        IssueEvent::ParentChanged {
            from: None,
            to: Some(IssueId::new("iss_2").unwrap()),
        },
        IssueEvent::ParentChanged {
            from: Some(IssueId::new("iss_2").unwrap()),
            to: None,
        },
        IssueEvent::HandedTo {
            thread: t.clone(),
            from: None,
        },
        IssueEvent::HandedTo {
            thread: t.clone(),
            from: Some(thread("t0")),
        },
        IssueEvent::LeadRemoved { thread: t.clone() },
        IssueEvent::HelperAdded { thread: t.clone() },
        IssueEvent::HelperRemoved { thread: t.clone() },
        IssueEvent::Linked {
            external: link.clone(),
        },
        IssueEvent::Unlinked { external: link },
    ];
    let edit = issue
        .edit(
            0,
            crate::domain::IssueEdit {
                priority: Some(Priority::Low),
                ..Default::default()
            },
            11,
        )
        .unwrap();
    let entries: Vec<Entry> = events
        .iter()
        .map(|event| Entry {
            id: EntryId::mint(),
            issue: issue.id.clone(),
            at: 11,
            author: Actor::Thread(t.clone()),
            kind: EntryKind::Event(event.clone()),
        })
        .collect();
    store
        .commit(owner("a"), 0, edit, entries)
        .await
        .unwrap()
        .unwrap();
    let read: Vec<EntryKind> = store
        .entries(owner("a"), issue.id, None, 100)
        .await
        .unwrap()
        .into_iter()
        .skip(1)
        .map(|entry| entry.kind)
        .collect();
    assert_eq!(
        read,
        events.into_iter().map(EntryKind::Event).collect::<Vec<_>>()
    );
}

struct Walk(u64);

impl Walk {
    fn next(&mut self, below: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % below
    }
}

async fn retitle(store: &LocalIssueStore, id: &IssueId, title: &str, now: i64) {
    let issue = store.read(owner("a"), id.clone()).await.unwrap().unwrap();
    let change = issue
        .edit(
            issue.version,
            crate::domain::IssueEdit {
                title: Some(Title::new(title).unwrap()),
                ..crate::domain::IssueEdit::default()
            },
            now,
        )
        .unwrap();
    store
        .commit(owner("a"), issue.version, change, Vec::new())
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn paging_by_change_under_random_writes_never_repeats_and_the_feed_covers_the_rest() {
    let (_directory, store) = store();
    let project = ProjectId::new("default").unwrap();
    let mut ids = Vec::new();
    for n in 0..40 {
        ids.push(
            store
                .create(owner("a"), draft(&format!("{n}")))
                .await
                .unwrap()
                .unwrap()
                .id,
        );
    }
    let all_filter = crate::application::IssueFilter {
        include_closed: true,
        ..crate::application::IssueFilter::default()
    };
    for seed in 0..25u64 {
        let mut walk = Walk(seed);
        let start = store.head(owner("a")).await.unwrap();
        let mut seen = std::collections::HashSet::new();
        let mut before = None;
        let mut now = 1_000 * i64::try_from(seed).unwrap();
        loop {
            let page = store
                .list(
                    owner("a"),
                    all_filter.clone(),
                    before.clone(),
                    1 + walk.next(7),
                )
                .await
                .unwrap();
            assert!(!page.restarted);
            for issue in &page.issues {
                assert!(
                    seen.insert(issue.id.clone()),
                    "seed {seed}: {} twice",
                    issue.id.as_str()
                );
            }
            for _ in 0..walk.next(4) {
                now += 1;
                if walk.next(5) == 0 {
                    ids.push(
                        store
                            .create(owner("a"), draft("new"))
                            .await
                            .unwrap()
                            .unwrap()
                            .id,
                    );
                } else {
                    let id = ids[walk.next(ids.len())].clone();
                    retitle(&store, &id, &format!("seed {seed} at {now}"), now).await;
                }
            }
            if !page.more {
                break;
            }
            let last = page.issues.last().unwrap();
            before = Some(IssueCursor {
                incarnation: page.head.incarnation.clone(),
                change_seq: last.change_seq,
            });
        }
        let changed: std::collections::HashSet<_> = store
            .changed_since(
                owner("a"),
                Some(project.clone()),
                start.change_seq,
                only(0, None),
                10_000,
            )
            .await
            .unwrap()
            .into_iter()
            .map(|issue| issue.id)
            .collect();
        for id in &ids {
            assert!(
                seen.contains(id) || changed.contains(id),
                "seed {seed}: {} missed",
                id.as_str()
            );
        }
    }
}

#[tokio::test]
async fn a_recreated_store_answers_an_old_cursor_as_a_restart() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("issues.sqlite3");
    let old = {
        let store = LocalIssueStore::open(&path).unwrap();
        store
            .create(owner("a"), draft("One"))
            .await
            .unwrap()
            .unwrap();
        store
            .create(owner("a"), draft("Two"))
            .await
            .unwrap()
            .unwrap();
        store.head(owner("a")).await.unwrap()
    };
    let store = LocalIssueStore::open(&path).unwrap();
    assert_eq!(store.head(owner("a")).await.unwrap(), old);
    drop(store);
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
    let store = LocalIssueStore::open(&path).unwrap();
    store
        .create(owner("a"), draft("Again"))
        .await
        .unwrap()
        .unwrap();
    let head = store.head(owner("a")).await.unwrap();
    assert_ne!(head.incarnation, old.incarnation);
    let page = store
        .list(owner("a"), Default::default(), Some(old.clone()), 10)
        .await
        .unwrap();
    assert!(page.restarted);
    assert_eq!(page.issues.len(), 1);
    let ahead = IssueCursor {
        incarnation: head.incarnation.clone(),
        change_seq: head.change_seq + 5,
    };
    assert!(
        store
            .list(owner("a"), Default::default(), Some(ahead), 10)
            .await
            .unwrap()
            .restarted
    );
}

fn outbox_states(store: &LocalIssueStore) -> Vec<(String, i64)> {
    let connection = store.connection.lock().unwrap();
    let mut statement = connection
        .prepare("SELECT state, assignment_id FROM issue_note_outbox ORDER BY entry_id")
        .unwrap();
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[tokio::test]
async fn a_comment_through_a_share_is_written_and_owes_the_lead_nothing() {
    let (_directory, store) = store();
    let mut new = draft("Shared");
    new.issue.status = Status::Working;
    new.issue.lead = Some(crate::domain::Assignment {
        id: None,
        thread: thread("lead"),
        role: crate::domain::Role::Lead,
        started_at: 10,
    });
    new.opened.kind = EntryKind::Event(IssueEvent::Opened(Box::new(new.issue.opened())));
    let issue = store.create(owner("a"), new).await.unwrap().unwrap();
    let entry = Entry {
        id: EntryId::mint(),
        issue: issue.id.clone(),
        at: 20,
        author: Actor::Person(PrincipalId::new("b").unwrap()),
        kind: EntryKind::Comment {
            body: crate::domain::CommentBody::new("seen from outside").unwrap(),
            intent: crate::domain::Intent::Note,
            decision: None,
        },
    };
    store
        .append(
            owner("a"),
            entry.clone(),
            crate::application::Appender::Shared,
            None,
        )
        .await
        .unwrap()
        .unwrap();
    assert!(outbox_states(&store).is_empty());
    let (_, entries) = store
        .page(owner("a"), issue.id.clone(), None, 8)
        .await
        .unwrap()
        .unwrap();
    assert!(entries.iter().any(|written| written.id == entry.id));
    assert_eq!(
        store
            .owner_of(OrganizationId::new("org").unwrap(), issue.id.clone())
            .await
            .unwrap(),
        Some(owner("a"))
    );
    assert_eq!(
        store
            .owner_of(OrganizationId::new("other").unwrap(), issue.id)
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn a_persons_comment_is_owed_to_the_open_lead_and_recalled_when_the_lead_ends() {
    let (_directory, store) = store();
    let mut new = draft("Led");
    new.issue.status = Status::Working;
    new.issue.lead = Some(crate::domain::Assignment {
        id: None,
        thread: thread("lead"),
        role: crate::domain::Role::Lead,
        started_at: 10,
    });
    new.opened.kind = EntryKind::Event(IssueEvent::Opened(Box::new(new.issue.opened())));
    let issue = store.create(owner("a"), new).await.unwrap().unwrap();
    let assignment = issue.lead.as_ref().unwrap().id.unwrap();
    assert!(store
        .lead_assignment_open(owner("a"), issue.id.clone(), assignment)
        .await
        .unwrap());
    let comment = |text: &str| Entry {
        id: EntryId::mint(),
        issue: issue.id.clone(),
        at: 20,
        author: Actor::Person(PrincipalId::new("a").unwrap()),
        kind: EntryKind::Comment {
            body: crate::domain::CommentBody::new(text).unwrap(),
            intent: crate::domain::Intent::Note,
            decision: None,
        },
    };
    let surface = crate::application::Appender::Person {
        surface: "credential".to_owned(),
    };
    let owed = comment("please look");
    store
        .append(owner("a"), owed.clone(), surface.clone(), None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(outbox_states(&store), [("owed".to_owned(), assignment.0)]);
    use crate::application::{NoteOutbox, OutboxState};
    let other = AssignmentId(assignment.0 + 1);
    let due = store.due(i64::MAX, 8).await.unwrap();
    assert_eq!(due.len(), 1);
    assert!(!due[0].tried);
    assert!(!store.mark_tried(owed.id.clone(), other).await.unwrap());
    assert!(store.mark_tried(owed.id.clone(), assignment).await.unwrap());
    assert!(store.due(i64::MAX, 8).await.unwrap()[0].tried);
    assert!(!store
        .settle(owed.id.clone(), assignment, OutboxState::Left)
        .await
        .unwrap());
    assert!(store
        .mark_left(owed.id.clone(), assignment, 21)
        .await
        .unwrap());
    assert!(!store
        .settle(owed.id.clone(), other, OutboxState::Left)
        .await
        .unwrap());
    assert_eq!(outbox_states(&store), [("left".to_owned(), assignment.0)]);
    let issue = store
        .read(owner("a"), issue.id.clone())
        .await
        .unwrap()
        .unwrap();
    store
        .commit(
            owner("a"),
            issue.version,
            issue.remove_lead(issue.version, 30).unwrap(),
            Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
    assert!(!store
        .lead_assignment_open(owner("a"), issue.id.clone(), assignment)
        .await
        .unwrap());
    store
        .append(owner("a"), comment("anyone?"), surface, None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(outbox_states(&store), [("recall".to_owned(), assignment.0)]);
    assert!(!store
        .settle(owed.id.clone(), assignment, OutboxState::Left)
        .await
        .unwrap());
    let recalled = store.due(i64::MAX, 8).await.unwrap();
    assert!(recalled[0].tried);
    assert!(store
        .settle(owed.id.clone(), assignment, OutboxState::Recall)
        .await
        .unwrap());
    assert!(outbox_states(&store).is_empty());
}

#[tokio::test]
async fn a_top_level_create_that_lands_after_the_project_took_a_source_is_refused() {
    let (_directory, store) = store();
    store
        .connection
        .lock()
        .unwrap()
        .execute(
            "INSERT INTO project_sources (organization_id, owner_kind, owner_id, project, kind, \
             state, repo_id, repo_name, source_version) \
             VALUES ('org', 'person', 'a', 'default', 'github', 'armed', 7, 'a/b', 1)",
            [],
        )
        .unwrap();
    assert_eq!(
        store
            .create(owner("a"), draft("Late"))
            .await
            .unwrap()
            .unwrap_err(),
        CommitRefusal::SourcedElsewhere
    );
    assert_eq!(store.head(owner("a")).await.unwrap().change_seq, 0);
    let mut mirror = draft("Mirror");
    mirror.only_if = crate::application::Opening::Mirror;
    let mirror = store.create(owner("a"), mirror).await.unwrap().unwrap();
    assert_eq!(mirror.number.get(), 1);
    let mut child = draft("Child");
    child.issue.parent = Some(mirror.id.clone());
    store.create(owner("a"), child).await.unwrap().unwrap();
}

#[tokio::test]
async fn a_closed_issue_commented_on_after_the_cutoff_is_in_the_closed_page() {
    let (_directory, store) = store();
    let project = ProjectId::new("default").unwrap();
    let issue = store
        .create(owner("a"), draft("Closed"))
        .await
        .unwrap()
        .unwrap();
    let closed = store
        .commit(
            owner("a"),
            0,
            issue.person_move(0, PersonMove::Close, 20).unwrap(),
            Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
    assert!(closed.status.is_closed());
    store
        .append(
            owner("a"),
            Entry {
                id: EntryId::mint(),
                issue: issue.id.clone(),
                at: 100,
                author: Actor::Person(PrincipalId::new("a").unwrap()),
                kind: EntryKind::Comment {
                    body: crate::domain::CommentBody::new("still here").unwrap(),
                    intent: crate::domain::Intent::Note,
                    decision: None,
                },
            },
            crate::application::Appender::Person {
                surface: "credential".to_owned(),
            },
            None,
        )
        .await
        .unwrap()
        .unwrap();
    let page = store
        .changed_since(
            owner("a"),
            Some(project.clone()),
            0,
            only(u64::from(u32::MAX), Some(50)),
            10,
        )
        .await
        .unwrap();
    assert_eq!(page.len(), 1, "closed before the cutoff, written after it");
    let later = store
        .changed_since(
            owner("a"),
            Some(project),
            0,
            only(u64::from(u32::MAX), Some(101)),
            10,
        )
        .await
        .unwrap();
    assert!(later.is_empty());
}

async fn move_under(store: &LocalIssueStore, id: &IssueId, parent: Option<&IssueId>, now: i64) {
    let issue = store.read(owner("a"), id.clone()).await.unwrap().unwrap();
    let change = issue
        .edit(
            issue.version,
            crate::domain::IssueEdit {
                parent: Some(parent.cloned()),
                ..crate::domain::IssueEdit::default()
            },
            now,
        )
        .unwrap();
    store
        .commit(owner("a"), issue.version, change, Vec::new())
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn a_closed_parent_whose_child_moves_in_or_out_after_the_cutoff_is_in_the_closed_page() {
    let (_directory, store) = store();
    let project = ProjectId::new("default").unwrap();
    let parent = store
        .create(owner("a"), draft("Closed parent"))
        .await
        .unwrap()
        .unwrap();
    store
        .commit(
            owner("a"),
            0,
            parent.person_move(0, PersonMove::Close, 20).unwrap(),
            Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
    let child = store
        .create(owner("a"), draft("Child"))
        .await
        .unwrap()
        .unwrap();
    let closed_in = |page: &[Issue]| page.iter().any(|issue| issue.id == parent.id);
    move_under(&store, &child.id, Some(&parent.id), 100).await;
    let page = store
        .changed_since(
            owner("a"),
            Some(project.clone()),
            0,
            only(u64::from(u32::MAX), Some(50)),
            10,
        )
        .await
        .unwrap();
    assert!(closed_in(&page), "a child moved in after the cutoff");
    move_under(&store, &child.id, None, 200).await;
    let page = store
        .changed_since(
            owner("a"),
            Some(project.clone()),
            0,
            only(u64::from(u32::MAX), Some(150)),
            10,
        )
        .await
        .unwrap();
    assert!(closed_in(&page), "a child moved out after the cutoff");
    let later = store
        .changed_since(
            owner("a"),
            Some(project),
            0,
            only(u64::from(u32::MAX), Some(201)),
            10,
        )
        .await
        .unwrap();
    assert!(!closed_in(&later));
}

#[test]
fn a_file_keyed_by_person_only_is_refused_by_its_version() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("issues.sqlite3");
    drop(LocalIssueStore::open(&path).unwrap());
    nessa_local_database::rusqlite::Connection::open(&path)
        .unwrap()
        .pragma_update(None, "user_version", 3)
        .unwrap();
    match LocalIssueStore::open(&path) {
        Err(nessa_local_database::OpenError::Version { found, expected }) => {
            assert_eq!((found, expected), (3, 10));
        }
        Err(other) => panic!("{other}"),
        Ok(_) => panic!("an older file opened"),
    }
}

fn lead_post(name: &str) -> crate::application::Decided {
    crate::application::Decided {
        thread: thread(name),
        facts: crate::application::ThreadFacts {
            action: crate::application::ThreadAction::Post,
            role: Some(crate::domain::Role::Lead),
            closed: false,
        },
    }
}

#[tokio::test]
async fn a_thread_write_whose_facts_moved_after_the_decision_is_refused() {
    use crate::application::{Decided, Opening, ThreadAction, ThreadFacts};
    let (_directory, store) = store();
    let issue = store
        .create(owner("a"), draft("Facts"))
        .await
        .unwrap()
        .unwrap();
    let helping = store
        .commit(
            owner("a"),
            issue.version,
            issue.add_helper(issue.version, thread("t1"), 10).unwrap(),
            Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
    let decided = |action: ThreadAction, on: &crate::domain::Issue| Decided {
        thread: thread("t1"),
        facts: ThreadFacts::of(action, on, &thread("t1")),
    };
    let post = decided(ThreadAction::Post, &helping);
    let moving = decided(ThreadAction::Move, &helping);
    let split = decided(ThreadAction::Split, &helping);
    assert_eq!(post.facts.role, Some(crate::domain::Role::Helper));
    let led = store
        .commit(
            owner("a"),
            helping.version,
            helping.hand_to(helping.version, thread("t1"), 20).unwrap(),
            Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
    let comment = || Entry {
        id: EntryId::mint(),
        issue: issue.id.clone(),
        at: 30,
        author: Actor::Thread(thread("t1")),
        kind: EntryKind::Comment {
            body: crate::domain::CommentBody::new("Half done").unwrap(),
            intent: crate::domain::Intent::Update,
            decision: None,
        },
    };
    assert_eq!(
        store
            .append(
                owner("a"),
                comment(),
                crate::application::Appender::Thread(post),
                None
            )
            .await
            .unwrap(),
        Err(CommitRefusal::Stale)
    );
    let start = led
        .agent_move(led.version, crate::domain::AgentMove::Submit, 40)
        .unwrap();
    assert_eq!(
        store
            .commit_decided(owner("a"), led.version, start.clone(), Vec::new(), moving)
            .await
            .unwrap()
            .map(|_| ()),
        Err(CommitRefusal::Stale)
    );
    let mut sub = draft("Sub");
    sub.issue.parent = Some(issue.id.clone());
    sub.only_if = Opening::Split {
        parent: issue.id.clone(),
        version: led.version,
        decided: split,
    };
    assert_eq!(
        store.create(owner("a"), sub).await.unwrap().map(|_| ()),
        Err(CommitRefusal::Stale)
    );
    store
        .append(
            owner("a"),
            comment(),
            crate::application::Appender::Thread(decided(ThreadAction::Post, &led)),
            None,
        )
        .await
        .unwrap()
        .unwrap();
    let now = store
        .read(owner("a"), issue.id.clone())
        .await
        .unwrap()
        .unwrap();
    let start = now
        .agent_move(now.version, crate::domain::AgentMove::Submit, 50)
        .unwrap();
    store
        .commit_decided(
            owner("a"),
            now.version,
            start,
            Vec::new(),
            decided(ThreadAction::Move, &now),
        )
        .await
        .unwrap()
        .unwrap();
}

async fn person_moves(store: &LocalIssueStore, id: &IssueId, to: PersonMove, now: i64) {
    let issue = store.read(owner("a"), id.clone()).await.unwrap().unwrap();
    let change = issue.person_move(issue.version, to, now).unwrap();
    store
        .commit(owner("a"), issue.version, change, Vec::new())
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn a_parents_children_page_by_number_with_closed_ones_and_nothing_else() {
    let (_directory, store) = store();
    let project = ProjectId::new("default").unwrap();
    let parent = store
        .create(owner("a"), draft("Parent"))
        .await
        .unwrap()
        .unwrap();
    let other = store
        .create(owner("a"), draft("Other parent"))
        .await
        .unwrap()
        .unwrap();
    let mut children = Vec::new();
    for at in 0..5 {
        let child = store
            .create(owner("a"), draft(&format!("Child {at}")))
            .await
            .unwrap()
            .unwrap();
        move_under(&store, &child.id, Some(&parent.id), 20 + at).await;
        children.push(child);
    }
    let elsewhere = store
        .create(owner("a"), draft("Under the other"))
        .await
        .unwrap()
        .unwrap();
    move_under(&store, &elsewhere.id, Some(&other.id), 30).await;
    person_moves(&store, &children[1].id, PersonMove::Close, 40).await;
    person_moves(&store, &children[2].id, PersonMove::Cancel, 41).await;
    let numbers = |page: &crate::application::NumberPage| {
        page.issues
            .iter()
            .map(|issue| issue.number.get())
            .collect::<Vec<_>>()
    };
    let first = store
        .children(owner("a"), project.clone(), parent.id.clone(), 0, 3)
        .await
        .unwrap()
        .unwrap();
    assert!(!first.complete);
    let above = first.issues.last().unwrap().number.get();
    let rest = store
        .children(owner("a"), project.clone(), parent.id.clone(), above, 3)
        .await
        .unwrap()
        .unwrap();
    assert!(rest.complete);
    let all: Vec<_> = numbers(&first).into_iter().chain(numbers(&rest)).collect();
    let expected: Vec<_> = children.iter().map(|child| child.number.get()).collect();
    assert_eq!(all, expected, "closed and canceled children are listed too");
    assert!(store
        .children(
            owner("a"),
            ProjectId::new("ch_aaaaaaaaaa").unwrap(),
            parent.id.clone(),
            0,
            10,
        )
        .await
        .unwrap()
        .is_none());
    assert!(store
        .children(owner("b"), project.clone(), parent.id.clone(), 0, 10)
        .await
        .unwrap()
        .is_none());
    assert!(store
        .children(owner("a"), project, IssueId::mint(), 0, 10)
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn a_child_closing_or_reopening_moves_its_parents_done_tally_and_change_number() {
    let (_directory, store) = store();
    let parent = store
        .create(owner("a"), draft("Parent"))
        .await
        .unwrap()
        .unwrap();
    let child = store
        .create(owner("a"), draft("Child"))
        .await
        .unwrap()
        .unwrap();
    let sibling = store
        .create(owner("a"), draft("Sibling"))
        .await
        .unwrap()
        .unwrap();
    move_under(&store, &child.id, Some(&parent.id), 20).await;
    move_under(&store, &sibling.id, Some(&parent.id), 21).await;
    let read = |id: IssueId| {
        let store = &store;
        async move { store.read(owner("a"), id).await.unwrap().unwrap() }
    };
    let before = read(parent.id.clone()).await;
    assert_eq!((before.tally.children, before.tally.done_children), (2, 0));
    person_moves(&store, &child.id, PersonMove::Close, 30).await;
    let done = read(parent.id.clone()).await;
    assert_eq!(done.tally.done_children, 1);
    assert!(
        done.change_seq > before.change_seq,
        "the parent's card moved on"
    );
    person_moves(&store, &sibling.id, PersonMove::Cancel, 31).await;
    let canceled = read(parent.id.clone()).await;
    assert_eq!(
        canceled.tally.done_children, 1,
        "a canceled child is not done"
    );
    assert_eq!(
        canceled.change_seq, done.change_seq,
        "nothing a reader sees on the parent changed"
    );
    person_moves(&store, &child.id, PersonMove::Reopen, 40).await;
    let reopened = read(parent.id.clone()).await;
    assert_eq!(reopened.tally.done_children, 0);
    assert!(reopened.change_seq > canceled.change_seq);
}

fn draft_in(project: &str, title: &str) -> NewIssue {
    let mut new = draft(title);
    new.issue.project = ProjectId::new(project).unwrap();
    new
}

#[tokio::test]
async fn every_project_counts_its_open_issues_and_pages_and_follows_them_all() {
    let (_directory, store) = store();
    let start = store.head(owner("a")).await.unwrap();
    let mut made = Vec::new();
    for (project, title) in [
        ("default", "One"),
        ("ch_aaaaaaaaaa", "Two"),
        ("ch_aaaaaaaaaa", "Three"),
        ("ch_bbbbbbbbbb", "Four"),
    ] {
        made.push(
            store
                .create(owner("a"), draft_in(project, title))
                .await
                .unwrap()
                .unwrap(),
        );
    }
    store
        .create(owner("b"), draft_in("default", "Theirs"))
        .await
        .unwrap()
        .unwrap();
    person_moves(&store, &made[3].id, PersonMove::Close, 30).await;

    let counts: Vec<_> = store
        .project_counts(owner("a"))
        .await
        .unwrap()
        .into_iter()
        .map(|count| (count.project.as_str().to_owned(), count.open))
        .collect();
    assert_eq!(
        counts,
        vec![
            ("ch_aaaaaaaaaa".to_owned(), 2),
            ("ch_bbbbbbbbbb".to_owned(), 0),
            ("default".to_owned(), 1),
        ],
        "every project with issues, closed ones not counted, another owner's left out"
    );

    let changed: Vec<_> = store
        .changed_since(owner("a"), None, start.change_seq, only(0, None), 64)
        .await
        .unwrap()
        .into_iter()
        .map(|issue| issue.title.as_str().to_owned())
        .collect();
    assert_eq!(changed, ["One", "Two", "Three", "Four"]);

    let head = store.head(owner("a")).await.unwrap().change_seq;
    let titles = |issues: Vec<Issue>| -> Vec<String> {
        issues
            .into_iter()
            .map(|issue| issue.title.as_str().to_owned())
            .collect()
    };
    let open = store
        .changed_since(owner("a"), None, start.change_seq, only(head, None), 2)
        .await
        .unwrap();
    let place = open[1].change_seq;
    assert_eq!(titles(open), ["One", "Two"]);
    for (old, rest) in [
        (only(head, None), vec!["Three"]),
        (only(head, Some(0)), vec!["Three", "Four"]),
        (only(head - 1, None), vec!["Three", "Four"]),
    ] {
        let told = store.changed_since(owner("a"), None, place, old, 10).await;
        assert_eq!(titles(told.unwrap()), rest, "{old:?}");
    }
}

fn brief_states(store: &LocalIssueStore) -> Vec<(i64, String, String)> {
    let connection = store.connection.lock().unwrap();
    let mut statement = connection
        .prepare(
            "SELECT assignment_id, thread, state FROM issue_lead_briefs ORDER BY assignment_id",
        )
        .unwrap();
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[tokio::test]
async fn every_new_lead_is_owed_one_brief_and_an_ended_lead_drops_an_unsent_one() {
    use crate::application::{BriefState, LeadBriefs};
    let (_directory, store) = store();
    let mut new = draft("Led");
    new.issue.status = Status::Working;
    new.issue.lead = Some(crate::domain::Assignment {
        id: None,
        thread: thread("first"),
        role: crate::domain::Role::Lead,
        started_at: 10,
    });
    new.opened.kind = EntryKind::Event(IssueEvent::Opened(Box::new(new.issue.opened())));
    let issue = store.create(owner("a"), new).await.unwrap().unwrap();
    let first = issue.lead.as_ref().unwrap().id.unwrap();
    assert_eq!(
        brief_states(&store),
        [(first.0, "first".to_owned(), "owed".to_owned())]
    );
    assert!(store.due_briefs(9, 8).await.unwrap().is_empty());
    let due = store.due_briefs(10, 8).await.unwrap();
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].title.as_str(), "Led");
    assert_eq!(due[0].description.as_str(), "Make it so");
    assert_eq!(due[0].thread, thread("first"));
    store.defer_brief(first, 50, 11).await.unwrap();
    assert!(store.due_briefs(49, 8).await.unwrap().is_empty());
    assert_eq!(store.due_briefs(50, 8).await.unwrap()[0].attempts, 1);
    assert_eq!(store.due_briefs(50, 8).await.unwrap()[0].generation, 0);
    assert!(store.renew_brief(first, 0, 60, 51).await.unwrap());
    assert!(!store.renew_brief(first, 0, 70, 52).await.unwrap());
    let renewed = &store.due_briefs(60, 8).await.unwrap()[0];
    assert_eq!((renewed.generation, renewed.attempts), (1, 2));

    let helped = store
        .read(owner("a"), issue.id.clone())
        .await
        .unwrap()
        .unwrap();
    store
        .commit(
            owner("a"),
            helped.version,
            helped
                .add_helper(helped.version, thread("helper"), 20)
                .unwrap(),
            Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(brief_states(&store).len(), 1);

    let led = store
        .read(owner("a"), issue.id.clone())
        .await
        .unwrap()
        .unwrap();
    let handed = store
        .commit(
            owner("a"),
            led.version,
            led.hand_to(led.version, thread("second"), 30).unwrap(),
            Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
    let second = handed.lead.as_ref().unwrap().id.unwrap();
    assert_eq!(
        brief_states(&store),
        [
            (first.0, "first".to_owned(), "dropped".to_owned()),
            (second.0, "second".to_owned(), "owed".to_owned()),
        ]
    );
    assert!(!store
        .settle_brief(first, BriefState::Sent, 31)
        .await
        .unwrap());
    assert!(store
        .settle_brief(second, BriefState::Sent, 31)
        .await
        .unwrap());
    assert!(!store
        .settle_brief(second, BriefState::Dropped, 32)
        .await
        .unwrap());
    assert_eq!(
        store.brief_state(second).await.unwrap(),
        Some(BriefState::Sent)
    );
    assert!(store.due_briefs(i64::MAX, 8).await.unwrap().is_empty());
    store
        .commit(
            owner("a"),
            handed.version,
            handed.remove_lead(handed.version, 40).unwrap(),
            Vec::new(),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        store.brief_state(second).await.unwrap(),
        Some(BriefState::Sent)
    );
}

#[tokio::test]
async fn a_project_holds_work_only_under_the_owner_that_keeps_its_issues() {
    let (_directory, store) = store();
    assert!(!store.holds_project(&owner("a"), "default").unwrap());
    store
        .create(owner("a"), draft("One"))
        .await
        .unwrap()
        .unwrap();
    assert!(store.holds_project(&owner("a"), "default").unwrap());
    assert!(!store.holds_project(&owner("b"), "default").unwrap());
    assert!(!store.holds_project(&owner("a"), "ch_elsewhere").unwrap());
}

async fn moved(
    store: &LocalIssueStore,
    owner: &Owner,
    id: &IssueId,
    to: PersonMove,
    by: Actor,
    at: i64,
) {
    let issue = store
        .read(owner.clone(), id.clone())
        .await
        .unwrap()
        .unwrap();
    let change = issue.person_move(issue.version, to, at).unwrap();
    let after = match to {
        PersonMove::Close => Status::Done,
        PersonMove::Cancel => Status::Canceled,
        _ => Status::Todo,
    };
    let entry = Entry {
        id: EntryId::mint(),
        issue: id.clone(),
        at,
        author: by,
        kind: EntryKind::Event(IssueEvent::StatusChanged {
            from: issue.status,
            to: after,
        }),
    };
    store
        .commit(owner.clone(), issue.version, change, vec![entry])
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn activity_counts_what_each_actor_opened_and_closed_in_the_window() {
    let (_directory, store) = store();
    let organization = OrganizationId::new("org").unwrap();
    let team = Owner::new(
        organization.clone(),
        OwnerRef::parse("group", "grp_red").unwrap(),
    );
    let person = Actor::Person(PrincipalId::new("p").unwrap());
    let agent = Actor::Thread(thread("t1"));
    let at = |title: &str, created_at: i64, by: &Actor| {
        let mut new = draft(title);
        new.issue.created_at = created_at;
        new.issue.created_by = by.clone();
        new.opened.author = by.clone();
        new.opened.at = created_at;
        new
    };
    let first = store
        .create(team.clone(), at("One", 100, &person))
        .await
        .unwrap()
        .unwrap();
    let second = store
        .create(team.clone(), at("Two", 150, &agent))
        .await
        .unwrap()
        .unwrap();
    store
        .create(team.clone(), at("Before", 99, &person))
        .await
        .unwrap()
        .unwrap();
    store
        .create(team.clone(), at("After", 200, &person))
        .await
        .unwrap()
        .unwrap();
    let mine = store
        .create(owner("p"), at("Mine", 120, &person))
        .await
        .unwrap()
        .unwrap();
    let elsewhere = Owner::person(
        OrganizationId::new("other").unwrap(),
        PrincipalId::new("p").unwrap(),
    );
    let theirs = store
        .create(elsewhere.clone(), at("Theirs", 120, &person))
        .await
        .unwrap()
        .unwrap();
    moved(
        &store,
        &team,
        &first.id,
        PersonMove::Close,
        agent.clone(),
        110,
    )
    .await;
    moved(
        &store,
        &team,
        &first.id,
        PersonMove::Reopen,
        person.clone(),
        120,
    )
    .await;
    moved(
        &store,
        &team,
        &first.id,
        PersonMove::Cancel,
        person.clone(),
        130,
    )
    .await;
    moved(
        &store,
        &team,
        &second.id,
        PersonMove::Close,
        person.clone(),
        199,
    )
    .await;
    moved(
        &store,
        &owner("p"),
        &mine.id,
        PersonMove::Close,
        person.clone(),
        200,
    )
    .await;
    moved(
        &store,
        &elsewhere,
        &theirs.id,
        PersonMove::Close,
        person.clone(),
        130,
    )
    .await;

    let tracker = Actor::Tracker(ExternalSource::Github);
    let mirrored = store
        .create(team.clone(), at("Mirrored", 140, &tracker))
        .await
        .unwrap()
        .unwrap();
    moved(&store, &team, &mirrored.id, PersonMove::Close, tracker, 141).await;
    let by_hand = store
        .create(team.clone(), at("Closed here", 99, &person))
        .await
        .unwrap()
        .unwrap();
    for status in Status::ALL.into_iter().filter(|status| status.is_closed()) {
        let to = if status == Status::Done {
            PersonMove::Close
        } else {
            PersonMove::Cancel
        };
        moved(&store, &team, &by_hand.id, to, agent.clone(), 150).await;
        moved(
            &store,
            &team,
            &by_hand.id,
            PersonMove::Reopen,
            agent.clone(),
            151,
        )
        .await;
    }

    let activity = store
        .activity(organization.clone(), 100, 200)
        .await
        .unwrap();
    let row = |owner: &Owner, actor: &Actor, created, closed| IssueActivity {
        owner: owner.clone(),
        actor: actor.clone(),
        created,
        closed,
    };
    assert_eq!(activity.len(), 3);
    for expected in [
        row(&team, &person, 1, 2),
        row(&team, &agent, 1, 3),
        row(&owner("p"), &person, 1, 0),
    ] {
        assert!(activity.contains(&expected), "{expected:?} in {activity:?}");
    }
    assert!(store
        .activity(organization, 201, 300)
        .await
        .unwrap()
        .is_empty());
}

fn by_app(title: &str) -> NewIssue {
    let author = Actor::App {
        app: ExtensionAppId::new("student-workspace").unwrap(),
        person: PrincipalId::new("p").unwrap(),
    };
    let mut new = draft(title);
    new.issue.created_by = author.clone();
    new.opened.author = author;
    new
}

#[tokio::test]
async fn spec_plugin_010_an_issue_an_app_opens_names_the_app_and_the_person() {
    let (_directory, store) = store();
    let opened = store
        .create(owner("p"), by_app("Help with the essay"))
        .await
        .unwrap()
        .unwrap();
    let read = store
        .read(owner("p"), opened.id.clone())
        .await
        .unwrap()
        .unwrap();
    let named = Actor::App {
        app: ExtensionAppId::new("student-workspace").unwrap(),
        person: PrincipalId::new("p").unwrap(),
    };
    assert_eq!(read.created_by, named);
    let entries = store
        .entries(owner("p"), opened.id, None, 10)
        .await
        .unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].author, named);
    let by_person = store
        .create(owner("p"), draft("Mine"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        store
            .read(owner("p"), by_person.id)
            .await
            .unwrap()
            .unwrap()
            .created_by,
        Actor::Person(PrincipalId::new("p").unwrap())
    );
}

#[tokio::test]
async fn spec_plugin_010_a_store_from_before_apps_keeps_its_issues_and_takes_an_apps() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("issues.sqlite3");
    let earlier = {
        let store = LocalIssueStore::open(&path).unwrap();
        store
            .create(owner("p"), draft("Before"))
            .await
            .unwrap()
            .unwrap()
    };
    nessa_local_database::rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch(
            "ALTER TABLE issues DROP COLUMN asked; ALTER TABLE entries DROP COLUMN asked; ALTER TABLE issues DROP COLUMN created_by_app; \
             ALTER TABLE entries DROP COLUMN author_app; \
             PRAGMA user_version = 8;",
        )
        .unwrap();
    let store = LocalIssueStore::open(&path).unwrap();
    assert_eq!(
        store
            .read(owner("p"), earlier.id.clone())
            .await
            .unwrap()
            .unwrap(),
        earlier
    );
    let opened = store
        .create(owner("p"), by_app("After"))
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        store
            .read(owner("p"), opened.id)
            .await
            .unwrap()
            .unwrap()
            .created_by,
        Actor::App { .. }
    ));
}

#[tokio::test]
async fn spec_plugin_010_an_app_is_stored_only_beside_a_person() {
    let (directory, store) = store();
    let issue = store
        .create(owner("p"), draft("Kept"))
        .await
        .unwrap()
        .unwrap();
    drop(store);
    let path = directory.path().join("private").join("issues.sqlite3");
    let connection = nessa_local_database::rusqlite::Connection::open(&path).unwrap();
    let insert = |kind: &str, author: &str| {
        connection.execute(
            "INSERT INTO entries (id, issue, at, author_kind, author, kind, body, author_app) \
             VALUES (?1, ?2, 1, ?3, ?4, 'event', '{}', 'student-workspace')",
            nessa_local_database::rusqlite::params![
                EntryId::mint().as_str(),
                issue.id.as_str(),
                kind,
                author
            ],
        )
    };
    assert!(insert("thread", "t").is_err());
    assert!(insert("person", "p").is_ok());
    assert!(actor_via("thread", "t", Some("student-workspace")).is_err());
    assert!(actor_via("person", "p", Some("Not An App")).is_err());
}

fn only(until: u64, since: Option<i64>) -> crate::application::OldClosed {
    crate::application::OldClosed { until, since }
}

fn named(id: &IssueId, asked: &[u8]) -> NewIssue {
    let mut new = draft("Named by its caller");
    new.issue.id = id.clone();
    new.opened.issue = id.clone();
    new.asked = Some(AskedFor::of(asked));
    new
}

#[tokio::test]
async fn spec_manage_001_the_same_named_issue_twice_is_one_issue() {
    let (_directory, store) = store();
    let id = IssueId::mint();
    let lookup = |who: &'static str, asked: &'static [u8]| {
        store.made_before(owner(who), id.clone(), AskedFor::of(asked))
    };
    assert_eq!(lookup("a", b"one").await.unwrap(), None);
    let made = store.create(owner("a"), named(&id, b"one")).await.unwrap();
    let made = made.unwrap();
    let again = store.create(owner("a"), named(&id, b"one")).await.unwrap();
    assert_eq!(again.unwrap(), made);
    assert_eq!(lookup("a", b"one").await.unwrap(), Some(Ok(made.clone())));
    for (who, asked) in [("a", b"two"), ("b", b"one")] {
        assert_eq!(
            store.create(owner(who), named(&id, asked)).await.unwrap(),
            Err(CommitRefusal::Reused)
        );
        assert_eq!(
            lookup(who, asked).await.unwrap(),
            Some(Err(CommitRefusal::Reused))
        );
    }
    let entries = store
        .entries(owner("a"), id.clone(), None, 8)
        .await
        .unwrap();
    assert_eq!(entries.len(), 1);
    let minted = draft("Named by Nessa");
    let taken = minted.issue.id.clone();
    store.create(owner("a"), minted).await.unwrap().unwrap();
    assert_eq!(
        store
            .create(owner("a"), named(&taken, b"one"))
            .await
            .unwrap(),
        Err(CommitRefusal::Reused)
    );
}

#[tokio::test]
async fn spec_manage_002_the_same_named_comment_twice_is_one_comment() {
    let (_directory, store) = store();
    let mut led = draft("Led");
    led.issue.lead = Some(Assignment {
        id: None,
        thread: thread("t1"),
        role: Role::Lead,
        started_at: 10,
    });
    let issue = store.create(owner("a"), led).await.unwrap().unwrap();
    let other = store.create(owner("a"), draft("Other")).await.unwrap();
    let other = other.unwrap();
    let id = EntryId::mint();
    let say = |on: &Issue, at: i64, asked: &'static [u8]| {
        let comment = Entry {
            id: id.clone(),
            issue: on.id.clone(),
            at,
            author: Actor::Person(PrincipalId::new("a").unwrap()),
            kind: EntryKind::Comment {
                body: crate::domain::CommentBody::new("Once").unwrap(),
                intent: crate::domain::Intent::Note,
                decision: None,
            },
        };
        let person = crate::application::Appender::Person {
            surface: "credential".to_owned(),
        };
        store.append(owner("a"), comment, person, Some(AskedFor::of(asked)))
    };
    let said = say(&issue, 50, b"one").await.unwrap().unwrap();
    assert_eq!(say(&issue, 60, b"one").await.unwrap().unwrap(), said);
    assert_eq!(said.at, 50);
    for (on, asked) in [(&issue, b"two"), (&other, b"one")] {
        assert_eq!(
            say(on, 70, asked).await.unwrap(),
            Err(CommitRefusal::Reused)
        );
    }
    let kept = store.entries(owner("a"), issue.id.clone(), None, 8).await;
    assert_eq!(kept.unwrap().len(), 2);
    assert_eq!(outbox_states(&store).len(), 1);
}
