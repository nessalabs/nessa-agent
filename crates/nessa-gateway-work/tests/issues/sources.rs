use std::sync::atomic::Ordering;
use std::time::Duration;

use nessa_contract_work::shapes::IssueErrorCode;
use nessa_gateway_frame::testing::{admitted, person};
use nessa_gateway_frame::AdmittedAs;
use nessa_issues_wire::TrackerRefused;
use serde_json::{json, Value};

use crate::fixture::*;
use crate::trackers::{Went, PROVIDER};

fn project() -> Value {
    json!({"projectId": "default"})
}

fn nessa(version: Option<u64>) -> Value {
    match version {
        Some(version) => {
            json!({"projectId": "default", "source": {"kind": "nessa"}, "sourceVersion": version})
        }
        None => json!({"projectId": "default", "source": {"kind": "nessa"}}),
    }
}

fn github(repository: &str) -> Value {
    json!({"projectId": "default", "source": {"kind": "github", "repository": repository}})
}

fn provider(version: u64) -> Value {
    json!({
        "projectId": "default", "sourceVersion": version,
        "source": {"kind": "provider", "providerId": PROVIDER}
    })
}

#[tokio::test]
async fn spec_workarea_041_a_project_takes_its_tasks_from_one_place() {
    let fixture = Fixture::new();
    let read = fixture.call("issue.readSource", project()).await.unwrap();
    assert_eq!(read["source"]["kind"], "nessa");
    assert_eq!(
        fixture.call("issue.sync", project()).await,
        no("issue_project_not_external")
    );
    let set = fixture
        .call("issue.setSource", github(REPOSITORY))
        .await
        .unwrap();
    assert_eq!(set["source"]["repository"], REPOSITORY);
    assert_eq!(set["source"]["repositoryId"], 7);
    let read = fixture.call("issue.readSource", project()).await.unwrap();
    assert_eq!(read["source"], set["source"]);
    let synced = fixture.call("issue.sync", project()).await.unwrap();
    assert_eq!(synced["status"]["state"], "syncing");
    let version = set["sync"]["sourceVersion"].as_u64().unwrap();
    assert_eq!(
        fixture
            .call("issue.setSource", nessa(Some(version + 5)))
            .await,
        no("issue_source_stale")
    );
    let back = fixture
        .call("issue.setSource", nessa(Some(version)))
        .await
        .unwrap();
    assert_eq!(back["source"]["kind"], "nessa");
}

#[tokio::test]
async fn spec_workarea_041_a_source_that_makes_no_sense_changes_nothing() {
    let fixture = Fixture::new();
    for source in [
        json!({"kind": "github"}),
        json!({"kind": "github", "repository": "no repository"}),
        json!({"kind": "nessa", "repository": REPOSITORY}),
        json!({"kind": "nessa", "providerId": PROVIDER}),
        json!({"kind": "provider", "providerId": PROVIDER}),
        json!({"kind": "nessa", "repository": null}),
    ] {
        let params = json!({"projectId": "default", "source": source});
        assert_eq!(
            fixture.call("issue.setSource", params.clone()).await,
            no("invalid_request"),
            "{params}"
        );
    }
    assert_eq!(fixture.door.asked(), []);
    assert_eq!(
        fixture
            .call("issue.setSource", github("nobody/knows"))
            .await,
        no("issue_source_not_found")
    );
    let hidden = json!({"projectId": HIDDEN});
    for method in ["issue.readSource", "issue.sync"] {
        assert_eq!(
            fixture.call(method, hidden.clone()).await,
            no("issue_not_permitted"),
            "{method}"
        );
    }
    let read = fixture.call("issue.readSource", project()).await.unwrap();
    assert_eq!(read["sync"]["sourceVersion"], 0);
}

#[tokio::test]
async fn spec_workarea_041_a_provider_is_chosen_and_left_while_nothing_else_moves() {
    let fixture = Fixture::new();
    let chosen = fixture.call("issue.setSource", provider(0)).await.unwrap();
    assert_eq!(chosen["source"]["kind"], "provider");
    assert_eq!(fixture.trackers.went(), [Went::Select("default".into(), 0)]);
    let version = chosen["sync"]["sourceVersion"].as_u64().unwrap();
    assert_eq!(
        fixture.call("issue.setSource", github(REPOSITORY)).await,
        no("issue_not_permitted")
    );
    assert_eq!(
        fixture.call("issue.setSource", nessa(None)).await,
        no("issue_source_stale")
    );
    assert_eq!(fixture.trackers.went(), []);
    let left = fixture
        .call("issue.setSource", nessa(Some(version)))
        .await
        .unwrap();
    assert_eq!(left["source"]["kind"], "nessa");
    assert_eq!(
        fixture.trackers.went(),
        [Went::Release("default".into(), version)]
    );
    fixture
        .trackers
        .refuses(TrackerRefused::before(IssueErrorCode::IssueNotPermitted));
    let version = left["sync"]["sourceVersion"].as_u64().unwrap();
    assert_eq!(
        fixture.call("issue.setSource", provider(version)).await,
        no("issue_not_permitted")
    );
}

#[tokio::test]
async fn spec_workarea_041_a_provider_is_offered_only_on_the_persons_own_board() {
    let fixture = Fixture::new();
    let read = fixture.call("issue.readSource", project()).await.unwrap();
    assert_eq!(read["availableProvider"], PROVIDER);
    fixture.trackers.went();
    let kai = admitted(
        person("kai", "org"),
        AdmittedAs::Share {
            person: "kai".into(),
        },
    );
    let read = call(&fixture.area, &kai, "issue.readSource", project())
        .await
        .unwrap();
    assert_eq!(read.get("availableProvider"), None);
    assert_eq!(
        call(&fixture.area, &kai, "issue.setSource", provider(0)).await,
        no("issue_not_permitted")
    );
    assert_eq!(fixture.trackers.went(), []);
}

#[tokio::test]
async fn spec_workarea_041_a_named_provider_version_is_brought_up_to_date_by_the_provider() {
    let fixture = Fixture::new();
    let named = json!({"projectId": "default", "providerSourceVersion": 4});
    let synced = fixture.call("issue.sync", named.clone()).await.unwrap();
    assert_eq!(synced["status"]["sourceVersion"], 4);
    fixture
        .trackers
        .refuses(TrackerRefused::during(IssueErrorCode::IssueSourceStale));
    assert_eq!(
        fixture.call("issue.sync", named).await,
        Err(("issue_source_stale", "unknown"))
    );
}

#[tokio::test]
async fn spec_workarea_041_a_source_waits_for_a_project_that_is_moving() {
    let fixture = Fixture::new();
    let moving = fixture.area.moves.moving().await;
    let mut change = Box::pin(fixture.call("issue.setSource", github(REPOSITORY)));
    let early = tokio::time::timeout(Duration::from_millis(50), &mut change).await;
    assert!(early.is_err());
    drop(moving);
    change.await.unwrap();
    assert!(!fixture.door.held.load(Ordering::SeqCst));
}

#[tokio::test]
async fn spec_workarea_041_plugins_and_visitors_reach_no_source() {
    let fixture = Fixture::new();
    for caller in nobody() {
        for (method, params) in [
            ("issue.readSource", project()),
            ("issue.setSource", github(REPOSITORY)),
            ("issue.setSource", provider(0)),
            ("issue.sync", project()),
        ] {
            assert_eq!(
                call(&fixture.area, &caller, method, params).await,
                no("issue_not_permitted"),
                "{method}"
            );
        }
    }
    assert_eq!(fixture.door.asked(), []);
    assert_eq!(fixture.trackers.went(), []);
}
