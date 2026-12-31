use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_app_package::{AppRecord, RecordPage, RecordPrefix, RecordWriter};
use nessa_auth_ports::application::owner_moves::OwnerMoves;
use nessa_auth_ports::application::session::AuthenticatedSession;
use nessa_auth_ports::domain::{Owner, OwnerRef, PrincipalId};
use nessa_chat_artifacts::CommentReader;
use nessa_contract_work::methods::names::{
    ARTIFACTS_FOLLOW, ISSUES_FOLLOW, ISSUES_GET_GITHUB, ISSUES_GET_SOURCE, KEPT_PAGES_FOLLOW,
    RECORDS_FOLLOW, WORKFLOWS_FOLLOW_LIST, WORKFLOW_RUNS_FOLLOW_LIST, WORKFLOW_RUNS_FOLLOW_VIEW,
};
use nessa_contract_work::shapes::IssueErrorCode;
use nessa_gateway_follows::{Followed, NotRead, Place, Then, Woken};
use nessa_gateway_frame::testing::person;
use nessa_gateway_frame::{ConnectionIds, FollowAsk, FollowCaller, OpensFollows};
use nessa_gateway_work::artifacts::Closed;
use nessa_gateway_work::following::{
    ArtifactFollowDoor, IssueBoardAccess, IssueFollowUnavailable, IssuesFollowDoor,
    ProviderNotKnown, RecordsFollowDoor, WorkFollows, WorkflowsOwner, WorkflowsPicture,
    WorkflowsView,
};
use nessa_installed_apps::application::AppsError;
use nessa_installed_apps::record::Cursor;
use nessa_installed_apps::records::RecordsError;
use nessa_issues::application::{
    CreateIssue, IssueSources, IssuesService, LinkedWorkNotifier, LinkedWorkReads,
    LinkedWorkSource, SignInMark, SourceFuture, SourceNotifier, SourceView,
};
use nessa_issues::domain::{
    Actor, Description, GithubIssueRef, Labels, LinkedWork, Priority, ProjectId, Title,
};
use nessa_issues::infrastructure::cedar::CedarIssuePolicyEvaluator;
use nessa_issues::infrastructure::{LocalIssueStore, SystemWallClock};
use nessa_product_values::shapes::FollowErrorCode;
use nessa_product_values::{ErrorCode, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};
use tokio::sync::watch;

struct StubArtifactDoor {
    without_chat: Mutex<Result<(), Closed>>,
    with_chat: Mutex<Result<CommentReader, Closed>>,
}

impl StubArtifactDoor {
    fn allowing() -> Arc<Self> {
        Arc::new(Self {
            without_chat: Mutex::new(Ok(())),
            with_chat: Mutex::new(Ok(CommentReader::Checked)),
        })
    }
}

#[async_trait]
impl ArtifactFollowDoor for StubArtifactDoor {
    async fn without_a_chat(&self, _session: &AuthenticatedSession) -> Result<(), Closed> {
        *self.without_chat.lock().unwrap()
    }

    async fn to_read(
        &self,
        _session: &AuthenticatedSession,
        _chat: &ConversationId,
    ) -> Result<CommentReader, Closed> {
        *self.with_chat.lock().unwrap()
    }
}

struct StubRecords {
    changes: watch::Sender<u64>,
    seen: Mutex<Vec<(ExtensionAppId, String, Option<Cursor>)>>,
    response: Mutex<Result<RecordPage, RecordsError>>,
}

impl StubRecords {
    fn new(response: Result<RecordPage, RecordsError>) -> Arc<Self> {
        Arc::new(Self {
            changes: watch::Sender::new(0),
            seen: Mutex::new(Vec::new()),
            response: Mutex::new(response),
        })
    }
}

#[async_trait]
impl RecordsFollowDoor for StubRecords {
    fn record_changes(&self, _app: &ExtensionAppId) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    async fn records(
        &self,
        app: ExtensionAppId,
        prefix: RecordPrefix,
        after: Option<Cursor>,
    ) -> Result<RecordPage, RecordsError> {
        self.seen
            .lock()
            .unwrap()
            .push((app, prefix.as_str().to_owned(), after));
        match &*self.response.lock().unwrap() {
            Ok(page) => Ok(RecordPage {
                records: page.records.clone(),
                cursor: page.cursor,
                more: page.more,
                restarted: page.restarted,
            }),
            Err(RecordsError::Apps(AppsError::NotInstalled)) => {
                Err(RecordsError::Apps(AppsError::NotInstalled))
            }
            Err(_) => Err(RecordsError::Apps(AppsError::StorageUnavailable)),
        }
    }
}

