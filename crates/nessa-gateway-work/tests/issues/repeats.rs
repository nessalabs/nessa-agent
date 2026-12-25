use nessa_contract_work::shapes::IssueErrorCode;
use nessa_gateway_frame::testing::{admitted, person};
use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_issues::application::{IssueRef, NoteOutbox};
use nessa_issues::domain::{EntryKind, Issue, ThreadId};
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};

use crate::fixture::*;

fn plugin(app: &str) -> Caller {
    let admitted_as = AdmittedAs::App {
        app: ExtensionAppId::new(app).unwrap(),
        person: principal("ann"),
        project: Some("default".to_owned()),
    };
    admitted(person("app", "org"), admitted_as)
}

fn trip(more: Value) -> Value {
    let mut params = json!({"projectId": "default", "title": "Trip", "requestId": "one"});
    for (field, value) in more.as_object().unwrap() {
        params[field] = value.clone();
    }
    params
}

async fn count(fixture: &Fixture) -> usize {
    let listed = fixture.call("issues.list", json!({})).await.unwrap();
    listed["items"].as_array().unwrap().len()
}

async fn comments(fixture: &Fixture, issue: &Issue) -> usize {
    let named = IssueRef::Id(issue.id.clone());
    let read = fixture.issues.read(ann(), named, None).await.unwrap();
    let entries = read.entries.iter();
    entries
        .filter(|entry| matches!(entry.kind, EntryKind::Comment { .. }))
        .count()
}

#[tokio::test]
async fn spec_manage_001_the_same_request_opens_one_issue() {
    let fixture = Fixture::new();
    let made = fixture
        .call("issues.create", trip(json!({})))
        .await
        .unwrap();
    let id = made["issue"]["issueId"].clone();
    let renamed = fixture
        .call(
            "issues.update",
            json!({"issueId": id, "ifRevision": made["issue"]["revision"], "title": "Away"}),
        )
        .await
        .unwrap();
    let again = fixture
        .call("issues.create", trip(json!({})))
        .await
        .unwrap();
    assert_eq!(again["issue"], renamed["issue"]);
    assert_eq!(
        fixture
            .call("issues.create", trip(json!({"title": "Other"})))
            .await,
        no("request_reused")
    );
    assert_eq!(count(&fixture).await, 1);

    for app in ["tasks", "notes"] {
        let caller = plugin(app);
        let first = call(&fixture.area, &caller, "issues.create", trip(json!({}))).await;
        let second = call(&fixture.area, &caller, "issues.create", trip(json!({}))).await;
        assert_eq!(first.as_ref().unwrap(), second.as_ref().unwrap());
        assert_ne!(first.unwrap()["issue"]["issueId"], id);
    }
    assert_eq!(count(&fixture).await, 3);
}

#[tokio::test]
async fn spec_manage_001_two_requests_at_once_open_one_issue() {
    let fixture = Fixture::new();
    let ask = || {
        call(
            &fixture.area,
            &fixture.caller,
            "issues.create",
            trip(json!({})),
        )
    };
    let (one, other) = tokio::join!(ask(), ask());
    assert_eq!(one.unwrap(), other.unwrap());
    assert_eq!(count(&fixture).await, 1);
}

#[tokio::test]
async fn spec_manage_002_the_same_request_writes_one_comment() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let other = fixture.open("Other", None).await;
    let said = |issue: &Issue, body: &str| json!({"issueId": issue.id.as_str(), "body": body, "requestId": "one"});
    let first = fixture
        .call("issues.addComment", said(&issue, "Seen"))
        .await;
    let second = fixture
        .call("issues.addComment", said(&issue, "Seen"))
        .await;
    assert_eq!(first.unwrap(), second.unwrap());
    for reused in [said(&issue, "Not seen"), said(&other, "Seen")] {
        assert_eq!(
            fixture.call("issues.addComment", reused).await,
            no("request_reused")
        );
    }
    let caller = plugin("tasks");
    let theirs = call(
        &fixture.area,
        &caller,
        "issues.addComment",
        said(&issue, "Seen"),
    );
    theirs.await.unwrap();
    assert_eq!(comments(&fixture, &issue).await, 2);
    assert_eq!(comments(&fixture, &other).await, 0);
}

#[tokio::test]
async fn spec_manage_003_a_repeat_finds_the_issue_before_it_looks_at_the_rest() {
    let fixture = Fixture::new();
    let start = trip(json!({"startLead": {}}));
    let made = fixture.call("issues.create", start.clone()).await.unwrap();
    fixture.door.asked();
    fixture.shut(Asked::StartLead, IssueErrorCode::SessionNotStarted);
    let again = fixture.call("issues.create", start.clone()).await.unwrap();
    assert_eq!(again["issue"], made["issue"]);
    assert_eq!(fixture.door.asked(), [Asked::Open, Asked::Project]);
    let led = std::mem::take(&mut *fixture.door.led.lock().unwrap());
    let id = made["issue"]["issueId"].as_str().unwrap();
    assert_eq!(led.len(), 1);
    assert_eq!(led[0].as_ref().unwrap().as_str(), id);

    fixture.shut(Asked::Project, IssueErrorCode::NotAllowed);
    assert_eq!(
        fixture.call("issues.create", start).await,
        no("not_allowed")
    );
}

