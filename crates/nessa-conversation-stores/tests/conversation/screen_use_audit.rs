use super::*;
use crate::application::ConversationCaller;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;

struct ClockAt(u64);
impl Clock for ClockAt {
    fn unix_milliseconds(&self) -> u64 {
        self.0
    }
}

#[tokio::test]
async fn spec_onscreen_007_each_use_keeps_its_turn_and_its_outcome() {
    let root = tempfile::tempdir().unwrap();
    let audit =
        DurableScreenUseAudit::new(root.path().join("audit"), Arc::new(ClockAt(7))).unwrap();
    let requested = ScreenUseAuditRecord {
        operation_id: "op-1".into(),
        caller: ConversationCaller {
            organization_id: OrganizationId::new("org").unwrap(),
            principal_id: PrincipalId::new("owner").unwrap(),
            surface_id: "agent-tool".into(),
            action_id: "call-1".into(),
            person: None,
        },
        source: ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap(),
        execution: "execution-1".into(),
        call: "call-1".into(),
        app: "Mail".into(),
        action: "type",
        letters: 12,
        click: None,
        outcome: ScreenUseOutcome::Requested,
    };
    let refused = ScreenUseAuditRecord {
        outcome: ScreenUseOutcome::Refused {
            code: "changed".into(),
        },
        ..requested.clone()
    };
    audit.record(requested).await.unwrap();
    audit.record(refused).await.unwrap();
    let mut files: Vec<_> = std::fs::read_dir(root.path().join("audit"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    files.sort();
    assert_eq!(files.len(), 2);
    let kept: Value = serde_json::from_str(&std::fs::read_to_string(&files[0]).unwrap()).unwrap();
    assert_eq!(
        (&kept["outcome"], &kept["code"]),
        (&json!("refused"), &json!("changed"))
    );
    assert_eq!(
        (&kept["app"], &kept["letters"]),
        (&json!("Mail"), &json!(12))
    );
    assert_eq!(kept["via"]["executionId"], "execution-1");
    assert_eq!(kept["initiator"]["principalId"], "owner");
    assert_eq!(kept["click"], Value::Null);
}

#[test]
fn spec_onscreen_030_a_click_keeps_its_reason_and_who_decided() {
    use nessa_workspace_windows::{ClickFound, ClickKind};
    let mut click = ScreenClickRecord {
        name: "Send".into(),
        reason: "You asked me to send it.".into(),
        kind: ClickKind::Unsure,
        found: None,
    };
    let asked = json!({
        "name": "Send",
        "reason": "You asked me to send it.",
        "kind": "unsure",
        "found": null,
    });
    assert_eq!(clicked(&click), asked);
    click.found = Some(ClickFound {
        name: "Send now".into(),
        kind: ClickKind::Changes,
        by: Some(ClickBy::Person),
    });
    let found = json!({"name": "Send now", "kind": "changes", "by": "person"});
    assert_eq!(clicked(&click)["found"], found);
}
