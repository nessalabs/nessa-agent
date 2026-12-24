mod handlers;
mod message;
mod receipts;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::commands::{CreationStage, MutationOutcome, MutationStage};
use nessa_agent_ports::agent_execution::executions::AdmissionNotice;
use nessa_agent_ports::agent_execution::sessions::{NoteDelivery, NoteState};
use nessa_auth::application::ports::AccessAdmission;
use nessa_contract_sessions::methods::{
    ConversationCreate, ConversationFork, ConversationMessage, ConversationMessageStatus,
    ConversationReceipt, ConversationSend, ConversationSetProfile, ConversationSteer,
    ConversationStop,
};
use nessa_conversation::application::{
    ConversationCaller, RequestedConversation, SubmissionMode, SubmittedMessage,
};
use nessa_conversation::domain::{ChannelId, ProfileId};
use nessa_gateway_frame::Routes;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationTitle};
use nessa_session_view::view::SubmissionReceipt;

use crate::door::{ChatDoor, Commanded, Opened};
use crate::refusals::NotRun;
use crate::standings::{PhoneDoor, Standings};

#[async_trait]
pub trait NewChats: Send + Sync {
    async fn starts_in(
        &self,
        by: &ConversationCaller,
        project: Option<&ChannelId>,
    ) -> Result<ConversationApprovalMode, NotRun>;

    async fn create(&self, chat: Opened, wanted: RequestedConversation) -> Result<(), NotRun>;

    async fn created(
        &self,
        chat: Opened,
        wanted: RequestedConversation,
    ) -> Result<Option<CreationStage>, NotRun>;

    async fn fork(&self, chat: Opened, of: Fork) -> Result<(), NotRun>;

    async fn set_profile(
        &self,
        chat: Opened,
        profile: ProfileId,
        if_unbound: bool,
    ) -> Result<bool, NotRun>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fork {
    pub source: ConversationId,
    pub title: Option<ConversationTitle>,
    pub side: bool,
}

#[async_trait]
pub trait Turns: Send + Sync {
    async fn submit(&self, by: Commanded, turn: SentTurn) -> Result<SubmissionReceipt, NotRun>;

    async fn submitted(
        &self,
        by: Commanded,
        turn: String,
        message: SubmittedMessage,
        mode: SubmissionMode,
    ) -> Result<Option<Progress>, NotRun>;

    async fn stop(&self, by: Commanded, turn: String) -> Result<Progress, NotRun>;

    async fn stopped(&self, by: Commanded, turn: String) -> Result<Option<Progress>, NotRun>;
}

pub struct SentTurn {
    pub id: String,
    pub message: SubmittedMessage,
    pub mode: SubmissionMode,
    pub offers_remember: bool,
    pub queued: Option<Arc<dyn AdmissionNotice>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub stage: MutationStage,
    pub outcome: Option<MutationOutcome>,
}

#[async_trait]
pub trait Notes: Send + Sync {
    async fn leave(
        &self,
        by: Commanded,
        text: String,
        delivery: NoteDelivery,
    ) -> Result<LeftNote, NotRun>;

    async fn left(&self, by: Commanded) -> Result<Option<LeftNote>, NotRun>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftNote {
    pub id: String,
    pub accepted_at_ms: u64,
    pub state: NoteState,
}

pub trait ReplyTimes: Send + Sync {
    fn asked_now(&self, chat: &ConversationId, turn: &str) -> Arc<dyn AdmissionNotice>;
}

pub struct SendingArea {
    pub door: Arc<dyn ChatDoor>,
    pub phone: Arc<dyn PhoneDoor>,
    pub standings: Standings,
    pub teams: Option<Arc<dyn AccessAdmission>>,
    pub times: Arc<dyn ReplyTimes>,
    pub chats: Arc<dyn NewChats>,
    pub turns: Arc<dyn Turns>,
    pub notes: Arc<dyn Notes>,
}

impl SendingArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ConversationCreate, _>(&area)
            .on::<ConversationFork, _>(&area)
            .on::<ConversationSetProfile, _>(&area)
            .on::<ConversationSend, _>(&area)
            .on::<ConversationSteer, _>(&area)
            .on::<ConversationStop, _>(&area)
            .on::<ConversationReceipt, _>(&area)
            .on::<ConversationMessage, _>(&area)
            .on::<ConversationMessageStatus, _>(&area)
    }
}
