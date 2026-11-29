use super::*;
use crate::application::{IssueFuture, PolicyUnavailable, ThreadFacts};
use crate::domain::{Label, PersonMove, Role};
use crate::infrastructure::{cedar::CedarIssuePolicyEvaluator, LocalIssueStore};
use nessa_auth::domain::{OrganizationId, PrincipalId};
use std::sync::atomic::{AtomicI64, Ordering};

struct Ticking(AtomicI64);

impl WallClock for Ticking {
    fn now_millis(&self) -> i64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}

struct Broken;

impl IssuePolicyEvaluator for Broken {
    fn evaluate(&self, _: ThreadFacts) -> Result<PolicyAnswer, PolicyUnavailable> {
        Err(PolicyUnavailable)
    }
}

fn owner() -> Owner {
    Owner::new(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("p").unwrap(),
    )
}

fn person() -> Actor {
    Actor::Person(PrincipalId::new("p").unwrap())
}

fn thread(name: &str) -> ThreadId {
    ThreadId::new(name).unwrap()
}

fn service_with(policy: Arc<dyn IssuePolicyEvaluator>) -> (tempfile::TempDir, IssuesService) {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap());
    (
        directory,
        IssuesService::new(store, policy, Arc::new(Ticking(AtomicI64::new(1000)))),
    )
}

fn service() -> (tempfile::TempDir, IssuesService) {
    service_with(Arc::new(CedarIssuePolicyEvaluator::new().unwrap()))
}

fn create(lead: Option<&str>) -> CreateIssue {
    CreateIssue {
        project: ProjectId::new("ch_gateway").unwrap(),
        title: Title::new("Stable Boat address").unwrap(),
        description: Description::new("It keeps one address across restarts.").unwrap(),
        priority: Priority::High,
        labels: Labels::default(),
        parent: None,
        external: Vec::new(),
        lead: lead.map(thread),
    }
}

fn body(text: &str) -> CommentBody {
    CommentBody::new(text).unwrap()
}

#[tokio::test]
async fn opening_with_a_lead_starts_the_work_and_records_each_step() {
    let (_directory, service) = service();
    let issue = service
        .create(owner(), person(), create(Some("t1")))
        .await
        .unwrap();
    assert_eq!(issue.status, Status::Working);
    assert_eq!(issue.role_of(&thread("t1")), Some(Role::Lead));
    let read = service
        .read(owner(), IssueRef::Number(issue.number), None)
        .await
        .unwrap();
    let kinds: Vec<_> = read
        .entries
        .iter()
        .map(|entry| entry.kind.clone())
        .collect();
    assert_eq!(
        kinds,
        vec![
            EntryKind::Event(IssueEvent::Opened),
            EntryKind::Event(IssueEvent::HandedTo {
                thread: thread("t1"),
                from: None
            }),
            EntryKind::Event(IssueEvent::StatusChanged {
                from: Status::Todo,
                to: Status::Working
            }),
        ]
    );
}

#[tokio::test]
async fn the_lead_moves_status_and_a_helper_may_only_post() {
    let (_directory, service) = service();
    let issue = service
        .create(owner(), person(), create(Some("t1")))
        .await
        .unwrap();
    let issue = service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(issue.id),
            issue.version,
            PersonChange::AddHelper(thread("t2")),
        )
        .await
        .unwrap();
    service
        .thread_post(
            thread("t2"),
            IssueRef::Number(issue.number),
            body("Tests pass"),
            Intent::Update,
            None,
        )
        .await
        .unwrap();
    let refused = service
        .thread_move(
            thread("t2"),
            IssueRef::Number(issue.number),
            issue.version,
            AgentMove::Submit,
        )
        .await;
    assert_eq!(
        refused,
        Err(IssueError::NotPermitted {
            policy_ids: Box::new([])
        })
    );
    let moved = service
        .thread_move(
            thread("t1"),
            IssueRef::Number(issue.number),
            issue.version,
            AgentMove::Submit,
        )
        .await
        .unwrap();
    assert_eq!(moved.status, Status::Review);
}

