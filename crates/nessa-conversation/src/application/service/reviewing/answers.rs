use super::super::{supervised, ConversationCaller, ConversationService, QuestionChoiceInput};
use super::pushes::asked_push;
use crate::application::app_reviews::{ReviewAnswer, ReviewAnswerer};
use crate::application::ConversationError;
use nessa_agent_domain::agent_execution::executions::{ExecutionId, Initiation, Initiator};
use nessa_agent_domain::agent_execution::permissions::{
    CustomPermissionCancellationReason, PendingQuestion, PendingReview, PermissionId,
    PermissionOptionId,
};
use nessa_agent_domain::agent_execution::questions::{QuestionChoice, QuestionId};
use nessa_agent_engine::handles::{Question, ReviewError};
use nessa_agent_ports::agent_execution::permissions::{
    is_remember_option, ActionContext, PermissionCaller,
};
use nessa_auth_ports::domain::PrincipalId;
use nessa_conversation_core::ConversationId;
use nessa_projection::{agent_question, agent_review};
use nessa_session_view::view::{ConversationPermission, ConversationQuestion};

fn stale() -> ConversationError {
    ConversationError::Review(ReviewError::NotWaiting)
}

fn range_of(
    shown: &impl serde::Serialize,
    offset: u64,
    max_bytes: usize,
) -> Result<(Vec<u8>, u64), ConversationError> {
    let bytes = serde_json::to_vec(shown).map_err(|_| ConversationError::InvalidInput)?;
    let total = bytes.len() as u64;
    if offset > total || (offset == total && total != 0) {
        return Err(ConversationError::InvalidInput);
    }
    let start = offset as usize;
    let end = start.saturating_add(max_bytes).min(bytes.len());
    Ok((bytes[start..end].to_vec(), total))
}

fn answerer_of(actor: &ActionContext, owner: bool) -> Result<ReviewAnswerer, ConversationError> {
    Ok(ReviewAnswerer {
        principal_id: PrincipalId::new(actor.principal_id())
            .map_err(|_| ConversationError::InvalidInput)?,
        surface_id: actor.surface_id().to_owned(),
        request_id: actor.request_id().to_owned(),
        owner,
    })
}

