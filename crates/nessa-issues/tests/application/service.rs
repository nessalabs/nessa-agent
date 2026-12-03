use super::*;
use crate::application::{GithubReadFacts, IssueFuture, PolicyUnavailable, ThreadFacts};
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

    fn read_github(&self, _: GithubReadFacts) -> Result<PolicyAnswer, PolicyUnavailable> {
        Err(PolicyUnavailable)
    }

    fn use_board(
        &self,
        _: crate::application::BoardFacts,
    ) -> Result<PolicyAnswer, PolicyUnavailable> {
        Err(PolicyUnavailable)
    }
}

fn owner() -> Owner {
    Owner::person(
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
        .create(
            owner(),
            person(),
            create(Some("t1")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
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
    assert_eq!(issue.version, 0);
    assert_eq!(
        kinds,
        vec![EntryKind::Event(IssueEvent::Opened(Box::new(
            crate::domain::OpenedValues {
                title: issue.title.clone(),
                description: issue.description.clone(),
                status: Status::Working,
                priority: Priority::High,
                labels: Labels::default(),
                parent: None,
                external: Vec::new(),
                lead: Some(thread("t1")),
            }
        )))]
    );
}

#[tokio::test]
async fn the_lead_moves_status_and_a_helper_may_only_post() {
    let (_directory, service) = service();
    let issue = service
        .create(
            owner(),
            person(),
            create(Some("t1")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let issue = service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(issue.id),
            issue.version,
            PersonChange::AddHelper(thread("t2")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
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
        .create(
            owner(),
            person(),
            create(Some("t1")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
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
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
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
        .create(
            owner(),
            person(),
            create(Some("t1")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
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
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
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
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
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
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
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
        .create(
            owner(),
            person(),
            create(Some("t1")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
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
        .create(
            owner(),
            person(),
            create(None),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let stranger = Owner::person(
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
                PersonChange::Move(PersonMove::Close),
                &nessa_auth::application::owner_moves::OwnerMoves::default()
                    .steady()
                    .await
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
        service
            .create(
                owner(),
                person(),
                orphan,
                &nessa_auth::application::owner_moves::OwnerMoves::default()
                    .steady()
                    .await
            )
            .await,
        Err(IssueError::NotFound)
    ));
    let parent = service
        .create(
            owner(),
            person(),
            create(None),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let mut child = create(None);
    child.parent = Some(IssueRef::Number(parent.number));
    let child = service
        .create(
            owner(),
            person(),
            child,
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    assert_eq!(child.parent, Some(parent.id));
    let listed = service
        .list(owner(), IssueFilter::default(), None)
        .await
        .unwrap()
        .issues;
    assert_eq!(listed.len(), 2);
}

#[tokio::test]
async fn a_comment_by_the_person_is_appended() {
    let (_directory, service) = service();
    let issue = service
        .create(
            owner(),
            person(),
            create(None),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    service
        .comment(
            owner(),
            person(),
            IssueRef::Id(issue.id.clone()),
            body("Use the pinned host"),
            Intent::Note,
            "surface".to_owned(),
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
    assert_eq!(read.issue.version, 0);
}

#[tokio::test]
async fn the_lead_splits_off_a_sub_issue_that_nobody_is_on_yet() {
    let (_directory, service) = service();
    let parent = service
        .create(
            owner(),
            person(),
            create(Some("lead")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(parent.id.clone()),
            parent.version,
            PersonChange::AddHelper(thread("helper")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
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
        .create(
            owner(),
            person(),
            create(Some("lead")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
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
        .thread_read(thread("lead"), IssueRef::Id(issue.id.clone()), None, 2)
        .await
        .unwrap();
    assert_eq!(read.entries.len(), 2);
    assert!(matches!(
        &read.entries[1].kind,
        EntryKind::Comment { body, .. } if body.as_str() == "update 2"
    ));
    assert!(read.more);
    let older = service
        .thread_read(
            thread("lead"),
            IssueRef::Id(issue.id.clone()),
            Some(read.entries[0].id.clone()),
            2,
        )
        .await
        .unwrap();
    assert!(!older.entries.is_empty());
    assert!(older
        .entries
        .iter()
        .all(|entry| !read.entries.iter().any(|newer| newer.id == entry.id)));
    assert!(matches!(
        service
            .thread_read(thread("stranger"), IssueRef::Id(issue.id), None, 2)
            .await,
        Err(IssueError::NotFound)
    ));
}

#[tokio::test]
async fn a_split_decided_before_a_hand_off_or_close_opens_nothing() {
    let (_directory, service) = service();
    let parent = service
        .create(
            owner(),
            person(),
            create(Some("lead")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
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
    assert!(matches!(
        split(parent.version + 1).await,
        Err(IssueError::Stale)
    ));
    let store = service.store.clone();
    let as_lead = |name: &str| crate::application::Decided {
        thread: thread(name),
        facts: ThreadFacts {
            action: crate::application::ThreadAction::Split,
            role: Some(Role::Lead),
            closed: false,
        },
    };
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
            kind: EntryKind::Event(IssueEvent::Opened(Box::new(parent.opened()))),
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
            decided: as_lead("lead"),
        },
        Opening::Split {
            parent: parent.id.clone(),
            version: parent.version,
            decided: as_lead("someone-else"),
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
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .create(
                owner(),
                fresh(draft(Opening::Split {
                    parent: parent.id.clone(),
                    version: parent.version,
                    decided: as_lead("lead"),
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
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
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
                    decided: as_lead("next"),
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
            None,
        )
        .await
        .unwrap()
        .issues;
    assert_eq!(listed.len(), 1, "no sub-issue opened");
}

#[tokio::test]
async fn an_edit_keeps_what_the_description_and_labels_were_and_became() {
    let (_directory, service) = service();
    let issue = service
        .create(
            owner(),
            person(),
            create(None),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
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
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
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
        .create(
            owner(),
            person(),
            create(Some("lead")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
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
                "surface".to_owned(),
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
    let all = MAX_ENTRIES + 30 + 1;
    assert_eq!(seen.len(), all);
    let mut unique = seen.clone();
    unique.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    unique.dedup();
    assert_eq!(unique.len(), all);

    let read = service
        .thread_read(thread("lead"), IssueRef::Id(issue.id.clone()), None, 20)
        .await
        .unwrap();
    assert_eq!(read.entries.len(), 20);
    assert!(read.more);
    assert_eq!(said(read.entries.last().unwrap()).as_deref(), Some(newest));
}

fn under(parent: &Issue, title: &str) -> CreateIssue {
    CreateIssue {
        title: Title::new(title).unwrap(),
        parent: Some(IssueRef::Id(parent.id.clone())),
        ..create(None)
    }
}

async fn chain(service: &IssuesService, top: Issue, levels: usize) -> Vec<Issue> {
    let mut issues = vec![top];
    for n in 1..levels {
        let next = service
            .create(
                owner(),
                person(),
                under(issues.last().unwrap(), &format!("level {n}")),
                &nessa_auth::application::owner_moves::OwnerMoves::default()
                    .steady()
                    .await,
            )
            .await
            .unwrap();
        issues.push(next);
    }
    issues
}

async fn reparent(
    service: &IssuesService,
    issue: &Issue,
    parent: Option<&Issue>,
) -> Result<Issue, IssueError> {
    let current = service
        .issue(owner(), IssueRef::Id(issue.id.clone()))
        .await
        .unwrap();
    service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(issue.id.clone()),
            current.version,
            PersonChange::Edit(IssueEdit {
                parent: Some(parent.map(|parent| parent.id.clone())),
                ..IssueEdit::default()
            }),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
}

#[tokio::test]
async fn the_tree_refuses_loops_depth_past_eight_and_other_projects() {
    let (_directory, service) = service();
    let top = service
        .create(
            owner(),
            person(),
            create(None),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let levels = chain(&service, top, 8).await;
    assert_eq!(
        service
            .create(
                owner(),
                person(),
                under(&levels[7], "ninth"),
                &nessa_auth::application::owner_moves::OwnerMoves::default()
                    .steady()
                    .await
            )
            .await
            .unwrap_err(),
        IssueError::ParentTooDeep
    );
    assert_eq!(
        reparent(&service, &levels[0], Some(&levels[0]))
            .await
            .unwrap_err(),
        IssueError::Refused(IssueRefusal::OwnParent)
    );
    assert_eq!(
        reparent(&service, &levels[2], Some(&levels[5]))
            .await
            .unwrap_err(),
        IssueError::ParentCycle
    );
    let elsewhere = service
        .create(
            owner(),
            person(),
            CreateIssue {
                project: ProjectId::new("ch_other").unwrap(),
                ..create(None)
            },
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    assert_eq!(
        reparent(&service, &elsewhere, Some(&levels[0]))
            .await
            .unwrap_err(),
        IssueError::ParentOtherProject
    );
    assert_eq!(
        service
            .create(
                owner(),
                person(),
                CreateIssue {
                    project: ProjectId::new("ch_other").unwrap(),
                    ..under(&levels[0], "across")
                },
                &nessa_auth::application::owner_moves::OwnerMoves::default()
                    .steady()
                    .await
            )
            .await
            .unwrap_err(),
        IssueError::ParentOtherProject
    );
}

#[tokio::test]
async fn a_move_counts_everything_under_the_issue_that_moves() {
    let (_directory, service) = service();
    let tall_top = service
        .create(
            owner(),
            person(),
            create(None),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let tall = chain(&service, tall_top, 6).await;
    let branch_top = service
        .create(
            owner(),
            person(),
            create(None),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let branch = chain(&service, branch_top, 4).await;
    assert_eq!(
        reparent(&service, &tall[0], Some(&branch[3]))
            .await
            .unwrap_err(),
        IssueError::ParentTooDeep
    );
    let moved = reparent(&service, &tall[0], Some(&branch[1]))
        .await
        .unwrap();
    assert_eq!(moved.parent, Some(branch[1].id.clone()));
    let old_parent_count = service
        .issue(owner(), IssueRef::Id(branch[1].id.clone()))
        .await
        .unwrap()
        .tally
        .children;
    assert_eq!(old_parent_count, 2);
    assert_eq!(
        service
            .create(
                owner(),
                person(),
                under(&tall[5], "too deep"),
                &nessa_auth::application::owner_moves::OwnerMoves::default()
                    .steady()
                    .await
            )
            .await
            .unwrap_err(),
        IssueError::ParentTooDeep
    );
    let lead = service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(tall[5].id.clone()),
            service
                .issue(owner(), IssueRef::Id(tall[5].id.clone()))
                .await
                .unwrap()
                .version,
            PersonChange::HandTo(thread("deep")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    assert_eq!(
        service
            .thread_split(
                thread("deep"),
                IssueRef::Id(lead.id.clone()),
                lead.version,
                Title::new("split").unwrap(),
                Description::default(),
                Priority::None,
            )
            .await
            .unwrap_err(),
        IssueError::ParentTooDeep
    );
}

#[tokio::test]
async fn every_write_moves_the_change_number_and_the_feed_reads_it_once() {
    let (_directory, service) = service();
    let project = ProjectId::new("ch_gateway").unwrap();
    let start = service.head(owner()).await.unwrap();
    let a = service
        .create(
            owner(),
            person(),
            create(None),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let b = service
        .create(
            owner(),
            person(),
            under(&a, "child"),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let a_now = service
        .issue(owner(), IssueRef::Id(a.id.clone()))
        .await
        .unwrap();
    assert!(a_now.change_seq > b.change_seq);
    assert_eq!(a_now.tally.children, 1);
    service
        .comment(
            owner(),
            person(),
            IssueRef::Id(b.id.clone()),
            body("hello"),
            Intent::Note,
            "surface".to_owned(),
        )
        .await
        .unwrap();
    let head = service.head(owner()).await.unwrap();
    assert_eq!(head.incarnation, start.incarnation);
    let changed = service
        .changed_since(owner(), Some(project.clone()), start.change_seq, 64)
        .await
        .unwrap();
    let ids: Vec<_> = changed.iter().map(|issue| issue.id.clone()).collect();
    assert_eq!(ids, vec![a.id.clone(), b.id.clone()]);
    assert_eq!(changed[1].change_seq, head.change_seq);
    assert_eq!(changed[1].tally.entries, 2);
    assert!(service
        .changed_since(owner(), Some(project), head.change_seq, 64)
        .await
        .unwrap()
        .is_empty());
}

fn replay(entries: &[Entry]) -> crate::domain::OpenedValues {
    let mut values: Option<crate::domain::OpenedValues> = None;
    for entry in entries {
        let EntryKind::Event(event) = &entry.kind else {
            continue;
        };
        if let IssueEvent::Opened(opened) = event {
            assert!(values.is_none(), "one opened entry");
            values = Some((**opened).clone());
            continue;
        }
        let values = values.as_mut().expect("opened comes first");
        match event {
            IssueEvent::StatusChanged { from, to } => {
                assert_eq!(values.status, *from);
                values.status = *to;
            }
            IssueEvent::PriorityChanged { from, to } => {
                assert_eq!(values.priority, *from);
                values.priority = *to;
            }
            IssueEvent::TitleChanged { from, to } => {
                assert_eq!(&values.title, from);
                values.title = to.clone();
            }
            IssueEvent::DescriptionChanged { from, to } => {
                assert_eq!(&values.description, from);
                values.description = to.clone();
            }
            IssueEvent::LabelsChanged { from, to } => {
                assert_eq!(&values.labels, from);
                values.labels = to.clone();
            }
            IssueEvent::ParentChanged { from, to } => {
                assert_eq!(&values.parent, from);
                values.parent = to.clone();
            }
            IssueEvent::HandedTo { thread, from } => {
                assert_eq!(&values.lead, from);
                values.lead = Some(thread.clone());
            }
            IssueEvent::LeadRemoved { thread } => {
                assert_eq!(values.lead.as_ref(), Some(thread));
                values.lead = None;
            }
            IssueEvent::Linked { external } => values.external.push(external.clone()),
            IssueEvent::Unlinked { external } => values.external.retain(|link| link != external),
            IssueEvent::HelperAdded { .. }
            | IssueEvent::HelperRemoved { .. }
            | IssueEvent::SubIssueOpened { .. } => {}
            IssueEvent::Opened(_) => unreachable!(),
        }
    }
    values.expect("an opened entry")
}

#[tokio::test]
async fn a_timeline_replayed_from_opened_rebuilds_the_issue() {
    let (_directory, service) = service();
    let parent = service
        .create(
            owner(),
            person(),
            create(None),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let issue = service
        .create(
            owner(),
            person(),
            create(Some("first")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let id = IssueRef::Id(issue.id.clone());
    let changes = [
        PersonChange::Edit(IssueEdit {
            title: Some(Title::new("Renamed").unwrap()),
            description: Some(Description::default()),
            priority: Some(Priority::Low),
            labels: Some(Labels::new(vec![Label::new("bug").unwrap()]).unwrap()),
            parent: Some(Some(parent.id.clone())),
        }),
        PersonChange::HandTo(thread("second")),
        PersonChange::Edit(IssueEdit {
            description: Some(Description::new("Written again").unwrap()),
            ..IssueEdit::default()
        }),
        PersonChange::RemoveLead,
        PersonChange::Move(PersonMove::Close),
    ];
    for change in changes {
        let now = service.issue(owner(), id.clone()).await.unwrap();
        service
            .person_change(
                owner(),
                person(),
                id.clone(),
                now.version,
                change,
                &nessa_auth::application::owner_moves::OwnerMoves::default()
                    .steady()
                    .await,
            )
            .await
            .unwrap();
    }
    let read = service.read(owner(), id.clone(), None).await.unwrap();
    assert!(!read.more);
    let rebuilt = replay(&read.entries);
    assert_eq!(rebuilt, read.issue.opened());
    assert_eq!(rebuilt.status, Status::Done);
    assert_eq!(rebuilt.lead, None);
}

struct DenyAll;

impl IssuePolicyEvaluator for DenyAll {
    fn evaluate(&self, _: ThreadFacts) -> Result<PolicyAnswer, PolicyUnavailable> {
        Ok(PolicyAnswer::Deny {
            policy_ids: Box::new([]),
        })
    }

    fn read_github(&self, _: GithubReadFacts) -> Result<PolicyAnswer, PolicyUnavailable> {
        Ok(PolicyAnswer::Deny {
            policy_ids: Box::new([]),
        })
    }

    fn use_board(
        &self,
        _: crate::application::BoardFacts,
    ) -> Result<PolicyAnswer, PolicyUnavailable> {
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
        .create(
            owner(),
            person(),
            create(Some("t1")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let issue = service
        .person_change(
            owner(),
            person(),
            IssueRef::Id(issue.id),
            issue.version,
            PersonChange::AddHelper(thread("t2")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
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
        .create(
            owner(),
            person(),
            create(Some("t1")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    assert!(service
        .thread_issues(thread("t1"))
        .await
        .unwrap()
        .is_empty());
    assert!(matches!(
        service
            .thread_read(thread("t1"), IssueRef::Id(issue.id.clone()), None, 10)
            .await,
        Err(IssueError::NotPermitted { .. })
    ));
    assert!(matches!(
        service
            .thread_text(thread("t1"), IssueRef::Id(issue.id), None)
            .await,
        Err(IssueError::NotPermitted { .. })
    ));
    let (_directory, service) = service_with(Arc::new(Broken));
    service
        .create(
            owner(),
            person(),
            create(Some("t1")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    assert_eq!(
        service.thread_issues(thread("t1")).await,
        Err(IssueError::PolicyUnavailable)
    );
}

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
    fn list(
        &self,
        owner: Owner,
        filter: IssueFilter,
        before: Option<crate::application::IssueCursor>,
        limit: usize,
    ) -> IssueFuture<'_, crate::application::IssuePage> {
        self.0.list(owner, filter, before, limit)
    }
    fn head(&self, owner: Owner) -> IssueFuture<'_, crate::application::IssueCursor> {
        self.0.head(owner)
    }
    fn changed_since(
        &self,
        owner: Owner,
        project: Option<ProjectId>,
        after: u64,
        limit: usize,
    ) -> IssueFuture<'_, Vec<Issue>> {
        self.0.changed_since(owner, project, after, limit)
    }
    fn by_number(
        &self,
        owner: Owner,
        project: Option<ProjectId>,
        above: u32,
        closed_since: Option<i64>,
        limit: usize,
    ) -> IssueFuture<'_, crate::application::NumberPage> {
        self.0.by_number(owner, project, above, closed_since, limit)
    }
    fn project_counts(
        &self,
        owner: Owner,
    ) -> IssueFuture<'_, Vec<crate::application::ProjectCount>> {
        self.0.project_counts(owner)
    }
    fn children(
        &self,
        owner: Owner,
        project: ProjectId,
        parent: IssueId,
        above: u32,
        limit: usize,
    ) -> IssueFuture<'_, Option<crate::application::NumberPage>> {
        self.0.children(owner, project, parent, above, limit)
    }
    fn page(
        &self,
        owner: Owner,
        id: IssueId,
        before: Option<EntryId>,
        limit: usize,
    ) -> IssueFuture<'_, Option<(Issue, Vec<Entry>)>> {
        self.0.page(owner, id, before, limit)
    }
    fn lead_assignment_open(
        &self,
        owner: Owner,
        issue: IssueId,
        assignment: crate::domain::AssignmentId,
    ) -> IssueFuture<'_, bool> {
        self.0.lead_assignment_open(owner, issue, assignment)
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
    fn commit_decided(
        &self,
        owner: Owner,
        base: u64,
        change: Change,
        entries: Vec<Entry>,
        decided: crate::application::Decided,
    ) -> IssueFuture<'_, Result<Issue, CommitRefusal>> {
        self.0.commit_decided(owner, base, change, entries, decided)
    }
    fn append(
        &self,
        owner: Owner,
        entry: Entry,
        by: crate::application::Appender,
    ) -> IssueFuture<'_, Result<(), CommitRefusal>> {
        self.0.append(owner, entry, by)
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
        .create(
            owner(),
            person(),
            create(Some("t1")),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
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
async fn two_issues_never_become_each_others_parent() {
    let (_directory, service) = service();
    let a = service
        .create(
            owner(),
            person(),
            create(None),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    let b = service
        .create(
            owner(),
            person(),
            create(None),
            &nessa_auth::application::owner_moves::OwnerMoves::default()
                .steady()
                .await,
        )
        .await
        .unwrap();
    reparent(&service, &a, Some(&b)).await.unwrap();
    assert_eq!(
        reparent(&service, &b, Some(&a)).await.unwrap_err(),
        IssueError::ParentCycle
    );
    let b_now = service
        .issue(owner(), IssueRef::Id(b.id.clone()))
        .await
        .unwrap();
    assert_eq!(b_now.parent, None);
    assert_eq!(b_now.version, b.version);
}
