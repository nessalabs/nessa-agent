use super::{
    scheduled_messages::Continuation,
    settled_turns::{in_record, invocation, took_it_on, Found},
};
use crate::application::{ConversationCaller, ConversationError, ConversationService};
use nessa_conversation_core::ConversationId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnStanding {
    NoSuchTurn,
    Working {
        waits_for_person: bool,
    },
    Ended {
        turn: String,
        outcome: &'static str,
        text: Option<String>,
    },
}

impl ConversationService {
    pub async fn last_turn_standing(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
    ) -> Result<TurnStanding, ConversationError> {
        self.check_view_access(id, caller).await?;
        let history = self.settled_history(id, caller).await;
        let history = history.ok_or(ConversationError::Unavailable)?;
        match history.last() {
            Some(last) => {
                let last = last.request.execution_id.as_str();
                self.turn_standing(id, caller, last).await
            }
            None => Ok(TurnStanding::NoSuchTurn),
        }
    }

    pub async fn turn_standing(
        &self,
        id: &ConversationId,
        caller: &ConversationCaller,
        turn: &str,
    ) -> Result<TurnStanding, ConversationError> {
        self.check_view_access(id, caller).await?;
        let live = match self.opened(id).await {
            true => self.live_now(id, caller).await?,
            false => None,
        };
        let working = TurnStanding::Working {
            waits_for_person: live
                .as_ref()
                .is_some_and(|live| !live.opened_reviews().is_empty()),
        };
        let still_there = live.as_ref().is_some_and(|live| {
            let state = live.agent.state();
            state.unfinished().iter().any(|one| one.id() == turn)
        });
        if still_there {
            return Ok(working);
        }
        let history = self.history_with(live, id).await;
        let history = history.ok_or(ConversationError::Unavailable)?;
        let Some(mut record) = invocation(&history, turn) else {
            return Ok(TurnStanding::NoSuchTurn);
        };
        loop {
            let Found::Finished(outcome, text) = in_record(&history, record, false) else {
                return Ok(working);
            };
            let Some(last) = took_it_on(&history, record) else {
                return Ok(working);
            };
            let last = last.request.execution_id.as_str();
            let continuation = match outcome {
                "failed" => self.continuation_of(id, last).await?,
                _ => Continuation::NotComing,
            };
            record = match continuation {
                Continuation::Coming => return Ok(working),
                Continuation::Sent(next) => match invocation(&history, &next) {
                    Some(next) => next,
                    None => return Ok(working),
                },
                Continuation::NotComing => {
                    return Ok(TurnStanding::Ended {
                        turn: last.to_owned(),
                        outcome,
                        text,
                    })
                }
            };
        }
    }
}