#[tokio::test]
async fn a_late_write_from_a_replaced_lead_is_refused() {
    let (_directory, service) = service();
    let issue = service
        .create(owner(), person(), create(Some("t1")))
        .await
        .unwrap();
    let read_version = issue.version;
    service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(issue.id.clone()),
            read_version,
            PersonChange::HandTo(thread("t2")),
        )
        .await
        .unwrap();
    // The old lead no longer finds the issue at all.
    assert_eq!(
        service
            .thread_move(
                thread("t1"),
                IssueRef::Id(issue.id.clone()),
                read_version,
                AgentMove::Submit
            )
            .await,
        Err(IssueError::NotFound)
    );
    assert_eq!(
        service
            .thread_post(
                thread("t1"),
                IssueRef::Id(issue.id.clone()),
                body("late"),
                Intent::Update,
                None
            )
            .await,
        Err(IssueError::NotFound)
    );
    // The new lead, writing from the version before the hand-off, is stale.
    assert_eq!(
        service
            .thread_move(
                thread("t2"),
                IssueRef::Id(issue.id),
                read_version,
                AgentMove::Submit
            )
            .await,
        Err(IssueError::Stale)
    );
}

#[tokio::test]
async fn closing_and_reopening_does_not_let_an_earlier_round_land() {
    let (_directory, service) = service();
    let issue = service
        .create(owner(), person(), create(Some("t1")))
        .await
        .unwrap();
    let earlier = issue.version;
    let id = IssueRef::Id(issue.id.clone());
    let closed = service
        .person_change(
            owner(),
            person(),
            id.clone(),
            earlier,
            PersonChange::Move(PersonMove::Close),
        )
        .await
        .unwrap();
    let reopened = service
        .person_change(
            owner(),
            person(),
            id.clone(),
            closed.version,
            PersonChange::Move(PersonMove::Reopen),
        )
        .await
        .unwrap();
    service
        .person_change(
            owner(),
            person(),
            id.clone(),
            reopened.version,
            PersonChange::HandTo(thread("t1")),
        )
        .await
        .unwrap();
    assert_eq!(
        service
            .thread_move(thread("t1"), id, earlier, AgentMove::Submit)
            .await,
        Err(IssueError::Stale)
    );
}

#[tokio::test]
async fn a_policy_that_cannot_answer_refuses_the_write() {
    let (_directory, service) = service_with(Arc::new(Broken));
    let issue = service
        .create(owner(), person(), create(Some("t1")))
        .await
        .unwrap();
    assert_eq!(
        service
            .thread_post(
                thread("t1"),
                IssueRef::Id(issue.id),
                body("x"),
                Intent::Note,
                None
            )
            .await,
        Err(IssueError::PolicyUnavailable)
    );
}

#[tokio::test]
async fn another_owner_cannot_read_or_change_the_issue() {
    let (_directory, service) = service();
    let issue = service
        .create(owner(), person(), create(None))
        .await
        .unwrap();
    let stranger = Owner::new(
        OrganizationId::new("org").unwrap(),
        PrincipalId::new("q").unwrap(),
    );
    assert!(matches!(
        service
            .read(stranger.clone(), IssueRef::Id(issue.id.clone()), None)
            .await,
        Err(IssueError::NotFound)
    ));
    assert!(matches!(
        service
            .person_change(
                stranger,
                person(),
                IssueRef::Id(issue.id),
                0,
                PersonChange::Move(PersonMove::Close)
            )
            .await,
        Err(IssueError::NotFound)
    ));
}

#[tokio::test]
async fn a_parent_must_be_one_of_the_owners_issues() {
    let (_directory, service) = service();
    let mut orphan = create(None);
    orphan.parent = Some(IssueRef::Number(IssueNumber::new(9).unwrap()));
    assert!(matches!(
        service.create(owner(), person(), orphan).await,
        Err(IssueError::NotFound)
    ));
    let parent = service
        .create(owner(), person(), create(None))
        .await
        .unwrap();
    let mut child = create(None);
    child.parent = Some(IssueRef::Number(parent.number));
    let child = service.create(owner(), person(), child).await.unwrap();
    assert_eq!(child.parent, Some(parent.id));
    let listed = service.list(owner(), IssueFilter::default()).await.unwrap();
    assert_eq!(listed.len(), 2);
}

#[tokio::test]
async fn a_comment_by_the_person_is_appended() {
    let (_directory, service) = service();
    let issue = service
        .create(owner(), person(), create(None))
        .await
        .unwrap();
    service
        .comment(
            owner(),
            person(),
            IssueRef::Id(issue.id.clone()),
            body("Use the pinned host"),
            Intent::Note,
        )
        .await
        .unwrap();
    let read = service
        .read(owner(), IssueRef::Id(issue.id), None)
        .await
        .unwrap();
    assert!(matches!(
        read.entries.last().unwrap().kind,
        EntryKind::Comment {
            intent: Intent::Note,
            ..
        }
    ));
    // A comment does not move the version: threads writing from it stay current.
    assert_eq!(read.issue.version, 0);
}

