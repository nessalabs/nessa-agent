use super::*;

#[test]
fn only_a_dispatch_counts_as_taken_and_a_spent_or_conflicting_request_is_read_from_the_record() {
    let failed = |error| Err::<(), _>(MutationFailure::Target(error));
    let ok = Ok::<(), MutationFailure<ConversationError>>(());
    assert_eq!(
        settled_by_answer(&ok, true),
        ByAnswer::Settled(SubmissionSettled::Taken)
    );
    assert_eq!(settled_by_answer(&ok, false), ByAnswer::Spent);
    assert_eq!(
        settled_by_answer(&failed(ConversationError::UnavailableAfterSave), false),
        ByAnswer::Spent
    );
    assert_eq!(
        settled_by_answer(&Err::<(), _>(MutationFailure::Conflict), false),
        ByAnswer::Conflict
    );
    assert_eq!(
        settled_by_answer(&failed(ConversationError::IdempotencyConflict), false),
        ByAnswer::Conflict
    );
    for gone in [
        ConversationError::NotFound,
        ConversationError::Deleted,
        ConversationError::Revoked,
        ConversationError::RevokedAfterSave,
        ConversationError::AfterItBegan(Box::new(ConversationError::Deleted)),
    ] {
        assert_eq!(
            settled_by_answer(&failed(gone), false),
            ByAnswer::Settled(SubmissionSettled::Gone)
        );
    }
    assert_eq!(
        settled_by_answer(&failed(ConversationError::Unavailable), false),
        ByAnswer::Settled(SubmissionSettled::Later)
    );
}
