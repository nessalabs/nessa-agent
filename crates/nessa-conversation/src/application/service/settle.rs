//! `decision.settle`: the one path an agent's ask to its owner ends through
//! when an answer is sent to the agent. A message the person typed, an
//! answer from the decision page or a voice call that names its ask, and
//! auto-pick's recommended choice are all submissions, and each settles
//! the waiting ask here, in two steps under the chat's summary lock:
//!
//! 1. [`ConversationService::settle_waiting_ask`] takes the lock, repairs an
//!    answer a restart left in flight ([`AnswerState`]), and asks the Cedar
//!    action `decision.settle` whether this writer may end this ask now.
//!    The yes ([`SettlingAsk`]) holds the lock, and the submission binds
//!    its answer to the ask (`answer_attempt`) before the agent is asked.
//! 2. Once the agent took the message, the summary write that records it
//!    settles the ask as decided by that writer; a message the chat refused
//!    before taking it leaves the binding undelivered, and the ask waits
//!    again. The lock is held from step 1 to that write, so a second writer
//!    waits and then finds the ask settled.
//!
//! A newer ask replacing a waiting one and a person losing the chat are
//! one-step settlements written under the same lock (`after_asking`,
//! `withdrawing`). The statechart is
//! `docs/state/services/gateway/decision-settlement.md`.
use super::agent_tools::AnswerState;
use super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use crate::application::access_policy::{AutoPickFact, SettleFact};
use crate::application::AskedOf;
use nessa_auth::domain::PrincipalId;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::view::{AskUndo, AutoPick, DecisionActor, OwnerAsk};
use nessa_sdk::domain::agent_execution::executions::Initiator;
use tokio::sync::OwnedMutexGuard;

use super::turn_origins::TurnOrigin;

/// A writer's yes from `decision.settle` for the ask waiting now, holding
/// the chat's summary lock until the submission settles it or gives up.
pub(super) struct SettlingAsk {
    ask_id: String,
    actor: DecisionActor,
    _asked: AskedOf,
    writes: OwnedMutexGuard<()>,
}

impl SettlingAsk {
    pub(super) fn into_parts(self) -> (String, DecisionActor, OwnedMutexGuard<()>) {
        (self.ask_id, self.actor, self.writes)
    }
}

/// Which writer a submission is, by how it arrived: auto-pick's own turn,
/// or a person's, naming its ask (from the decision page, or spoken in a
/// voice call) or not (typed in the chat). `None` for anything else, which
/// settles nothing.
pub(super) fn settle_actor(
    origin: Option<&TurnOrigin>,
    expected: Option<&str>,
    spoken: bool,
) -> Option<DecisionActor> {
    match origin? {
        TurnOrigin::AutoPick => Some(DecisionActor::AutoPick),
        TurnOrigin::Person { .. } => Some(match (expected, spoken) {
            (None, _) => DecisionActor::Chat,
            (Some(_), true) => DecisionActor::Voice,
            (Some(_), false) => DecisionActor::Pill,
        }),
        _ => None,
    }
}

impl ConversationService {
    /// Step 1 of settling: the ask waiting in `thread`, if `actor` may end
    /// it now. With `expected`, only that ask; auto-pick always names its
    /// ask. `None` when nothing waits, the ask is another one, an answer is
    /// already bound and delivered, or the policy says no.
    ///
    /// # Errors
    /// `Unavailable` when an answer a restart left in flight cannot yet be
    /// told delivered or not, or the policy could not decide; the stores'
    /// own errors.
    pub(super) async fn settle_waiting_ask(
        &self,
        thread: &ConversationId,
        actor: DecisionActor,
        caller: &ConversationCaller,
        initiator: &Initiator,
        expected: Option<&str>,
    ) -> Result<Option<SettlingAsk>, ConversationError> {
        let writes = self.inner.records.summary_writes().lock(thread).await;
        let summary = self.inner.summaries.load(thread).await?;
        let Some(ask) = summary.as_ref().and_then(|summary| summary.ask()) else {
            return Ok(None);
        };
        if expected.is_some_and(|expected| ask.ask_id != expected) {
            return Ok(None);
        }
        match self
            .recover_answer(thread, summary.as_ref(), &writes)
            .await?
        {
            AnswerState::Waiting => {}
            AnswerState::Answered => return Ok(None),
            AnswerState::Unconfirmed => return Err(ConversationError::Unavailable),
        }
        let Some(record) = load_conversation(self.inner.metadata.as_ref(), thread).await? else {
            return Ok(None);
        };
        let sender = match initiator {
            Initiator::Shared(person) => ConversationCaller {
                principal_id: PrincipalId::new(person.person())
                    .map_err(|_| ConversationError::InvalidInput)?,
                ..caller.clone()
            },
            _ => caller.clone(),
        };
        let auto_pick = match actor {
            DecisionActor::AutoPick => Some(self.auto_pick_fact(thread, ask, &sender).await?),
            _ => None,
        };
        let fact = SettleFact {
            actor: actor.as_str(),
            auto_pick,
        };
        Ok(self
            .access()
            .may_settle(&record, ask.asked_of.as_deref(), &sender, fact)?
            .map(|asked| SettlingAsk {
                ask_id: ask.ask_id.clone(),
                actor,
                _asked: asked,
                writes,
            }))
    }

    /// What auto-pick's rule in `decision.settle` reads about `ask`, as
    /// things stand under the summary lock: the person's settings and pause
    /// now, and the time now.
    async fn auto_pick_fact(
        &self,
        thread: &ConversationId,
        ask: &OwnerAsk,
        sender: &ConversationCaller,
    ) -> Result<AutoPickFact, ConversationError> {
        let settings = self
            .inner
            .summaries
            .decision_settings(&sender.organization_id, &sender.principal_id)
            .await?;
        let paused = self
            .inner
            .summaries
            .decisions(thread)
            .await?
            .into_iter()
            .any(|decision| decision.ask.ask_id == ask.ask_id && decision.auto_pick_paused);
        Ok(AutoPickFact {
            agent_allowed: ask.auto_pick == Some(AutoPick::Allowed),
            recommended_easy: ask.recommended_undo() == Some(AskUndo::Easy),
            access: ask.access.is_some(),
            setting_on: settings.auto_pick,
            paused,
            now_ms: self.inner.clock.unix_milliseconds(),
            due_ms: ask.shown_at_ms.map(|shown| {
                shown.saturating_add(u64::from(settings.auto_pick_after_seconds) * 1000)
            }),
        })
    }
}
