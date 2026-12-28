//! One agreement rule for a turn's saved initiation and message sender.
use nessa_agent_domain::agent_execution::{
    executions::{Initiation, Initiator},
    prompts::{MessageSender, UserMessage},
};

pub fn validate_message_author(
    initiation: &Initiation,
    message: &UserMessage,
) -> Result<(), &'static str> {
    if !message.person_words().is_empty() && !matches!(message.sender(), MessageSender::Agent(_)) {
        return Err("only an agent's message passes on the person's words");
    }
    match (initiation.initiator(), message.sender()) {
        (Initiator::Agent(source), MessageSender::Agent(sender)) if source == sender => Ok(()),
        (Initiator::Agent(_), _) | (_, MessageSender::Agent(_)) => {
            Err("agent message sender and initiation disagree")
        }
        _ => Ok(()),
    }
}
