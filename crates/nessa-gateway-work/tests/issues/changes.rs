use std::sync::atomic::Ordering;
use std::time::Duration;

use nessa_contract_work::shapes::IssueErrorCode;
use nessa_gateway_frame::testing::{admitted, person};
use nessa_gateway_frame::AdmittedAs;
use nessa_issues::application::{IssueRef, NoteOutbox, OutboxRow};
use nessa_issues::domain::{Actor, EntryKind, Issue, Priority, Status, ThreadId};
use nessa_issues::infrastructure::LocalIssueStore;
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};

use crate::fixture::*;

const METHODS: [&str; 9] = [
    "issues.getText",
    "issues.listChildren",
    "issues.getGithub",
    "issues.update",
    "issues.setStatus",
    "issues.setLead",
    "issues.setHelper",
    "issues.addComment",
    "issues.setExternalLink",
];

fn params(method: &str, issue: &Issue) -> Value {
    let named = json!({"issueId": issue.id.as_str()});
    match method {
        "issues.getText" => named,
        "issues.listChildren" => json!({"parentIssueId": issue.id.as_str()}),
        "issues.getGithub" => json!({"issueId": issue.id.as_str(), "refresh": "cached"}),
        "issues.update" => on(issue, json!({"title": "Renamed"})),
        "issues.setStatus" => on(issue, json!({"action": "close"})),
        "issues.setLead" => on(issue, json!({"sessionId": "lead"})),
        "issues.setHelper" => on(issue, json!({"sessionId": "helper", "helping": true})),
        "issues.addComment" => json!({"issueId": issue.id.as_str(), "body": "Seen"}),
        "issues.setExternalLink" => on(
            issue,
            json!({"external": {"source": "github", "reference": LINK}, "linked": true}),
        ),
        other => panic!("{other} is not asked of the area"),
    }
}

#[tokio::test]
async fn spec_workarea_027_an_edit_changes_what_it_names_and_leaves_the_rest() {
    let fixture = Fixture::new();
    let parent = fixture.open("Parent", None).await;
    let issue = fixture.open("Child", None).await;
    let edited = fixture
        .change(
            "issues.update",
            &issue,
            json!({"title": "Renamed", "priority": "high", "labels": ["gateway"]}),
        )
        .await;
    assert_eq!(edited.title.as_str(), "Renamed");
    assert_eq!(edited.description, issue.description);
    assert_eq!(edited.priority, Priority::High);
    assert_eq!(edited.parent, None);

    let number = parent.number.get().to_string();
    let under = fixture
        .change("issues.update", &edited, json!({"parentIssueId": number}))
        .await;
    assert_eq!(under.parent, Some(parent.id.clone()));
    assert_eq!(under.labels, edited.labels);
    let kept = fixture
        .change("issues.update", &under, json!({"description": ""}))
        .await;
    assert_eq!(kept.parent, Some(parent.id.clone()));
    assert_eq!(kept.description.as_str(), "");
    let alone = fixture
        .change("issues.update", &kept, json!({"parentIssueId": null}))
        .await;
    assert_eq!(alone.parent, None);
}

#[tokio::test]
async fn spec_workarea_027_null_is_not_a_value_except_where_it_takes_away() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    for (method, field) in [
        ("issues.update", "title"),
        ("issues.update", "description"),
        ("issues.update", "priority"),
        ("issues.update", "labels"),
        ("issues.setLead", "startLead"),
        ("issues.addComment", "intent"),
    ] {
        let mut params = params(method, &issue);
        params[field] = Value::Null;
        assert_eq!(
            fixture.call(method, params).await,
            no("invalid_request"),
            "{method} {field}"
        );
    }
    for method in METHODS {
        let mut params = params(method, &issue);
        params["owner"] = Value::Null;
        assert_eq!(
            fixture.call(method, params).await,
            no("invalid_request"),
            "{method}"
        );
    }
    assert_eq!(fixture.door.asked(), []);
}

#[tokio::test]
async fn spec_workarea_027_a_task_moves_where_the_person_says() {
    let fixture = Fixture::new();
    let mut issue = fixture.open("Task", None).await;
    for (action, status) in [
        ("park", Status::Backlog),
        ("unpark", Status::Todo),
        ("close", Status::Done),
        ("reopen", Status::Todo),
        ("cancel", Status::Canceled),
    ] {
        issue = fixture
            .change("issues.setStatus", &issue, json!({"action": action}))
            .await;
        assert_eq!(issue.status, status, "{action}");
    }
    let again = on(&issue, json!({"action": "cancel"}));
    assert_eq!(
        fixture.call("issues.setStatus", again).await,
        no("issue_status_move")
    );
    let odd = on(&issue, json!({"action": "explode"}));
    assert_eq!(
        fixture.call("issues.setStatus", odd).await,
        no("invalid_request")
    );
}