#[tokio::test]
async fn the_lead_splits_off_a_sub_issue_that_nobody_is_on_yet() {
    let (_directory, service) = service();
    let parent = service
        .create(owner(), person(), create(Some("lead")))
        .await
        .unwrap();
    service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(parent.id.clone()),
            parent.version,
            PersonChange::AddHelper(thread("helper")),
        )
        .await
        .unwrap();
    let base = service
        .read(owner(), IssueRef::Id(parent.id.clone()), None)
        .await
        .unwrap()
        .issue
        .version;
    let split = |by: &str| {
        service.thread_split(
            thread(by),
            IssueRef::Id(parent.id.clone()),
            base,
            Title::new("Safari only").unwrap(),
            Description::default(),
            Priority::Low,
        )
    };
    assert!(matches!(
        split("helper").await,
        Err(IssueError::NotPermitted { .. })
    ));
    assert!(matches!(split("stranger").await, Err(IssueError::NotFound)));
    let child = split("lead").await.unwrap();
    assert_eq!(child.parent, Some(parent.id.clone()));
    assert_eq!(child.project, parent.project);
    assert_eq!(child.status, Status::Todo);
    assert!(child.lead.is_none());
    assert_eq!(child.created_by, Actor::Thread(thread("lead")));
    // The owner sees it among their own issues.
    let read = service
        .read(owner(), IssueRef::Id(child.id), None)
        .await
        .unwrap();
    assert_eq!(read.issue.title.as_str(), "Safari only");
}

#[tokio::test]
async fn a_thread_reads_only_an_issue_it_is_on_and_only_the_newest_entries() {
    let (_directory, service) = service();
    let issue = service
        .create(owner(), person(), create(Some("lead")))
        .await
        .unwrap();
    for n in 0..3 {
        service
            .thread_post(
                thread("lead"),
                IssueRef::Id(issue.id.clone()),
                body(&format!("update {n}")),
                Intent::Update,
                None,
            )
            .await
            .unwrap();
    }
    let read = service
        .thread_read(thread("lead"), IssueRef::Id(issue.id.clone()), 2)
        .await
        .unwrap();
    assert_eq!(read.entries.len(), 2);
    assert!(matches!(
        &read.entries[1].kind,
        EntryKind::Comment { body, .. } if body.as_str() == "update 2"
    ));
    assert!(matches!(
        service
            .thread_read(thread("stranger"), IssueRef::Id(issue.id), 2)
            .await,
        Err(IssueError::NotFound)
    ));
}

/// A tracker whose open issues the test sets.
struct Tracker(std::sync::Mutex<Result<crate::application::OpenIssues, SourceError>>);

impl Tracker {
    fn open(issues: &[(u64, &str)], complete: bool) -> crate::application::OpenIssues {
        crate::application::OpenIssues {
            issues: issues
                .iter()
                .map(|(number, title)| crate::application::OutsideIssue {
                    issue: ExternalIssue::parse(
                        "github",
                        &format!("nessalabs/nessa-agent#{number}"),
                    )
                    .unwrap(),
                    title: (*title).to_owned(),
                    body: format!("body {number}"),
                })
                .collect(),
            complete,
        }
    }

    fn set(&self, answer: Result<crate::application::OpenIssues, SourceError>) {
        *self.0.lock().unwrap() = answer;
    }
}

impl ExternalIssues for Tracker {
    fn open_issues(&self, _: &ExternalProject) -> crate::application::SourceFuture<'_> {
        let answer = self.0.lock().unwrap().clone();
        Box::pin(async move { answer })
    }
}

fn tracked() -> (tempfile::TempDir, IssuesService, Arc<Tracker>) {
    let (directory, service) = service();
    let tracker = Arc::new(Tracker(std::sync::Mutex::new(Ok(Tracker::open(&[], true)))));
    (directory, service.with_external(tracker.clone()), tracker)
}

fn project() -> ProjectId {
    // The project `create` opens its issues in.
    ProjectId::new("ch_gateway").unwrap()
}

fn github() -> ExternalProject {
    ExternalProject::parse("github", "nessalabs/nessa-agent").unwrap()
}

