use std::path::PathBuf;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_agent_ports::agent_execution::commands::CreationStage;
use nessa_agent_ports::agent_execution::permissions::PermissionCaller;
use nessa_agent_ports::agent_execution::sessions::NoteDelivery;
use nessa_artifacts::application::ChatArtifacts;
use nessa_auth_ports::domain::{OrganizationId, Owner, PrincipalId};
use nessa_changes::application::{FileAnswer, FileRequest, StoredGuide};
use nessa_changes::domain::{ChangeVersion, PullName};
use nessa_contract_sessions::shapes::ProjectIcon;
use nessa_conversation::application::{
    ChangesFailure, ChannelListing, CompanionKey, ConversationCaller, ConversationChanges,
    ConversationError, ConversationModelSelection, ConversationService, DecisionExplainOutcome,
    DecisionForCall, DecisionLogPageResult, DecisionOverview, DecisionsRead, FolderPack,
    HelperSettingsChange, ListedPermissionRule, PlacedChannel, PlacedCompanion, ProjectRulesRead,
    QuestionChoiceInput, RequestedConversation, RuleChangeOutcome, RuleChangeRequest,
    RulePrincipal, SeedChunk, SeedState, StoredHelperQueue, StoredHelperSettings, SubmissionMode,
    SubmittedMessage, VoiceRead, VoiceReadAnswer,
};
use nessa_conversation::domain::{
    Channel, ChannelId, ChannelPlace, ChannelRequest, ChannelSwitch, ChannelTwin, ProfileId,
    ProjectTool, ReplyStyle, ReplyStyleSettings, StyleRole, ToolSettings, ToolWay,
};
use nessa_product_values::shapes::{ProjectErrorCode, SessionErrorCode};
use nessa_product_values::Applied;
use nessa_projection::transcript::{SessionIdentity, TranscriptAttachmentRange, TranscriptPage};
use nessa_session_view::domain::{
    ConversationApprovalMode, ConversationId, ConversationModelId, ConversationTitle,
};
use nessa_session_view::view::{
    ConversationReorderOutcome, ConversationSandboxView, OwnerAsk, SubmissionReceipt,
};
use nessa_types::agents::AgentId;
use serde_json::Value;

use crate::answering::{Asked, Questions, Range, Reviews, Shown};
use crate::changes::{ChangesRefused, ChatChanges};
use crate::companions::{ChatCompanions, CompanionFailed};
use crate::decisions::{ChatDecisions, DecisionHelper, DecisionHistory, Explanation, LogPage};
use crate::door::{Commanded, Opened};
use crate::failed::Failed;
use crate::permission_rules::{KeptRules, RulesFailed};
use crate::project_rules::{RulesAsked, RulesOfProjects};
use crate::project_tools::{ToolChoices, ToolsFailed};
use crate::projects::{FitIcon, FolderCopies, KeptProjects, MadeProjects, NotDone};
use crate::reading::{ChatHistory, Pages};
use crate::refusals::NotRun;
use crate::reply_styles::{ReplyStyleChoices, StylesFailed};
use crate::running::{HowItRuns, WaitingTurns};
use crate::sending::{Fork, LeftNote, NewChats, Notes, Progress, SentTurn, Turns};
use crate::step_agents::{StepAgentChoices, StepsFailed};
use crate::upkeep::ChatUpkeep;
use crate::voice::application::AutoPickPause;
use crate::voice::{DecisionsUnread, WaitingDecisions};
use nessa_conversation::domain::{StepAgents, StepPick};
use nessa_conversation_core::step_agents::Step;

pub struct NoConversations;

const NOT_CONFIGURED: Failed = Failed {
    code: SessionErrorCode::NotSupported,
    applied: Applied::No,
};

#[async_trait]
impl ChatUpkeep for NoConversations {
    async fn rename(&self, _: Opened, _: ConversationTitle) -> Result<bool, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn archive(&self, _: Opened, _: bool) -> Result<bool, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn delete(&self, _: Opened, _: ChatArtifacts) -> Result<bool, Failed> {
        Err(NOT_CONFIGURED)
    }
}

