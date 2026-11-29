use super::*;
use crate::application::IssueStore;
use crate::domain::PersonMove;

fn owner(name: &str) -> Owner {
    Owner::new(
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
async fn a_thread_appends_only_while_it_holds_an_assignment() {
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
                crate::application::Appender::Thread(thread("t1"))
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
            crate::application::Appender::Thread(thread("t1")),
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