struct StubWorkflows {
    changes: watch::Sender<u64>,
    refusal: Mutex<Option<&'static str>>,
}

impl StubWorkflows {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            changes: watch::Sender::new(0),
            refusal: Mutex::new(None),
        })
    }
}

#[async_trait]
impl WorkflowsView for StubWorkflows {
    fn changes(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    async fn shown(
        &self,
        owner: &WorkflowsOwner,
        what: &WorkflowsPicture,
    ) -> Result<Value, &'static str> {
        if let Some(code) = *self.refusal.lock().unwrap() {
            return Err(code);
        }
        Ok(json!({
            "org": owner.organization,
            "person": owner.person,
            "what": format!("{what:?}"),
        }))
    }
}

struct StubIssuesDoor {
    board_access: Mutex<Result<Option<IssueBoardAccess>, IssueFollowUnavailable>>,
    plugin_reads: Mutex<Result<(), IssueErrorCode>>,
    project_allowed: Mutex<Result<bool, IssueErrorCode>>,
    available_provider: Mutex<Result<Option<String>, ProviderNotKnown>>,
    admit_method: Mutex<Result<bool, IssueFollowUnavailable>>,
    admit_calls: Mutex<Vec<&'static str>>,
}

impl StubIssuesDoor {
    fn allowing() -> Arc<Self> {
        Arc::new(Self {
            board_access: Mutex::new(Ok(Some(IssueBoardAccess::Owner))),
            plugin_reads: Mutex::new(Ok(())),
            project_allowed: Mutex::new(Ok(true)),
            available_provider: Mutex::new(Ok(None)),
            admit_method: Mutex::new(Ok(true)),
            admit_calls: Mutex::new(Vec::new()),
        })
    }
}

#[async_trait]
impl IssuesFollowDoor for StubIssuesDoor {
    fn requested_owner(
        &self,
        session: &AuthenticatedSession,
        named: Option<&(String, String)>,
    ) -> Option<Owner> {
        let context = session.context();
        let subject = match named {
            None => OwnerRef::Person(context.principal_id().clone()),
            Some((kind, id)) if kind == "person" => {
                OwnerRef::Person(PrincipalId::new(id.clone()).ok()?)
            }
            _ => return None,
        };
        Some(Owner::new(context.organization_id().clone(), subject))
    }

    fn board_access(
        &self,
        _service: &IssuesService,
        _session: &AuthenticatedSession,
        _owner: &Owner,
        _method: &'static str,
    ) -> Result<Option<IssueBoardAccess>, IssueFollowUnavailable> {
        *self.board_access.lock().unwrap()
    }

    async fn plugin_reads(
        &self,
        _owner: &Owner,
        _project: &ProjectId,
    ) -> Result<(), IssueErrorCode> {
        *self.plugin_reads.lock().unwrap()
    }

    async fn project_allowed(
        &self,
        _session: &AuthenticatedSession,
        _follow_id: &str,
        _owner: &Owner,
        _access: IssueBoardAccess,
        _project: &ProjectId,
    ) -> Result<bool, IssueErrorCode> {
        *self.project_allowed.lock().unwrap()
    }

    async fn available_provider(
        &self,
        _session: &AuthenticatedSession,
        _follow_id: &str,
        _project: &ProjectId,
        _view: &SourceView,
    ) -> Result<Option<String>, ProviderNotKnown> {
        self.available_provider.lock().unwrap().clone()
    }

    async fn admit_method(
        &self,
        _session: &AuthenticatedSession,
        method: &'static str,
    ) -> Result<bool, IssueFollowUnavailable> {
        self.admit_calls.lock().unwrap().push(method);
        *self.admit_method.lock().unwrap()
    }
}

fn ask(
    method: &'static str,
    params: Value,
    app: Option<&str>,
    person_id: &str,
) -> (AuthenticatedSession, FollowAsk) {
    let session = person("session-principal", "org-1");
    let ask = FollowAsk {
        connection: ConnectionIds::default().next(),
        session: session.clone(),
        person: PrincipalId::new(person_id).unwrap(),
        app: app.map(|id| ExtensionAppId::new(id).unwrap()),
        method,
        params,
    };
    (session, ask)
}