#[async_trait]
impl ChatCompanions for NoConversations {
    async fn set(&self, _: Opened, _: PlacedCompanion) -> Result<bool, CompanionFailed> {
        Err(CompanionFailed::Chat(NOT_CONFIGURED))
    }

    async fn remove(
        &self,
        _: Opened,
        _: CompanionKey,
        _: Option<String>,
    ) -> Result<bool, CompanionFailed> {
        Err(CompanionFailed::Chat(NOT_CONFIGURED))
    }
}

#[async_trait]
impl ReplyStyleChoices for NoConversations {
    async fn read(
        &self,
        _: ConversationCaller,
        _: Option<ChannelId>,
    ) -> Result<ReplyStyleSettings, StylesFailed> {
        Err(StylesFailed::NotConfigured)
    }

    async fn choose(
        &self,
        _: ConversationCaller,
        _: Option<ChannelId>,
        _: StyleRole,
        _: Option<ReplyStyle>,
    ) -> Result<ReplyStyleSettings, StylesFailed> {
        Err(StylesFailed::NotConfigured)
    }
}

#[async_trait]
impl ToolChoices for NoConversations {
    async fn read(
        &self,
        _: ConversationCaller,
        _: Option<ChannelId>,
    ) -> Result<ToolSettings, ToolsFailed> {
        Err(ToolsFailed::NotConfigured)
    }

    async fn choose(
        &self,
        _: ConversationCaller,
        _: Option<ChannelId>,
        _: ProjectTool,
        _: Option<ToolWay>,
    ) -> Result<ToolSettings, ToolsFailed> {
        Err(ToolsFailed::NotConfigured)
    }

    async fn let_suggest(
        &self,
        _: ConversationCaller,
        _: bool,
    ) -> Result<ToolSettings, ToolsFailed> {
        Err(ToolsFailed::NotConfigured)
    }

    async fn answer(
        &self,
        _: ConversationCaller,
        _: ChannelId,
        _: ViewId,
        _: Vec<ProjectTool>,
    ) -> Result<ToolSettings, ToolsFailed> {
        Err(ToolsFailed::NotConfigured)
    }
}

#[async_trait]
impl StepAgentChoices for NoConversations {
    async fn read(&self, _: ConversationCaller, _: ChannelId) -> Result<StepAgents, StepsFailed> {
        Err(StepsFailed::NotConfigured)
    }

    async fn choose(
        &self,
        _: ConversationCaller,
        _: ChannelId,
        _: Vec<Step>,
        _: Option<StepPick>,
    ) -> Result<StepAgents, StepsFailed> {
        Err(StepsFailed::NotConfigured)
    }
}

impl KeptRules for NoConversations {
    fn may_remember(&self, _: RulePrincipal) -> Result<(), RulesFailed> {
        Err(RulesFailed::NotConfigured)
    }

    fn list(&self, _: RulePrincipal) -> Result<Vec<ListedPermissionRule>, RulesFailed> {
        Err(RulesFailed::NotConfigured)
    }

    fn revoke(
        &self,
        _: &str,
        _: RulePrincipal,
        _: &ConversationCaller,
    ) -> Result<bool, RulesFailed> {
        Err(RulesFailed::NotConfigured)
    }
}

#[async_trait]
impl WaitingDecisions for NoConversations {
    async fn waiting(
        &self,
        _: &ConversationCaller,
    ) -> Result<Vec<DecisionForCall>, DecisionsUnread> {
        Err(DecisionsUnread::NotConfigured)
    }

    async fn chat_of(
        &self,
        _: &ConversationCaller,
        _: &str,
    ) -> Result<ConversationId, DecisionsUnread> {
        Err(DecisionsUnread::NotConfigured)
    }

