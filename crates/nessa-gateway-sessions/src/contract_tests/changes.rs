use async_trait::async_trait;
use nessa_changes::application::{ChangesError, ChangesRead, FileAnswer, FileRequest, FileSide};
use nessa_conversation::application::{ChangesFailure, ConversationCaller, ConversationChanges};
use nessa_product_values::Applied;
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};

use crate::changes::{ChangesRefused, ChatChanges};
use crate::stand_ins::{SmallRepository, REPOSITORY};

#[async_trait]
pub trait ChangesHarness: Sync {
    fn person(&self, principal: &str, request_id: &str) -> ConversationCaller;

    fn changes(&self) -> &dyn ChatChanges;

    fn repository(&self) -> &SmallRepository;

    async fn chat(&self, owner: &ConversationCaller) -> ConversationId;
}

fn refused<T>(why: impl Into<ChangesFailure>) -> Result<T, ChangesRefused> {
    Err(ChangesRefused {
        why: why.into(),
        applied: Applied::No,
    })
}

pub fn a_guide(path: &str) -> Value {
    json!({
        "overview": {
            "title": "A note is added",
            "summary": "The folder had no note, and now it has one",
            "points": ["It is short", "It is plain text", "Nothing else moved"],
            "flow": { "unchanged": "A note is read, not run" }
        },
        "parts": [{
            "title": "The note",
            "body": "People asked for it",
            "files": [{ "path": path }]
        }]
    })
}

const NOTE: &str = "notes.txt";
const TEXT: &[u8] = b"one\ntwo\n";

pub async fn changes_contract(harness: &dyn ChangesHarness) {
    let owner = harness.person("person", "read");
    let stranger = harness.person("stranger", "read");
    let changes = harness.changes();
    harness.repository().put(NOTE, TEXT);
    let chat = harness.chat(&owner).await;

    let read = changes.read(&owner, &chat, None).await.expect("reads");
    let ConversationChanges::Read(ChangesRead::Ready(ready)) = read else {
        panic!("a change was expected: {read:?}");
    };
    let version = ready.listing.version().to_string();
    let row = ready.listing.file(NOTE).expect("the note").clone();
    assert_eq!(ready.listing.files().len(), 1);
    let again = changes.read(&owner, &chat, Some(&version)).await;
    let again = again.expect("reads the kept one");
    assert_eq!(again, ConversationChanges::Read(ChangesRead::Ready(ready)));
    let gone = changes.read(&owner, &chat, Some(&"0".repeat(64))).await;
    let moved = ConversationChanges::Read(ChangesRead::Moved);
    assert_eq!(gone, Ok(moved));

    let asked = FileRequest {
        version: version.clone(),
        path: NOTE.to_owned(),
        side: FileSide::New,
        old_blob: None,
        new_blob: row.new_blob().map(ToString::to_string),
        offset: 4,
        max_bytes: 100,
    };
    let file = changes.file(&owner, &chat, asked.clone()).await;
    let part = FileAnswer::Ready {
        size: 8,
        offset: 4,
        data: TEXT[4..].to_vec(),
    };
    assert_eq!(file, Ok(part));
    let nothing = FileRequest {
        max_bytes: 0,
        ..asked.clone()
    };
    let file = changes.file(&owner, &chat, nothing).await;
    let invalid = ChangesError::InvalidRequest("maxBytes".to_owned());
    assert_eq!(file, refused(invalid));

    let kept = changes.guide(&owner, &chat).await.expect("reads");
    assert_eq!(kept, Some((REPOSITORY.into(), None)));
    let guide = a_guide(NOTE);
    let set = changes.set_guide(&owner, &chat, &version, guide.clone());
    let (root, told) = set.await.expect("keeps");
    assert_eq!(
        (root, told.to_string()),
        (REPOSITORY.into(), version.clone())
    );
    let kept = changes.guide(&owner, &chat).await.expect("reads");
    let (_, stored) = kept.expect("a repository");
    let stored = stored.expect("a guide");
    assert_eq!((stored.guide, stored.version), (guide.clone(), told));
    let elsewhere = changes.set_guide(&owner, &chat, &version, a_guide("other.txt"));
    let elsewhere = elsewhere.await.expect_err("names no changed file");
    assert_eq!(elsewhere.applied, Applied::No);

    let not_theirs = ChangesFailure::NotFound;
    let read = changes.read(&stranger, &chat, None).await;
    assert_eq!(read, refused(not_theirs.clone()));
    let file = changes.file(&stranger, &chat, asked).await;
    assert_eq!(file, refused(not_theirs.clone()));
    let kept = changes.guide(&stranger, &chat).await;
    assert_eq!(kept, refused(not_theirs.clone()));
    let set = changes.set_guide(&stranger, &chat, &version, guide).await;
    let set = set.expect_err("not theirs");
    assert_eq!((set.why, set.applied), (not_theirs, Applied::Unknown));

    harness.repository().fail_guides();
    let lost = ChangesFailure::Changes(ChangesError::StoreUnavailable);
    let kept = changes.guide(&owner, &chat).await;
    assert_eq!(kept, refused(lost.clone()));
    let set = changes.set_guide(&owner, &chat, &version, a_guide(NOTE));
    let set = set.await.expect_err("the store does not answer");
    assert_eq!((set.why, set.applied), (lost, Applied::Unknown));
}
