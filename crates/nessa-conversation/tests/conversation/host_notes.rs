use super::*;

#[test]
fn a_busy_conversation_stays_busy_for_the_issue_outbox() {
    assert!(matches!(
        host_note_error(NoteRecordError::Busy),
        HostNoteError::Busy
    ));
    assert!(matches!(
        host_note_error(NoteRecordError::Full),
        HostNoteError::Full
    ));
    assert!(matches!(
        host_note_error(NoteRecordError::RateLimited),
        HostNoteError::RateLimited
    ));
    assert!(matches!(
        host_note_error(NoteRecordError::NotLoaded),
        HostNoteError::Conversation(ConversationError::Unavailable)
    ));
}
