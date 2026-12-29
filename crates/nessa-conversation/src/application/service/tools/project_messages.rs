use super::super::sending::project_notices::is_notice;
use super::super::sending::turn_origins::owner_wrote;
use super::super::{ConversationError, ConversationService};
use crate::application::AgentToolSource;
use nessa_agent_domain::agent_execution::executions::{ExecutionId, Initiator, InvocationStage};
use nessa_agent_ports::agent_execution::sessions::{
    InvocationRecord, NoteDelivery, NoteRecord, NoteState,
};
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
    pub async fn leave_agent_note(
        &self,
        source: &AgentToolSource,
        target: ConversationId,
        text: String,
    ) -> Result<(NoteRecord, NoteState), ConversationError> {
        if !source.owner_initiated() {
            self.check_project_message(source, &target).await?;
        }
        self.leave_note(
            target,
            source.caller(),
            Initiator::Agent(source.author()?),
            text,
            NoteDelivery::RecordOnly,
        )
        .await
    }

    pub(super) async fn person_wrote(
        &self,
        chat: &ConversationId,
        history: &[InvocationRecord],
        turn: &ExecutionId,
    ) -> Result<bool, ConversationError> {
        let mut records = history.iter();
        let Some(record) = records.find(|record| &record.request.execution_id == turn) else {
            return Ok(false);
        };
        let origin = self.turn_origin(chat, record).await?;
        Ok(owner_wrote(record.initiation.initiator(), &origin))
    }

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