    async fn read(
        &self,
        _: &ConversationCaller,
        _: &ConversationId,
        _: &str,
        _: VoiceRead,
    ) -> Result<VoiceReadAnswer, DecisionsUnread> {
        Err(DecisionsUnread::NotConfigured)
    }
}

#[async_trait]
impl AutoPickPause for NoConversations {
    async fn began(&self, _: &OrganizationId, _: &PrincipalId) {}

    async fn ended(
        &self,
        _: &OrganizationId,
        _: &PrincipalId,
        _: u64,
    ) -> Result<(), ConversationError> {
        Ok(())
    }
}

#[async_trait]
impl ChatDecisions for NoConversations {
    async fn asked_in(&self, _: Opened) -> Result<DecisionsRead, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn pause_pick(&self, _: Opened, _: &str, _: bool) -> Result<bool, Failed> {
        Err(NOT_CONFIGURED)
    }
}

#[async_trait]
impl DecisionHistory for NoConversations {
    async fn log(
        &self,
        _: ConversationCaller,
        _: LogPage,
    ) -> Result<DecisionLogPageResult, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn overview(
        &self,
        _: ConversationCaller,
        _: Option<String>,
    ) -> Result<DecisionOverview, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn explain(
        &self,
        _: ConversationCaller,
        _: Explanation,
    ) -> Result<DecisionExplainOutcome, Failed> {
        Err(NOT_CONFIGURED)
    }
}

#[async_trait]
impl DecisionHelper for NoConversations {
    async fn settings(
        &self,
        _: ConversationCaller,
        _: Option<String>,
    ) -> Result<StoredHelperSettings, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn set(
        &self,
        _: ConversationCaller,
        _: Option<String>,
        _: HelperSettingsChange,
        _: u64,
    ) -> Result<StoredHelperSettings, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn queue(
        &self,
        _: ConversationCaller,
        _: Option<String>,
    ) -> Result<StoredHelperQueue, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn show_anyway(
        &self,
        _: ConversationCaller,
        _: ConversationId,
        _: String,
    ) -> Result<OwnerAsk, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn forget_note(&self, _: ConversationCaller, _: String) -> Result<bool, Failed> {
        Err(NOT_CONFIGURED)
    }
}

#[async_trait]
impl RulesOfProjects for NoConversations {
    async fn read(&self, _: ConversationCaller, _: RulesAsked) -> Result<ProjectRulesRead, Failed> {
        Err(NOT_CONFIGURED)
    }

    async fn change(
        &self,
        _: ConversationCaller,
        _: RuleChangeRequest,
    ) -> Result<RuleChangeOutcome, Failed> {
        Err(NOT_CONFIGURED)
    }
}

const NOT_RUN: NotRun = NotRun {
    code: SessionErrorCode::NotSupported,
    applied: Applied::No,
    beside: None,
};

#[async_trait]
impl HowItRuns for NoConversations {
    async fn set_model(
        &self,
        _: Opened,
        _: Option<AgentId>,
        _: ConversationModelId,
    ) -> Result<ConversationModelSelection, NotRun> {
        Err(NOT_RUN)
    }

    async fn switch_agent(
        &self,
        _: Opened,
        _: AgentId,
        _: ConversationModelId,
    ) -> Result<Option<ConversationApprovalMode>, NotRun> {
        Err(NOT_RUN)
    }

    async fn set_approval_mode(
        &self,
        _: Opened,
        _: ConversationApprovalMode,
    ) -> Result<ConversationApprovalMode, NotRun> {
        Err(NOT_RUN)
    }

    async fn start_fresh(&self, _: Opened) -> Result<bool, NotRun> {
        Err(NOT_RUN)
    }

    async fn reset_sandbox(
        &self,
        _: Opened,
        _: Option<u64>,
    ) -> Result<ConversationSandboxView, NotRun> {
        Err(NOT_RUN)
    }
}

#[async_trait]
impl WaitingTurns for NoConversations {
    async fn reorder(
        &self,
        _: Opened,
        _: Vec<String>,
    ) -> Result<ConversationReorderOutcome, NotRun> {
        Err(NOT_RUN)
    }

