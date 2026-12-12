use super::*;
use crate::application::ArtifactListingStore;

const CHAT: &str = "6f1c2c9e-5a0b-4b5e-9a39-7c2f1d0e8b11";

/// A chat whose history cannot be read keeps its rows and stays owed, but
/// is not read again on every wake: only after its wait, or once a write
/// marks it with a new token.
#[tokio::test]
async fn spec_library_001_a_chat_whose_drain_fails_waits_unless_it_is_written_again() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("data");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = Arc::new(
        crate::infrastructure::LocalArtifactListing::open(&private.join("listing.sqlite3"))
            .unwrap(),
    );
    let index = ArtifactListingIndex::new(store.clone(), Box::new(|| false));
    store.owe(CHAT).await.unwrap();

    let mut failed = Failed::default();
    assert!(
        failed.due(&index, CHAT).await,
        "a chat that never failed is due"
    );
    failed
        .failed(&index, CHAT.to_owned(), unreadable(None))
        .await;
    assert!(
        !failed.due(&index, CHAT).await,
        "a failed chat waits out its retry"
    );

    store.owe(CHAT).await.unwrap();
    assert!(
        failed.due(&index, CHAT).await,
        "a write's new token makes it due at once"
    );

    failed
        .failed(&index, CHAT.to_owned(), unreadable(None))
        .await;
    assert_eq!(
        failed.0[CHAT].wait,
        SWEEP * 2,
        "each failure doubles the wait"
    );
    failed.keep_only(&[]);
    assert!(failed.0.is_empty(), "a chat no longer owed is forgotten");
}

/// The pacing keeps the token the drain read, not one a later write marked:
/// that write is due at once.
#[tokio::test]
async fn spec_library_001_a_write_after_a_failed_drain_read_is_due_at_once() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("data");
    nessa_local_storage::create_directory(&private).unwrap();
    let store = Arc::new(
        crate::infrastructure::LocalArtifactListing::open(&private.join("listing.sqlite3"))
            .unwrap(),
    );
    let index = ArtifactListingIndex::new(store.clone(), Box::new(|| false));
    let read = store.owe(CHAT).await.unwrap();
    store.owe(CHAT).await.unwrap();

    let mut failed = Failed::default();
    failed
        .failed(&index, CHAT.to_owned(), unreadable(Some(read)))
        .await;
    assert!(
        failed.due(&index, CHAT).await,
        "the mark written after the drain's read is newer, so the chat is due"
    );
}

fn unreadable(token: Option<crate::application::OwedToken>) -> DrainFailed {
    DrainFailed {
        error: ConversationError::Unavailable,
        token,
    }
}