#[tokio::test]
async fn spec_workarea_027_threads_and_links_come_and_go() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let helper = |helping: bool| json!({"sessionId": "helper", "helping": helping});
    let link = |linked: bool| json!({"external": {"source": "github", "reference": LINK}, "linked": linked});
    let helped = fixture
        .change("issues.setHelper", &issue, helper(true))
        .await;
    assert_eq!(helped.helpers.len(), 1);
    assert_eq!(
        fixture
            .call("issues.setHelper", on(&helped, helper(true)))
            .await,
        no("already_linked")
    );
    assert_eq!(
        fixture.door.asked(),
        [
            Asked::Open,
            Asked::Thread,
            Asked::Unstopped,
            Asked::Issue,
            Asked::Open,
            Asked::Thread,
            Asked::Unstopped,
            Asked::Issue
        ]
    );
    let alone = fixture
        .change("issues.setHelper", &helped, helper(false))
        .await;
    assert!(alone.helpers.is_empty());
    assert_eq!(
        fixture.door.asked(),
        [Asked::Open, Asked::Unstopped, Asked::Issue]
    );
    let linked = fixture
        .change("issues.setExternalLink", &alone, link(true))
        .await;
    assert_eq!(linked.external.len(), 1);
    let loose = fixture
        .change("issues.setExternalLink", &linked, link(false))
        .await;
    assert!(loose.external.is_empty());
    assert_eq!(
        fixture
            .call("issues.setExternalLink", on(&loose, link(false)))
            .await,
        no("not_linked")
    );
}

#[tokio::test]
async fn spec_workarea_027_long_text_and_sub_tasks_are_read() {
    let fixture = Fixture::new();
    let parent = fixture.open("Parent", None).await;
    let first = fixture.open("First", Some(&parent)).await;
    let second = fixture.open("Second", Some(&parent)).await;
    let named = json!({"issueId": parent.id.as_str()});
    let text = fixture.call("issues.getText", named.clone()).await.unwrap();
    assert_eq!(text, json!({"text": "As it was", "bytes": 9}));
    let said = fixture
        .call(
            "issues.addComment",
            json!({"issueId": parent.id.as_str(), "body": "Seen", "intent": "plan"}),
        )
        .await
        .unwrap();
    let entry = json!({"issueId": parent.id.as_str(), "entryId": said["entryId"], "field": "body"});
    let text = fixture.call("issues.getText", entry).await.unwrap();
    assert_eq!(text["text"], "Seen");
    for wrong in [json!({"field": "title"}), json!({"entryId": ""})] {
        let mut params = named.clone();
        for (field, value) in wrong.as_object().unwrap() {
            params[field] = value.clone();
        }
        assert_eq!(
            fixture.call("issues.getText", params).await,
            no("invalid_request")
        );
    }

    let children = fixture
        .call(
            "issues.listChildren",
            params("issues.listChildren", &parent),
        )
        .await
        .unwrap();
    let shown: Vec<&Value> = children["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|card| &card["issueId"])
        .collect();
    assert_eq!(shown, [first.id.as_str(), second.id.as_str()]);
    assert_eq!(children["complete"], true);
    let children = params("issues.listChildren", &parent);
    let mut after = children.clone();
    after["after"] = json!({"number": first.number.get()});
    let rest = fixture.call("issues.listChildren", after).await.unwrap();
    assert_eq!(rest["items"].as_array().unwrap().len(), 1);
    let mut far = children;
    far["after"] = json!({"number": u64::from(u32::MAX) + 1});
    assert_eq!(
        fixture.call("issues.listChildren", far).await,
        no("invalid_request")
    );
}

#[tokio::test]
async fn spec_workarea_027_the_lead_is_given_and_taken_back() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let led = fixture
        .change("issues.setLead", &issue, json!({"sessionId": "lead"}))
        .await;
    assert_eq!(led.lead.as_ref().unwrap().thread.as_str(), "lead");
    assert_eq!(led.status, Status::Working);
    let back = fixture
        .change("issues.setLead", &led, json!({"sessionId": null}))
        .await;
    assert_eq!(back.lead, None);
    assert_eq!(
        fixture
            .call("issues.setLead", on(&back, json!({"sessionId": null})))
            .await,
        no("not_linked")
    );
    for neither in [json!({}), json!({"sessionId": null, "startLead": {}})] {
        assert_eq!(
            fixture.call("issues.setLead", on(&back, neither)).await,
            no("invalid_request")
        );
    }
}