#[tokio::test]
async fn a_github_project_mirrors_open_issues_and_follows_their_titles_and_state() {
    let (_directory, service, tracker) = tracked();
    assert!(matches!(
        service.sync(owner(), project()).await,
        Err(IssueError::NoSource)
    ));
    let set = service
        .set_source(owner(), project(), Some(github()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(set.synced_at, None);
    // A project that takes its issues from GitHub does not open its own.
    assert!(matches!(
        service.create(owner(), person(), create(None)).await,
        Err(IssueError::SourcedElsewhere)
    ));

    tracker.set(Ok(Tracker::open(
        &[(1, "Fix export"), (2, "Pin host\u{7}")],
        true,
    )));
    let first = service.sync(owner(), project()).await.unwrap();
    assert_eq!((first.created, first.updated, first.closed), (2, 0, 0));
    let listed = service.list(owner(), IssueFilter::default()).await.unwrap();
    assert_eq!(listed.len(), 2);
    let pinned = listed
        .iter()
        .find(|i| i.title.as_str() == "Pin host")
        .unwrap();
    assert_eq!(
        pinned.created_by,
        Actor::Tracker(crate::domain::ExternalSource::Github)
    );
    assert_eq!(pinned.description.as_str(), "body 2");

    // Reading again changes nothing.
    let again = service.sync(owner(), project()).await.unwrap();
    assert_eq!((again.created, again.updated, again.closed), (0, 0, 0));

    // A renamed issue takes the new title; one gone from the open list closes.
    tracker.set(Ok(Tracker::open(&[(1, "Fix Safari export")], true)));
    let renamed = service.sync(owner(), project()).await.unwrap();
    assert_eq!((renamed.updated, renamed.closed), (1, 1));
    let all = service
        .list(
            owner(),
            IssueFilter {
                include_closed: true,
                ..IssueFilter::default()
            },
        )
        .await
        .unwrap();
    assert!(all.iter().any(|i| i.title.as_str() == "Fix Safari export"));
    assert!(all
        .iter()
        .any(|i| i.title.as_str() == "Pin host" && i.status == Status::Done));

    // A read cut short closes nothing; one open again there reopens here.
    tracker.set(Ok(Tracker::open(&[], false)));
    let partial = service.sync(owner(), project()).await.unwrap();
    assert_eq!(partial.closed, 0);
    tracker.set(Ok(Tracker::open(
        &[(1, "Fix Safari export"), (2, "Pin host")],
        true,
    )));
    let reopened = service.sync(owner(), project()).await.unwrap();
    assert_eq!((reopened.created, reopened.reopened), (0, 1));
    let source = service.source(owner(), project()).await.unwrap().unwrap();
    assert_eq!(source.synced_at, Some(reopened.synced_at));
}

#[tokio::test]
async fn a_tracker_that_cannot_be_read_changes_nothing() {
    let (_directory, service, tracker) = tracked();
    service
        .set_source(owner(), project(), Some(github()))
        .await
        .unwrap();
    tracker.set(Err(SourceError::Unauthorized));
    assert_eq!(
        service.sync(owner(), project()).await,
        Err(IssueError::Source(SourceError::Unauthorized))
    );
    assert!(service
        .list(owner(), IssueFilter::default())
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        service
            .source(owner(), project())
            .await
            .unwrap()
            .unwrap()
            .synced_at,
        None
    );
    // Back to Nessa: the project opens its own issues again.
    service.set_source(owner(), project(), None).await.unwrap();
    assert!(service
        .create(owner(), person(), create(None))
        .await
        .is_ok());
}

#[tokio::test]
async fn a_split_decided_before_a_hand_off_or_close_opens_nothing() {
    let (_directory, service) = service();
    let parent = service
        .create(owner(), person(), create(Some("lead")))
        .await
        .unwrap();
    let split = |base: u64| {
        service.thread_split(
            thread("lead"),
            IssueRef::Id(parent.id.clone()),
            base,
            Title::new("Safari only").unwrap(),
            Description::default(),
            Priority::Low,
        )
    };
    // A split from an older read than the current version is refused.
    assert!(matches!(
        split(parent.version - 1).await,
        Err(IssueError::Stale)
    ));
    // The store itself refuses a split whose facts moved on after the
    // service checked them: the thread no longer leads, or the parent is
    // closed, or its version moved.
    let store = service.store.clone();
    let draft = |guard: Opening| NewIssue {
        issue: Issue {
            parent: Some(parent.id.clone()),
            ..parent.clone()
        },
        opened: Entry {
            id: EntryId::mint(),
            issue: parent.id.clone(),
            at: 1,
            author: Actor::Thread(thread("lead")),
            kind: EntryKind::Event(IssueEvent::Opened),
        },
        only_if: guard,
    };
    let fresh = |draft: NewIssue| {
        let id = IssueId::mint();
        NewIssue {
            issue: Issue {
                id: id.clone(),
                ..draft.issue
            },
            opened: Entry {
                issue: id,
                ..draft.opened
            },
            only_if: draft.only_if,
        }
    };
    for guard in [
        Opening::Split {
            parent: parent.id.clone(),
            version: parent.version + 1,
            lead: thread("lead"),
        },
        Opening::Split {
            parent: parent.id.clone(),
            version: parent.version,
            lead: thread("someone-else"),
        },
    ] {
        assert_eq!(
            store
                .create(owner(), fresh(draft(guard)))
                .await
                .unwrap()
                .map(|_| ()),
            Err(CommitRefusal::Stale)
        );
    }
    let handed = service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(parent.id.clone()),
            parent.version,
            PersonChange::HandTo(thread("next")),
        )
        .await
        .unwrap();
    // The old lead's split, checked at the old version, lands nowhere.
    assert_eq!(
        store
            .create(
                owner(),
                fresh(draft(Opening::Split {
                    parent: parent.id.clone(),
                    version: parent.version,
                    lead: thread("lead"),
                }))
            )
            .await
            .unwrap()
            .map(|_| ()),
        Err(CommitRefusal::Stale)
    );
    let closed = service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(parent.id.clone()),
            handed.version,
            PersonChange::Move(PersonMove::Cancel),
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .create(
                owner(),
                fresh(draft(Opening::Split {
                    parent: parent.id.clone(),
                    version: closed.version,
                    lead: thread("next"),
                }))
            )
            .await
            .unwrap()
            .map(|_| ()),
        Err(CommitRefusal::Stale)
    );
    let listed = service
        .list(
            owner(),
            IssueFilter {
                include_closed: true,
                ..IssueFilter::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(listed.len(), 1, "no sub-issue opened");
}

#[tokio::test]
async fn the_lead_splits_under_a_mirror_in_a_github_project() {
    let (_directory, service, tracker) = tracked();
    service
        .set_source(owner(), project(), Some(github()))
        .await
        .unwrap()
        .unwrap();
    tracker.set(Ok(Tracker::open(&[(1, "Fix export")], true)));
    service.sync(owner(), project()).await.unwrap();
    let mirror = service
        .list(owner(), IssueFilter::default())
        .await
        .unwrap()
        .remove(0);
    let led = service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(mirror.id.clone()),
            mirror.version,
            PersonChange::HandTo(thread("lead")),
        )
        .await
        .unwrap();
    let child = service
        .thread_split(
            thread("lead"),
            IssueRef::Id(mirror.id.clone()),
            led.version,
            Title::new("Only on Safari").unwrap(),
            Description::default(),
            Priority::None,
        )
        .await
        .unwrap();
    assert_eq!(child.parent, Some(mirror.id));
    assert!(child.external.is_empty());
}

#[tokio::test]
async fn an_edit_keeps_what_the_description_and_labels_were_and_became() {
    let (_directory, service) = service();
    let issue = service
        .create(owner(), person(), create(None))
        .await
        .unwrap();
    service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(issue.id.clone()),
            issue.version,
            PersonChange::Edit(IssueEdit {
                description: Some(Description::new("One address, pinned.").unwrap()),
                labels: Some(Labels::new(vec![Label::new("boat").unwrap()]).unwrap()),
                ..IssueEdit::default()
            }),
        )
        .await
        .unwrap();
    let read = service
        .read(owner(), IssueRef::Id(issue.id), None)
        .await
        .unwrap();
    let events: Vec<_> = read
        .entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Event(event) => Some(event.clone()),
            EntryKind::Comment { .. } => None,
        })
        .collect();
    assert!(events.contains(&IssueEvent::DescriptionChanged {
        from: Description::new("It keeps one address across restarts.").unwrap(),
        to: Description::new("One address, pinned.").unwrap(),
    }));
    assert!(events.contains(&IssueEvent::LabelsChanged {
        from: Labels::default(),
        to: Labels::new(vec![Label::new("boat").unwrap()]).unwrap(),
    }));
}

