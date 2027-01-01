use super::*;
use crate::application::ConversationCaller;
use crate::domain::{ChannelId, ToolWays};
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;

struct At(u64);
impl Clock for At {
    fn unix_milliseconds(&self) -> u64 {
        self.0
    }
}

fn caller() -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("person").unwrap(),
        surface_id: "desktop".into(),
        action_id: "request-1".into(),
        person: None,
    }
}

fn read(directory: &std::path::Path, id: &str) -> Value {
    serde_json::from_slice(&std::fs::read(directory.join(format!("{id}.json"))).unwrap()).unwrap()
}

#[tokio::test]
async fn a_coordinator_switch_keeps_both_states_its_main_chat_and_who_asked() {
    let directory = tempfile::tempdir().unwrap();
    let audit =
        DurableSettingsAudit::new(directory.path().join("settings"), Arc::new(At(7))).unwrap();
    let old = ConversationId::new("00000000-0000-4000-8000-000000000001").unwrap();
    let change = SettingsChange::ChannelCoordinator {
        channel: ChannelId::from_random([1; 10]),
        before: true,
        after: false,
        coordinator: old.clone(),
    };
    for outcome in [
        SettingsOutcome::Requested,
        SettingsOutcome::Applied {
            changed: true,
            coordinator: Some(old.clone()),
        },
    ] {
        let record = SettingsAuditRecord {
            operation_id: "op-1".into(),
            caller: caller(),
            change: change.clone(),
            outcome,
        };
        audit.record(record.clone()).await.unwrap();
        audit.record(record).await.unwrap();
    }
    let asked = read(
        &directory.path().join("settings"),
        "settings-op-1-requested",
    );
    assert_eq!(asked["kind"], "channel_coordinator");
    assert_eq!(asked["transition"]["before"]["on"], true);
    assert_eq!(asked["transition"]["requested"]["on"], false);
    assert_eq!(
        asked["target"]["coordinatorConversationId"],
        old.to_string()
    );
    assert_eq!(asked["initiator"]["principalId"], "person");
    assert_eq!(asked["correlationId"], "request-1");
    let done = read(&directory.path().join("settings"), "settings-op-1-outcome");
    assert_eq!(done["outcome"]["outcome"], "applied");
    assert_eq!(
        done["outcome"]["coordinatorConversationId"],
        old.to_string()
    );
    assert_eq!(done["observedAtMs"], 7);
}

#[tokio::test]
async fn an_app_revoke_names_its_server_and_a_contradicting_rewrite_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let directory = directory.path().join("settings");
    let audit = DurableSettingsAudit::new(directory.clone(), Arc::new(At(1))).unwrap();
    let record = |server: &str| SettingsAuditRecord {
        operation_id: "op-2".into(),
        caller: caller(),
        change: SettingsChange::AppUntrust {
            server: server.into(),
        },
        outcome: SettingsOutcome::Failed,
    };
    audit.record(record("charts")).await.unwrap();
    let kept = read(&directory, "settings-op-2-outcome");
    assert_eq!(kept["kind"], "app_untrust");
    assert_eq!(kept["target"]["server"], "charts");
    assert_eq!(kept["outcome"]["outcome"], "failed");
    assert!(audit.record(record("huddle")).await.is_err());
}

#[tokio::test]
async fn spec_whodoes_004_recorded() {
    use crate::domain::StepPicks;
    use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
    use nessa_conversation_core::step_agents::Step;
    use nessa_session_view::domain::ConversationModelId;
    use nessa_types::agents::AgentId;
    let directory = tempfile::tempdir().unwrap();
    let directory = directory.path().join("settings");
    let audit = DurableSettingsAudit::new(directory.clone(), Arc::new(At(1))).unwrap();
    let pick = |effort: Option<&str>| StepPick {
        agent: AgentId::CODEX,
        model: ConversationModelId::new("gpt-6.1-sol").unwrap(),
        effort: effort.map(|level| EffortLevel::new(level.to_owned()).unwrap()),
    };
    let channel = ChannelId::from_random([1; 10]);
    audit
        .record(SettingsAuditRecord {
            operation_id: "op-4".into(),
            caller: caller(),
            change: SettingsChange::StepAgents {
                channel: channel.clone(),
                steps: vec![Step::Work, Step::Docs],
                before: Box::new(StepPicks::default().with(&[Step::Work], Some(&pick(None)))),
                requested: Some(pick(Some("high"))),
            },
            outcome: SettingsOutcome::Requested,
        })
        .await
        .unwrap();
    let kept = read(&directory, "settings-op-4-requested");
    assert_eq!(kept["kind"], "step_agents");
    assert_eq!(
        kept["target"],
        json!({ "channelId": channel.as_str(), "steps": ["work", "docs"] })
    );
    let shown =
        |effort: Value| json!({ "agent": "codex", "model": "gpt-6.1-sol", "effort": effort });
    assert_eq!(
        kept["transition"],
        json!({
            "before": { "work": shown(Value::Null), "docs": null },
            "requested": shown(json!("high")),
        })
    );
}

