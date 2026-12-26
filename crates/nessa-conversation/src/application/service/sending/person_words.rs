use super::super::ConversationService;
use super::turn_origins::TurnOrigin;
use crate::application::{AgentToolSource, SubmittedPersonWords};
use nessa_agent_domain::agent_execution::{
    executions::Initiator,
    prompts::{PersonWords, UserMessage},
};
use nessa_agent_ports::agent_execution::sessions::InvocationRecord;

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
            let not_theirs = || PersonWordsRefused::NotTheirs(name.clone());
            let named = if name == THIS_TURN {
                source.execution()
            } else {
                name
            };
            let record = first_sent(&snapshot.invocations, named).ok_or_else(not_theirs)?;
            let turn = record.request.execution_id.as_str();
            if words.iter().any(|earlier| earlier.turn == turn) {
                return Err(PersonWordsRefused::Repeated(name.clone()));
            }
            if !self.wrote(source, record).await? {
                return Err(not_theirs());
            }
            let text = record.request.user_message.text_str();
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

    async fn wrote(
        &self,
        source: &AgentToolSource,
        record: &InvocationRecord,
    ) -> Result<bool, PersonWordsRefused> {
        if record.actor.principal_id() != source.asked_of.as_str()
            || !matches!(record.initiation.initiator(), Initiator::Owner)
            || record.request.user_message.text_str().trim().is_empty()
        {
            return Ok(false);
        }
        self.turn_origin(&source.source, record)
            .await
            .map(|origin| matches!(origin, TurnOrigin::Person { .. }))
            .map_err(|_| PersonWordsRefused::Unavailable)
    }
}

fn first_sent<'a>(history: &'a [InvocationRecord], turn: &str) -> Option<&'a InvocationRecord> {
    let found = |turn: &str| {
        history
            .iter()
            .find(|record| record.request.execution_id.as_str() == turn)
    };
    let mut record = found(turn)?;
    while let Some(source) = &record.resumed_from {
        record = found(source.as_str())?;
    }
    Some(record)
}