#[tokio::test]
async fn reads_show_the_newest_entries_and_page_back_to_the_first() {
    let (_directory, service) = service();
    let issue = service
        .create(owner(), person(), create(Some("lead")))
        .await
        .unwrap();
    // More comments than one page holds, some of them as large as allowed.
    let large = "x".repeat(CommentBody::MAX_BYTES);
    for n in 0..(MAX_ENTRIES + 30) {
        let text = if n % 40 == 0 {
            large.clone()
        } else {
            format!("comment {n}")
        };
        service
            .comment(
                owner(),
                person(),
                IssueRef::Id(issue.id.clone()),
                body(&text),
                Intent::Note,
            )
            .await
            .unwrap();
    }
    let newest = "comment 129";
    let said = |entry: &Entry| match &entry.kind {
        EntryKind::Comment { body, .. } => Some(body.as_str().to_owned()),
        EntryKind::Event(_) => None,
    };
    let first = service
        .read(owner(), IssueRef::Id(issue.id.clone()), None)
        .await
        .unwrap();
    assert_eq!(said(first.entries.last().unwrap()).as_deref(), Some(newest));
    assert!(first.more);
    // Paging back by the oldest entry returned reaches every entry once.
    let mut seen: Vec<EntryId> = first.entries.iter().map(|e| e.id.clone()).collect();
    let mut page = first;
    while page.more {
        page = service
            .read(
                owner(),
                IssueRef::Id(issue.id.clone()),
                Some(page.entries[0].id.clone()),
            )
            .await
            .unwrap();
        assert!(!page.entries.is_empty());
        let mut ids: Vec<EntryId> = page.entries.iter().map(|e| e.id.clone()).collect();
        ids.extend(seen);
        seen = ids;
    }
    // Opening with a lead records opened, handed-to and the move to Working first.
    let all = MAX_ENTRIES + 30 + 3;
    assert_eq!(seen.len(), all);
    let mut unique = seen.clone();
    unique.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    unique.dedup();
    assert_eq!(unique.len(), all);

    // A thread's read is the newest window too, however long the timeline.
    let read = service
        .thread_read(thread("lead"), IssueRef::Id(issue.id.clone()), 20)
        .await
        .unwrap();
    assert_eq!(read.entries.len(), 20);
    assert!(read.more);
    assert_eq!(said(read.entries.last().unwrap()).as_deref(), Some(newest));
}

