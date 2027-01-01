use super::super::tools::agent_tools::AnswerState;
use super::super::{load_conversation, ConversationCaller, ConversationError, ConversationService};
use crate::application::access_policy::{
    easy_choice, AutoPickFact, HelperSettleFact, SettleFact, VoiceSettleFact,
};
use crate::application::AskedOf;
use crate::domain::Conversation;
use nessa_agent_domain::agent_execution::executions::Initiator;
use nessa_agent_domain::agent_execution::prompts::{AnsweredAsk, UserMessage};
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation_core::ConversationId;
use nessa_product_values::message_fits;
use nessa_session_view::view::{
    DecisionActor, DecisionSettings, OwnerAsk, SettleKind, Settlement, MAX_ASK_CHOICES,
    MAX_ASK_LABEL_BYTES, MAX_ASK_QUESTION_BYTES,
};
use tokio::sync::OwnedMutexGuard;

use super::super::sending::turn_origins::TurnOrigin;

const _: () = assert!(
    AnsweredAsk::MAX_QUESTION_BYTES == MAX_ASK_QUESTION_BYTES
        && AnsweredAsk::MAX_OPTION_BYTES == MAX_ASK_LABEL_BYTES
        && AnsweredAsk::MAX_OPTIONS == MAX_ASK_CHOICES,
    "a message keeps any question an agent may ask"
);

pub(in crate::application::service) struct SettlingAsk {
    ask_id: String,
    settlement: Settlement,
    answered: Option<AnsweredAsk>,
    _asked: AskedOf,
    writes: OwnedMutexGuard<()>,
}

impl SettlingAsk {
    pub(in crate::application::service) fn into_parts(
        self,
    ) -> (String, Settlement, OwnedMutexGuard<()>) {
        (self.ask_id, self.settlement, self.writes)
    }
}

