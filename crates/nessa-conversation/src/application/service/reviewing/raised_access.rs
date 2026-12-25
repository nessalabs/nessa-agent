//! Raising a conversation to Full settles what it already asks.
//!
//! Full means the agent runs commands without asking. A review the agent
//! opened before the raise still waits on the person, and the turn waits on
//! it, so the raise would not reach the very call that made the person raise
//! it. The raise is the person's answer to what is waiting: once the agent has
//! taken Full, every review its running turn still waits on is allowed once,
//! and the answer is recorded as the mode's (`ApprovalBasis::Mode`, "full")
//! for the person who raised it. It is allowed once, never remembered: a call
//! the harness still asks for under Full (a write to its own settings, say)
//! asks again next time.
//!
//! ```text
//! setApprovalMode(full) ──▶ agent acknowledges Full ──▶ committed
//!   ──▶ for each review the agent still waits on (oldest first):
//!         its first allow option that is not remembered ──▶ answered
//!   ──▶ the turn carries on; its next calls are decided at Full
//! ```
//!
//! Only the agent's own reviews: an MCP app's review is the gateway's own
//! policy, which Full does not lift. Only a raise to Full: Auto still lets the
//! agent's classifier ask, so a review open under Ask stays the person's.
//!
//! An answer is audited like the person's own. One that fails — its audit
//! above all — fails the raise as the person's answer would fail, after the
//! other reviews are tried: the mode the agent took stays taken, but the
//! raise never reports success over an answer that could not be audited.
//! The reviews it could not answer are kept under its request id
//! ([`UnsettledRaise`]), so a replay of that same request (a lost reply, a
//! retry) tries them again and reports what still fails, rather than
//! answering the saved mode alone.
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

/// The mode name an answer made by raising to Full is recorded under.
const FULL_ACCESS: &str = "full";

const SAVED_WAIT: Duration = Duration::from_secs(2);
const SAVED_AGAIN: Duration = Duration::from_millis(20);

/// The option Full answers `review` with: its first allow for this request
/// alone, the card's Allow once — never a Nessa rule it would remember, nor a
/// choice the harness keeps past this request (an `allow_always`), whatever
/// order the harness lists them in. `None` when it offers no such allow, and
/// the review stays the person's.
pub(in crate::application::service) fn allowed_once(
    review: &PendingReview,
) -> Option<&PermissionOptionId> {
    once_allow(review.options.choices())
}

fn once_allow(choices: &[PermissionOption]) -> Option<&PermissionOptionId> {
    once_option(choices, PermissionEffect::Allow).map(PermissionOption::id)
}

/// The review keys a raise to Full could not answer, under that raise's
/// request id: held with the live conversation, whose agent holds the
/// reviews, and replaced by each raise.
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

/// Allows once every review `live`'s agent still waits on, for `actor`'s raise
/// to Full under `request_id`, and says how many it allowed. A review
/// answered or gone meanwhile is stale and skipped.
///
/// # Errors
/// The first answer that failed otherwise (an audit failure, say), as
/// [`ConversationError::PermissionAnswer`], once every review was tried.
/// The reviews it failed are kept for a replay of `request_id`.
pub(in crate::application::service) async fn allow_waiting_reviews(
    id: &ConversationId,
    live: &LiveConversation,
    actor: &ActionContext,
    request_id: &str,
) -> Result<usize, ConversationError> {
    allow_reviews(id, live, actor, request_id, None).await
}

/// A replay of the raise under `request_id`: tries again the reviews it could
/// not answer, those still waiting, and reports as the raise did. Nothing
/// kept for it (all answered, or another raise since) is `Ok(0)`.
///
/// # Errors
/// As [`allow_waiting_reviews`].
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
    let reviews = live.handle.acting_as(actor.clone().into()).reviews();
    let deadline = clock::now() + SAVED_WAIT;
    let mut allowed = 0;
    let mut failed = None;
    let mut unsettled = Vec::new();
    let mut tried = HashSet::new();
    loop {
        let snapshot = live.agent.session_manager().snapshot().await;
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
