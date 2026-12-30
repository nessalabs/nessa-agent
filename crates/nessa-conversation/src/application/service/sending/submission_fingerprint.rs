use crate::application::{ConversationError, SubmissionMode, SubmittedMessage};
use nessa_session_view::view::is_interaction_key;
use sha2::{Digest, Sha256};

pub(in crate::application::service) fn submission_fingerprint(
    execution_id: &str,
    message: &SubmittedMessage,
    mode: SubmissionMode,
) -> Result<[u8; 32], ConversationError> {
    let mut canonical = serde_json::to_value(&(
        execution_id,
        match mode {
            SubmissionMode::Queue => "queue",
            SubmissionMode::Steer => "steer",
        },
        message.text.as_str(),
        message
            .images
            .iter()
            .map(|image| (image.digest.as_str(), image.media_type.as_str(), image.size))
            .collect::<Vec<_>>(),
        message
            .files
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
    ))
    .map_err(|_| ConversationError::InvalidInput)?;
    if !message.uploads.is_empty() {
        let uploads = serde_json::to_value(
            message
                .uploads
                .iter()
                .map(|file| {
                    (
                        file.digest.as_str(),
                        file.media_type.as_str(),
                        file.size,
                        file.name.as_str(),
                    )
                })
                .collect::<Vec<_>>(),
        )
        .map_err(|_| ConversationError::InvalidInput)?;
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(uploads);
    }
    if let Some(artifact) = &message.artifact {
        let artifact = serde_json::to_value((
            "artifact",
            artifact.artifact.as_str(),
            artifact.version,
            artifact.quote.as_deref(),
            artifact.comment.as_deref(),
        ))
        .map_err(|_| ConversationError::InvalidInput)?;
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(artifact);
    }
    if let Some(press) = &message.press {
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(serde_json::json!([
                "press",
                press.view().to_string(),
                press.version().to_string(),
                press.action(),
                press.words()
            ]));
    }
    if !message.person_words.is_empty() {
        let words = message
            .person_words
            .iter()
            .map(|words| (words.turn.as_str(), words.text.as_str()))
            .collect::<Vec<_>>();
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(serde_json::json!(["person_words", words]));
    }
    if let Some(ask_id) = &message.expected_ask_id {
        if !is_interaction_key(ask_id) {
            return Err(ConversationError::InvalidInput);
        }
        let ask = if message.returns_ask {
            serde_json::json!(["return", ask_id])
        } else {
            serde_json::json!(["ask", ask_id])
        };
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(ask);
    } else if message.returns_ask {
        return Err(ConversationError::InvalidInput);
    }
    if let Some(ask_id) = &message.follow_up_of {
        if message.expected_ask_id.is_some() || !is_interaction_key(ask_id) {
            return Err(ConversationError::InvalidInput);
        }
        canonical
            .as_array_mut()
            .ok_or(ConversationError::InvalidInput)?
            .push(serde_json::json!(["follow_up", ask_id]));
    }
    let canonical = serde_json::to_vec(&canonical).map_err(|_| ConversationError::InvalidInput)?;
    let mut digest = Sha256::new();
    digest.update(b"nessa.conversation.submit\0");
    digest.update(canonical);
    Ok(digest.finalize().into())
}