#[tokio::test]
async fn spec_workarea_030_a_new_lead_is_started_only_for_a_task_that_can_take_it() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let start = json!({"startLead": {}});
    let mut old = on(&issue, start.clone());
    old["ifRevision"] = json!(issue.version + 7);
    assert_eq!(
        fixture.call("issues.setLead", old).await,
        no("revision_moved")
    );
    let closed = fixture
        .change("issues.setStatus", &issue, json!({"action": "close"}))
        .await;
    assert_eq!(
        fixture
            .call("issues.setLead", on(&closed, start.clone()))
            .await,
        no("issue_closed")
    );
    assert!(!fixture.door.asked().contains(&Asked::StartLead));
    let open = fixture
        .change("issues.setStatus", &closed, json!({"action": "reopen"}))
        .await;
    let led = fixture.change("issues.setLead", &open, start).await;
    assert_eq!(led.lead.unwrap().thread.as_str(), STARTED);
    assert!(fixture.door.abandoned.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_workarea_030_a_lead_started_for_a_refused_hand_off_is_taken_away() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let start = on(&issue, json!({"startLead": {}}));
    *fixture.door.before_the_lead_starts.lock().unwrap() = Some(issue.clone());
    assert_eq!(
        fixture.call("issues.setLead", start.clone()).await,
        no("revision_moved")
    );
    let abandoned = std::mem::take(&mut *fixture.door.abandoned.lock().unwrap());
    assert_eq!(abandoned, [ThreadId::new(STARTED).unwrap()]);
    assert_eq!(fixture.stored(&issue.id).await.lead, None);

    let issue = fixture.stored(&issue.id).await;
    let start = on(&issue, json!({"startLead": {}}));
    for (code, told) in [
        (IssueErrorCode::Unavailable, "unavailable"),
        (IssueErrorCode::SessionNotStarted, "session_not_started"),
        (IssueErrorCode::NotAllowed, "not_allowed"),
    ] {
        fixture.shut(Asked::StartLead, code);
        for (may_have_started, happened) in [(false, "no"), (true, "unknown")] {
            let door = &fixture.door;
            door.may_have_started
                .store(may_have_started, Ordering::SeqCst);
            assert_eq!(
                fixture.call("issues.setLead", start.clone()).await,
                Err((told, happened))
            );
        }
    }
    assert!(fixture.door.abandoned.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_workarea_029_a_save_that_failed_may_have_happened() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let path = fixture._directory.path().join("private/issues.sqlite3");
    let other = rusqlite::Connection::open(path).unwrap();
    other
        .execute_batch(
            "CREATE TRIGGER broken_issue BEFORE UPDATE ON issues \
             BEGIN SELECT RAISE(ABORT, 'no'); END; \
             CREATE TRIGGER broken_entry BEFORE INSERT ON entries \
             BEGIN SELECT RAISE(ABORT, 'no'); END;",
        )
        .unwrap();
    for method in METHODS.into_iter().skip(3) {
        assert_eq!(
            fixture.call(method, params(method, &issue)).await,
            Err(("unavailable", "unknown")),
            "{method}"
        );
    }
    let start = on(&issue, json!({"startLead": {}}));
    assert_eq!(
        fixture.call("issues.setLead", start).await,
        Err(("unavailable", "unknown"))
    );
    assert_eq!(fixture.door.abandoned.lock().unwrap().len(), 1);
    assert_eq!(fixture.stored(&issue.id).await, issue);
}

async fn owed(store: &LocalIssueStore) -> Vec<OutboxRow> {
    store.due(i64::MAX / 2, 10).await.unwrap()
}

#[tokio::test]
async fn spec_workarea_028_a_comment_wakes_the_lead_only_when_the_owner_wrote_it() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    fixture
        .change("issues.setLead", &issue, json!({"sessionId": "lead"}))
        .await;
    fixture.door.shared.store(true, Ordering::SeqCst);
    let kai = admitted(
        person("kai", "org"),
        AdmittedAs::Share {
            person: "kai".into(),
        },
    );
    let comment = json!({"issueId": issue.id.as_str(), "body": "From a share"});
    let said = call(&fixture.area, &kai, "issues.addComment", comment)
        .await
        .unwrap();
    assert_eq!(said["issueId"], issue.id.as_str());
    assert!(owed(&fixture.store).await.is_empty());
    let read = fixture
        .issues
        .read(ann(), IssueRef::Id(issue.id.clone()), None)
        .await
        .unwrap();
    let written = read
        .entries
        .iter()
        .find(|entry| matches!(entry.kind, EntryKind::Comment { .. }))
        .unwrap();
    assert_eq!(written.author, Actor::Person(principal("kai")));

    fixture.door.shared.store(false, Ordering::SeqCst);
    let comment = json!({"issueId": issue.id.as_str(), "body": "From the owner"});
    fixture.call("issues.addComment", comment).await.unwrap();
    let owed = owed(&fixture.store).await;
    assert_eq!(owed.len(), 1);
    assert_eq!(owed[0].actor_surface, fixture.caller.credential().as_str());
}

