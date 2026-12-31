mod handlers;
mod message;
mod receipts;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::commands::{CreationStage, MutationOutcome, MutationStage};
use nessa_agent_ports::agent_execution::executions::AdmissionNotice;
use nessa_agent_ports::agent_execution::sessions::{NoteDelivery, NoteState};
use nessa_auth_ports::application::ports::AccessAdmission;
use nessa_contract_sessions::methods::{
    SessionsAddNote, SessionsCreate, SessionsFork, SessionsGetNote, SessionsGetReceipt,
    SessionsSend, SessionsSetProfile, SessionsSteer, TurnsStop,
};
use nessa_conversation::application::{RequestedConversation, SubmissionMode, SubmittedMessage};
use nessa_conversation::domain::ProfileId;
use nessa_gateway_frame::{Caller, Routes};
use nessa_product_values::SharedRefusal;
use nessa_session_view::domain::{ConversationId, ConversationTitle};
use nessa_session_view::view::SubmissionReceipt;

use crate::door::{ChatDoor, Commanded, Opened};
use crate::refusals::NotRun;
use crate::set_aside::SetAside;
use crate::standings::Standings;

#[async_trait]
pub trait NewChats: Send + Sync {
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

#[async_trait]
pub trait SavedStartDoor: Send + Sync {
    async fn may_start(&self, caller: &Caller, call: &'static str) -> Result<(), SharedRefusal>;
}

pub trait ReplyTimes: Send + Sync {
    fn asked_now(&self, chat: &ConversationId, turn: &str) -> Arc<dyn AdmissionNotice>;
}

pub struct SendingArea {
    pub door: Arc<dyn ChatDoor>,
    pub standings: Standings,
    pub teams: Option<Arc<dyn AccessAdmission>>,
    pub times: Arc<dyn ReplyTimes>,
    pub chats: Arc<dyn NewChats>,
    pub turns: Arc<dyn Turns>,
    pub notes: Arc<dyn Notes>,
    pub set_aside: Arc<dyn SetAside>,
    pub saved: Option<Arc<dyn SavedStartDoor>>,
}

impl SendingArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SessionsCreate, _>(&area)
            .on::<SessionsFork, _>(&area)
            .on::<SessionsSetProfile, _>(&area)
            .on::<SessionsSend, _>(&area)
            .on::<SessionsSteer, _>(&area)
            .on::<TurnsStop, _>(&area)
            .on::<SessionsGetReceipt, _>(&area)
            .on::<SessionsAddNote, _>(&area)
            .on::<SessionsGetNote, _>(&area)
    }
}
