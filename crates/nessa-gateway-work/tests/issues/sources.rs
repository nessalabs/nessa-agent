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
            json!({"projectId": "default", "source": {"kind": "nessa"}, "ifSourceRevision": version})
        }
        None => json!({"projectId": "default", "source": {"kind": "nessa"}}),
    }
}

fn github(repository: &str) -> Value {
    json!({"projectId": "default", "source": {"kind": "github", "repository": repository}})
}

fn provider(version: u64) -> Value {
    json!({
        "projectId": "default", "ifSourceRevision": version,
        "source": {"kind": "provider", "providerId": PROVIDER}
    })
}

#[tokio::test]
async fn spec_workarea_041_a_project_takes_its_tasks_from_one_place() {
    let fixture = Fixture::new();
    let read = fixture.call("issues.getSource", project()).await.unwrap();
    assert_eq!(read["source"]["kind"], "nessa");
    assert_eq!(
        fixture.call("issues.syncSource", project()).await,
        no("project_issues_not_external")
    );
    let set = fixture
        .call("issues.setSource", github(REPOSITORY))
        .await
        .unwrap();
    assert_eq!(set["source"]["repository"], REPOSITORY);
    assert_eq!(set["source"]["repositoryId"], 7);
    let read = fixture.call("issues.getSource", project()).await.unwrap();
    assert_eq!(read["source"], set["source"]);
    let synced = fixture.call("issues.syncSource", project()).await.unwrap();
    assert_eq!(synced["status"]["state"], "syncing");
    let version = set["sync"]["sourceRevision"].as_u64().unwrap();
    assert_eq!(
        fixture
            .call("issues.setSource", nessa(Some(version + 5)))
            .await,
        no("revision_moved")
    );
    let back = fixture
        .call("issues.setSource", nessa(Some(version)))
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
            fixture.call("issues.setSource", params.clone()).await,
            no("invalid_request"),
            "{params}"
        );
    }
    assert_eq!(fixture.door.asked(), []);
    assert_eq!(
        fixture
            .call("issues.setSource", github("nobody/knows"))
            .await,
        no("issue_source_not_found")
    );
    let hidden = json!({"projectId": HIDDEN});
    for method in ["issues.getSource", "issues.syncSource"] {
        assert_eq!(
            fixture.call(method, hidden.clone()).await,
            no("not_allowed"),
            "{method}"
        );
    }
    let read = fixture.call("issues.getSource", project()).await.unwrap();
    assert_eq!(read["sync"]["sourceRevision"], 0);
}

#[tokio::test]
async fn spec_workarea_041_a_provider_is_chosen_and_left_while_nothing_else_moves() {
    let fixture = Fixture::new();
    let chosen = fixture.call("issues.setSource", provider(0)).await.unwrap();
    assert_eq!(chosen["source"]["kind"], "provider");
    assert_eq!(fixture.trackers.went(), [Went::Select("default".into(), 0)]);
    let version = chosen["sync"]["sourceRevision"].as_u64().unwrap();
    assert_eq!(
        fixture.call("issues.setSource", github(REPOSITORY)).await,
        no("not_allowed")
    );
    assert_eq!(
        fixture.call("issues.setSource", nessa(None)).await,
        no("revision_moved")
    );
    assert_eq!(fixture.trackers.went(), []);
    let left = fixture
        .call("issues.setSource", nessa(Some(version)))
        .await
        .unwrap();
    assert_eq!(left["source"]["kind"], "nessa");
    assert_eq!(
        fixture.trackers.went(),
        [Went::Release("default".into(), version)]
    );
    fixture
        .trackers
        .refuses(TrackerRefused::before(IssueErrorCode::NotAllowed));
    let version = left["sync"]["sourceRevision"].as_u64().unwrap();
    assert_eq!(
        fixture.call("issues.setSource", provider(version)).await,
        no("not_allowed")
    );
}

#[tokio::test]
async fn spec_workarea_041_a_provider_is_offered_only_on_the_persons_own_board() {
    let fixture = Fixture::new();
    let read = fixture.call("issues.getSource", project()).await.unwrap();
    assert_eq!(read["availableProvider"], PROVIDER);
    fixture.trackers.went();
    let kai = admitted(
        person("kai", "org"),
        AdmittedAs::Share {
            person: "kai".into(),
        },
    );
    let read = call(&fixture.area, &kai, "issues.getSource", project())
        .await
        .unwrap();
    assert_eq!(read.get("availableProvider"), None);
    assert_eq!(
        call(&fixture.area, &kai, "issues.setSource", provider(0)).await,
        no("not_allowed")
    );
    assert_eq!(fixture.trackers.went(), []);
}

#[tokio::test]
async fn spec_workarea_041_a_named_provider_version_is_brought_up_to_date_by_the_provider() {
    let fixture = Fixture::new();
    let named = json!({"projectId": "default", "ifSourceRevision": 4});
    let synced = fixture
        .call("issues.syncSource", named.clone())
        .await
        .unwrap();
    assert_eq!(synced["status"]["sourceRevision"], 4);
    fixture
        .trackers
        .refuses(TrackerRefused::during(IssueErrorCode::RevisionMoved));
    assert_eq!(
        fixture.call("issues.syncSource", named).await,
        Err(("revision_moved", "unknown"))
    );
}

#[tokio::test]
async fn spec_workarea_041_a_source_waits_for_a_project_that_is_moving() {
    let fixture = Fixture::new();
    let moving = fixture.area.moves.moving().await;
    let mut change = Box::pin(fixture.call("issues.setSource", github(REPOSITORY)));
    let early = tokio::time::timeout(Duration::from_millis(50), &mut change).await;
    assert!(early.is_err());
    drop(moving);
    change.await.unwrap();
    assert_eq!(fixture.door.held.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn spec_workarea_041_plugins_and_visitors_reach_no_source() {
    let fixture = Fixture::new();
    for caller in nobody() {
        for (method, params) in [
            ("issues.getSource", project()),
            ("issues.setSource", github(REPOSITORY)),
            ("issues.setSource", provider(0)),
            ("issues.syncSource", project()),
        ] {
            assert_eq!(
                call(&fixture.area, &caller, method, params).await,
                no("not_allowed"),
                "{method}"
            );
        }
    }
    assert_eq!(fixture.door.asked(), []);
    assert_eq!(fixture.trackers.went(), []);
}