#[tokio::test]
async fn spec_projtools_002_what_became_of_the_tools_is_told() {
    let directory = tempfile::tempdir().unwrap();
    let directory = directory.path().join("settings");
    let audit = DurableSettingsAudit::new(directory.clone(), Arc::new(At(1))).unwrap();
    let channel = ChannelId::from_random([1; 10]);
    let view = ViewId::from_bytes([7; 16]);
    let (services, keys) = (ProjectTool::Services, ProjectTool::Keys);
    let changes = [
        (
            SettingsChange::ToolWay {
                channel: Some(channel.clone()),
                tool: services,
                before: None,
                requested: Some(ToolWay::Off),
            },
            json!({
                "kind": "tool_way",
                "target": { "channelId": channel.as_str(), "tool": "services" },
                "transition": { "before": null, "requested": "off" },
            }),
        ),
        (
            SettingsChange::ToolSuggestions {
                before: true,
                after: false,
            },
            json!({
                "kind": "tool_suggestions",
                "target": null,
                "transition": { "before": { "on": true }, "requested": { "on": false } },
            }),
        ),
        (
            SettingsChange::ToolSuggestionAnswer {
                channel: channel.clone(),
                view,
                before: ToolWays::default().with(keys, Some(ToolWay::Helps)),
                added: vec![services, keys],
            },
            json!({
                "kind": "tool_suggestion_answer",
                "target": { "channelId": channel.as_str(), "viewId": view.to_string() },
                "transition": {
                    "before": { "services": null, "keys": "helps" },
                    "requested": { "always": ["services", "keys"] },
                },
            }),
        ),
    ];
    for (number, (change, told)) in changes.into_iter().enumerate() {
        let record = SettingsAuditRecord {
            operation_id: format!("tools-{number}"),
            caller: caller(),
            change,
            outcome: SettingsOutcome::Requested,
        };
        audit.record(record).await.unwrap();
        let kept = read(&directory, &format!("settings-tools-{number}-requested"));
        for part in ["kind", "target", "transition"] {
            assert_eq!(kept[part], told[part], "{part}");
        }
    }
}

#[tokio::test]
async fn spec_devrun_010_a_setting_is_told_without_what_a_person_typed() {
    let directory = tempfile::tempdir().unwrap();
    let audit =
        DurableSettingsAudit::new(directory.path().join("settings"), Arc::new(At(7))).unwrap();
    let applied = |changed| SettingsOutcome::Applied {
        changed,
        coordinator: None,
    };
    let untrust = SettingsChange::AppUntrust {
        server: "their-own-server".into(),
    };
    let made = SettingsChange::ChannelMade {
        channel: ChannelId::from_random([1; 10]),
        name: "Secret plan".into(),
        folder: crate::domain::ChannelPath::new(
            crate::conversation_test_support::absolute("/home/person/secret").into(),
        )
        .unwrap(),
    };
    let steps = [
        ("op-1", untrust.clone(), SettingsOutcome::Requested),
        ("op-1", untrust, applied(false)),
        ("op-2", made.clone(), SettingsOutcome::Requested),
        ("op-2", made.clone(), applied(true)),
        ("op-3", made, SettingsOutcome::Failed),
    ];

    let told = nessa_telemetry::testing::told_lines_in(async {
        for (operation, change, outcome) in steps {
            let record = SettingsAuditRecord {
                operation_id: operation.into(),
                caller: caller(),
                change,
                outcome,
            };
            audit.record(record.clone()).await.unwrap();
            audit.record(record).await.unwrap();
        }
    })
    .await;

    let channel = ChannelId::from_random([1; 10]);
    let made = format!("setting=channel_made channel={}", channel.as_str());
    assert_eq!(
        told,
        [
            "settings.change_requested setting=app_untrust request=op-1".to_owned(),
            "settings.unchanged setting=app_untrust request=op-1".to_owned(),
            format!("settings.change_requested {made} request=op-2"),
            format!("settings.changed {made} request=op-2"),
            format!("settings.change_failed {made} request=op-3"),
        ]
    );
}