    async fn remove(&self, _: Opened, _: String) -> Result<bool, NotRun> {
        Err(NOT_RUN)
    }

    async fn close(&self, _: Opened) -> Result<(), NotRun> {
        Err(NOT_RUN)
    }
}

const NOT_DONE: NotDone = NotDone {
    code: ProjectErrorCode::NotSupported,
    applied: Applied::No,
};

#[async_trait]
impl KeptProjects for NoConversations {
    fn whose(&self, _: &ConversationCaller) -> Result<Owner, NotDone> {
        Err(NOT_DONE)
    }

    async fn list(&self, _: &ConversationCaller) -> Result<ChannelListing, NotDone> {
        Err(NOT_DONE)
    }

    async fn icon(
        &self,
        _: &ConversationCaller,
        _: &ChannelId,
        _: FitIcon,
    ) -> Result<Option<ProjectIcon>, NotDone> {
        Err(NOT_DONE)
    }

    async fn set_switch(
        &self,
        _: &ConversationCaller,
        _: &ChannelId,
        _: ChannelSwitch,
        _: bool,
    ) -> Result<PlacedChannel, NotDone> {
        Err(NOT_DONE)
    }

    async fn set_defaults(
        &self,
        _: &ConversationCaller,
        _: &ChannelId,
        _: AgentId,
        _: ConversationModelId,
    ) -> Result<PlacedChannel, NotDone> {
        Err(NOT_DONE)
    }

    async fn set_home(
        &self,
        _: &ConversationCaller,
        _: &ChannelId,
        _: u64,
        _: Option<ChannelTwin>,
    ) -> Result<PlacedChannel, NotDone> {
        Err(NOT_DONE)
    }
}

#[async_trait]
impl MadeProjects for NoConversations {
    fn id(&self, by: &ConversationCaller, owner: &Owner, request_id: &str) -> ChannelId {
        ConversationService::channel_id(by, owner, request_id)
    }

    fn offers(&self, _: AgentId) -> bool {
        false
    }

    async fn made_before(
        &self,
        _: &ConversationCaller,
        _: &Owner,
        _: &str,
    ) -> Result<bool, NotDone> {
        Err(NOT_DONE)
    }

    async fn make(
        &self,
        _: ConversationCaller,
        _: Owner,
        _: String,
        _: ChannelRequest,
    ) -> Result<Channel, NotDone> {
        Err(NOT_DONE)
    }

    async fn place_of(&self, _: &Channel) -> Result<ChannelPlace, NotDone> {
        Err(NOT_DONE)
    }
}

#[async_trait]
impl FolderCopies for NoConversations {
    async fn pack(&self, _: &ConversationCaller, _: &ChannelId) -> Result<FolderPack, NotDone> {
        Err(NOT_DONE)
    }

    async fn read(
        &self,
        _: &ConversationCaller,
        _: &ChannelId,
        _: String,
        _: u64,
    ) -> Result<Vec<u8>, NotDone> {
        Err(NOT_DONE)
    }

    async fn seed(
        &self,
        _: &ConversationCaller,
        _: &ChannelId,
        _: SeedChunk,
    ) -> Result<SeedState, NotDone> {
        Err(NOT_DONE)
    }
}

const NOT_SERVED: ChangesRefused = ChangesRefused {
    why: ChangesFailure::Unavailable,
    applied: Applied::No,
};

#[async_trait]
impl ChatChanges for NoConversations {
    async fn read(
        &self,
        _: &ConversationCaller,
        _: &ConversationId,
        _: Option<&str>,
    ) -> Result<ConversationChanges, ChangesRefused> {
        Err(NOT_SERVED)
    }

    async fn file(
        &self,
        _: &ConversationCaller,
        _: &ConversationId,
        _: FileRequest,
    ) -> Result<FileAnswer, ChangesRefused> {
        Err(NOT_SERVED)
    }

