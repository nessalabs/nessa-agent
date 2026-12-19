use super::agent_tools::AnswerState;
use super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use crate::application::access_policy::{AutoPickFact, SettleFact};
use crate::application::AskedOf;
use crate::domain::Conversation;
use nessa_auth::domain::PrincipalId;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_protocol::conversation::view::{
    DecisionActor, DecisionSettings, OwnerAsk, SettleKind, Settlement,
};
use nessa_sdk::domain::agent_execution::executions::Initiator;
use tokio::sync::OwnedMutexGuard;

use super::turn_origins::TurnOrigin;

pub(super) struct SettlingAsk {
    ask_id: String,
    settlement: Settlement,
    _asked: AskedOf,
    writes: OwnedMutexGuard<()>,
}

impl SettlingAsk {
    pub(super) fn into_parts(self) -> (String, Settlement, OwnedMutexGuard<()>) {
        (self.ask_id, self.settlement, self.writes)
    }
}

pub(super) fn settlement_of(
    origin: Option<&TurnOrigin>,
    expected: Option<&str>,
    spoken: bool,
    returns_ask: bool,
) -> Option<Settlement> {
    let by = match origin? {
        TurnOrigin::AutoPick => DecisionActor::AutoPick,
        TurnOrigin::Person { .. } => match (expected, spoken) {
            (None, _) => DecisionActor::Chat,
            (Some(_), true) => DecisionActor::Voice,
            (Some(_), false) => DecisionActor::Pill,
        },
        _ => return None,
    };
    let kind = if returns_ask {
        SettleKind::Returned
    } else {
        SettleKind::Decided
    };
    Some(Settlement { by, kind })
}

impl ConversationService {
    pub(super) async fn settle_waiting_ask(
        &self,
        thread: &ConversationId,
        settlement: Settlement,
        caller: &ConversationCaller,
        initiator: &Initiator,
        expected: Option<&str>,
    ) -> Result<Option<SettlingAsk>, ConversationError> {
        let writes = self.inner.records.summary_writes().lock(thread).await;
        let summary = match self.inner.summaries.load(thread).await {
            Ok(summary) => summary,
            Err(_)
                if expected.is_none() && settlement == Settlement::decided(DecisionActor::Chat) =>
            {
                return Ok(None)
            }
            Err(error) => return Err(error),
        };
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
        let auto_pick = match settlement.by {
            DecisionActor::AutoPick => Some(self.auto_pick_fact(thread, ask, &sender).await?),
            _ => None,
        };
        let fact = SettleFact {
            actor: settlement.by,
            kind: settlement.kind,
            auto_pick,
        };
        Ok(self
            .access()
            .may_settle(&record, ask.asked_of.as_deref(), &sender, fact)?
            .map(|asked| SettlingAsk {
                ask_id: ask.ask_id.clone(),
                settlement,
                _asked: asked,
                writes,
            }))
    }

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
            .decisions
            .into_iter()
            .any(|decision| decision.ask.ask_id == ask.ask_id && decision.auto_pick_paused);
        Ok(AutoPickFact::of(
            ask,
            settings,
            paused,
            self.inner.clock.unix_milliseconds(),
        ))
    }

    pub(super) fn auto_pick_due(
        &self,
        record: &Conversation,
        ask: &OwnerAsk,
        answerer: &ConversationCaller,
        settings: DecisionSettings,
        paused: bool,
    ) -> Result<Option<u64>, ConversationError> {
        let Some(deadline) = ask.auto_pick_deadline(settings) else {
            return Ok(None);
        };
        let fact = SettleFact {
            actor: DecisionActor::AutoPick,
            kind: SettleKind::Decided,
            auto_pick: Some(AutoPickFact::of(ask, settings, paused, deadline)),
        };
        Ok(self
            .access()
            .may_settle(record, ask.asked_of.as_deref(), answerer, fact)?
            .map(|_| deadline))
    }
}