struct DenyAll;

impl IssuePolicyEvaluator for DenyAll {
    fn evaluate(&self, _: ThreadFacts) -> Result<PolicyAnswer, PolicyUnavailable> {
        Ok(PolicyAnswer::Deny {
            policy_ids: Box::new([]),
        })
    }
}

fn store_at(directory: &tempfile::TempDir) -> Arc<LocalIssueStore> {
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    Arc::new(LocalIssueStore::open(&private.join("issues.sqlite3")).unwrap())
}

#[tokio::test]
async fn every_thread_read_and_write_keeps_cedars_decision_before_it_answers() {
    let directory = tempfile::tempdir().unwrap();
    let store = store_at(&directory);
    let service = IssuesService::new(
        store.clone(),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        Arc::new(Ticking(AtomicI64::new(1000))),
    );
    let issue = service
        .create(owner(), person(), create(Some("t1")))
        .await
        .unwrap();
    let issue = service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(issue.id),
            issue.version,
            PersonChange::AddHelper(thread("t2")),
        )
        .await
        .unwrap();
    assert_eq!(service.thread_issues(thread("t1")).await.unwrap().len(), 1);
    service
        .thread_post(
            thread("t1"),
            IssueRef::Id(issue.id.clone()),
            body("plan"),
            Intent::Plan,
            None,
        )
        .await
        .unwrap();
    // The helper may not move the status: the refusal is kept too.
    assert!(matches!(
        service
            .thread_move(
                thread("t2"),
                IssueRef::Id(issue.id.clone()),
                issue.version,
                AgentMove::Submit,
            )
            .await,
        Err(IssueError::NotPermitted { .. })
    ));
    let kept = store.decisions(owner(), issue.id.clone()).await.unwrap();
    let seen: Vec<_> = kept
        .iter()
        .map(|record| {
            (
                record.thread.as_str().to_owned(),
                record.facts.action,
                record.facts.role,
                record.version,
                record.answer.clone(),
            )
        })
        .collect();
    let permit = |id: &str| {
        Ok(PolicyAnswer::Permit {
            policy_ids: vec![id.into()].into_boxed_slice(),
        })
    };
    assert_eq!(
        seen,
        vec![
            (
                "t1".to_owned(),
                ThreadAction::Read,
                Some(Role::Lead),
                issue.version,
                permit("issue.thread.read")
            ),
            (
                "t1".to_owned(),
                ThreadAction::Post,
                Some(Role::Lead),
                issue.version,
                permit("issue.thread.post")
            ),
            (
                "t2".to_owned(),
                ThreadAction::Move,
                Some(Role::Helper),
                issue.version,
                Ok(PolicyAnswer::Deny {
                    policy_ids: Box::new([])
                })
            ),
        ]
    );
    assert!(kept.iter().all(|record| record.owner == owner()));
}

