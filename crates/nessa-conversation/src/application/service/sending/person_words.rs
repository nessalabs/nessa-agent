use super::super::ConversationService;
use crate::application::{AgentToolSource, SubmittedPersonWords};
use nessa_agent_domain::agent_execution::prompts::{PersonWords, UserMessage};
use nessa_projection::words_of_person;

const THIS_TURN: &str = "current";

#[derive(Debug, PartialEq, Eq)]
pub enum PersonWordsRefused {
    TooMany,
    Repeated(String),
    NotTheirs(String),
    TooLong(String),
    Unavailable,
}

impl PersonWordsRefused {
    pub fn code(&self) -> String {
        match self {
            Self::TooMany => format!(
                "invalid_request: attach takes at most {} turns",
                UserMessage::MAX_PERSON_WORDS
            ),
            Self::Repeated(turn) => format!("invalid_request: attach names {turn} twice"),
            Self::NotTheirs(turn) => format!(
                "not_the_persons_message: {turn} is not text the person wrote in this chat; \
                 find the turnId of one with read_transcript, or send without it"
            ),
            Self::TooLong(turn) => format!(
                "persons_message_too_long: the message of {turn} is over {} bytes and is \
                 never cut; send without it and say what it asks",
                PersonWords::MAX_TEXT_BYTES
            ),
            Self::Unavailable => "command_unavailable".into(),
        }
    }
}

impl ConversationService {
    pub async fn person_words(
        &self,
        source: &AgentToolSource,
        named: &[String],
    ) -> Result<Vec<SubmittedPersonWords>, PersonWordsRefused> {
        if named.is_empty() {
            return Ok(Vec::new());
        }
        if named.len() > UserMessage::MAX_PERSON_WORDS {
            return Err(PersonWordsRefused::TooMany);
        }
        let live = self
            .live(&source.source)
            .await
            .ok_or(PersonWordsRefused::Unavailable)?;
        let snapshot = live
            .agent
            .session()
            .snapshot()
            .await
            .ok_or(PersonWordsRefused::Unavailable)?;
        let mut words: Vec<SubmittedPersonWords> = Vec::with_capacity(named.len());
        for name in named {
            let turn = if name == THIS_TURN {
                source.execution()
            } else {
                name
            };
            if words.iter().any(|earlier| earlier.turn == turn) {
                return Err(PersonWordsRefused::Repeated(name.clone()));
            }
            let text = snapshot
                .invocations
                .iter()
                .find(|record| record.request.execution_id.as_str() == turn)
                .filter(|record| record.actor.principal_id() == source.asked_of.as_str())
                .and_then(words_of_person)
                .ok_or_else(|| PersonWordsRefused::NotTheirs(name.clone()))?;
            if text.len() > PersonWords::MAX_TEXT_BYTES {
                return Err(PersonWordsRefused::TooLong(name.clone()));
            }
            words.push(SubmittedPersonWords {
                turn: turn.to_owned(),
                text: text.to_owned(),
            });
        }
        Ok(words)
    }
}
