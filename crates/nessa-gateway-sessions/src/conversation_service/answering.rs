use async_trait::async_trait;
use nessa_agent_ports::agent_execution::permissions::PermissionCaller;
use nessa_contract_sessions::methods::names;
use nessa_conversation::application::{ConversationService, QuestionChoiceInput};

use super::{not_answered, not_run};
use crate::answering::{Asked, Questions, Range, Reviews, Shown};
use crate::door::{Commanded, Opened};
use crate::refusals::NotRun;

pub struct ServiceAnswers(pub ConversationService);

fn shown((bytes, total): (Vec<u8>, u64)) -> Shown {
    Shown { bytes, total }
}

#[async_trait]
impl Reviews for ServiceAnswers {
    async fn answer(
        &self,
        by: Commanded,
        review: Asked,
        option: String,
        standing: PermissionCaller,
    ) -> Result<(), NotRun> {
        let answered = match by.by.actor() {
            Ok(actor) => {
                self.0
                    .answer_as(
                        by.chat.chat,
                        by.chat.acting,
                        actor,
                        review.turn,
                        review.id,
                        review.key,
                        option,
                        standing,
                        by.started,
                    )
                    .await
            }
            Err(error) => Err(error),
        };
        answered.map_err(not_run(names::CONVERSATION_ANSWER))
    }

    async fn cancel(&self, by: Commanded, review: Asked, reason: String) -> Result<(), NotRun> {
        let cancelled = match by.by.actor() {
            Ok(actor) => {
                self.0
                    .cancel_permission_as(
                        by.chat.chat,
                        by.chat.acting,
                        actor,
                        review.turn,
                        review.id,
                        review.key,
                        reason,
                    )
                    .await
            }
            Err(error) => Err(error),
        };
        cancelled.map_err(not_run(names::CONVERSATION_CANCEL))
    }

    async fn show(&self, chat: Opened, key: String, range: Range) -> Result<Shown, NotRun> {
        self.0
            .permission_review(chat.chat, chat.acting, key, range.offset, range.most)
            .await
            .map(shown)
            .map_err(not_answered(names::CONVERSATION_PERMISSION_REVIEW))
    }
}

#[async_trait]
impl Questions for ServiceAnswers {
    async fn answer(
        &self,
        by: Commanded,
        question: Asked,
        choices: Option<Vec<QuestionChoiceInput>>,
    ) -> Result<(), NotRun> {
        let answered = match by.by.actor() {
            Ok(actor) => {
                self.0
                    .answer_question_as(
                        by.chat.chat,
                        by.chat.acting,
                        actor,
                        question.turn,
                        question.id,
                        question.key,
                        choices,
                    )
                    .await
            }
            Err(error) => Err(error),
        };
        answered.map_err(not_run(names::CONVERSATION_ANSWER_QUESTION))
    }

    async fn show(&self, chat: Opened, key: String, range: Range) -> Result<Shown, NotRun> {
        self.0
            .question_review(chat.chat, chat.acting, key, range.offset, range.most)
            .await
            .map(shown)
            .map_err(not_answered(names::CONVERSATION_QUESTION_REVIEW))
    }
}