#[tokio::test]
async fn a_thread_cedar_does_not_let_read_sees_nothing_of_the_issue() {
    let (_directory, service) = service_with(Arc::new(DenyAll));
    let issue = service
        .create(owner(), person(), create(Some("t1")))
        .await
        .unwrap();
    assert!(service
        .thread_issues(thread("t1"))
        .await
        .unwrap()
        .is_empty());
    assert!(matches!(
        service
            .thread_read(thread("t1"), IssueRef::Id(issue.id.clone()), 10)
            .await,
        Err(IssueError::NotPermitted { .. })
    ));
    assert!(matches!(
        service
            .thread_text(thread("t1"), IssueRef::Id(issue.id), None)
            .await,
        Err(IssueError::NotPermitted { .. })
    ));
    // A policy that cannot answer shows nothing either.
    let (_directory, service) = service_with(Arc::new(Broken));
    service
        .create(owner(), person(), create(Some("t1")))
        .await
        .unwrap();
    assert_eq!(
        service.thread_issues(thread("t1")).await,
        Err(IssueError::PolicyUnavailable)
    );
}

/// The real store, except that it cannot keep a decision.
struct NoAudit(Arc<LocalIssueStore>);

impl IssueStore for NoAudit {
    fn create(&self, owner: Owner, new: NewIssue) -> IssueFuture<'_, Result<Issue, CommitRefusal>> {
        self.0.create(owner, new)
    }
    fn read(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Option<Issue>> {
        self.0.read(owner, id)
    }
    fn read_number(&self, owner: Owner, number: IssueNumber) -> IssueFuture<'_, Option<Issue>> {
        self.0.read_number(owner, number)
    }
    fn list(&self, owner: Owner, filter: IssueFilter, limit: usize) -> IssueFuture<'_, Vec<Issue>> {
        self.0.list(owner, filter, limit)
    }
    fn entries(
        &self,
        owner: Owner,
        id: IssueId,
        before: Option<EntryId>,
        limit: usize,
    ) -> IssueFuture<'_, Vec<Entry>> {
        self.0.entries(owner, id, before, limit)
    }
    fn entry(&self, owner: Owner, id: IssueId, entry: EntryId) -> IssueFuture<'_, Option<Entry>> {
        self.0.entry(owner, id, entry)
    }
    fn commit(
        &self,
        owner: Owner,
        base: u64,
        change: Change,
        entries: Vec<Entry>,
    ) -> IssueFuture<'_, Result<Issue, CommitRefusal>> {
        self.0.commit(owner, base, change, entries)
    }
    fn append(
        &self,
        owner: Owner,
        entry: Entry,
        holder: Option<ThreadId>,
    ) -> IssueFuture<'_, Result<(), CommitRefusal>> {
        self.0.append(owner, entry, holder)
    }
    fn mirror_of(
        &self,
        owner: Owner,
        project: ProjectId,
        of: ExternalIssue,
    ) -> IssueFuture<'_, Option<Issue>> {
        self.0.mirror_of(owner, project, of)
    }
    fn open_mirrors(
        &self,
        owner: Owner,
        project: ProjectId,
    ) -> IssueFuture<'_, Vec<(ExternalIssue, Issue)>> {
        self.0.open_mirrors(owner, project)
    }
    fn record_decisions(&self, _: Vec<DecisionRecord>) -> IssueFuture<'_, ()> {
        Box::pin(async { Err(StoreError::Unavailable) })
    }
    fn decisions(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Vec<DecisionRecord>> {
        self.0.decisions(owner, id)
    }
    fn assigned_to(&self, thread: ThreadId) -> IssueFuture<'_, Vec<(Owner, Issue)>> {
        self.0.assigned_to(thread)
    }
    fn assignments(&self, owner: Owner, id: IssueId) -> IssueFuture<'_, Vec<AssignmentRecord>> {
        self.0.assignments(owner, id)
    }
    fn source(&self, owner: Owner, project: ProjectId) -> IssueFuture<'_, Option<ProjectSource>> {
        self.0.source(owner, project)
    }
    fn set_source(
        &self,
        owner: Owner,
        project: ProjectId,
        source: Option<ExternalProject>,
    ) -> IssueFuture<'_, ()> {
        self.0.set_source(owner, project, source)
    }
    fn mark_synced(
        &self,
        owner: Owner,
        project: ProjectId,
        source: ExternalProject,
        at: i64,
    ) -> IssueFuture<'_, ()> {
        self.0.mark_synced(owner, project, source, at)
    }
}