#[test]
fn opener_declares_the_seven_work_follow_methods() {
    let opener = WorkFollows {
        artifacts: None,
        artifact_door: StubArtifactDoor::allowing(),
        issues: None,
        issues_door: StubIssuesDoor::allowing(),
        records: None,
        workflows: None,
    };
    assert_eq!(
        opener.methods(),
        &[
            ARTIFACTS_FOLLOW,
            ISSUES_FOLLOW,
            KEPT_PAGES_FOLLOW,
            RECORDS_FOLLOW,
            WORKFLOWS_FOLLOW_LIST,
            WORKFLOW_RUNS_FOLLOW_LIST,
            WORKFLOW_RUNS_FOLLOW_VIEW,
        ]
    );
}

#[tokio::test]
async fn artifacts_follow_enforces_app_parity_null_checks_and_guard() {
    let door = StubArtifactDoor::allowing();
    let opener = WorkFollows {
        artifacts: None,
        artifact_door: door.clone(),
        issues: None,
        issues_door: StubIssuesDoor::allowing(),
        records: None,
        workflows: None,
    };
    let artifact_id = "0123456789abcdef0123456789abcdef";
    let chat_id = "00000000-0000-4000-8000-000000000001";

    let (_, null_chat) = ask(
        ARTIFACTS_FOLLOW,
        json!({ "followId": "f1", "artifactId": artifact_id, "sessionId": null }),
        None,
        "owner-1",
    );
    assert_eq!(
        opener.open(null_chat).err(),
        Some(SharedRefusal::InvalidRequest.code())
    );

    let (_, app_without_chat) = ask(
        ARTIFACTS_FOLLOW,
        json!({ "followId": "f2", "artifactId": artifact_id }),
        Some("notes"),
        "owner-1",
    );
    assert_eq!(
        opener.open(app_without_chat).err(),
        Some(SharedRefusal::InvalidRequest.code())
    );

    let (session, app_with_chat) = ask(
        ARTIFACTS_FOLLOW,
        json!({ "followId": "f3", "artifactId": artifact_id, "sessionId": chat_id }),
        Some("notes"),
        "owner-1",
    );
    let mut ready = opener.open(app_with_chat).unwrap();
    let guard = ready
        .check
        .as_ref()
        .expect("artifacts.follow is always guarded");
    let caller = guard.admit(session.clone()).await.unwrap();
    assert!(matches!(
        ready.source.read(&caller, None).await,
        Err(NotRead::Refused(refusal)) if refusal.code == SharedRefusal::NotSupported.code()
    ));

    *door.with_chat.lock().unwrap() = Err(Closed::NoChat);
    assert!(matches!(
        guard.admit(session.clone()).await,
        Err(NotRead::Refused(refusal)) if refusal.code == "artifact_not_found"
    ));

    *door.with_chat.lock().unwrap() = Err(Closed::OthersChat);
    assert!(matches!(
        guard.admit(session.clone()).await,
        Err(NotRead::Refused(refusal)) if refusal.code == "capabilities_refused"
    ));

    let (person_session, person_without_chat) = ask(
        ARTIFACTS_FOLLOW,
        json!({ "followId": "f4", "artifactId": artifact_id }),
        None,
        "owner-1",
    );
    let ready = opener.open(person_without_chat).unwrap();
    let guard = ready.check.expect("artifacts.follow is guarded");
    *door.without_chat.lock().unwrap() = Err(Closed::Shared(SharedRefusal::NotAllowed));
    assert!(matches!(
        guard.admit(person_session.clone()).await,
        Err(NotRead::Refused(refusal)) if refusal.code == SharedRefusal::NotAllowed.code()
    ));
    *door.without_chat.lock().unwrap() = Err(Closed::Shared(SharedRefusal::Unavailable));
    assert!(matches!(
        guard.admit(person_session).await,
        Err(NotRead::Again(Some(refusal))) if refusal.code == SharedRefusal::Unavailable.code()
    ));
}

#[test]
fn spec_chatview_027_an_app_follows_no_kept_pages_and_no_store_says_so() {
    let opener = WorkFollows {
        artifacts: None,
        artifact_door: StubArtifactDoor::allowing(),
        issues: None,
        issues_door: StubIssuesDoor::allowing(),
        records: None,
        workflows: None,
    };
    for (app, refused) in [
        (Some("notes"), SharedRefusal::NotAllowed),
        (None, SharedRefusal::NotSupported),
    ] {
        let follow = json!({ "followId": "k1" });
        let (_, asked) = ask(KEPT_PAGES_FOLLOW, follow, app, "owner-1");
        assert_eq!(opener.open(asked).err(), Some(refused.code()), "{app:?}");
    }
}

