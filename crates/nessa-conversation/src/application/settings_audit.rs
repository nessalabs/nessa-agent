//! Evidence of a person's change to a gateway-wide setting made from
//! Settings: no longer always allowing an app, turning a channel's
//! coordinator on or off, and how agents talk.
//!
//! Each change is recorded twice under one operation id: `Requested`,
//! before anything changes (a failure refuses the change), and then what came
//! of it. A change applied whose outcome cannot be recorded answers a failure,
//! so no success goes unrecorded. A change that failed answers its own cause;
//! the outcome record's failure is only logged then, so neither cause is lost.
use super::{ConversationCaller, ConversationFuture};
use crate::domain::{
    ChannelDefaults, ChannelId, ChannelPath, ChannelTwin, ReplyStyle, StepPick, StepPicks,
    StyleRole,
};
use nessa_conversation_core::{step_agents::Step, ConversationId};

/// What the person asked to change, with what it was before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsChange {
    /// Stop always allowing `server`'s app ("Always allow this app").
    AppUntrust {
        server: String,
    },
    /// `channel`'s coordinator turned on or off, from `before` to `after`;
    /// `coordinator` is its main conversation, kept either way.
    ChannelCoordinator {
        channel: ChannelId,
        before: bool,
        after: bool,
        coordinator: ConversationId,
    },
    /// How `role`'s agents talk, at the Nessa level (`channel` `None`) or in
    /// one channel, from `before` to `requested`; `None` inherits.
    ReplyStyle {
        channel: Option<ChannelId>,
        role: StyleRole,
        before: Option<ReplyStyle>,
        requested: Option<ReplyStyle>,
    },
    /// Who does `steps` of `channel`'s work, from the picks `before` to
    /// `requested`; `None` takes their picks back.
    StepAgents {
        channel: ChannelId,
        steps: Vec<Step>,
        before: StepPicks,
        requested: Option<StepPick>,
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

/// One step of a settings change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsOutcome {
    /// Asked; recorded before anything changes.
    Requested,
    /// Applied. `changed` is false when there was nothing to change (an app
    /// not always allowed). `coordinator` is a channel's main conversation
    /// afterwards.
    Applied {
        changed: bool,
        coordinator: Option<ConversationId>,
    },
    /// Nothing changed: the store refused it or could not be written.
    Failed,
}

/// One record: who asked, under which request, for what, and what came of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsAuditRecord {
    /// The gateway's own id for this change, shared by its records: the
    /// caller's request id may come again.
    pub operation_id: String,
    pub caller: ConversationCaller,
    pub change: SettingsChange,
    pub outcome: SettingsOutcome,
}

/// Commits each record before the step it records is reported.
pub trait SettingsAudit: Send + Sync {
    fn record(&self, record: SettingsAuditRecord) -> ConversationFuture<'_, ()>;
}
