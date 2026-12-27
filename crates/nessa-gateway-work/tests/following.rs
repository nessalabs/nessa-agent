use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_app_package::{AppRecord, RecordPage, RecordPrefix, RecordWriter};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_auth::domain::PrincipalId;
use nessa_contract_work::methods::names::{
    ARTIFACTS_FOLLOW, RECORDS_FOLLOW, WORKFLOWS_FOLLOW_LIST, WORKFLOW_RUNS_FOLLOW_LIST,
    WORKFLOW_RUNS_FOLLOW_VIEW,
};
use nessa_chat_artifacts::CommentReader;
use nessa_gateway_follows::{Followed, NotRead, Place, Then, Woken};
use nessa_gateway_frame::testing::person;
use nessa_gateway_frame::{ConnectionIds, FollowAsk, FollowCaller, OpensFollows};
use nessa_gateway_work::artifacts::Closed;
use nessa_gateway_work::following::{
    ArtifactFollowDoor, RecordsFollowDoor, WorkFollows, WorkflowsOwner, WorkflowsPicture,
    WorkflowsView,
};
use nessa_installed_apps::application::AppsError;
use nessa_installed_apps::record::Cursor;
use nessa_installed_apps::records::RecordsError;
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
fn opener_declares_the_five_work_follow_methods() {
    let opener = WorkFollows {
        artifacts: None,
        artifact_door: StubArtifactDoor::allowing(),
        records: None,
        workflows: None,
    };
    assert_eq!(
        opener.methods(),
        &[
            ARTIFACTS_FOLLOW,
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