#[tokio::test]
async fn records_follow_enforces_app_parity_and_reads_pages() {
    let record = AppRecord {
        key: "todo/1".to_owned(),
        json: json!({ "done": false }).to_string(),
        revision: 4,
        writer: RecordWriter::App,
    };
    let page = RecordPage {
        records: vec![record],
        cursor: Cursor {
            revision: 4,
            deletions: 1,
        },
        more: true,
        restarted: false,
    };
    let records = StubRecords::new(Ok(page));
    let opener = WorkFollows {
        artifacts: None,
        artifact_door: StubArtifactDoor::allowing(),
        issues: None,
        issues_door: StubIssuesDoor::allowing(),
        records: Some(records.clone()),
        workflows: None,
    };

    let (_, person_ask) = ask(RECORDS_FOLLOW, json!({ "followId": "r1" }), None, "owner-1");
    assert_eq!(
        opener.open(person_ask).err(),
        Some(SharedRefusal::NotAllowed.code())
    );

    let (_, null_prefix) = ask(
        RECORDS_FOLLOW,
        json!({ "followId": "r2", "prefix": null }),
        Some("notes"),
        "owner-1",
    );
    assert_eq!(
        opener.open(null_prefix).err(),
        Some(SharedRefusal::InvalidRequest.code())
    );

    let (session, app_ask) = ask(
        RECORDS_FOLLOW,
        json!({ "followId": "r3", "prefix": "todo/", "after": "2/1/todo/" }),
        Some("notes"),
        "owner-1",
    );
    let mut ready = opener.open(app_ask).unwrap();
    assert_eq!(ready.follow_id, "r3");
    assert_eq!(ready.after.as_deref(), Some("2/1/todo/"));
    assert!(ready.check.is_none());

    let caller = FollowCaller::unguarded(session);
    let read = ready
        .source
        .read(&caller, Some(&Place::new("2/1/todo/")))
        .await
        .unwrap();
    assert!(!read.start);
    assert_eq!(read.changes.len(), 1);
    assert_eq!(read.changes[0].change["key"], "todo/1");
    assert_eq!(read.changes[0].place, Some(Place::new("4/1/todo/")));
    assert_eq!(read.then, Then::ReadOn(Some(Place::new("4/1/todo/"))));
    assert_eq!(
        records.seen.lock().unwrap()[0],
        (
            ExtensionAppId::new("notes").unwrap(),
            "todo/".to_owned(),
            Some(Cursor {
                revision: 2,
                deletions: 1,
            }),
        )
    );

    *records.response.lock().unwrap() = Err(RecordsError::Apps(AppsError::NotInstalled));
    assert!(matches!(
        ready.source.read(&caller, None).await,
        Err(NotRead::Refused(refusal)) if refusal.code == SharedRefusal::NotAllowed.code()
    ));

    *records.response.lock().unwrap() = Err(RecordsError::Apps(AppsError::StorageUnavailable));
    assert!(matches!(
        ready.source.read(&caller, None).await,
        Err(NotRead::Again(Some(refusal))) if refusal.code == SharedRefusal::Unavailable.code()
    ));
}