#[tokio::test]
async fn spec_workarea_028_no_project_and_no_name_reach_no_task_here() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    for admitted_as in [
        AdmittedAs::App {
            app: ExtensionAppId::new("tasks").unwrap(),
            person: principal("ann"),
            project: None,
        },
        AdmittedAs::Visitor {
            person: principal("ann"),
        },
    ] {
        let caller = admitted(person("ann", "org"), admitted_as);
        for method in METHODS {
            assert_eq!(
                call(&fixture.area, &caller, method, params(method, &issue)).await,
                no("not_allowed"),
                "{method}"
            );
        }
    }
    assert_eq!(fixture.door.asked(), []);
    assert_eq!(fixture.stored(&issue.id).await, issue);
}

#[tokio::test]
async fn spec_workarea_028_what_the_door_refuses_changes_nothing() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    for (code, told) in [
        (IssueErrorCode::InvalidRequest, "invalid_request"),
        (IssueErrorCode::IssueNotFound, "issue_not_found"),
        (IssueErrorCode::NotAllowed, "not_allowed"),
        (IssueErrorCode::Unavailable, "unavailable"),
        (IssueErrorCode::IssueSourceNotFound, "unavailable"),
    ] {
        for at in [Asked::Open, Asked::Issue] {
            fixture.shut(at, code);
            for method in METHODS {
                assert_eq!(
                    fixture.call(method, params(method, &issue)).await,
                    no(told),
                    "{method} at {at:?}"
                );
            }
        }
    }
    fixture.shut(Asked::Thread, IssueErrorCode::SessionNotFound);
    for method in ["issues.setLead", "issues.setHelper"] {
        assert_eq!(
            fixture.call(method, params(method, &issue)).await,
            no("session_not_found")
        );
    }
    fixture.shut(Asked::Project, IssueErrorCode::NotAllowed);
    assert_eq!(
        fixture
            .call("issues.listChildren", params("issues.listChildren", &issue))
            .await,
        no("not_allowed")
    );
    assert_eq!(fixture.stored(&issue.id).await, issue);
}

#[tokio::test]
async fn spec_workarea_029_a_change_waits_for_a_project_that_is_moving() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let moving = fixture.area.moves.moving().await;
    let close = params("issues.setStatus", &issue);
    let mut change = Box::pin(fixture.call("issues.setStatus", close));
    let early = tokio::time::timeout(Duration::from_millis(50), &mut change).await;
    assert!(early.is_err());
    assert_eq!(fixture.stored(&issue.id).await, issue);
    drop(moving);
    change.await.unwrap();
    assert_eq!(fixture.stored(&issue.id).await.status, Status::Done);
}

#[tokio::test]
async fn spec_workarea_029_each_method_tells_its_own_refusals() {
    let mut fixture = Fixture::new();
    let parent = fixture.open("Parent", None).await;
    let child = fixture.open("Child", Some(&parent)).await;
    let id = |issue: &Issue| json!({"parentIssueId": issue.id.as_str()});
    for (issue, edit, code) in [
        (&parent, id(&parent), "issue_own_parent"),
        (&parent, id(&child), "issue_parent_cycle"),
        (&parent, json!({"title": "Parent"}), "issue_unchanged"),
        (&parent, json!({"parentIssueId": "999"}), "issue_not_found"),
        (&parent, json!({"parentIssueId": "x"}), "invalid_request"),
        (&parent, json!({"title": ""}), "invalid_request"),
    ] {
        assert_eq!(
            fixture.call("issues.update", on(issue, edit)).await,
            no(code)
        );
    }
    let mut stale = params("issues.update", &parent);
    stale["ifRevision"] = json!(parent.version + 3);
    assert_eq!(
        fixture.call("issues.update", stale).await,
        no("revision_moved")
    );
    assert_eq!(
        fixture
            .call("issues.getGithub", params("issues.getGithub", &parent))
            .await,
        no("not_allowed")
    );
    fixture.area.issues = None;
    for method in METHODS {
        assert_eq!(
            fixture.call(method, params(method, &parent)).await,
            no("unavailable"),
            "{method}"
        );
    }
}
