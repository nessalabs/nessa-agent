mod handlers;

use std::sync::Arc;

use async_trait::async_trait;
use nessa_agent_ports::agent_execution::permissions::PermissionCaller;
use nessa_contract_sessions::methods::{
    ConversationAnswer, ConversationAnswerQuestion, ConversationCancel,
    ConversationPermissionReview, ConversationQuestionReview,
};
use nessa_conversation::application::QuestionChoiceInput;
use nessa_gateway_frame::Routes;

use crate::door::{ChatDoor, Commanded, Opened};
use crate::permission_rules::KeptRules;
use crate::refusals::NotRun;
use crate::standings::{PhoneDoor, Standings};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub turn: String,
    pub id: String,
    pub key: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub offset: u64,
    pub most: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub bytes: Vec<u8>,
    pub total: u64,
}

#[async_trait]
pub trait Reviews: Send + Sync {
    async fn answer(
        &self,
        by: Commanded,
        review: Asked,
        option: String,
        standing: PermissionCaller,
    ) -> Result<(), NotRun>;

    async fn cancel(&self, by: Commanded, review: Asked, reason: String) -> Result<(), NotRun>;

    async fn show(&self, chat: Opened, key: String, range: Range) -> Result<Shown, NotRun>;
}

#[async_trait]
pub trait Questions: Send + Sync {
    async fn answer(
        &self,
        by: Commanded,
        question: Asked,
        choices: Option<Vec<QuestionChoiceInput>>,
    ) -> Result<(), NotRun>;

    async fn show(&self, chat: Opened, key: String, range: Range) -> Result<Shown, NotRun>;
}

pub struct AnsweringArea {
    pub door: Arc<dyn ChatDoor>,
    pub phone: Arc<dyn PhoneDoor>,
    pub standings: Standings,
    pub rules: Option<Arc<dyn KeptRules>>,
    pub reviews: Arc<dyn Reviews>,
    pub questions: Arc<dyn Questions>,
}

impl AnsweringArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<ConversationAnswer, _>(&area)
            .on::<ConversationAnswerQuestion, _>(&area)
            .on::<ConversationCancel, _>(&area)
            .on::<ConversationPermissionReview, _>(&area)
            .on::<ConversationQuestionReview, _>(&area)
    }
}
