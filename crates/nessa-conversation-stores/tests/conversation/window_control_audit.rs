use super::*;
use crate::application::ConversationCaller;
use nessa_auth_ports::{domain::OrganizationId, domain::PrincipalId};
use nessa_conversation_core::ConversationId;

struct ClockAt(u64);
impl Clock for ClockAt {
    fn unix_milliseconds(&self) -> u64 {
        self.0
    }
}

fn record(outcome: WindowControlOutcome) -> WindowControlAuditRecord {
    WindowControlAuditRecord {
        operation_id: "op-1".into(),
        caller: ConversationCaller {
            organization_id: OrganizationId::new("org").unwrap(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "agent-tool".into(),
            action_id: "call-1".into(),
            person: None,
        },
        via: WindowControlVia::Agent {
            source: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
            execution: "execution-1".into(),
            call: "call-1".into(),
        },
        window_id: Some("00000000-0000-4000-8000-0000000000aa".into()),
        action: WindowAction::Close(
            ConversationId::new("00000000-0000-4000-8000-000000000002").unwrap(),
        ),
        policies: vec!["owner.workspace_control".into()],
        outcome,
    }
}

#[tokio::test]
async fn each_change_keeps_its_request_and_its_outcome_once() {
    let root = tempfile::tempdir().unwrap();
    let audit =
        DurableWindowControlAudit::new(root.path().join("audit"), Arc::new(ClockAt(7))).unwrap();
    audit
        .record(record(WindowControlOutcome::Requested))
        .await
        .unwrap();
    audit
        .record(record(WindowControlOutcome::Applied { revision: 4 }))
        .await
        .unwrap();
    audit
        .record(record(WindowControlOutcome::Requested))
        .await
        .unwrap();
    let mut files: Vec<_> = std::fs::read_dir(root.path().join("audit"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    files.sort();
    assert_eq!(files.len(), 2);
    let outcome: Value =
        serde_json::from_str(&std::fs::read_to_string(&files[0]).unwrap()).unwrap();
    assert_eq!(outcome["phase"], "outcome");
    assert_eq!(outcome["severity"], "destructive");
    assert_eq!(outcome["action"]["kind"], "close_pane");
    assert_eq!(outcome["outcome"]["revision"], 4);
    assert_eq!(outcome["via"]["kind"], "agent_tool");
}

#[tokio::test]
async fn spec_appright_014_a_plugins_change_keeps_the_plugin_and_its_person() {
    let root = tempfile::tempdir().unwrap();
    let audit =
        DurableWindowControlAudit::new(root.path().join("audit"), Arc::new(ClockAt(7))).unwrap();
    let mut change = record(WindowControlOutcome::Applied { revision: 4 });
    change.caller.principal_id = PrincipalId::new("app:notes").unwrap();
    change.via = WindowControlVia::App {
        acts_for: PrincipalId::new("owner").unwrap(),
    };
    audit.record(change).await.unwrap();
    let file = std::fs::read_dir(root.path().join("audit"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(file.path()).unwrap()).unwrap();
    assert_eq!(kept["initiator"]["principalId"], "app:notes");
    assert_eq!(kept["via"], json!({ "kind": "app", "actsFor": "owner" }));
}

#[tokio::test]
async fn spec_devrun_010_a_change_of_a_window_tells_who_asked_and_what_came_of_it() {
    let root = tempfile::tempdir().unwrap();
    let audit =
        DurableWindowControlAudit::new(root.path().join("audit"), Arc::new(ClockAt(7))).unwrap();
    let refused = WindowControlOutcome::Refused {
        code: "window_busy".into(),
    };
    let unconfirmed = WindowControlOutcome::Unconfirmed {
        code: "window_silent".into(),
    };
    let told = nessa_telemetry::testing::told_lines_in(async {
        audit
            .record(record(WindowControlOutcome::Requested))
            .await
            .unwrap();
        for (id, outcome, via) in [
            ("op-1", WindowControlOutcome::Applied { revision: 4 }, None),
            ("op-1", WindowControlOutcome::Applied { revision: 4 }, None),
            (
                "op-2",
                WindowControlOutcome::Unchanged { revision: 4 },
                Some(WindowControlVia::Session),
            ),
            (
                "op-3",
                refused,
                Some(WindowControlVia::App {
                    acts_for: PrincipalId::new("owner").unwrap(),
                }),
            ),
            ("op-4", unconfirmed, None),
        ] {
            let mut change = record(outcome);
            change.operation_id = id.into();
            change.via = via.unwrap_or(change.via);
            audit.record(change).await.unwrap();
        }
    })
    .await;
    let by = "act=close_pane by";
    let agent = "agent conversation=00000000-0000-4000-8000-000000000001 turn=execution-1";
    assert_eq!(
        told,
        [
            format!("window.change_requested {by}={agent}"),
            format!("window.changed {by}={agent}"),
            format!("window.unchanged {by}=session"),
            format!("window.change_refused {by}=app failure=window_busy"),
            format!("window.change_unconfirmed {by}={agent} failure=window_silent"),
        ]
    );
}
