//! Which SDK session a conversation's agent runs in: the one rule.
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sdk::domain::agent_execution::sessions::SessionId;

/// The SDK session a conversation's agent runs in, named by the
/// conversation's id. Every key the SDK is given for a conversation — its
/// session storage, its provider opens, and so the MCP grants issued for
/// them — and every lookup by one, such as the view's tool UIs, is this.
pub fn conversation_session(id: &ConversationId) -> SessionId {
    SessionId::new(id.to_string()).expect("a conversation id (a UUID) names an SDK session")
}

/// The conversation whose agent runs in `session`, the inverse of
/// [`conversation_session`]; `None` for a session that names no
/// conversation.
pub fn session_conversation(session: &SessionId) -> Option<ConversationId> {
    let id = ConversationId::new(session.as_str()).ok()?;
    (conversation_session(&id) == *session).then_some(id)
}
