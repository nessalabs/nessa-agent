use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_conversation_core::ConversationId;

pub fn conversation_session(id: &ConversationId) -> SessionId {
    SessionId::new(id.to_string()).expect("a conversation id (a UUID) names an SDK session")
}
