use super::*;
use nessa_conversation_core::ConversationId;

struct ClockAt(u64);
impl Clock for ClockAt {
    fn unix_milliseconds(&self) -> u64 {
        self.0
    }
}

#[tokio::test]
async fn connector_use_decisions_keep_turn_connector_and_answer() {
    let root = tempfile::tempdir().unwrap();
    let audit =
        DurableConnectorUseAudit::new(root.path().join("audit"), Arc::new(ClockAt(7))).unwrap();
    audit
        .record(ConnectorUseAuditRecord {
            conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
            organization: "org".into(),
            connector: "cn_abcdefghij".into(),
            host: None,
            method: "tools/call".into(),
            execution: Some("execution".into()),
            principal: Some("member".into()),
            owner_initiated: false,
            allowed: false,
            undecided: false,
            policies: vec!["team_chat.no_person_connector".into()],
            reason: Some("forbidden".into()),
        })
        .await
        .unwrap();
    let files: Vec<_> = std::fs::read_dir(root.path().join("audit"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    let stored: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&files[0]).unwrap()).unwrap();
    assert_eq!(stored["connectorId"], "cn_abcdefghij");
    assert_eq!(stored["method"], "tools/call");
    assert_eq!(stored["executionId"], "execution");
    assert_eq!(stored["initiator"]["principalId"], "member");
    assert_eq!(stored["decision"]["allowed"], false);
    assert_eq!(
        stored["decision"]["policies"][0],
        "team_chat.no_person_connector"
    );
    assert_eq!(stored["observedAtMs"], 7);
}

#[tokio::test]
async fn spec_devrun_010_only_a_refused_use_of_a_connector_is_told_without_its_name() {
    let root = tempfile::tempdir().unwrap();
    let audit =
        DurableConnectorUseAudit::new(root.path().join("audit"), Arc::new(ClockAt(9))).unwrap();
    let used = |allowed, undecided| ConnectorUseAuditRecord {
        conversation: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        organization: "organization".into(),
        connector: "payroll".into(),
        host: Some("payroll.example".into()),
        method: "tools/call".into(),
        execution: Some("turn-1".into()),
        principal: Some("owner".into()),
        owner_initiated: true,
        allowed,
        undecided,
        policies: Vec::new(),
        reason: Some("Payroll is closed".into()),
    };
    let told = nessa_telemetry::testing::told_lines_in(async {
        audit.record(used(true, false)).await.unwrap();
        audit.record(used(false, false)).await.unwrap();
        audit.record(used(false, true)).await.unwrap();
    })
    .await;
    let of = "conversation=00000000-0000-4000-8000-000000000001 turn=turn-1";
    assert_eq!(
        told,
        [
            format!("connector.use_refused {of}"),
            format!("connector.use_not_decided {of}"),
        ]
    );
}