#[tokio::test]
async fn spec_manage_003_a_save_whose_end_is_not_known_keeps_the_lead_chat() {
    let fixture = Fixture::new();
    let path = fixture._directory.path().join("private/issues.sqlite3");
    let other = rusqlite::Connection::open(path).unwrap();
    other
        .execute_batch(
            "CREATE TRIGGER broken BEFORE INSERT ON issues BEGIN SELECT RAISE(ABORT, 'no'); END;",
        )
        .unwrap();
    let start = trip(json!({"startLead": {}}));
    assert_eq!(
        fixture.call("issues.create", start.clone()).await,
        Err(("unavailable", "unknown"))
    );
    assert!(fixture.door.abandoned.lock().unwrap().is_empty());
    other.execute_batch("DROP TRIGGER broken").unwrap();
    let made = fixture.call("issues.create", start).await.unwrap();
    assert_eq!(made["issue"]["lead"]["sessionId"], STARTED);
    let led = std::mem::take(&mut *fixture.door.led.lock().unwrap());
    assert_eq!(led.len(), 2);
    assert_eq!(led[0], led[1]);
}

#[tokio::test]
async fn spec_manage_003_nothing_read_after_the_chat_started_keeps_it() {
    let fixture = Fixture::new();
    let start = trip(json!({"startLead": {}}));
    fixture.shut(Asked::Unstopped, IssueErrorCode::Unavailable);
    assert_eq!(
        fixture.call("issues.create", start.clone()).await,
        Err(("unavailable", "unknown"))
    );
    assert!(fixture.door.abandoned.lock().unwrap().is_empty());
    *fixture.door.shuts.lock().unwrap() = None;
    let made = fixture.call("issues.create", start).await.unwrap();
    assert_eq!(made["issue"]["lead"]["sessionId"], STARTED);
}

#[tokio::test]
async fn spec_manage_004_a_plugin_manages_issues_as_itself() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let child = fixture.open("Part", Some(&issue)).await;
    let caller = plugin("tasks");
    let ask = |method: &'static str, params: Value| call(&fixture.area, &caller, method, params);
    let text = ask("issues.getText", json!({"issueId": issue.id.as_str()})).await;
    assert!(text.is_ok());
    let children = ask(
        "issues.listChildren",
        json!({"parentIssueId": issue.id.as_str()}),
    )
    .await
    .unwrap();
    assert!(children.to_string().contains(child.id.as_str()));
    for (method, more) in [
        ("issues.update", json!({"title": "Renamed"})),
        ("issues.setLead", json!({"sessionId": "lead"})),
        (
            "issues.setHelper",
            json!({"sessionId": "helper", "helping": true}),
        ),
        (
            "issues.setExternalLink",
            json!({"external": {"source": "github", "reference": LINK}, "linked": true}),
        ),
        ("issues.setStatus", json!({"action": "close"})),
    ] {
        let now = fixture.stored(&issue.id).await;
        ask(method, on(&now, more)).await.unwrap();
        if method == "issues.setLead" {
            let led = fixture.stored(&issue.id).await.lead.unwrap();
            assert_eq!(led.thread, ThreadId::new("lead").unwrap());
        }
    }
    let now = fixture.stored(&issue.id).await;
    assert_eq!(now.title.as_str(), "Renamed");
    assert!(now.status.is_closed());
    let named = IssueRef::Id(issue.id.clone());
    let read = fixture.issues.read(ann(), named, None).await.unwrap();
    let theirs = read.entries.iter().filter(|entry| {
        matches!(&entry.author, nessa_issues::domain::Actor::App { app, person }
            if app.as_str() == "tasks" && person.as_str() == "ann")
    });
    assert!(theirs.count() >= 5);
}

#[tokio::test]
async fn spec_manage_005_a_plugins_comment_stays_on_the_timeline() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    fixture
        .change("issues.setLead", &issue, json!({"sessionId": "lead"}))
        .await;
    let comment = json!({"issueId": issue.id.as_str(), "body": "From a program"});
    let caller = plugin("tasks");
    call(&fixture.area, &caller, "issues.addComment", comment)
        .await
        .unwrap();
    assert_eq!(comments(&fixture, &issue).await, 1);

    assert!(fixture
        .store
        .due(i64::MAX / 2, 10)
        .await
        .unwrap()
        .is_empty());
}
