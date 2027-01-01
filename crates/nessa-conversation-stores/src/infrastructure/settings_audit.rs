use super::mode_audit::write_telling;
use crate::application::{
    ConversationError, ConversationFuture, HomeAt, SettingsAudit, SettingsAuditRecord,
    SettingsChange, SettingsOutcome,
};
use crate::domain::{ProjectTool, ReplyStyle, StepPick, ToolWay};
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::create_directory;
use nessa_telemetry::Fact;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};

pub struct DurableSettingsAudit {
    directory: PathBuf,
    clock: Arc<dyn Clock>,
}

impl DurableSettingsAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Result<Self, ConversationError> {
        create_directory(&directory).map_err(|_| ConversationError::Audit)?;
        Ok(Self { directory, clock })
    }
}

fn style(choice: Option<&ReplyStyle>) -> Value {
    match choice {
        None => Value::Null,
        Some(ReplyStyle::Plain) => json!({ "style": "plain" }),
        Some(ReplyStyle::Off) => json!({ "style": "off" }),
        Some(ReplyStyle::Custom(text)) => json!({ "style": "custom", "text": text.as_str() }),
    }
}

fn pick(pick: Option<&StepPick>) -> Value {
    pick.map_or(Value::Null, |pick| {
        json!({
            "agent": pick.agent.name(),
            "model": pick.model.as_str(),
            "effort": pick.effort.as_ref().map(|level| level.as_str()),
        })
    })
}

fn home(at: &HomeAt) -> Value {
    json!({
        "version": at.version,
        "homeBox": at.home.as_ref().map(|twin| twin.box_id().as_str()),
        "twinChannelId": at.home.as_ref().map(|twin| twin.channel().as_str()),
    })
}

pub fn stored(record: &SettingsAuditRecord) -> Value {
    let (kind, target, transition) = match &record.change {
        SettingsChange::AppUntrust { server } => (
            "app_untrust",
            json!({ "server": server }),
            json!({ "before": "always_allowed", "requested": "ask" }),
        ),
        SettingsChange::OwnBranches {
            channel,
            before,
            after,
        } => (
            "own_branches",
            json!({ "channelId": channel.as_str() }),
            json!({ "before": { "on": before }, "requested": { "on": after } }),
        ),
        SettingsChange::ChannelCoordinator {
            channel,
            before,
            after,
            coordinator,
        } => (
            "channel_coordinator",
            json!({
                "channelId": channel.as_str(),
                "coordinatorConversationId": coordinator.to_string(),
            }),
            json!({ "before": { "on": before }, "requested": { "on": after } }),
        ),
        SettingsChange::ChannelDefaults {
            channel,
            before,
            after,
        } => (
            "channel_defaults",
            json!({ "channelId": channel.as_str() }),
            json!({
                "before": { "agent": before.agent.name(), "model": before.model.as_str() },
                "requested": { "agent": after.agent.name(), "model": after.model.as_str() },
            }),
        ),
        SettingsChange::StepAgents {
            channel,
            steps,
            before,
            requested,
        } => (
            "step_agents",
            json!({
                "channelId": channel.as_str(),
                "steps": steps.iter().map(|step| step.as_str()).collect::<Vec<_>>(),
            }),
            json!({
                "before": steps
                    .iter()
                    .map(|step| (step.as_str().to_owned(), pick(before.get(*step))))
                    .collect::<serde_json::Map<_, _>>(),
                "requested": pick(requested.as_ref()),
            }),
        ),
        SettingsChange::ToolWay {
            channel,
            tool,
            before,
            requested,
        } => (
            "tool_way",
            json!({
                "channelId": channel.as_ref().map(|channel| channel.as_str()),
                "tool": tool.as_str(),
            }),
            json!({
                "before": before.map(ToolWay::as_str),
                "requested": requested.map(ToolWay::as_str),
            }),
        ),
        SettingsChange::ToolSuggestions { before, after } => (
            "tool_suggestions",
            Value::Null,
            json!({ "before": { "on": before }, "requested": { "on": after } }),
        ),
        SettingsChange::ToolSuggestionAnswer {
            channel,
            view,
            before,
            added,
        } => {
            let now = |tool: &ProjectTool| before.get(*tool).map(ToolWay::as_str);
            (
                "tool_suggestion_answer",
                json!({ "channelId": channel.as_str(), "viewId": view.to_string() }),
                json!({
                    "before": added
                        .iter()
                        .map(|tool| (tool.as_str().to_owned(), json!(now(tool))))
                        .collect::<serde_json::Map<_, _>>(),
                    "requested": { "always": added.iter().map(|tool| tool.as_str()).collect::<Vec<_>>() },
                }),
            )
        }
        SettingsChange::ReplyStyle {
            channel,
            role,
            before,
            requested,
        } => (
            "reply_style",
            json!({
                "channelId": channel.as_ref().map(|channel| channel.as_str()),
                "role": role.as_str(),
            }),
            json!({ "before": style(before.as_ref()), "requested": style(requested.as_ref()) }),
        ),
        SettingsChange::ChannelMade {
            channel,
            name,
            folder,
        } => (
            "channel_made",
            json!({ "channelId": channel.as_str() }),
            json!({ "before": null, "requested": { "name": name, "folder": folder.as_path() } }),
        ),
        SettingsChange::ChannelFolderCopied { channel } => (
            "channel_folder_copied",
            json!({ "channelId": channel.as_str() }),
            Value::Null,
        ),
        SettingsChange::ChannelHome {
            channel,
            before,
            after,
        } => (
            "channel_home",
            json!({ "channelId": channel.as_str() }),
            json!({ "before": home(before), "requested": home(after) }),
        ),
    };
    let (step, outcome) = match &record.outcome {
        SettingsOutcome::Requested => ("requested", Value::Null),
        SettingsOutcome::Applied {
            changed,
            coordinator,
        } => (
            "outcome",
            json!({
                "outcome": "applied",
                "changed": changed,
                "coordinatorConversationId": coordinator.as_ref().map(ToString::to_string),
            }),
        ),
        SettingsOutcome::Failed => ("outcome", json!({ "outcome": "failed" })),
    };
    json!({
        "kind": kind,
        "operationId": record.operation_id,
        "phase": step,
        "target": target,
        "transition": transition,
        "outcome": outcome,
        "cause": "caller_requested",
        "initiator": {
            "kind": "caller",
            "organizationId": record.caller.organization_id.as_str(),
            "principalId": record.caller.principal_id.as_str(),
            "surfaceId": record.caller.surface_id,
        },
        "correlationId": record.caller.action_id,
    })
}

