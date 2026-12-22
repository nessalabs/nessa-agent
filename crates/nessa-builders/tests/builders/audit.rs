use std::sync::Arc;

use nessa_builders::application::{Action, AuditRecord, BuildersAudit, Outcome};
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
