use super::*;
use nessa_conversation_core::ConversationId;

struct ClockAt(u64);
impl Clock for ClockAt {
    fn unix_milliseconds(&self) -> u64 {
        self.0
    }
}
fn record() -> AgentToolAuditRecord {
    AgentToolAuditRecord {
        source: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        target: Some(ConversationId::new("00000000-0000-4000-8000-000000000002").unwrap()),
        execution: "source-execution".into(),
        lease: "source-lease".into(),
        call: "call".into(),
        request: "request".into(),
        command: "scoped-command".into(),
        tool: "send_message".into(),
        principal: "owner".into(),
        surface: "panel".into(),
        owner_initiated: true,
        allowed: true,
        policies: vec!["owner.agent_tools".into()],
        reason: None,
    }
}
#[tokio::test]
async fn agent_tool_decisions_preserve_source_target_actor_and_are_immutable() {
    let root = tempfile::tempdir().unwrap();
    let audit =
        DurableAgentToolAudit::new(root.path().join("audit"), Arc::new(ClockAt(42))).unwrap();
    audit.record(record()).await.unwrap();
    audit.record(record()).await.unwrap();
    let files: Vec<_> = std::fs::read_dir(root.path().join("audit"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    let value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
    assert_eq!(value["source"]["executionId"], "source-execution");
    assert_eq!(value["source"]["leaseId"], "source-lease");
    assert_eq!(value["target"], "00000000-0000-4000-8000-000000000002");
    assert_eq!(value["initiator"]["principalId"], "owner");
    assert_eq!(value["requestId"], "request");
    assert_eq!(value["commandId"], "scoped-command");
    assert_eq!(value["decision"]["policies"], json!(["owner.agent_tools"]));
    let mut changed = record();
    changed.allowed = false;
    assert!(matches!(
        audit.record(changed).await,
        Err(ConversationError::Audit)
    ));
    let mut changed_request = record();
    changed_request.request = "another-logical-request".into();
    assert!(matches!(
        audit.record(changed_request).await,
        Err(ConversationError::Audit)
    ));
    let mut changed_command = record();
    changed_command.command = "another-scoped-command".into();
    assert!(matches!(
        audit.record(changed_command).await,
        Err(ConversationError::Audit)
    ));
}
#[tokio::test]
async fn an_unwritable_agent_tool_audit_returns_a_visible_failure() {
    let root = tempfile::tempdir().unwrap();
    let destination = root.path().join("audit");
    let audit = DurableAgentToolAudit::new(destination.clone(), Arc::new(ClockAt(42))).unwrap();
    std::fs::remove_dir(&destination).unwrap();
    std::fs::write(destination, b"not a directory").unwrap();
    assert!(matches!(
        audit.record(record()).await,
        Err(ConversationError::Audit)
    ));
}

#[tokio::test]
async fn spec_devrun_010_a_nessa_tool_is_told_once_as_allowed_or_refused_and_why() {
    let root = tempfile::tempdir().unwrap();
    let audit =
        DurableAgentToolAudit::new(root.path().join("audit"), Arc::new(ClockAt(42))).unwrap();
    let told = nessa_telemetry::testing::told_lines_in(async {
        audit.record(record()).await.unwrap();
        audit.record(record()).await.unwrap();
        let mut contradicting = record();
        contradicting.allowed = false;
        audit.record(contradicting.clone()).await.unwrap_err();
        contradicting.call = "another".into();
        contradicting.target = None;
        contradicting.reason = Some("not_permitted".into());
        audit.record(contradicting).await.unwrap();
    })
    .await;
    let of =
        "conversation=00000000-0000-4000-8000-000000000001 turn=source-execution tool=send_message";
    assert_eq!(
        told,
        [
            format!("agent_tool.allowed {of} target=00000000-0000-4000-8000-000000000002"),
            format!("agent_tool.refused {of} cause=not_permitted"),
        ]
    );
}
