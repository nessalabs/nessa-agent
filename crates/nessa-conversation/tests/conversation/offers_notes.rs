use super::*;

#[test]
fn a_persons_new_queued_message_offers_notes_whether_or_not_a_turn_runs_now() {
    assert!(offers_notes(false, true, &SubmissionMode::Queue));
    assert!(!offers_notes(true, true, &SubmissionMode::Queue));
    assert!(!offers_notes(false, false, &SubmissionMode::Queue));
    assert!(!offers_notes(false, true, &SubmissionMode::Steer));
}
