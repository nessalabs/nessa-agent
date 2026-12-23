use super::*;
use nessa_conversation_core::ConversationId;
use std::sync::atomic::{AtomicU64, Ordering};

struct TestClock(AtomicU64);
impl Clock for TestClock {
    fn unix_milliseconds(&self) -> u64 {
        self.0.fetch_add(1, Ordering::SeqCst)
    }
}

fn record(allowed: bool) -> DriveToolAuditRecord {
    DriveToolAuditRecord {
        conversation_id: ConversationId::new("00000000-0000-4000-8000-000000000826").unwrap(),
        turn: Some("turn-1".into()),
        call: "call-1".into(),
        initiator_principal_id: "driver".into(),
        initiator_surface_id: "panel".into(),
        authority: DriveAuthority::Grant {
            grant: "grant-1".into(),
            revision: 3,
        },
        tool: "run".into(),
        allowed,
        rules: vec!["grant-allows-tool".into()],
        reason: (!allowed).then(|| "refused".into()),
    }
}

fn audit(directory: &std::path::Path) -> DurableDriveToolAudit {
    DurableDriveToolAudit::new(directory.join("drive-tools"), Arc::new(TestClock(1.into())))
        .unwrap()
}

#[tokio::test]
async fn a_decision_is_written_once_and_acknowledged_again() {
    let root = tempfile::tempdir().unwrap();
    let audit = audit(root.path());
    audit.record(record(true)).await.unwrap();
    audit.record(record(true)).await.unwrap();
    let files: Vec<_> = std::fs::read_dir(root.path().join("drive-tools"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    let stored: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
    assert_eq!(stored["decision"]["outcome"], "allowed");
    assert_eq!(stored["decision"]["rules"], json!(["grant-allows-tool"]));
    assert_eq!(stored["initiator"]["grant"], "grant-1");
    assert_eq!(stored["initiator"]["policyRevision"], 3);
    assert_eq!(stored["initiator"]["principalId"], "driver");
    assert_eq!(stored["target"]["tool"], "run");
    assert_eq!(stored["target"]["call"], "call-1");
}

#[tokio::test]
async fn a_contradicting_record_for_the_same_decision_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let audit = audit(root.path());
    audit.record(record(false)).await.unwrap();
    let mut other = record(false);
    other.reason = Some("another reason".into());
    assert!(matches!(
        audit.record(other).await,
        Err(ConversationError::Audit)
    ));
}

#[tokio::test]
async fn spec_devrun_010_a_guests_tool_call_is_told_without_the_tool_or_the_guest() {
    let root = tempfile::tempdir().unwrap();
    let audit = DurableDriveToolAudit::new(
        root.path().join("audit"),
        Arc::new(TestClock(AtomicU64::new(1))),
    )
    .unwrap();
    let told = nessa_telemetry::testing::told_lines_in(async {
        audit.record(record(true)).await.unwrap();
        audit.record(record(true)).await.unwrap();
        let mut shared = record(false);
        shared.authority = DriveAuthority::Share;
        audit.record(shared).await.unwrap();
    })
    .await;
    let of = "conversation=00000000-0000-4000-8000-000000000826 turn=turn-1";
    assert_eq!(
        told,
        [
            format!("guest_tool.allowed {of} by=grant"),
            format!("guest_tool.refused {of} by=share"),
        ]
    );
}
