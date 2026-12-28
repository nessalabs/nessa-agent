use super::*;
use crate::application::{GrantLogPlace, GrantLogRead, GRANT_LOG_RETAINED};

async fn since(store: &LocalConversationStore, after: Option<&GrantLogPlace>) -> GrantLogRead {
    store
        .grant_log_since("phone", after.cloned())
        .await
        .unwrap()
}

fn told(read: &GrantLogRead) -> Vec<(String, bool)> {
    let entries = read.entries.iter();
    entries
        .map(|entry| (entry.conversation_id.clone(), entry.held.is_some()))
        .collect()
}

#[tokio::test]
async fn spec_follow_028_the_store_tells_what_is_held_and_then_each_change() {
    let opened = opened();
    let store = &opened.store;
    let (first, second) = (new_id(), new_id());
    for id in [&first, &second] {
        store.create(owned(id)).await.unwrap();
    }
    let mut changes = store.grant_log_changes();
    let empty = since(store, None).await;
    assert!(empty.start && empty.entries.is_empty());
    assert!(!since(store, Some(&empty.head)).await.start);

    assert!(grant(store, &first, "phone").await);
    assert!(changes.has_changed().unwrap());
    changes.mark_unchanged();
    assert!(grant(store, &first, "laptop").await);
    let begun = since(store, Some(&empty.head)).await;
    assert!(begun.start, "the first grant begins a log");
    assert_eq!(told(&begun), [(first.to_string(), true)]);

    assert!(grant(store, &second, "phone").await);
    assert!(revoke(store, &first, "phone").await);
    let later = since(store, Some(&begun.head)).await;
    assert!(!later.start);
    let both = [(second.to_string(), true), (first.to_string(), false)];
    assert_eq!(told(&later), both);
    let places: Vec<_> = later.entries.iter().map(|entry| entry.position).collect();
    let next = begun.head.position + 1;
    assert_eq!(places, [Some(next), Some(next + 1)]);
    assert_eq!(later.head.position, next + 1);
    let halfway = GrantLogPlace {
        position: next,
        ..begun.head.clone()
    };
    assert_eq!(told(&since(store, Some(&halfway)).await), both[1..]);

    let quiet = since(store, Some(&later.head)).await;
    assert!(!quiet.start && quiet.entries.is_empty());
    assert_eq!(quiet.head, later.head);
}

#[tokio::test]
async fn spec_follow_028_a_place_the_log_no_longer_reaches_starts_over() {
    let opened = opened();
    let store = &opened.store;
    let id = new_id();
    store.create(owned(&id)).await.unwrap();
    assert!(grant(store, &id, "phone").await);
    let first = since(store, None).await.head;
    for _ in 0..GRANT_LOG_RETAINED / 2 {
        assert!(revoke(store, &id, "phone").await);
        assert!(grant(store, &id, "phone").await);
    }
    let head = since(store, None).await.head;
    assert_eq!(head.position, first.position + GRANT_LOG_RETAINED);
    let whole_log = since(store, Some(&first)).await;
    assert!(!whole_log.start);
    assert_eq!(whole_log.entries.len() as u64, GRANT_LOG_RETAINED);
    let place = |incarnation: &str, position| GrantLogPlace {
        incarnation: incarnation.to_owned(),
        position,
    };
    for lost in [
        place(&first.incarnation, first.position - 1),
        place(&first.incarnation, head.position + 1),
        place(&first.incarnation, u64::MAX),
        place("another-log", head.position),
    ] {
        let read = since(store, Some(&lost)).await;
        assert!(read.start, "{lost:?}");
        assert_eq!(told(&read), [(id.to_string(), true)]);
        assert_eq!(read.head, head);
    }
}
