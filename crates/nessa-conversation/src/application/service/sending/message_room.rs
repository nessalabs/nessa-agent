use crate::application::SubmittedPersonWords;
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    prompts::{PersonWords, PromptText, UserMessage},
    ExecutionError,
};
use nessa_product_values::message_fits;

pub(super) fn passed_on(
    words: Vec<SubmittedPersonWords>,
) -> Result<Vec<PersonWords>, ExecutionError> {
    words
        .into_iter()
        .map(|words| PersonWords::new(ExecutionId::new(words.turn)?, PromptText::new(words.text)?))
        .collect()
}

pub(super) fn has_room_for(text: &str, words: &[SubmittedPersonWords]) -> bool {
    let Ok(text) = PromptText::new(text) else {
        return true;
    };
    passed_on(words.to_vec())
        .and_then(|words| UserMessage::text_only(text).passing_on(words))
        .is_ok_and(|message| message_fits(message.written_texts()))
}
