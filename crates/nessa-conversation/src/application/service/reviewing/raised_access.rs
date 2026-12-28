use super::super::{recorded_reviews, LiveConversation};
use crate::application::ConversationError;
use nessa_agent_domain::agent_execution::permissions::{
    PendingReview, PermissionEffect, PermissionOption, PermissionOptionId,
};
use nessa_agent_engine::handles::{Permission, ReviewError};
use nessa_agent_ports::agent_execution::permissions::{
    once_option, ActionContext, ApprovalBasis, ApprovalModeSnapshot,
};
use nessa_conversation_core::ConversationId;
use nessa_timer::clock;
use std::{collections::HashSet, time::Duration};

const FULL_ACCESS: &str = "full";

const SAVED_WAIT: Duration = Duration::from_secs(2);
const SAVED_AGAIN: Duration = Duration::from_millis(20);

pub(in crate::application::service) fn allowed_once(
    review: &PendingReview,
) -> Option<&PermissionOptionId> {
    once_allow(review.options.choices())
}

fn once_allow(choices: &[PermissionOption]) -> Option<&PermissionOptionId> {
    once_option(choices, PermissionEffect::Allow).map(PermissionOption::id)
}

#[derive(Default)]
pub(in crate::application::service) struct UnsettledRaise(
    std::sync::Mutex<Option<(String, Vec<String>)>>,
);

impl UnsettledRaise {
    fn keep(&self, request_id: &str, keys: Vec<String>) {
        let mut held = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *held = (!keys.is_empty()).then(|| (request_id.to_owned(), keys));
    }
    fn take(&self, request_id: &str) -> Option<Vec<String>> {
        let mut held = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if held.as_ref().is_some_and(|(id, _)| id == request_id) {
            return held.take().map(|(_, keys)| keys);
        }
        None
    }
}

pub(in crate::application::service) async fn allow_waiting_reviews(
    id: &ConversationId,
    live: &LiveConversation,
    actor: &ActionContext,
    request_id: &str,
) -> Result<usize, ConversationError> {
    allow_reviews(id, live, actor, request_id, None).await
}

pub(in crate::application::service) async fn replay_unsettled(
    id: &ConversationId,
    live: &LiveConversation,
    actor: &ActionContext,
    request_id: &str,
) -> Result<usize, ConversationError> {
    let Some(keys) = live.unsettled_raise.take(request_id) else {
        return Ok(0);
    };
    allow_reviews(id, live, actor, request_id, Some(&keys)).await
}

async fn allow_reviews(
    id: &ConversationId,
    live: &LiveConversation,
    actor: &ActionContext,
    request_id: &str,
    only: Option<&[String]>,
) -> Result<usize, ConversationError> {
    let mode = ApprovalModeSnapshot::new(FULL_ACCESS, request_id)
        .map_err(|_| ConversationError::InvalidInput)?;
    let reviews = live.agent.acting_as(actor.clone().into()).reviews();
    let deadline = clock::now() + SAVED_WAIT;
    let mut allowed = 0;
    let mut failed = None;
    let mut unsettled = Vec::new();
    let mut tried = HashSet::new();
    loop {
        let snapshot = live.agent.session().snapshot().await;
        for asked in recorded_reviews(live, snapshot.as_ref()) {
            let Some(review) = asked.waits() else {
                continue;
            };
            let key = review.content.key();
            if !tried.insert(key.clone()) || only.is_some_and(|keys| !keys.contains(&key)) {
                continue;
            }
            let Some(option_id) = allowed_once(review) else {
                continue;
            };
            let basis = ApprovalBasis::Mode(mode.clone());
            match reviews.choose_by(&asked, option_id, basis).await {
                Ok(()) => allowed += 1,
                Err(ReviewError::NotWaiting) => {}
                Err(error) => {
                    tracing::warn!(
                        conversation_id = %id,
                        permission_id = %review.id.as_str(),
                        error = %error,
                        "a review open when access was raised to full was not allowed",
                    );
                    failed.get_or_insert(ConversationError::PermissionAnswer(error));
                    unsettled.push(key);
                }
            }
        }
        let saving = |asked: &Permission| {
            let key = asked.waits().map(|review| review.content.key());
            key.is_some_and(|key| !tried.contains(&key))
        };
        if !live.permissions().iter().any(saving) || clock::now() >= deadline {
            break;
        }
        clock::sleep(SAVED_AGAIN).await;
    }
    live.unsettled_raise.keep(request_id, unsettled);
    failed.map_or(Ok(allowed), Err)
}

#[cfg(test)]
mod tests {
    use super::once_allow;
    use nessa_agent_domain::agent_execution::permissions::{
        PermissionDecision, PermissionEffect, PermissionOption, PermissionOptionId, PermissionScope,
    };
    use nessa_agent_ports::agent_execution::permissions::REMEMBER_ALLOW;

    fn option(id: &str, effect: PermissionEffect) -> PermissionOption {
        PermissionOption::new(
            PermissionOptionId::new(id).unwrap(),
            id,
            PermissionDecision::new(effect, PermissionScope::request()),
        )
        .unwrap()
    }

    #[test]
    fn full_answers_with_the_first_allow_nothing_remembers() {
        let choices = [
            option("deny", PermissionEffect::Deny),
            option("always", PermissionEffect::Allow).kept_by_the_harness(),
            option(REMEMBER_ALLOW, PermissionEffect::Allow),
            option("once", PermissionEffect::Allow),
        ];
        assert_eq!(once_allow(&choices).map(|id| id.as_str()), Some("once"));
    }

    #[test]
    fn a_review_offering_only_remembered_allows_stays_the_persons() {
        let choices = [
            option("always", PermissionEffect::Allow).kept_by_the_harness(),
            option(REMEMBER_ALLOW, PermissionEffect::Allow),
            option("deny", PermissionEffect::Deny),
        ];
        assert_eq!(once_allow(&choices), None);
    }
}