fn fact(record: &SettingsAuditRecord) -> Fact {
    let name = match record.outcome {
        SettingsOutcome::Requested => "settings.change_requested",
        SettingsOutcome::Applied { changed: true, .. } => "settings.changed",
        SettingsOutcome::Applied { changed: false, .. } => "settings.unchanged",
        SettingsOutcome::Failed => "settings.change_failed",
    };
    let (setting, channel) = match &record.change {
        SettingsChange::AppUntrust { .. } => ("app_untrust", None),
        SettingsChange::OwnBranches { channel, .. } => ("own_branches", Some(channel)),
        SettingsChange::ChannelCoordinator { channel, .. } => {
            ("channel_coordinator", Some(channel))
        }
        SettingsChange::ChannelDefaults { channel, .. } => ("channel_defaults", Some(channel)),
        SettingsChange::StepAgents { channel, .. } => ("step_agents", Some(channel)),
        SettingsChange::ReplyStyle { channel, .. } => ("reply_style", channel.as_ref()),
        SettingsChange::ToolWay { channel, .. } => ("tool_way", channel.as_ref()),
        SettingsChange::ToolSuggestions { .. } => ("tool_suggestions", None),
        SettingsChange::ToolSuggestionAnswer { channel, .. } => {
            ("tool_suggestion_answer", Some(channel))
        }
        SettingsChange::ChannelMade { channel, .. } => ("channel_made", Some(channel)),
        SettingsChange::ChannelFolderCopied { channel } => ("channel_folder_copied", Some(channel)),
        SettingsChange::ChannelHome { channel, .. } => ("channel_home", Some(channel)),
    };
    Fact::new(name)
        .word("setting", setting)
        .id_some("channel", channel.map(|channel| channel.as_str()))
        .id("request", &record.operation_id)
}

impl SettingsAudit for DurableSettingsAudit {
    fn record(&self, record: SettingsAuditRecord) -> ConversationFuture<'_, ()> {
        let mut value = stored(&record);
        let step = match record.outcome {
            SettingsOutcome::Requested => "requested",
            SettingsOutcome::Applied { .. } | SettingsOutcome::Failed => "outcome",
        };
        let id = format!("settings-{}-{step}", record.operation_id);
        if let Value::Object(fields) = &mut value {
            fields.insert("recordId".into(), json!(id));
            fields.insert("observedAtMs".into(), json!(self.clock.unix_milliseconds()));
        }
        let fact = fact(&record);
        Box::pin(write_telling(self.directory.clone(), id, value, fact))
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/settings_audit.rs"]
mod tests;
