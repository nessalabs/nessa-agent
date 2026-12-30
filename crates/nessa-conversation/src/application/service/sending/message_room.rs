use crate::application::SubmittedPersonWords;
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    prompts::{
        ArtifactAsk, LinkedFile, PersonWords, PromptText, UploadedFileReference, UserMessage,
    },
    ExecutionError,
};
use nessa_product_values::{json_bytes, limits::MAX_MESSAGE_JSON_BYTES};

const ATTACHED_ROW_BYTES: usize = 192;

pub(super) fn shows_whole(message: &UserMessage) -> bool {
    let rows = message.images().len()
        + message.uploads().len()
        + message.person_words().len()
        + usize::from(message.press().is_some());
    std::iter::once(message.text_str())
        .chain(message.person_words().iter().map(PersonWords::text))
        .chain(
            message
                .person_words()
                .iter()
                .map(|words| words.turn().as_str()),
        )
        .chain(message.files().iter().map(LinkedFile::path))
        .chain(message.uploads().iter().map(UploadedFileReference::name))
        .chain(message.artifact().and_then(ArtifactAsk::quote))
        .map(json_bytes)
        .fold(rows * ATTACHED_ROW_BYTES, usize::saturating_add)
        <= MAX_MESSAGE_JSON_BYTES
}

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
        .is_ok_and(|message| shows_whole(&message))
}