#[tokio::test]
async fn a_decision_that_cannot_be_kept_refuses_the_read_and_writes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let store = store_at(&directory);
    let service = IssuesService::new(
        Arc::new(NoAudit(store.clone())),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        Arc::new(Ticking(AtomicI64::new(1000))),
    );
    let issue = service
        .create(owner(), person(), create(Some("t1")))
        .await
        .unwrap();
    let before = store
        .entries(owner(), issue.id.clone(), None, 100)
        .await
        .unwrap();
    assert_eq!(
        service.thread_issues(thread("t1")).await,
        Err(IssueError::Unavailable)
    );
    assert_eq!(
        service
            .thread_post(
                thread("t1"),
                IssueRef::Id(issue.id.clone()),
                body("plan"),
                Intent::Plan,
                None
            )
            .await,
        Err(IssueError::Unavailable)
    );
    assert!(matches!(
        service
            .thread_move(
                thread("t1"),
                IssueRef::Id(issue.id.clone()),
                issue.version,
                AgentMove::Submit
            )
            .await,
        Err(IssueError::Unavailable)
    ));
    let after = store
        .entries(owner(), issue.id.clone(), None, 100)
        .await
        .unwrap();
    assert_eq!(after, before);
    assert_eq!(
        store
            .read(owner(), issue.id)
            .await
            .unwrap()
            .unwrap()
            .version,
        issue.version
    );
}

#[tokio::test]
async fn a_persons_link_to_the_tracked_repository_is_a_reference_not_a_mirror() {
    let (_directory, service, tracker) = tracked();
    // Before the project took GitHub's issues, the person linked their own
    // issue to GitHub #7 and to pull request #9.
    let mut native = create(None);
    native.external = vec![
        ExternalIssue::parse("github", "nessalabs/nessa-agent#7").unwrap(),
        ExternalIssue::parse("github", "nessalabs/nessa-agent#9").unwrap(),
    ];
    let native = service.create(owner(), person(), native).await.unwrap();
    service
        .set_source(owner(), project(), Some(github()))
        .await
        .unwrap();
    tracker.set(Ok(Tracker::open(&[(7, "Seven on GitHub")], true)));
    let first = service.sync(owner(), project()).await.unwrap();
    // #7 gets its own mirror; #9 (not an open issue there) closes nothing.
    assert_eq!((first.created, first.updated, first.closed), (1, 0, 0));
    let still = service
        .read(owner(), IssueRef::Id(native.id.clone()), None)
        .await
        .unwrap()
        .issue;
    assert_eq!(still.title, native.title);
    assert_eq!(still.status, native.status);
    // #7 closing there closes its mirror, and only it.
    tracker.set(Ok(Tracker::open(&[], true)));
    let closed = service.sync(owner(), project()).await.unwrap();
    assert_eq!(closed.closed, 1);
    let still = service
        .read(owner(), IssueRef::Id(native.id), None)
        .await
        .unwrap()
        .issue;
    assert_eq!(still.status, native.status);
}

#[tokio::test]
async fn an_old_mirror_behind_five_hundred_newer_issues_is_still_followed() {
    let (_directory, service, tracker) = tracked();
    service
        .set_source(owner(), project(), Some(github()))
        .await
        .unwrap();
    tracker.set(Ok(Tracker::open(&[(1, "Oldest")], true)));
    assert_eq!(service.sync(owner(), project()).await.unwrap().created, 1);
    // MAX_LIST newer issues in the same project push the mirror out of a
    // first page.
    service.set_source(owner(), project(), None).await.unwrap();
    for _ in 0..MAX_LIST {
        service
            .create(owner(), person(), create(None))
            .await
            .unwrap();
    }
    service
        .set_source(owner(), project(), Some(github()))
        .await
        .unwrap();
    tracker.set(Ok(Tracker::open(&[(1, "Oldest, renamed")], true)));
    let renamed = service.sync(owner(), project()).await.unwrap();
    assert_eq!((renamed.created, renamed.updated), (0, 1));
    tracker.set(Ok(Tracker::open(&[], true)));
    assert_eq!(service.sync(owner(), project()).await.unwrap().closed, 1);
}
