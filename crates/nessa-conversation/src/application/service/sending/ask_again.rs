use super::super::{
    load_conversation, ConversationCaller, ConversationError, ConversationService, SubmissionMode,
    SubmitFailure, SubmittedMessage, Writer,
};
use nessa_agent_domain::agent_execution::prompts::MessageSender;
use nessa_agent_ports::agent_execution::sessions::CommittedSession;
use nessa_conversation_core::ConversationId;
use nessa_session_view::ask_again::{ask_again_execution, ask_again_text, missed_questions};

impl ConversationService {
    pub async fn ask_again(
        &self,
        id: ConversationId,
        caller: ConversationCaller,
        turn: String,
    ) -> Result<(), ConversationError> {
        caller.actor()?;
        let record = load_conversation(self.inner.metadata.as_ref(), &id)
            .await?
            .ok_or(ConversationError::NotFound)?;
        self.access().admit(&record, &caller)?;
        let Some((committed, order)) = self.committed_if_present_with_order(&id).await? else {
            return Err(ConversationError::InvalidInput);
        };
        let execution = ask_again_execution(&turn);
        if let Some(asked) = asked_before(&committed, &execution) {
            return asked;
        }
        let projection = self.detached(&id, &committed, &order);
        let text = ask_again_text(&missed_questions(projection.view(), &turn))
            .ok_or(ConversationError::InvalidInput)?;
        let submitted = self
            .submit_as(
                id.clone(),
                caller,
                execution.clone(),
                SubmittedMessage {
                    text,
                    ..Default::default()
                },
                SubmissionMode::Queue,
                Writer::Internal,
            )
            .await
            .map_err(SubmitFailure::into_error);
        match submitted {
            Err(ConversationError::IdTaken) => self
                .committed_if_present_with_order(&id)
                .await?
                .and_then(|(committed, _)| asked_before(&committed, &execution))
                .unwrap_or(Err(ConversationError::IdTaken)),
            submitted => submitted.map(|_| ()),
        }
    }
}

fn asked_before(
    committed: &CommittedSession,
    execution: &str,
) -> Option<Result<(), ConversationError>> {
    let asked = committed
        .snapshot()?
        .invocations
        .iter()
        .find(|sent| sent.request.execution_id.as_str() == execution)?;
    Some(match asked.request.user_message.sender() {
        MessageSender::Internal => Ok(()),
        _ => Err(ConversationError::IdTaken),
    })
}