impl ConversationService {
    pub async fn answer_question(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution: String,
        question: String,
        key: String,
        choices: Option<Vec<QuestionChoiceInput>>,
    ) -> Result<(), ConversationError> {
        let actor = caller.actor()?;
        self.answer_question_as(id, caller, actor, execution, question, key, choices)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn answer_question_as(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        actor: nessa_agent_ports::agent_execution::permissions::ActionContext,
        execution: String,
        question: String,
        key: String,
        choices: Option<Vec<QuestionChoiceInput>>,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        let caller = access;
        supervised(async move {
            let _admission = service.admit().await?;
            let execution_id =
                ExecutionId::new(&execution).map_err(|_| ConversationError::InvalidInput)?;
            let question_id =
                QuestionId::new(&question).map_err(|_| ConversationError::InvalidInput)?;
            let choices = choices
                .map(|choices| {
                    choices
                        .into_iter()
                        .map(|choice| {
                            QuestionChoice::new(choice.key, choice.values, choice.own_words)
                                .map_err(|_| ConversationError::InvalidInput)
                        })
                        .collect::<Result<Vec<_>, _>>()
                })
                .transpose()?;
            let live = service.resolve_holding_reviews(&id, &caller).await?;
            let _shared = service.shared_effect(&id, &caller).await?;
            let asked = service
                .live_asked_of(&id, &live, &execution_id, &caller)
                .await?
                .ok_or(ConversationError::NotFound)?;
            if asked.conversation() != &id {
                return Err(ConversationError::NotFound);
            }
            let shown = |pending: &PendingQuestion| {
                pending.key() == key
                    && pending.execution_id == execution_id
                    && pending.id == question_id
            };
            let question = live.question(shown).ok_or_else(stale)?;
            let prompt = question
                .waits()
                .and_then(|w| {
                    w.question
                        .questions()
                        .first()
                        .map(|q| q.prompt().to_owned())
                })
                .or_else(|| question.waits().map(|w| w.question.message().to_owned()))
                .unwrap_or_else(|| "Question".to_owned());
            let own_words = choices
                .as_ref()
                .and_then(|list| list.iter().find_map(|c| c.own_words().map(str::to_owned)));
            let reviews = live.agent.acting_as(actor.into()).reviews();
            let answered = match choices {
                Some(choices) => reviews.answer(&question, choices).await,
                None => reviews.decline(&question).await,
            };
            match answered {
                Ok(()) => {
                    if own_words.is_some() {
                        service
                            .record_question_override(
                                &id,
                                execution_id.as_str(),
                                question_id.as_str(),
                                &prompt,
                                own_words.as_deref(),
                                &caller,
                            )
                            .await;
                    }
                    Ok(())
                }
                Err(error) => Err(match error {
                    ReviewError::NotWaiting => stale(),
                    ReviewError::Invalid(_) => ConversationError::InvalidInput,
                    _ => ConversationError::Unavailable,
                }),
            }
        })
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn answer(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution: String,
        permission: String,
        review: String,
        option: String,
        permission_caller: PermissionCaller,
    ) -> Result<(), ConversationError> {
        let actor = caller.actor()?;
        self.answer_as(
            id,
            caller,
            actor,
            execution,
            permission,
            review,
            option,
            permission_caller,
            Initiation::owner(),
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn answer_as(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        actor: nessa_agent_ports::agent_execution::permissions::ActionContext,
        execution: String,
        permission: String,
        review: String,
        option: String,
        permission_caller: PermissionCaller,
        initiation: Initiation,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        let caller = access;
        let answered_by = answerer_of(&actor, matches!(initiation.initiator(), Initiator::Owner))?;
        supervised(async move {
            let _admission = service.admit().await?;
            let execution_id =
                ExecutionId::new(&execution).map_err(|_| ConversationError::InvalidInput)?;
            let permission_id =
                PermissionId::new(&permission).map_err(|_| ConversationError::InvalidInput)?;
            let option_id = PermissionOptionId::new(option.as_str())
                .map_err(|_| ConversationError::InvalidInput)?;
            if is_remember_option(option_id.as_str()) {
                if let Some(rules) = service.inner.permission_rules.as_ref() {
                    rules.note_answerer(
                        &id.to_string(),
                        &execution_id,
                        actor.request_id(),
                        permission_caller,
                    );
                }
            }
            let live = service.resolve_holding_reviews(&id, &caller).await?;
            let _shared = service.shared_effect(&id, &caller).await?;
            if !service
                .review_is_for(&id, &live, &execution_id, &caller)
                .await?
            {
                return Err(ConversationError::NotFound);
            }
            let app_before = live.app_reviews.review(&review);
            match live
                .app_reviews
                .answer(&execution, &permission, &review, &option, answered_by)
            {
                ReviewAnswer::Ended => {
                    if let Some(app_rev) = app_before {
                        let is_deny = app_rev.options.iter().any(|o| {
                            o.id == option
                                && o.effect
                                    == nessa_session_view::view::ConversationPermissionOptionEffect::Deny
                        });
                        if is_deny {
                            service
                                .record_review_refusal(
                                    &id,
                                    &execution,
                                    &permission,
                                    Some(&app_rev.tool_id),
                                    &app_rev.tool_name,
                                    &app_rev.title,
                                    initiation.initiator(),
                                    &caller,
                                )
                                .await;
                        }
                    }
                    return Ok(());
                }
                ReviewAnswer::Stale => return Err(stale()),
                ReviewAnswer::NotAnAppReview => {}
            }
            let shown = |pending: &PendingReview| {
                pending.content.key() == review
                    && pending.execution_id == execution_id
                    && pending.id == permission_id
            };
            let (deny_meta, answer): (Option<(String, String, String)>, _) = match live.permission(shown) {
                Some(asked) => {
                    let meta = asked.waits().and_then(|w| {
                        let is_deny = w.options.find(&option_id).is_some_and(|o| {
                            o.decision().effect()
                                == nessa_agent_domain::agent_execution::permissions::PermissionEffect::Deny
                        });
                        is_deny.then(|| {
                            let name = w.content.tool_name();
                            let title = w.content.title().unwrap_or("Permission");
                            let target = if name.trim().is_empty() {
                                title.to_owned()
                            } else {
                                name.to_owned()
                            };
                            (
                                w.tool_id.as_str().to_owned(),
                                target,
                                title.to_owned(),
                            )
                        })
                    });
                    let reviews = live.agent.acting_as(actor.into()).reviews();
                    (meta, reviews.choose(&asked, &option_id).await)
                }
                None => (None, Err(ReviewError::NotWaiting)),
            };
            service.inner.live_changes.publish(&id);
            answer.map_err(ConversationError::PermissionAnswer)?;
            if let Some((tool_id, target, before)) = deny_meta {
                service
                    .record_review_refusal(
                        &id,
                        &execution,
                        &permission,
                        Some(&tool_id),
                        &target,
                        &before,
                        initiation.initiator(),
                        &caller,
                    )
                    .await;
            }
            Ok(())
        })
        .await
    }

    pub async fn waiting_review(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        review: &str,
    ) -> Result<ConversationPermission, ConversationError> {
        let _admission = self.admit().await?;
        let Some(live) = self.live_now(&id, &caller).await? else {
            return Err(stale());
        };
        if let Some(shown) = live.app_reviews.review(review) {
            return Ok(shown);
        }
        live.permission(|pending| pending.content.key() == review)
            .and_then(|asked| asked.waits().and_then(agent_review))
            .ok_or_else(stale)
    }

    pub async fn permission_review(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        review: String,
        offset: u64,
        max_bytes: usize,
    ) -> Result<(Vec<u8>, u64), ConversationError> {
        let mut shown = self
            .waiting_review(id.clone(), caller.clone(), &review)
            .await?;
        let whole = |range: &(Vec<u8>, u64)| range.0.len() as u64 == range.1;
        let range = range_of(&shown, offset, max_bytes)?;
        let Some(asked) = asked_push(&shown).filter(|_| whole(&range)) else {
            return Ok(range);
        };
        let push = self.push_of(&id, &caller, asked).await?;
        shown = self.waiting_review(id, caller, &review).await?;
        let alone = range_of(&shown, offset, max_bytes)?;
        shown.push = push;
        let told = range_of(&shown, offset, max_bytes)?;
        Ok(match whole(&told) {
            true => told,
            false => alone,
        })
    }

    pub async fn waiting_question(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        question: &str,
    ) -> Result<ConversationQuestion, ConversationError> {
        let _admission = self.admit().await?;
        let Some(live) = self.live_now(&id, &caller).await? else {
            return Err(stale());
        };
        let asked = live.question(|pending| pending.key() == question);
        let pending = asked.as_ref().and_then(Question::waits).ok_or_else(stale)?;
        if self
            .live_asked_of(&id, &live, &pending.execution_id, &caller)
            .await?
            .is_none()
        {
            return Err(stale());
        }
        Ok(agent_question(pending))
    }

    pub async fn question_review(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        question: String,
        offset: u64,
        max_bytes: usize,
    ) -> Result<(Vec<u8>, u64), ConversationError> {
        let shown = self.waiting_question(id, caller, &question).await?;
        range_of(&shown, offset, max_bytes)
    }

    pub async fn cancel_permission(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        execution: String,
        permission: String,
        review: String,
        reason: String,
    ) -> Result<(), ConversationError> {
        let actor = caller.actor()?;
        self.cancel_permission_as(id, caller, actor, execution, permission, review, reason)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn cancel_permission_as(
        &self,
        id: ConversationId,
        access: ConversationCaller,
        actor: nessa_agent_ports::agent_execution::permissions::ActionContext,
        execution: String,
        permission: String,
        review: String,
        reason: String,
    ) -> Result<(), ConversationError> {
        let service = self.clone();
        let caller = access;
        let answered_by = answerer_of(&actor, false)?;
        supervised(async move {
            let _admission = service.admit().await?;
            if reason.len() > 1024 {
                return Err(ConversationError::InvalidInput);
            }
            CustomPermissionCancellationReason::new("withdrawn", reason.as_str())
                .map_err(|_| ConversationError::InvalidInput)?;
            let execution_id =
                ExecutionId::new(&execution).map_err(|_| ConversationError::InvalidInput)?;
            let permission_id =
                PermissionId::new(&permission).map_err(|_| ConversationError::InvalidInput)?;
            let live = service.resolve_holding_reviews(&id, &caller).await?;
            let _shared = service.shared_effect(&id, &caller).await?;
            if !service
                .review_is_for(&id, &live, &execution_id, &caller)
                .await?
            {
                return Err(ConversationError::NotFound);
            }
            match live
                .app_reviews
                .cancel(&execution, &permission, &review, answered_by)
            {
                ReviewAnswer::Ended => return Ok(()),
                ReviewAnswer::Stale => return Err(stale()),
                ReviewAnswer::NotAnAppReview => {}
            }
            let shown = |pending: &PendingReview| {
                pending.content.key() == review
                    && pending.execution_id == execution_id
                    && pending.id == permission_id
            };
            let asked = live.permission(shown).ok_or_else(stale)?;
            let reviews = live.agent.acting_as(actor.into()).reviews();
            let withdrawn = reviews.withdraw(&asked, reason).await;
            withdrawn.map_err(ConversationError::Review)
        })
        .await
    }
}
