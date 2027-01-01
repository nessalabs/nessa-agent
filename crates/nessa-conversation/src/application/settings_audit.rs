use super::{ConversationCaller, ConversationFuture};
use crate::domain::{
    ChannelDefaults, ChannelId, ChannelPath, ChannelTwin, ProjectTool, ReplyStyle, StepPick,
    StepPicks, StyleRole, ToolWay, ToolWays,
};
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_conversation_core::{step_agents::Step, ConversationId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsChange {
    AppUntrust {
        server: String,
    },
    OwnBranches {
        channel: ChannelId,
        before: bool,
        after: bool,
    },
    ChannelCoordinator {
        channel: ChannelId,
        before: bool,
        after: bool,
        coordinator: ConversationId,
    },
    ReplyStyle {
        channel: Option<ChannelId>,
        role: StyleRole,
        before: Option<ReplyStyle>,
        requested: Option<ReplyStyle>,
    },
    StepAgents {
        channel: ChannelId,
        steps: Vec<Step>,
        before: Box<StepPicks>,
        requested: Option<StepPick>,
    },
    ToolWay {
        channel: Option<ChannelId>,
        tool: ProjectTool,
        before: Option<ToolWay>,
        requested: Option<ToolWay>,
    },
    ToolSuggestions {
        before: bool,
        after: bool,
    },
    ToolSuggestionAnswer {
        channel: ChannelId,
        view: ViewId,
        before: ToolWays,
        added: Vec<ProjectTool>,
    },
    ChannelDefaults {
        channel: ChannelId,
        before: ChannelDefaults,
        after: ChannelDefaults,
    },
    ChannelMade {
        channel: ChannelId,
        name: String,
        folder: ChannelPath,
    },
    ChannelFolderCopied {
        channel: ChannelId,
    },
    ChannelHome {
        channel: ChannelId,
        before: HomeAt,
        after: HomeAt,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomeAt {
    pub version: u64,
    pub home: Option<ChannelTwin>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsOutcome {
    Requested,
    Applied {
        changed: bool,
        coordinator: Option<ConversationId>,
    },
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsAuditRecord {
    pub operation_id: String,
    pub caller: ConversationCaller,
    pub change: SettingsChange,
    pub outcome: SettingsOutcome,
}

pub trait SettingsAudit: Send + Sync {
    fn record(&self, record: SettingsAuditRecord) -> ConversationFuture<'_, ()>;
}