pub(in crate::application::service) fn settlement_of(
    origin: Option<&TurnOrigin>,
    expected: Option<&str>,
    spoken: bool,
    returns_ask: bool,
) -> Option<Settlement> {
    let by = match origin? {
        TurnOrigin::AutoPick => DecisionActor::AutoPick,
        TurnOrigin::DecisionHelper => DecisionActor::Helper,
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

fn answered_by(ask: &OwnerAsk, text: &str, kind: SettleKind) -> Option<AnsweredAsk> {
    let picked = match kind {
        SettleKind::Decided => ask.named_choice(text),
        SettleKind::Returned => return None,
    };
    AnsweredAsk::new(
        &ask.ask_id,
        &ask.question,
        ask.choices.iter().map(|choice| choice.label.as_str()),
        picked.and_then(|at| u8::try_from(at).ok()),
    )
    .ok()
}

pub(in crate::application::service) fn answering(
    message: UserMessage,
    saved: Option<&UserMessage>,
    settling: Option<&SettlingAsk>,
) -> UserMessage {
    let answered = match saved {
        Some(saved) => saved.answered(),
        None => settling.and_then(|settling| settling.answered.as_ref()),
    };
    match message.clone().answering(answered.cloned()) {
        whole if message_fits(whole.written_texts()) => whole,
        _ => message,
    }
}

pub(in crate::application::service) struct SettleAttempt<'a> {
    pub settlement: Settlement,
    pub caller: &'a ConversationCaller,
    pub initiator: &'a Initiator,
    pub expected: Option<&'a str>,
    pub text: &'a str,
    pub voice_grant_id: Option<&'a str>,
}

impl ConversationService {
    pub(in crate::application::service) async fn settle_waiting_ask(
        &self,
        thread: &ConversationId,
        attempt: SettleAttempt<'_>,
    ) -> Result<Option<SettlingAsk>, ConversationError> {
        let SettleAttempt {
            settlement,
            caller,
            initiator,
            expected,
            text,
            voice_grant_id,
        } = attempt;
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
        let project_id = self.project_id_of(thread).await?;
        let auto_pick = match settlement.by {
            DecisionActor::AutoPick => Some(
                self.auto_pick_fact(thread, &project_id, ask, &sender)
                    .await?,
            ),
            _ => None,
        };
        let voice = match settlement.by {
            DecisionActor::Voice => {
                let grant_live = voice_grant_id.is_some_and(|grant_id| {
                    ask.shown_at_ms.is_some()
                        && self.voice_grant_live(
                            &sender.organization_id,
                            &sender.principal_id,
                            grant_id,
                        )
                });
                Some(VoiceSettleFact::of(ask, text, grant_live))
            }
            _ => None,
        };
        let stale_rule_basis = self
            .has_stale_rule_basis(record.organization(), &project_id, record.owner(), ask)
            .await?;
        let helper = match settlement.by {
            DecisionActor::Helper => {
                let flags = self
                    .inner
                    .summaries
                    .helper_settings(
                        &sender.organization_id,
                        &sender.principal_id,
                        Some(&project_id),
                    )
                    .await?
                    .effective();
                Some(HelperSettleFact {
                    send_back_on: flags.send_back,
                    answer_on: flags.helper_answers(),
                    choice_easy: easy_choice(ask, text),
                    access: ask.access.is_some(),
                })
            }
            _ => None,
        };
        let fact = SettleFact {
            actor: settlement.by,
            kind: settlement.kind,
            ask_kind: ask.kind,
            stale_rule_basis,
            still_screening: ask.shown_at_ms.is_none(),
            auto_pick,
            voice,
            helper,
        };
        Ok(self
            .access()
            .may_settle(&record, ask.asked_of.as_deref(), &sender, fact)?
            .map(|asked| SettlingAsk {
                ask_id: ask.ask_id.clone(),
                settlement,
                answered: answered_by(ask, text, settlement.kind),
                _asked: asked,
                writes,
            }))
    }

    async fn auto_pick_fact(
        &self,
        thread: &ConversationId,
        project_id: &str,
        ask: &OwnerAsk,
        sender: &ConversationCaller,
    ) -> Result<AutoPickFact, ConversationError> {
        let settings = self
            .auto_pick_settings(&sender.organization_id, &sender.principal_id, project_id)
            .await?;
        let stored = self
            .inner
            .summaries
            .decisions(thread)
            .await?
            .decisions
            .into_iter()
            .find(|decision| decision.ask.ask_id == ask.ask_id);
        let paused = stored
            .as_ref()
            .is_some_and(|decision| decision.auto_pick_paused)
            || self.voice_lease_live(&sender.organization_id, &sender.principal_id);
        let mut effective = stored.map_or_else(|| ask.clone(), |decision| decision.ask);
        effective.call_pause_ended_at_ms =
            nessa_conversation_core::decision_voice_lease::effective_pause_end_ms(
                effective.call_pause_ended_at_ms,
                self.voice_lease_expired_end_ms(&sender.organization_id, &sender.principal_id),
            );
        Ok(AutoPickFact::of(
            &effective,
            settings,
            paused,
            self.inner.clock.unix_milliseconds(),
        ))
    }

    pub(in crate::application::service) async fn auto_pick_settings(
        &self,
        organization: &OrganizationId,
        person: &PrincipalId,
        project_id: &str,
    ) -> Result<DecisionSettings, ConversationError> {
        Ok(self
            .inner
            .summaries
            .helper_settings(organization, person, Some(project_id))
            .await?
            .effective()
            .auto_pick())
    }

    pub(in crate::application::service) async fn auto_pick_due(
        &self,
        record: &Conversation,
        ask: &OwnerAsk,
        answerer: &ConversationCaller,
        paused: bool,
    ) -> Result<Option<u64>, ConversationError> {
        let project_id = self.project_id_of(record.id()).await?;
        let settings = self
            .auto_pick_settings(
                &answerer.organization_id,
                &answerer.principal_id,
                &project_id,
            )
            .await?;
        let lease_live = self.voice_lease_live(&answerer.organization_id, &answerer.principal_id);
        let mut effective = ask.clone();
        effective.call_pause_ended_at_ms =
            nessa_conversation_core::decision_voice_lease::effective_pause_end_ms(
                effective.call_pause_ended_at_ms,
                self.voice_lease_expired_end_ms(&answerer.organization_id, &answerer.principal_id),
            );
        let Some(deadline) = effective.auto_pick_deadline(settings) else {
            return Ok(None);
        };
        let stale_rule_basis = self
            .has_stale_rule_basis(
                record.organization(),
                &project_id,
                record.owner(),
                &effective,
            )
            .await?;
        let fact = SettleFact {
            actor: DecisionActor::AutoPick,
            kind: SettleKind::Decided,
            ask_kind: effective.kind,
            stale_rule_basis,
            still_screening: effective.shown_at_ms.is_none(),
            auto_pick: Some(AutoPickFact::of(
                &effective,
                settings,
                paused || lease_live,
                deadline,
            )),
            voice: None,
            helper: None,
        };
        Ok(self
            .access()
            .may_settle(record, effective.asked_of.as_deref(), answerer, fact)?
            .map(|_| deadline))
    }

    pub(in crate::application::service) fn voice_grant_live(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        grant_id: &str,
    ) -> bool {
        self.inner
            .reviewing
            .voice_lease
            .as_ref()
            .is_some_and(|authority| authority.grant_live(organization, principal, grant_id))
    }

    pub(in crate::application::service) fn voice_lease_live(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> bool {
        self.inner
            .reviewing
            .voice_lease
            .as_ref()
            .is_some_and(|authority| authority.lease_live(organization, principal))
    }

    pub(in crate::application::service) fn voice_lease_expired_end_ms(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) -> Option<u64> {
        self.inner
            .reviewing
            .voice_lease
            .as_ref()
            .and_then(|authority| authority.expired_lease_end_ms(organization, principal))
    }

    pub async fn voice_lease_started(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
    ) {
        if let Ok(waiting) = self
            .inner
            .summaries
            .waiting_asks_for_person(organization, principal)
            .await
        {
            for entry in waiting {
                self.inner.live_changes.publish(&entry.conversation);
            }
        }
        self.wake_auto_pick();
    }

    pub async fn record_call_pause_ended(
        &self,
        organization: &OrganizationId,
        principal: &PrincipalId,
        ended_at_ms: u64,
    ) -> Result<(), ConversationError> {
        let affected = self
            .inner
            .summaries
            .stamp_call_pause_ended(organization, principal, ended_at_ms)
            .await?;
        for conversation in affected {
            self.inner.live_changes.publish(&conversation);
        }
        self.wake_auto_pick();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_agent_domain::agent_execution::prompts::PromptText;
    use nessa_product_values::{json_bytes, limits::MAX_MESSAGE_JSON_BYTES};

    #[test]
    fn spec_dset_012_a_message_keeps_the_question_only_where_both_fit() {
        let asked = AnsweredAsk::new(&"a".repeat(32), "Which?", ["One", "Two"], None).unwrap();
        let written = |length| UserMessage::text_only(PromptText::new("x".repeat(length)).unwrap());
        let saved = written(1).answering(Some(asked.clone()));
        let beside: usize = saved.written_texts().skip(1).map(json_bytes).sum();
        let room = MAX_MESSAGE_JSON_BYTES - beside - json_bytes("");
        let kept = answering(written(room), Some(&saved), None);
        assert_eq!(kept.answered(), Some(&asked));
        let full = answering(written(room + 1), Some(&saved), None);
        assert_eq!(full, written(room + 1));
    }
}
