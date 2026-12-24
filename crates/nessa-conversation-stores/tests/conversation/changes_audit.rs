use super::*;
use nessa_conversation_core::ConversationId;

struct ClockAt(u64);
impl Clock for ClockAt {
    fn unix_milliseconds(&self) -> u64 {
        self.0
    }
}

fn record() -> ChangesAuditRecord {
    ChangesAuditRecord {
        conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        action: "changes.guide_write",
        organization: "org".into(),
        principal: "owner".into(),
        surface: "desktop".into(),
        action_id: "action-1".into(),
        allowed: true,
        policies: vec!["owner.changes".into()],
        reason: None,
    }
}

#[tokio::test]
async fn a_changes_decision_keeps_its_caller_and_policies_and_is_immutable() {
    let root = tempfile::tempdir().unwrap();
    let audit = DurableChangesAudit::new(root.path().join("audit"), Arc::new(ClockAt(7))).unwrap();
    audit.record(record()).await.unwrap();
    audit.record(record()).await.unwrap();
    let files: Vec<_> = std::fs::read_dir(root.path().join("audit"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
    assert_eq!(value["action"], "changes.guide_write");
    assert_eq!(value["initiator"]["principalId"], "owner");
    assert_eq!(value["initiator"]["actionId"], "action-1");
    assert_eq!(value["decision"]["policies"], json!(["owner.changes"]));
    let mut changed = record();
    changed.allowed = false;
    assert!(matches!(
        audit.record(changed).await,
        Err(ConversationError::Audit)
    ));
    let mut another = record();
    another.action_id = "action-2".into();
    audit.record(another).await.unwrap();
}

#[tokio::test]
async fn two_surfaces_reusing_an_action_id_each_keep_their_own_decision() {
    let root = tempfile::tempdir().unwrap();
    let audit = DurableChangesAudit::new(root.path().join("audit"), Arc::new(ClockAt(7))).unwrap();
    audit.record(record()).await.unwrap();
    let mut browser = record();
    browser.surface = "browser-window".into();
    audit.record(browser).await.unwrap();
    assert_eq!(
        std::fs::read_dir(root.path().join("audit"))
            .unwrap()
            .count(),
        2
    );
}

#[tokio::test]
async fn spec_devrun_010_a_new_guide_and_a_refusal_are_told_and_an_allowed_read_is_not() {
    let root = tempfile::tempdir().unwrap();
    let audit = DurableChangesAudit::new(root.path().join("audit"), Arc::new(ClockAt(7))).unwrap();
    let decided = |action, allowed| ChangesAuditRecord {
        action,
        allowed,
        action_id: format!("{action}-{allowed}"),
        reason: (!allowed).then(|| "not_permitted".into()),
        ..record()
    };
    let told = nessa_telemetry::testing::told_lines_in(async {
        for action in ["changes.guide_write", "changes.list"] {
            audit.record(decided(action, true)).await.unwrap();
            audit.record(decided(action, false)).await.unwrap();
            audit.record(decided(action, false)).await.unwrap();
        }
    })
    .await;
    let of = "conversation=00000000-0000-4000-8000-000000000001";
    assert_eq!(
        told,
        [
            format!("changes.guide_write_allowed {of}"),
            format!("changes.guide_write_refused {of} cause=not_permitted"),
            format!("changes.read_refused {of} cause=not_permitted"),
        ]
    );
}
