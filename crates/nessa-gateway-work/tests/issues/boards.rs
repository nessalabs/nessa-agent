use std::sync::atomic::Ordering;

use nessa_contract_work::shapes::IssueErrorCode;
use nessa_gateway_frame::testing::{admitted, person};
use nessa_gateway_frame::{AdmittedAs, Caller};
use nessa_issues::domain::{Actor, Priority, ThreadId};
use nessa_types::app_identity::ExtensionAppId;
use serde_json::{json, Value};

use crate::fixture::*;

const METHODS: [&str; 3] = ["issue.create", "issue.list", "issue.read"];

fn plugin(project: Option<&str>) -> Caller {
    let admitted_as = AdmittedAs::App {
        app: ExtensionAppId::new("tasks").unwrap(),
        person: principal("ann"),
        project: project.map(str::to_owned),
    };
    admitted(person("app", "org"), admitted_as)
}

fn new_task() -> Value {
    json!({"projectId": "default", "title": "Trip"})
}

fn with(mut params: Value, more: Value) -> Value {
    for (field, value) in more.as_object().unwrap() {
        params[field] = value.clone();
    }
    params
}

fn titles(listed: &Value) -> Vec<&str> {
    let cards = listed["issues"].as_array().unwrap();
    cards
        .iter()
        .map(|card| card["title"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn spec_workarea_038_a_task_lands_with_everything_it_was_given() {
    let fixture = Fixture::new();
    let parent = fixture.open("Parent", None).await;
    let made = fixture
        .call(
            "issue.create",
            with(
                new_task(),
                json!({
                    "description": "Two days", "priority": "high", "labels": ["travel"],
                    "parent": parent.number.get().to_string(), "leadThreadId": "lead",
                    "external": [{"source": "github", "reference": LINK}]
                }),
            ),
        )
        .await
        .unwrap();
    assert_eq!(fixture.door.asked().last(), Some(&Asked::Project));
    let id = made["issue"]["issueId"].as_str().unwrap();
    let read = fixture
        .call("issue.read", json!({"issue": id}))
        .await
        .unwrap();
    assert_eq!(read["issue"]["title"], "Trip");
    let id = nessa_issues::domain::IssueId::new(id).unwrap();
    let stored = fixture.stored(&id).await;
    assert_eq!(stored.description.as_str(), "Two days");
    assert_eq!(stored.priority, Priority::High);
    assert_eq!(stored.parent, Some(parent.id));
    assert_eq!(stored.lead.unwrap().thread.as_str(), "lead");
    assert_eq!(stored.external.len(), 1);
}

#[tokio::test]
async fn spec_workarea_038_a_task_that_cannot_be_read_is_not_made() {
    let fixture = Fixture::new();
    for wrong in [
        json!({"title": ""}),
        json!({"parent": "x"}),
        json!({"description": null}),
        json!({"startLead": null}),
        json!({"leadThreadId": "lead", "startLead": {}}),
    ] {
        assert_eq!(
            fixture
                .call("issue.create", with(new_task(), wrong.clone()))
                .await,
            no("invalid_request"),
            "{wrong}"
        );
    }
    assert_eq!(fixture.door.asked(), []);
    let hidden = with(new_task(), json!({"projectId": HIDDEN, "startLead": {}}));
    assert_eq!(
        fixture.call("issue.create", hidden).await,
        no("issue_not_permitted")
    );
    assert_eq!(fixture.door.asked(), [Asked::Open, Asked::Project]);
}

#[tokio::test]
async fn spec_workarea_038_a_lead_whose_task_did_not_land_is_taken_away() {
    let fixture = Fixture::new();
    let start = with(new_task(), json!({"startLead": {}}));
    let abandoned = || std::mem::take(&mut *fixture.door.abandoned.lock().unwrap());
    fixture.shut(Asked::Unstopped, IssueErrorCode::IssueNotPermitted);
    for (keeps_chats, happened) in [(false, "no"), (true, "unknown")] {
        let kept = &fixture.door.keeps_chats;
        kept.store(keeps_chats, Ordering::SeqCst);
        assert_eq!(
            fixture.call("issue.create", start.clone()).await,
            Err(("issue_not_permitted", happened))
        );
        assert_eq!(abandoned(), [ThreadId::new(STARTED).unwrap()]);
    }
    let plugins = plugin(Some("default"));
    assert_eq!(
        call(&fixture.area, &plugins, "issue.create", start.clone()).await,
        Err(("issue_not_permitted", "unknown"))
    );
    assert!(abandoned().is_empty());
    *fixture.door.shuts.lock().unwrap() = None;
    fixture.door.asked();
    let made = fixture.call("issue.create", start.clone()).await.unwrap();
    assert_eq!(made["issue"]["lead"]["threadId"], STARTED);
    assert_eq!(
        fixture.door.asked(),
        [
            Asked::Open,
            Asked::Project,
            Asked::StartLead,
            Asked::Unstopped,
            Asked::Project
        ]
    );
    fixture.shut(Asked::Unstopped, IssueErrorCode::IssueNotPermitted);
    fixture.door.keeps_chats.store(false, Ordering::SeqCst);
    assert_eq!(
        fixture.call("issue.create", start.clone()).await,
        Err(("issue_not_permitted", "unknown"))
    );
    assert!(abandoned().is_empty());

    fixture.shut(Asked::StartLead, IssueErrorCode::IssueThreadNotStarted);
    for (may_have_started, happened) in [(false, "no"), (true, "unknown")] {
        let started = &fixture.door.may_have_started;
        started.store(may_have_started, Ordering::SeqCst);
        assert_eq!(
            fixture.call("issue.create", start.clone()).await,
            Err(("issue_thread_not_started", happened))
        );
    }
    assert!(abandoned().is_empty());
    let listed = fixture.call("issue.list", json!({})).await.unwrap();
    assert_eq!(titles(&listed), ["Trip"]);
}

#[tokio::test]
async fn spec_workarea_039_a_list_shows_only_the_projects_the_caller_sees() {
    let fixture = Fixture::new();
    fixture.open("First", None).await;
    fixture.open_in(HIDDEN, "Secret", None).await;
    fixture.open("Second", None).await;
    let listed = fixture.call("issue.list", json!({})).await.unwrap();
    assert_eq!(titles(&listed), ["Second", "First"]);
    assert_eq!(listed["more"], false);
    assert!(!listed.to_string().contains("Secret"));
    let before = json!({"before": {
        "incarnation": listed["head"]["incarnation"], "changeSeq": listed["head"]["changeSeq"]
    }});
    let older = fixture.call("issue.list", before).await.unwrap();
    assert_eq!(titles(&older), ["First"]);
    for (params, told) in [
        (json!({"projectId": HIDDEN}), "issue_not_permitted"),
        (json!({"projectId": ""}), "invalid_request"),
        (json!({"projectId": null}), "invalid_request"),
    ] {
        assert_eq!(fixture.call("issue.list", params).await, no(told));
    }
    fixture.door.shared.store(true, Ordering::SeqCst);
    assert_eq!(
        fixture.call("issue.list", json!({})).await,
        no("issue_not_permitted")
    );
    fixture.shut(Asked::Project, IssueErrorCode::IssuesUnavailable);
    let named = json!({"projectId": "default"});
    assert_eq!(
        fixture.call("issue.list", named).await,
        no("issues_unavailable")
    );
}

#[tokio::test]
async fn spec_workarea_040_a_plugin_makes_lists_and_reads_tasks_as_itself() {
    let fixture = Fixture::new();
    let elsewhere = fixture.open_in("elsewhere", "Theirs", None).await;
    let plugin = plugin(Some("default"));
    let made = call(&fixture.area, &plugin, "issue.create", new_task())
        .await
        .unwrap();
    let id = made["issue"]["issueId"].as_str().unwrap();
    let id = nessa_issues::domain::IssueId::new(id).unwrap();
    let Actor::App { app, person } = fixture.stored(&id).await.created_by else {
        panic!("a plugin's task names the plugin");
    };
    assert_eq!((app.as_str(), person.as_str()), ("tasks", "ann"));
    let later = fixture.open_in("elsewhere", "Later", None).await;
    let listed = call(&fixture.area, &plugin, "issue.list", json!({}))
        .await
        .unwrap();
    assert_eq!(titles(&listed), ["Trip"]);
    assert!(listed["head"]["changeSeq"].as_u64().unwrap() < later.change_seq);
    let named = json!({"projectId": "elsewhere"});
    let listed = call(&fixture.area, &plugin, "issue.list", named)
        .await
        .unwrap();
    assert_eq!(titles(&listed), ["Later", "Theirs"]);

    fixture.shut(Asked::Issue, IssueErrorCode::IssueNotPermitted);
    let under = with(
        new_task(),
        json!({"parent": elsewhere.number.get().to_string()}),
    );
    assert_eq!(
        call(&fixture.area, &plugin, "issue.create", under).await,
        no("issue_not_permitted")
    );
}

#[tokio::test]
async fn spec_workarea_040_no_project_and_no_name_reach_no_task() {
    let fixture = Fixture::new();
    let issue = fixture.open("Task", None).await;
    let visitor = AdmittedAs::Visitor {
        person: principal("ann"),
    };
    for (caller, told) in [
        (plugin(None), "forbidden"),
        (
            admitted(person("ann", "org"), visitor),
            "issue_not_permitted",
        ),
    ] {
        for method in METHODS {
            let params = match method {
                "issue.create" => new_task(),
                "issue.list" => json!({}),
                _ => json!({"issue": issue.id.as_str()}),
            };
            assert_eq!(
                call(&fixture.area, &caller, method, params).await,
                no(told),
                "{method}"
            );
        }
    }
    assert_eq!(fixture.door.asked(), []);
}
