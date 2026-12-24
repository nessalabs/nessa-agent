use std::sync::Arc;

use nessa_builders::application::{Action, AuditRecord, BuildersAudit, How, Outcome, TakenHow};
use nessa_builders::domain::BuildersProblem;
use nessa_builders::infrastructure::DurableBuildersAudit;
use serde_json::{json, Value};

use super::support::caller;

fn invited(outcome: Outcome) -> AuditRecord {
    AuditRecord {
        operation_id: "operation-1".into(),
        request: "invite-maya".into(),
        caller: caller(),
        action: Action::Invite {
            page: "page_1".into(),
            role: "build",
        },
        outcome,
    }
}

#[tokio::test]
async fn a_change_leaves_what_was_asked_and_how_it_ended() {
    let disk = tempfile::tempdir().unwrap();
    let kept = disk.path().join("audit");
    let audit = DurableBuildersAudit::new(kept.clone(), Arc::new(|| 7));
    audit.record(&invited(Outcome::Requested)).await.unwrap();
    audit
        .record(&invited(Outcome::Done {
            result: Some("member_1".into()),
            taken: None,
            left: None,
        }))
        .await
        .unwrap();

    let read = |step: &str| -> Value {
        let file = kept.join(format!("page-builders-operation-1-{step}.json"));
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    };
    let asked = read("requested");
    assert_eq!(asked["event"], "invite-requested");
    assert_eq!(asked["requestId"], "invite-maya");
    assert_eq!(asked["observedAtMs"], 7);
    assert_eq!(asked["initiator"]["principalId"], "me");
    assert_eq!(
        asked["target"],
        json!({ "pageId": "page_1", "role": "build" })
    );
    assert_eq!(read("done")["detail"]["result"], "member_1");
}

#[tokio::test]
async fn a_record_that_cannot_be_kept_is_a_refusal() {
    let disk = tempfile::tempdir().unwrap();
    let in_the_way = disk.path().join("audit");
    std::fs::write(&in_the_way, b"a file").unwrap();
    let audit = DurableBuildersAudit::new(in_the_way, Arc::new(|| 7));
    assert_eq!(
        audit.record(&invited(Outcome::Requested)).await,
        Err(BuildersProblem::AuditUnavailable)
    );
}

#[tokio::test]
async fn what_changed_is_written_down() {
    let disk = tempfile::tempdir().unwrap();
    let kept = disk.path().join("audit");
    let audit = DurableBuildersAudit::new(kept.clone(), Arc::new(|| 7));
    let mut record = invited(Outcome::Done {
        result: Some("artifact-1@2".into()),
        taken: Some(TakenHow {
            release: "release_1".into(),
            how: How::AlreadyIn,
        }),
        left: None,
    });
    record.action = Action::TakeIn {
        page: "page_1".into(),
        access: nessa_cloud_contract::PageReach::Private,
        over: None,
    };
    audit.record(&record).await.unwrap();
    record.operation_id = "operation-2".into();
    record.action = Action::RemovePerson {
        page: "page_1".into(),
        person: "member_1".into(),
        change: 3,
        was: Some("edit"),
    };
    audit.record(&record).await.unwrap();
    let read = |operation: &str| -> Value {
        let file = kept.join(format!("page-builders-{operation}-done.json"));
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    };
    assert_eq!(
        read("operation-1")["detail"],
        json!({
            "result": "artifact-1@2",
            "release": "release_1",
            "how": "already_in",
            "left": null,
        })
    );
    assert_eq!(
        read("operation-2")["target"],
        json!({
            "pageId": "page_1",
            "personId": "member_1",
            "expectedChange": 3,
            "roleBefore": "edit",
        })
    );
}

#[tokio::test]
async fn spec_devrun_010_a_change_of_a_pages_builders_is_told_once_it_is_kept() {
    let disk = tempfile::tempdir().unwrap();
    let audit = DurableBuildersAudit::new(disk.path().join("audit"), Arc::new(|| 7));
    let told = nessa_telemetry::testing::told_lines_in(async {
        audit.record(&invited(Outcome::Requested)).await.unwrap();
        let done = invited(Outcome::Done {
            result: Some("member_1".into()),
            taken: None,
            left: None,
        });
        audit.record(&done).await.unwrap();
        audit.record(&done).await.unwrap_err();
    })
    .await;
    let of = "act=invite page=page_1 request=operation-1";
    assert_eq!(
        told,
        [
            format!("page_builders.change_requested {of}"),
            format!("page_builders.changed {of}"),
        ]
    );
}
