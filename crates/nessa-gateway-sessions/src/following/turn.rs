use super::{
    parts::text_in_parts,
    trying::Patience,
    view::{not_read, service, watched},
};
use async_trait::async_trait;
use nessa_agent_ports::agent_execution::sessions::{ChangeWatchState, CommittedChangeWatch};
use nessa_contract_sessions::shapes::{TurnFollowed, TurnOutcome, TurnState};
use nessa_conversation::application::{
    ConversationCaller, ConversationError, ConversationService, TurnStanding, WatchRecords,
};
use nessa_gateway_follows::{Followed, NotRead, Place, Read, Refusal, Then, Woken};
use nessa_gateway_frame::follows::Admitted;
use nessa_product_values::{limits::FOLLOW_ASK_AGAIN_MS, shapes::FollowErrorCode, SharedRefusal};
use nessa_session_view::domain::ConversationId;
use serde::{de::IntoDeserializer, Deserialize};
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

const GATHERS: Duration = Duration::from_millis(250);
const LOOK_AGAIN: Duration = Duration::from_millis(FOLLOW_ASK_AGAIN_MS);

struct Kept {
    service: Arc<ConversationService>,
    records: CommittedChangeWatch,
    live: watch::Receiver<u64>,
}

pub struct OneTurn {
    conversation: ConversationId,
    turn: String,
    kept: Result<Kept, NotRead>,
    patience: Patience,
    ended: bool,
}

impl OneTurn {
    pub fn new(
        service_opt: Option<&Arc<ConversationService>>,
        record_watches: Option<&Arc<dyn WatchRecords>>,
        conversation: ConversationId,
        turn: String,
    ) -> Self {
        Self {
            kept: kept(service_opt, record_watches, &conversation),
            conversation,
            turn,
            patience: Patience::default(),
            ended: false,
        }
    }
}

fn kept(
    service_opt: Option<&Arc<ConversationService>>,
    record_watches: Option<&Arc<dyn WatchRecords>>,
    conversation: &ConversationId,
) -> Result<Kept, NotRead> {
    let service = service(service_opt)?.clone();
    Ok(Kept {
        records: watched(record_watches, conversation)?,
        live: service.live_changes_unseen(conversation),
        service,
    })
}

#[async_trait]
impl Followed for OneTurn {
    type Caller = Admitted<ConversationCaller>;
    type Change = TurnFollowed;

    async fn changed(&mut self) -> Woken {
        let Ok(kept) = &mut self.kept else {
            return Woken::Closed;
        };
        if self.ended {
            return std::future::pending().await;
        }
        let changed = tokio::select! {
            records = kept.records.changed() => records == ChangeWatchState::Dirty,
            live = kept.live.changed() => live.is_ok(),
        };
        if changed {
            Woken::Changed
        } else {
            Woken::Closed
        }
    }

    async fn read(
        &mut self,
        caller: &Admitted<ConversationCaller>,
        _: Option<&Place>,
    ) -> Result<Read<TurnFollowed>, NotRead> {
        let kept = self.kept.as_ref().map_err(Clone::clone)?;
        let standing = kept
            .service
            .turn_standing(&self.conversation, &caller.proof, &self.turn)
            .await;
        let standing = standing.map_err(|error: ConversationError| {
            let later = self.patience.later(&error);
            later.unwrap_or_else(|| not_read(&error))
        })?;
        self.patience.over();
        match standing {
            TurnStanding::NoSuchTurn => Err(NotRead::Refused(Refusal {
                code: FollowErrorCode::TurnNotFound.as_str(),
                details: None,
            })),
            TurnStanding::Working { waits_for_person } => Ok(working(waits_for_person)),
            TurnStanding::Ended {
                turn,
                outcome,
                text,
            } => {
                let told = ended(&turn, outcome, text)?;
                self.ended = true;
                Ok(told)
            }
        }
    }

    fn gathers(&self) -> Duration {
        GATHERS
    }
}

fn working(waits_for_person: bool) -> Read<TurnFollowed> {
    let state = if waits_for_person {
        TurnState::WaitingForPerson
    } else {
        TurnState::Working
    };
    Read {
        then: Then::Rest {
            place: None,
            facts: Vec::new(),
            look_again: Some(LOOK_AGAIN),
        },
        ..Read::picture(TurnFollowed {
            state,
            turn_id: None,
            outcome: None,
            text: None,
        })
    }
}

fn ended(turn: &str, outcome: &str, text: Option<String>) -> Result<Read<TurnFollowed>, NotRead> {
    let known: Result<_, serde::de::value::Error> =
        TurnOutcome::deserialize(outcome.into_deserializer());
    let known = known.map_err(|_| {
        tracing::error!(
            outcome,
            "a turn ended in a way the protocol has no word for"
        );
        NotRead::Again(Some(SharedRefusal::Unavailable.into()))
    })?;
    let part = |text| TurnFollowed {
        state: TurnState::Ended,
        turn_id: Some(turn.to_owned()),
        outcome: Some(known),
        text,
    };
    Ok(match text {
        None => Read::picture(part(None)),
        Some(text) => {
            let parts = text_in_parts(&text);
            Read::whole(parts.into_iter().map(|text| part(Some(text))).collect())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_answer_001_every_outcome_the_history_has_is_told_by_its_name() {
        for outcome in [
            "completed",
            "output_limit",
            "request_limit",
            "refused",
            "cancelled",
            "failed",
        ] {
            let read = ended("t", outcome, None).unwrap();
            let told = serde_json::to_value(&read.changes[0].change).unwrap();
            assert_eq!(
                told,
                serde_json::json!({"state": "ended", "turnId": "t", "outcome": outcome})
            );
        }
        assert!(ended("t", "unheard of", None).is_err());
    }

    #[test]
    fn spec_answer_003_a_long_answer_is_told_in_parts_that_join_to_it() {
        let text = "é\"\n\u{1}x".repeat(30_000);
        let read = ended("t", "completed", Some(text.clone())).unwrap();
        assert!(read.start && read.changes.len() > 2);
        let joined: String = read
            .changes
            .into_iter()
            .map(|row| row.change.text.unwrap())
            .collect();
        assert_eq!(joined, text);
    }
}
