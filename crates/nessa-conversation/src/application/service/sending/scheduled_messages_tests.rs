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

#[test]
fn reconcile_retry_overflow_records_full_rescan_obligation() {
    use crate::application::ConversationTurnOriginAuditRecord;
    use std::future::Future;
    use std::pin::Pin;

    struct NoopAudit;
    impl crate::application::ConversationTurnOriginAudit for NoopAudit {
        fn record<'a>(
            &'a self,
            _record: ConversationTurnOriginAuditRecord,
        ) -> Pin<
            Box<dyn Future<Output = Result<(), crate::application::ConversationError>> + Send + 'a>,
        > {
            Box::pin(async { Ok(()) })
        }
    }

    let state = super::super::SendingState::new(
        Arc::new(NoopAudit),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        None,
        crate::application::CardsWiring::default(),
    );
    state.remember_reconcile_retry("conv-1", 1, 100, 2);
    state.remember_reconcile_retry("conv-2", 1, 200, 2);
    assert!(!state.take_reconcile_rescan_owed());

    state.remember_reconcile_retry("conv-3", 1, 300, 2);
    assert!(state.take_reconcile_rescan_owed());
    assert!(!state.take_reconcile_rescan_owed());
}
