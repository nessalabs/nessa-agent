use super::*;
use crate::application::{PolicyUnavailable, ThreadFacts};
use crate::domain::{PersonMove, Role};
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
    std::fs::create_dir_all(&private).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&private, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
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
        .read(owner(), IssueRef::Number(issue.number))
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
            .read(stranger.clone(), IssueRef::Id(issue.id.clone()))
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
    let read = service.read(owner(), IssueRef::Id(issue.id)).await.unwrap();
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
    let split = |by: &str| {
        service.thread_split(
            thread(by),
            IssueRef::Id(parent.id.clone()),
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
    let read = service.read(owner(), IssueRef::Id(child.id)).await.unwrap();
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