#[tokio::test]
async fn workflows_follow_opens_all_three_views_and_maps_refusals() {
    let workflows = StubWorkflows::new();
    let opener = WorkFollows {
        artifacts: None,
        artifact_door: StubArtifactDoor::allowing(),
        issues: None,
        issues_door: StubIssuesDoor::allowing(),
        records: None,
        workflows: Some(workflows.clone()),
    };

    for (method, params, expected_what) in [
        (WORKFLOWS_FOLLOW_LIST, json!({ "followId": "w1" }), "List"),
        (
            WORKFLOW_RUNS_FOLLOW_LIST,
            json!({ "followId": "w2", "workflowId": "refunds" }),
            "RunsOf(\"refunds\")",
        ),
        (
            WORKFLOW_RUNS_FOLLOW_VIEW,
            json!({ "followId": "w3", "runId": "run-1" }),
            "Run(\"run-1\")",
        ),
    ] {
        let (session, follow_ask) = ask(method, params, Some("notes"), "owner-person");
        let mut ready = opener.open(follow_ask).unwrap();
        assert!(ready.check.is_none());
        let caller = FollowCaller::unguarded(session);
        let read = ready.source.read(&caller, None).await.unwrap();
        assert!(read.start);
        assert_eq!(read.changes.len(), 1);
        assert_eq!(read.changes[0].change["org"], "org-1");
        assert_eq!(read.changes[0].change["person"], "owner-person");
        assert_eq!(read.changes[0].change["what"], expected_what);
    }

    let (session, follow_ask) = ask(
        WORKFLOWS_FOLLOW_LIST,
        json!({ "followId": "w4" }),
        None,
        "owner-person",
    );
    let mut ready = opener.open(follow_ask).unwrap();
    let caller = FollowCaller::unguarded(session);
    *workflows.refusal.lock().unwrap() = Some("unavailable");
    assert!(matches!(
        ready.source.read(&caller, None).await,
        Err(NotRead::Again(Some(refusal))) if refusal.code == "unavailable"
    ));
    *workflows.refusal.lock().unwrap() = Some("workflow_not_found");
    assert!(matches!(
        ready.source.read(&caller, None).await,
        Err(NotRead::Refused(refusal)) if refusal.code == "workflow_not_found"
    ));

    workflows.changes.send_modify(|v| *v += 1);
    assert_eq!(ready.source.changed().await, Woken::Changed);

    let without_workflows = WorkFollows {
        artifacts: None,
        artifact_door: StubArtifactDoor::allowing(),
        issues: None,
        issues_door: StubIssuesDoor::allowing(),
        records: None,
        workflows: None,
    };
    let (session, follow_ask) = ask(
        WORKFLOWS_FOLLOW_LIST,
        json!({ "followId": "w5" }),
        None,
        "owner-person",
    );
    let mut ready = without_workflows.open(follow_ask).unwrap();
    let caller = FollowCaller::unguarded(session);
    assert!(matches!(
        ready.source.read(&caller, None).await,
        Err(NotRead::Refused(refusal)) if refusal.code == SharedRefusal::NotSupported.code()
    ));
    assert_eq!(ready.source.changed().await, Woken::Closed);
}

struct StubLinkedSource;

impl LinkedWorkSource for StubLinkedSource {
    fn generation(&self) -> Option<SignInMark> {
        Some((1, 1))
    }

    fn read<'a>(&'a self, _: &'a [GithubIssueRef]) -> SourceFuture<'a, LinkedWork> {
        Box::pin(async { Ok(LinkedWork::default()) })
    }
}

struct StubLinkedNotifier;

impl LinkedWorkNotifier for StubLinkedNotifier {
    fn changed(&self, _: &Owner, _: &ProjectId) {}
}

fn issue_service() -> (tempfile::TempDir, Arc<IssuesService>) {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("issues.sqlite3");
    let store = Arc::new(LocalIssueStore::open(&path).unwrap());
    struct Wake(IssuesService);
    impl SourceNotifier for Wake {
        fn source_changed(&self, owner: &Owner, project: &ProjectId) {
            self.0.wake(owner, project);
        }
    }
    let service = IssuesService::new(
        store.clone(),
        Arc::new(CedarIssuePolicyEvaluator::new().unwrap()),
        Arc::new(SystemWallClock),
    );
    let sources = IssueSources::new(
        store,
        None,
        None,
        Arc::new(SystemWallClock),
        Arc::new(Wake(service.clone())),
    );
    let linked = Arc::new(LinkedWorkReads::new(
        Arc::new(StubLinkedSource),
        Arc::new(SystemWallClock),
        Arc::new(StubLinkedNotifier),
    ));
    let service = Arc::new(service.with_sources(sources).with_linked(linked));
    (dir, service)
}

