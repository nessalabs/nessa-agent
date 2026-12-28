use super::*;
use crate::application::{NamedFileFound, NamedFileNudgeDecision};
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;

fn record(decision: NamedFileNudgeDecision, at: u64) -> NamedFileNudgeAuditRecord {
    NamedFileNudgeAuditRecord {
        conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        organization_id: OrganizationId::new("organization").unwrap(),
        settled_execution: "turn/../1".into(),
        decision,
        names: vec!["report.md".into()],
        found: vec![NamedFileFound::Created],
        because: None,
        on_behalf_of_principal_id: PrincipalId::new("owner").unwrap(),
        on_behalf_of_surface_id: "credential-1".into(),
        observed_at_ms: at,
    }
}

#[tokio::test]
async fn one_decision_per_chain_is_kept_and_a_contradiction_fails_closed() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("named-file-nudges");
    let audit = DurableNamedFileNudgeAudit::new(directory.clone()).unwrap();
    let first = record(NamedFileNudgeDecision::Queued, 5);
    assert!(!audit
        .decided(&first.conversation_id, &first.settled_execution)
        .await
        .unwrap());
    audit.record(first.clone()).await.unwrap();
    assert!(audit
        .decided(&first.conversation_id, &first.settled_execution)
        .await
        .unwrap());
    assert!(!audit
        .decided(&first.conversation_id, "another-turn")
        .await
        .unwrap());
    audit
        .record(record(NamedFileNudgeDecision::Queued, 9))
        .await
        .unwrap();
    assert!(audit
        .record(record(NamedFileNudgeDecision::PersonSpoke, 9))
        .await
        .is_err());
    let entries: Vec<_> = std::fs::read_dir(&directory).unwrap().collect();
    assert_eq!(entries.len(), 1);
    let path = entries[0].as_ref().unwrap().path();
    let stored: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(stored["decision"], "queued");
    assert_eq!(stored["cause"], "named_file");
    assert_eq!(stored["names"], json!(["report.md"]));
    assert_eq!(stored["found"], json!(["created"]));
    assert_eq!(stored["target"]["settledExecutionId"], "turn/../1");
    assert_eq!(stored["observedAtMs"], 5);
    assert_eq!(stored["initiator"]["kind"], "gateway");
    assert_eq!(stored["onBehalfOf"]["principalId"], "owner");
    assert!(!path.to_string_lossy().contains(".."));
}

#[tokio::test]
async fn spec_devrun_010_a_reminder_to_show_a_file_is_told_once_without_the_file() {
    let root = tempfile::tempdir().unwrap();
    let audit = DurableNamedFileNudgeAudit::new(root.path().join("nudges")).unwrap();
    let mut decided = record(NamedFileNudgeDecision::Queued, 5);
    decided.settled_execution = "turn-1".into();
    let told = nessa_telemetry::testing::told_lines_in(async {
        audit.record(decided.clone()).await.unwrap();
        audit.record(decided).await.unwrap();
    })
    .await;
    assert_eq!(
        told,
        ["conversation.file_reminder_decided outcome=queued conversation=00000000-0000-4000-8000-000000000001 turn=turn-1"]
    );
}
