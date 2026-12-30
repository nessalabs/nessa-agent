use super::*;

#[test]
fn continuation_initiation_accepts_group_and_system_labels() {
    for label in ["owner", "group", "system"] {
        let row = ScheduledMessage {
            execution_id: "exec-1".into(),
            conversation: "conv-1".into(),
            organization_id: "org-1".into(),
            principal_id: "group:team".into(),
            surface_id: String::new(),
            action_id: String::new(),
            initiation: label.into(),
            grant_id: None,
            policy_revision: None,
            tools_checked: false,
            agent: "agent".into(),
            model: "default".into(),
            prompt: "continue".into(),
            causal_execution: String::new(),
            due_at_ms: 1000,
            delivering: false,
            retry_failures: 0,
            command_evidence: None,
        };
        assert!(
            continuation_initiation(&row).is_ok(),
            "expected {label} initiation to be accepted"
        );
    }
}