#[tokio::test]
async fn issues_follow_checks_nulls_guard_app_parity_and_also_may_errors() {
    let (_dir, service) = issue_service();
    let door = StubIssuesDoor::allowing();
    let opener = WorkFollows {
        artifacts: None,
        artifact_door: StubArtifactDoor::allowing(),
        issues: Some(service.clone()),
        issues_door: door.clone(),
        records: None,
        workflows: None,
    };

    for params in [
        json!({ "followId": "i1", "projectId": null }),
        json!({ "followId": "i2", "owner": null }),
        json!({ "followId": "i3", "after": null }),
        json!({ "followId": "i4", "closedSince": null }),
    ] {
        let (_, bad) = ask(ISSUES_FOLLOW, params, None, "session-principal");
        assert_eq!(
            opener.open(bad).err(),
            Some(SharedRefusal::InvalidRequest.code())
        );
    }

    let (session, _) = ask(
        ISSUES_FOLLOW,
        json!({ "followId": "seed" }),
        None,
        "session-principal",
    );
    let owner = Owner::person(
        session.context().organization_id().clone(),
        session.context().principal_id().clone(),
    );
    let author = Actor::Person(session.context().principal_id().clone());
    let moves = OwnerMoves::default().steady().await;
    service
        .create(
            owner,
            author,
            CreateIssue {
                named: None,
                project: ProjectId::new("default").unwrap(),
                title: Title::new("Ship 7D").unwrap(),
                description: Description::default(),
                priority: Priority::None,
                labels: Labels::default(),
                parent: None,
                external: vec![],
                lead: None,
            },
            &moves,
        )
        .await
        .unwrap();

    let (session, project_ask) = ask(
        ISSUES_FOLLOW,
        json!({ "followId": "p1", "projectId": "default" }),
        None,
        "session-principal",
    );
    let mut ready = opener.open(project_ask).unwrap();
    let check = ready.check.expect("issues.follow uses a guard");
    let caller = check.admit(session.clone()).await.unwrap();
    let read = ready.source.read(&caller, None).await.unwrap();
    assert!(read.start);
    assert_eq!(read.changes.len(), 1);
    assert_eq!(read.changes[0].change["issue"]["title"], "Ship 7D");
    let Then::Rest { facts, .. } = read.then else {
        panic!("expected rest");
    };
    assert!(facts
        .iter()
        .any(|fact| fact["source"]["projectId"] == "default"));
    assert!(facts.iter().any(|fact| !fact["github"]["reads"].is_null()));
    assert_eq!(
        *door.admit_calls.lock().unwrap(),
        vec![ISSUES_GET_SOURCE, ISSUES_GET_GITHUB]
    );

    door.admit_calls.lock().unwrap().clear();
    *door.admit_method.lock().unwrap() = Ok(false);
    let read = ready.source.read(&caller, None).await.unwrap();
    let Then::Rest { facts, .. } = read.then else {
        panic!("expected rest");
    };
    assert!(facts.is_empty());

    *door.admit_method.lock().unwrap() = Err(IssueFollowUnavailable);
    assert!(matches!(
        ready.source.read(&caller, None).await,
        Err(NotRead::Again(Some(refusal))) if refusal.code == SharedRefusal::Unavailable.code()
    ));

    door.admit_calls.lock().unwrap().clear();
    let (session, app_ask) = ask(
        ISSUES_FOLLOW,
        json!({ "followId": "app-1", "projectId": "default" }),
        Some("board-app"),
        "session-principal",
    );
    let mut ready = opener.open(app_ask).unwrap();
    let check = ready.check.expect("app issues.follow uses a guard");
    let caller = check.admit(session.clone()).await.unwrap();
    let read = ready.source.read(&caller, None).await.unwrap();
    let Then::Rest { facts, .. } = read.then else {
        panic!("expected rest");
    };
    assert!(facts.is_empty());
    assert!(door.admit_calls.lock().unwrap().is_empty());

    let (session, app_without_project) = ask(
        ISSUES_FOLLOW,
        json!({ "followId": "app-2" }),
        Some("board-app"),
        "session-principal",
    );
    let ready = opener.open(app_without_project).unwrap();
    let check = ready.check.expect("app issues.follow uses a guard");
    assert!(matches!(
        check.admit(session).await,
        Err(NotRead::Refused(refusal)) if refusal.code == FollowErrorCode::IssueNotPermitted.as_str()
    ));

    let without_issues = WorkFollows {
        artifacts: None,
        artifact_door: StubArtifactDoor::allowing(),
        issues: None,
        issues_door: StubIssuesDoor::allowing(),
        records: None,
        workflows: None,
    };
    let (session, missing) = ask(
        ISSUES_FOLLOW,
        json!({ "followId": "no-service" }),
        None,
        "session-principal",
    );
    let mut ready = without_issues.open(missing).unwrap();
    let check = ready.check.expect("issues.follow uses a guard");
    let caller = check.admit(session).await.unwrap();
    assert!(matches!(
        ready.source.read(&caller, None).await,
        Err(NotRead::Refused(refusal)) if refusal.code == SharedRefusal::NotSupported.code()
    ));
    assert_eq!(ready.source.changed().await, Woken::Closed);
}
