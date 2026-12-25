use super::{trace_conversation_index, trace_conversation_read, ConversationError, ConversationId};
use nessa_agent_ports::agent_execution::agents::AgentError;
use nessa_agent_ports::agent_execution::sessions::StorageError;
use std::sync::{Arc, Mutex, PoisonError};

#[test]
fn a_refused_conversation_read_is_traced_with_the_conversation_and_why() {
    let id = ConversationId::new("11111111-1111-4111-8111-111111111111").unwrap();
    let text = captured(|| {
        trace_conversation_read(&id, Some(&ConversationError::Unavailable));
        trace_conversation_read(
            &id,
            Some(&ConversationError::not_started(&AgentError::Storage(
                StorageError::Busy,
            ))),
        );
        trace_conversation_read(
            &id,
            Some(&ConversationError::not_started(&AgentError::Transport(
                "pipe closed".into(),
            ))),
        );
        trace_conversation_index(Some(&ConversationError::Unavailable));
    });
    assert!(text.contains("conversation read asked"), "{text}");
    assert!(text.contains("conversation read refused"), "{text}");
    assert!(
        text.contains("11111111-1111-4111-8111-111111111111"),
        "{text}"
    );
    assert!(text.contains("method=\"sessions.get\""), "{text}");
    assert!(text.contains("subject=\"conversation\""), "{text}");
    assert!(text.contains("code=\"busy\""), "{text}");
    assert!(text.contains("causes=unavailable"), "{text}");
    assert!(text.contains("code=\"agent_operation_failed\""), "{text}");
    assert!(text.contains("causes=storage-busy"), "{text}");
    assert!(text.contains("causes=provider-lost"), "{text}");
    assert!(!text.contains("pipe closed"), "{text}");
    // The index is the list, not a conversation.
    assert!(text.contains("conversation index asked"), "{text}");
    assert!(text.contains("conversation index refused"), "{text}");
    assert!(text.contains("method=\"sessions.list\""), "{text}");
    assert!(text.contains("subject=\"index\""), "{text}");
}

#[test]
fn a_conversation_read_that_answers_is_not_a_refusal() {
    let id = ConversationId::new("11111111-1111-4111-8111-111111111111").unwrap();
    let text = captured(|| trace_conversation_read(&id, None));
    assert!(text.contains("conversation read asked"), "{text}");
    assert!(!text.contains("conversation read refused"), "{text}");
    assert!(!text.contains("code="), "{text}");
}

fn captured(log: impl FnOnce()) -> String {
    let captured = Capture(Arc::new(Mutex::new(Vec::new())));
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(captured.clone())
        .with_ansi(false)
        .finish();
    tracing::subscriber::with_default(subscriber, log);
    let bytes = captured
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    String::from_utf8(bytes).unwrap()
}

#[derive(Clone)]
struct Capture(Arc<Mutex<Vec<u8>>>);
impl std::io::Write for Capture {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(buffer);
        Ok(buffer.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Capture {
    type Writer = Self;
    fn make_writer(&'a self) -> Self {
        self.clone()
    }
}
