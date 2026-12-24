use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use nessa_agent_ports::agent_execution::permissions::{is_remember_option, PermissionCaller};
use nessa_contract_sessions::limits::MAX_REVIEW_RANGE_BYTES;
use nessa_contract_sessions::methods::{
    ConversationAnswer, ConversationAnswerQuestion, ConversationCancel,
    ConversationPermissionReview, ConversationQuestionReview,
};
use nessa_contract_sessions::shapes::{
    ConversationAnswerParams, ConversationAnswerQuestionParams, ConversationCancelParams,
    ConversationPermissionReviewParams, ConversationPermissionReviewResult,
    ConversationQuestionChoice, ConversationQuestionReviewParams, ConversationQuestionReviewResult,
};
use nessa_conversation::application::{AccessAction, QuestionChoiceInput, RulePrincipal};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_product_values::shapes::ConversationMutationResult;
use nessa_product_values::{Method, ReadBack, SharedRefusal};
use nessa_session_view::view::is_interaction_key;

use super::{AnsweringArea, Asked, Range};
use crate::door::{command, open, Commanded, NotOpened, Opened};
use crate::permission_rules::RulesFailed;
use crate::refusals::refused;

type Answer<M> = Result<<M as Method>::Answer, Refused<<M as Method>::Error>>;

fn invalid<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn key<E>(key: String) -> Result<String, Refused<E>> {
    if is_interaction_key(&key) {
        Ok(key)
    } else {
        Err(invalid())
    }
}

fn range<E>(offset: u64, most: u64) -> Result<Range, Refused<E>> {
    usize::try_from(most)
        .ok()
        .filter(|most| (1..=MAX_REVIEW_RANGE_BYTES).contains(most))
        .map(|most| Range { offset, most })
        .ok_or_else(invalid)
}

fn choice(choice: ConversationQuestionChoice) -> QuestionChoiceInput {
    QuestionChoiceInput {
        key: choice.key,
        values: choice.values,
        own_words: choice.own_words,
    }
}

const fn answered(request_id: String) -> ConversationMutationResult {
    ConversationMutationResult {
        request_id,
        applied: true,
    }
}

impl AnsweringArea {
    async fn commanded<M: Method>(
        &self,
        caller: &Caller,
        chat: &str,
        request_id: &str,
    ) -> Result<Commanded, Refused<M::Error>>
    where
        M::Error: ReadBack,
    {
        command::<M>(self.door.as_ref(), caller, chat, request_id)
            .await
            .map_err(NotOpened::told)
    }

    async fn opened<M: Method>(
        &self,
        caller: &Caller,
        chat: &str,
    ) -> Result<Opened, Refused<M::Error>>
    where
        M::Error: ReadBack,
    {
        let (door, act) = (self.door.as_ref(), AccessAction::Act);
        open::<M>(door, caller, chat, caller.frame(), act)
            .await
            .map_err(NotOpened::told)
    }

    async fn may_remember<E: ReadBack>(
        &self,
        caller: &Caller,
    ) -> Result<PermissionCaller, Refused<E>> {
        let allowed = self.phone.may_remember(caller).await;
        allowed.map_err(|shut| NotOpened::Shut(shut).told())?;
        let standing = self.standings.of(caller).await.map_err(Refused::Shared)?;
        if let Some(rules) = &self.rules {
            rules.may_remember(standing).map_err(|failed| {
                Refused::Shared(match failed {
                    RulesFailed::NotAllowed => SharedRefusal::NotAllowed,
                    RulesFailed::InvalidRequest => SharedRefusal::InvalidRequest,
                    RulesFailed::NotConfigured | RulesFailed::Unavailable => {
                        SharedRefusal::Unavailable
                    }
                })
            })?;
        }
        Ok(match standing {
            RulePrincipal::Owner => PermissionCaller::Owner,
            RulePrincipal::Grant => PermissionCaller::Grant,
        })
    }
}

#[async_trait]
impl Handle<ConversationAnswer> for AnsweringArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationAnswerParams,
    ) -> Answer<ConversationAnswer> {
        let by = self
            .commanded::<ConversationAnswer>(caller, &params.conversation_id, &params.request_id)
            .await?;
        let review = Asked {
            turn: params.execution_id,
            id: params.permission_id,
            key: key(params.review)?,
        };
        let standing = if is_remember_option(&params.option_id) {
            self.may_remember(caller).await?
        } else {
            PermissionCaller::Grant
        };
        let done = self.reviews.answer(by, review, params.option_id, standing);
        done.await.map_err(refused)?;
        Ok(answered(params.request_id))
    }
}

#[async_trait]
impl Handle<ConversationCancel> for AnsweringArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationCancelParams,
    ) -> Answer<ConversationCancel> {
        let by = self
            .commanded::<ConversationCancel>(caller, &params.conversation_id, &params.request_id)
            .await?;
        let review = Asked {
            turn: params.execution_id,
            id: params.permission_id,
            key: key(params.review)?,
        };
        let done = self.reviews.cancel(by, review, params.reason);
        done.await.map_err(refused)?;
        Ok(answered(params.request_id))
    }
}

#[async_trait]
impl Handle<ConversationAnswerQuestion> for AnsweringArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationAnswerQuestionParams,
    ) -> Answer<ConversationAnswerQuestion> {
        let (chat, request_id) = (&params.conversation_id, params.request_id);
        let by = self
            .commanded::<ConversationAnswerQuestion>(caller, chat, &request_id)
            .await?;
        let question = Asked {
            turn: params.execution_id,
            id: params.question_id,
            key: key(params.question)?,
        };
        let choices = params
            .choices
            .map(|choices| choices.into_iter().map(choice).collect());
        let done = self.questions.answer(by, question, choices);
        done.await.map_err(refused)?;
        Ok(answered(request_id))
    }
}

#[async_trait]
impl Handle<ConversationPermissionReview> for AnsweringArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationPermissionReviewParams,
    ) -> Answer<ConversationPermissionReview> {
        let chat = self
            .opened::<ConversationPermissionReview>(caller, &params.conversation_id)
            .await?;
        let (range, key) = (range(params.offset, params.max_bytes)?, key(params.review)?);
        let shown = self.reviews.show(chat, key, range).await;
        let shown = shown.map_err(refused)?;
        Ok(ConversationPermissionReviewResult {
            offset: params.offset,
            total_bytes: shown.total,
            data: STANDARD.encode(shown.bytes),
        })
    }
}

#[async_trait]
impl Handle<ConversationQuestionReview> for AnsweringArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: ConversationQuestionReviewParams,
    ) -> Answer<ConversationQuestionReview> {
        let chat = self
            .opened::<ConversationQuestionReview>(caller, &params.conversation_id)
            .await?;
        let (range, key) = (
            range(params.offset, params.max_bytes)?,
            key(params.question)?,
        );
        let shown = self.questions.show(chat, key, range).await;
        let shown = shown.map_err(refused)?;
        Ok(ConversationQuestionReviewResult {
            offset: params.offset,
            total_bytes: shown.total,
            data: STANDARD.encode(shown.bytes),
        })
    }
}
