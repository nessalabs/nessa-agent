use super::super::sending::project_notices::is_notice;
use super::super::sending::turn_origins::owner_wrote;
use super::super::{ConversationError, ConversationService};
use nessa_agent_domain::agent_execution::executions::{Initiator, InvocationStage};
use nessa_agent_ports::agent_execution::sessions::InvocationRecord;
use nessa_conversation_core::ConversationId;

pub const MOST_TURNS_WITHOUT_PERSON: usize = 10;

pub const WAITS_FOR_PERSON: &str = "waits_for_person";
pub const OWN_WORDS_ONLY: &str = "own_words_only";

pub(super) fn messages_its_project(
    source: &ConversationId,
    target: Option<&ConversationId>,
    initiator: &Initiator,
) -> bool {
    matches!(initiator, Initiator::Agent(_)) && target.is_some_and(|target| target != source)
}

impl ConversationService {
    pub(super) async fn waits_for_person(
        &self,
        lead: &ConversationId,
        history: &[InvocationRecord],
    ) -> Result<bool, ConversationError> {
        let mut turns = 0;
        for record in history.iter().rev() {
            if is_notice(lead, record)
                || owner_wrote(
                    record.initiation.initiator(),
                    &self.turn_origin(lead, record).await?,
                )
            {
                return Ok(false);
            }
            let ran = record
                .scheduling
                .iter()
                .any(|event| event.stage == InvocationStage::Running);
            if ran && record.resumed_from.is_none() {
                turns += 1;
            }
            if turns > MOST_TURNS_WITHOUT_PERSON {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
