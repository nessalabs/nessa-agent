#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod conversation_service;
mod handlers;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_contract_sessions::methods::{SessionsAddWork, SessionsGetWork, SessionsUndoWork};
use nessa_conversation::application::{ConversationCaller, WorkChange, WorkOutcome, WorkStanding};
use nessa_gateway_frame::{Caller, Routes};
use nessa_product_values::shapes::SessionErrorCode;
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;

pub use conversation_service::ServiceChatWork;

pub const MOST_FILES: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failed {
    pub code: SessionErrorCode,
    pub applied: Applied,
}

#[async_trait]
pub trait OpensChats: Send + Sync {
    async fn open(
        &self,
        method: &'static str,
        caller: &Caller,
        chat: &ConversationId,
        request_id: String,
    ) -> Result<ConversationCaller, &'static str>;
}

#[async_trait]
pub trait ChatWork: Send + Sync {
    async fn standing(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
    ) -> Result<Option<WorkStanding>, Failed>;

    async fn change(
        &self,
        chat: ConversationId,
        by: ConversationCaller,
        change: WorkChange,
    ) -> Result<WorkOutcome, Failed>;
}

pub struct ChatWorkArea {
    pub door: Arc<dyn OpensChats>,
    pub work: Arc<dyn ChatWork>,
}

impl ChatWorkArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<SessionsGetWork, _>(&area)
            .on::<SessionsAddWork, _>(&area)
            .on::<SessionsUndoWork, _>(&area)
    }
}