    async fn guide(
        &self,
        _: &ConversationCaller,
        _: &ConversationId,
    ) -> Result<Option<(PathBuf, Option<StoredGuide>)>, ChangesRefused> {
        Err(NOT_SERVED)
    }

    async fn set_guide(
        &self,
        _: &ConversationCaller,
        _: &ConversationId,
        _: &str,
        _: Value,
    ) -> Result<(PathBuf, ChangeVersion), ChangesRefused> {
        Err(NOT_SERVED)
    }

    async fn pull_guide(&self, _: &PullName) -> Result<Option<StoredGuide>, ChangesRefused> {
        Err(NOT_SERVED)
    }
}

#[async_trait]
impl NewChats for NoConversations {
    async fn create(&self, _: Opened, _: RequestedConversation) -> Result<(), NotRun> {
        Err(NOT_RUN)
    }

    async fn created(
        &self,
        _: Opened,
        _: RequestedConversation,
    ) -> Result<Option<CreationStage>, NotRun> {
        Err(NOT_RUN)
    }

    async fn fork(&self, _: Opened, _: Fork) -> Result<(), NotRun> {
        Err(NOT_RUN)
    }

    async fn set_profile(&self, _: Opened, _: ProfileId, _: bool) -> Result<bool, NotRun> {
        Err(NOT_RUN)
    }
}

#[async_trait]
impl Turns for NoConversations {
    async fn submit(&self, _: Commanded, _: SentTurn) -> Result<SubmissionReceipt, NotRun> {
        Err(NOT_RUN)
    }

    async fn submitted(
        &self,
        _: Commanded,
        _: String,
        _: SubmittedMessage,
        _: SubmissionMode,
    ) -> Result<Option<Progress>, NotRun> {
        Err(NOT_RUN)
    }

    async fn stop(&self, _: Commanded, _: String) -> Result<Progress, NotRun> {
        Err(NOT_RUN)
    }

    async fn stopped(&self, _: Commanded, _: String) -> Result<Option<Progress>, NotRun> {
        Err(NOT_RUN)
    }
}

#[async_trait]
impl Notes for NoConversations {
    async fn leave(&self, _: Commanded, _: String, _: NoteDelivery) -> Result<LeftNote, NotRun> {
        Err(NOT_RUN)
    }

    async fn left(&self, _: Commanded) -> Result<Option<LeftNote>, NotRun> {
        Err(NOT_RUN)
    }
}

#[async_trait]
impl Reviews for NoConversations {
    async fn answer(
        &self,
        _: Commanded,
        _: Asked,
        _: String,
        _: PermissionCaller,
    ) -> Result<(), NotRun> {
        Err(NOT_RUN)
    }

    async fn cancel(&self, _: Commanded, _: Asked, _: String) -> Result<(), NotRun> {
        Err(NOT_RUN)
    }

    async fn show(&self, _: Opened, _: String, _: Range) -> Result<Shown, NotRun> {
        Err(NOT_RUN)
    }
}

#[async_trait]
impl Questions for NoConversations {
    async fn answer(
        &self,
        _: Commanded,
        _: Asked,
        _: Option<Vec<QuestionChoiceInput>>,
    ) -> Result<(), NotRun> {
        Err(NOT_RUN)
    }

    async fn show(&self, _: Opened, _: String, _: Range) -> Result<Shown, NotRun> {
        Err(NOT_RUN)
    }
}

#[async_trait]
impl ChatHistory for NoConversations {
    async fn turn_now(&self, _: Opened) -> Result<Option<String>, NotRun> {
        Err(NOT_RUN)
    }

    async fn transcript(&self, _: Opened, _: Pages) -> Result<TranscriptPage, NotRun> {
        Err(NOT_RUN)
    }

    async fn file(
        &self,
        _: Opened,
        _: String,
        _: u64,
    ) -> Result<TranscriptAttachmentRange, NotRun> {
        Err(NOT_RUN)
    }

    async fn who(&self, _: Opened) -> Result<SessionIdentity, NotRun> {
        Err(NOT_RUN)
    }
}
