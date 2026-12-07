//! Offline selection consumes saved identities and the existing entry admission.
use super::{
    catalogue_tests::{catalogue_scope, page, start, value},
    fixtures::{
        cache, cache_path, id, plan, scope as transcript_scope, source_records, FixedClock,
    },
};
use crate::read_only_sync::application::{
    offline::{SavedReads, SavedTranscript},
    CacheError,
};
use crate::retained::{RetainedCache, RetainedTranscript};
use nessa_local_database::rusqlite::params;
use nessa_protocol::clock::Clock;
use nessa_protocol::conversation::domain::ConversationId;
use nessa_sync::replication::application::ReplicaStore;
use nessa_sync::replication::catalogue::{
    CatalogueStore, MAX_CATALOGUE_ENTRIES, MAX_CATALOGUE_PAYLOAD_BYTES,
};
use std::{path::Path, sync::Arc};
use uuid::Uuid;

struct Monotonic;
impl Clock for Monotonic {
    fn elapsed_ms(&self) -> u64 {
        0
    }
}
fn public_reader(path: &Path) -> RetainedCache {
    RetainedCache::open(path, Arc::new(FixedClock), Arc::new(Monotonic)).unwrap()
}

#[test]
fn public_catalogue_pages_keep_actual_snapshot_progress_through_between_page_deletion() {
    let root = tempfile::tempdir().unwrap();
    let path = cache_path(root.path(), "public-pages.sqlite3");
    let mut writer = cache(&path);
    let first = value(1, false);
    let mut second = value(2, false);
    second.manifest.key.creation = 2;
    second.manifest.key.id = id("00000000-0000-0000-0000-000000000002");
    second.payload = serde_json::to_vec(&serde_json::json!({"id":second.manifest.key.id.as_str(),
        "createdAtMs":20,"agent":null,"model":"model","approvalMode":"ask","summary":null}))
    .unwrap();
    let pass = start(&mut writer, 2);
    CatalogueStore::apply_page(&mut writer, page(pass, vec![first, second.clone()])).unwrap();
    drop(writer);
    let mut reader = public_reader(&path);
    let old = reader
        .catalogue_page("receiver", "origin", "catalogue", None, 1)
        .unwrap()
        .unwrap();
    assert!(old.next().is_some());
    assert!(!old.entries()[0].manifest().deleted);
    let mut writer = cache(&path);
    let pass = start(&mut writer, 3);
    CatalogueStore::apply_page(&mut writer, page(pass, vec![value(3, true)])).unwrap();
    drop(writer);
    let later = reader
        .catalogue_page("receiver", "origin", "catalogue", old.next(), 1)
        .unwrap()
        .unwrap();
    assert_ne!(old.progress().generation, later.progress().generation);
    assert_ne!(old.progress().completed, later.progress().completed);
    assert!(
        !old.entries()[0].manifest().deleted,
        "owned old snapshot is unchanged"
    );
    let current = reader
        .catalogue_page("receiver", "origin", "catalogue", None, 1)
        .unwrap()
        .unwrap();
    assert!(current.entries()[0].manifest().deleted);
    assert!(current.entries()[0].metadata().is_none());
    assert!(reader
        .catalogue_page("other-receiver", "origin", "catalogue", None, 1)
        .unwrap()
        .is_none());
    assert!(reader
        .catalogue_page("receiver", "origin", "catalogue", None, 0)
        .is_err());
    assert_eq!(
        reader.saved_catalogue_scope("receiver").unwrap(),
        Some(catalogue_scope())
    );
    drop(reader);
    let mut reopened = public_reader(&path);
    assert!(
        reopened
            .catalogue_page("receiver", "origin", "catalogue", None, 1)
            .unwrap()
            .unwrap()
            .entries()[0]
            .manifest()
            .deleted
    );
}

#[tokio::test]
async fn public_transcript_retains_real_progress_and_distinguishes_deletion_and_not_loaded() {
    let root = tempfile::tempdir().unwrap();
    let path = cache_path(root.path(), "public-transcript.sqlite3");
    let (scope, records) = source_records(root.path()).await;
    let conversation = ConversationId::new(scope.stream().as_str()).unwrap();
    let mut writer = cache(&path);
    writer.apply(plan(&scope, 0, records.clone())).unwrap();
    let expected = writer.cached_progress(&scope).unwrap().unwrap();
    drop(writer);
    let mut reader = public_reader(&path);
    let retained = reader
        .transcript_view("receiver", "origin", &conversation, Uuid::nil())
        .unwrap();
    let RetainedTranscript::Retained(snapshot) = &retained else {
        panic!("missing retained transcript")
    };
    let (progress, view) = (snapshot.progress(), snapshot.view());
    assert_eq!(progress.scope(), &expected.scope);
    assert_eq!(progress.downloaded(), expected.downloaded);
    assert_eq!(progress.applied(), expected.applied);
    assert_eq!(progress.facts(), expected.facts);
    assert_eq!(progress.generation(), expected.generation);
    let original_view = serde_json::to_value(view).unwrap();
    assert!(matches!(
        reader
            .transcript_view("other", "origin", &conversation, Uuid::nil())
            .unwrap(),
        RetainedTranscript::NotLoaded
    ));
    let mut writer = cache(&path);
    let pass = start(&mut writer, 1);
    CatalogueStore::apply_page(&mut writer, page(pass, vec![value(1, true)])).unwrap();
    assert!(
        writer.apply(plan(&scope, 0, records)).is_err(),
        "retained tombstone fences a late physical apply"
    );
    drop(writer);
    assert!(matches!(
        reader
            .transcript_view("receiver", "origin", &conversation, Uuid::new_v4())
            .unwrap(),
        RetainedTranscript::Deleted
    ));
    assert_eq!(
        serde_json::to_value(view).unwrap(),
        original_view,
        "owned snapshot cannot claim to update after deletion"
    );
    drop(reader);
    assert!(matches!(
        public_reader(&path)
            .transcript_view("receiver", "origin", &conversation, Uuid::nil())
            .unwrap(),
        RetainedTranscript::Deleted
    ));
}

#[test]
fn public_empty_retained_transcript_is_distinct_from_not_loaded() {
    let root = tempfile::tempdir().unwrap();
    let path = cache_path(root.path(), "public-empty.sqlite3");
    let scope = transcript_scope();
    let conversation = ConversationId::new(scope.stream().as_str()).unwrap();
    let mut writer = cache(&path);
    writer.observe_head(&scope, 0).unwrap();
    drop(writer);
    let mut reader = public_reader(&path);
    let RetainedTranscript::Retained(snapshot) = reader
        .transcript_view("receiver", "origin", &conversation, Uuid::nil())
        .unwrap()
    else {
        panic!("empty checkpoint must remain retained")
    };
    let (progress, view) = (snapshot.progress(), snapshot.view());
    assert_eq!(progress.downloaded(), 0);
    assert_eq!(progress.applied(), 0);
    assert_eq!(progress.facts(), 0);
    let document = serde_json::to_value(view).unwrap();
    assert_eq!(document["messages"], serde_json::json!([]));
    assert!(matches!(
        reader
            .transcript_view("receiver", "other-origin", &conversation, Uuid::nil())
            .unwrap(),
        RetainedTranscript::NotLoaded
    ));
}

#[tokio::test]
async fn public_partial_physical_prefix_does_not_claim_semantic_apply() {
    let root = tempfile::tempdir().unwrap();
    let path = cache_path(root.path(), "public-partial.sqlite3");
    let (scope, records) = source_records(root.path()).await;
    assert!(records.len() > 1);
    let mut writer = cache(&path);
    writer
        .apply(plan(&scope, 0, records[..1].to_vec()))
        .unwrap();
    drop(writer);
    let mut reader = public_reader(&path);
    let conversation = ConversationId::new(scope.stream().as_str()).unwrap();
    let RetainedTranscript::Retained(snapshot) = reader
        .transcript_view("receiver", "origin", &conversation, Uuid::nil())
        .unwrap()
    else {
        panic!("pending physical prefix must stay retained")
    };
    let progress = snapshot.progress();
    assert_eq!(progress.downloaded(), 1);
    assert_eq!(progress.applied(), 0);
    assert_eq!(progress.facts(), 0);
    drop(reader);
    let mut writer = cache(&path);
    writer
        .apply(plan(&scope, 1, records[1..].to_vec()))
        .unwrap();
    drop(writer);
    let RetainedTranscript::Retained(snapshot) = public_reader(&path)
        .transcript_view("receiver", "origin", &conversation, Uuid::nil())
        .unwrap()
    else {
        panic!("resumed physical suffix lost checkpoint")
    };
    let progress = snapshot.progress();
    assert_eq!(progress.downloaded(), records.last().unwrap().position);
    assert_eq!(progress.applied(), progress.downloaded());
    assert!(progress.facts() > 0);
}

#[test]
fn public_catalogue_refuses_corrupt_metadata_without_advancing_saved_progress() {
    let root = tempfile::tempdir().unwrap();
    let path = cache_path(root.path(), "public-corrupt.sqlite3");
    let mut writer = cache(&path);
    let pass = start(&mut writer, 1);
    CatalogueStore::apply_page(&mut writer, page(pass, vec![value(1, false)])).unwrap();
    let expected = CatalogueStore::progress(&mut writer, &catalogue_scope()).unwrap();
    writer
        .connection
        .execute(
            "UPDATE catalogue_entries SET payload=?1",
            [b"invalid json".as_slice()],
        )
        .unwrap();
    drop(writer);
    let mut reader = public_reader(&path);
    assert!(matches!(
        reader.catalogue_page("receiver", "origin", "catalogue", None, 1),
        Err(crate::retained::ReadFailure::CacheDamaged)
    ));
    drop(reader);
    assert_eq!(
        CatalogueStore::progress(&mut cache(&path), &catalogue_scope()).unwrap(),
        expected
    );
}

#[test]
fn offline_catalogue_reads_saved_scope_and_bounded_pages() {
    let root = tempfile::tempdir().unwrap();
    let path = cache_path(root.path(), "cache.sqlite3");
    let mut cache = cache(&path);
    let scope = catalogue_scope();
    assert!(cache
        .retained_catalogue_page(scope.receiver(), scope.origin(), scope.stream(), None, 2)
        .unwrap()
        .is_none());
    assert!(cache
        .retained_transcript_progress(scope.receiver(), scope.origin(), scope.stream())
        .unwrap()
        .is_none());
    for limit in [0, MAX_CATALOGUE_ENTRIES + 1] {
        assert!(matches!(
            cache.retained_catalogue_page(
                scope.receiver(),
                scope.origin(),
                scope.stream(),
                None,
                limit
            ),
            Err(CacheError::InvalidPolicy)
        ));
    }
    let first = value(1, false);
    let mut second = value(2, false);
    second.manifest.key.creation = 2;
    second.manifest.key.id = id("00000000-0000-0000-0000-000000000002");
    second.payload=serde_json::to_vec(&serde_json::json!({"id":second.manifest.key.id.as_str(),"createdAtMs":20,"agent":null,"model":"model","approvalMode":"ask","summary":null})).unwrap();
    let mut third = value(3, true);
    third.manifest.key.creation = 3;
    third.manifest.key.id = id("00000000-0000-0000-0000-000000000003");
    let pass = start(&mut cache, 3);
    CatalogueStore::apply_page(
        &mut cache,
        page(pass, vec![first.clone(), second.clone(), third.clone()]),
    )
    .unwrap();
    let progress = CatalogueStore::progress(&mut cache, &scope)
        .unwrap()
        .unwrap();
    let first_page = cache
        .retained_catalogue_page(scope.receiver(), scope.origin(), scope.stream(), None, 2)
        .unwrap()
        .unwrap();
    assert_eq!(first_page.progress(), &progress);
    assert_eq!(first_page.entries().len(), 2);
    assert_eq!(first_page.entries()[0].manifest(), &first.manifest);
    assert_eq!(first_page.entries()[1].manifest(), &second.manifest);
    assert_eq!(
        first_page.entries()[1].metadata().unwrap().id().to_string(),
        second.manifest.key.id.as_str()
    );
    assert_eq!(first_page.next(), Some(&second.manifest.key));
    super::catalogue_rows::PAYLOAD_READS.with(|count| count.set(0));
    let found = cache
        .retained_catalogue_entry(
            scope.receiver(),
            scope.origin(),
            scope.stream(),
            &second.manifest.key.id,
        )
        .unwrap()
        .unwrap();
    assert_eq!(found.manifest(), &second.manifest);
    assert_eq!(found.metadata(), first_page.entries()[1].metadata());
    assert_eq!(
        super::catalogue_rows::PAYLOAD_READS.with(|count| count.get()),
        1
    );
    let deleted = cache
        .retained_catalogue_entry(
            scope.receiver(),
            scope.origin(),
            scope.stream(),
            &third.manifest.key.id,
        )
        .unwrap()
        .unwrap();
    assert!(deleted.manifest().deleted);
    assert!(deleted.metadata().is_none());
    assert!(cache
        .retained_catalogue_entry(
            &id("other-receiver"),
            scope.origin(),
            scope.stream(),
            &second.manifest.key.id
        )
        .unwrap()
        .is_none());
    let last = cache
        .retained_catalogue_page(
            scope.receiver(),
            scope.origin(),
            scope.stream(),
            first_page.next(),
            2,
        )
        .unwrap()
        .unwrap();
    assert_eq!(last.entries().len(), 1);
    assert_eq!(last.entries()[0].manifest(), &third.manifest);
    assert!(last.entries()[0].metadata().is_none());
    assert!(last.next().is_none());
    assert!(cache
        .retained_catalogue_page(
            &id("other-receiver"),
            scope.origin(),
            scope.stream(),
            None,
            2
        )
        .unwrap()
        .is_none());
    assert!(cache
        .retained_catalogue_page(
            scope.receiver(),
            scope.origin(),
            scope.stream(),
            Some(&third.manifest.key),
            2
        )
        .unwrap()
        .unwrap()
        .entries()
        .is_empty());
}

#[test]
fn offline_catalogue_refuses_selected_corruption_without_payload_acquisition() {
    let root = tempfile::tempdir().unwrap();
    let mut cache = cache(&cache_path(root.path(), "cache.sqlite3"));
    let pass = start(&mut cache, 1);
    CatalogueStore::apply_page(&mut cache, page(pass, vec![value(1, false)])).unwrap();
    let scope = catalogue_scope();
    let before = CatalogueStore::progress(&mut cache, &scope).unwrap();
    cache
        .connection
        .execute(
            "UPDATE catalogue_entries SET payload=zeroblob(?1)",
            [(MAX_CATALOGUE_PAYLOAD_BYTES + 1) as i64],
        )
        .unwrap();
    super::catalogue_rows::PAYLOAD_READS.with(|count| count.set(0));
    assert!(matches!(
        cache.retained_catalogue_page(scope.receiver(), scope.origin(), scope.stream(), None, 2),
        Err(CacheError::Quota)
    ));
    assert_eq!(
        super::catalogue_rows::PAYLOAD_READS.with(|count| count.get()),
        0
    );
    assert_eq!(
        CatalogueStore::progress(&mut cache, &scope).unwrap(),
        before
    );
    let length: i64 = cache
        .connection
        .query_row("SELECT length(payload) FROM catalogue_entries", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(length, (MAX_CATALOGUE_PAYLOAD_BYTES + 1) as i64);
    cache
        .connection
        .execute(
            "UPDATE catalogue_entries SET payload=?1",
            [value(1, false).payload],
        )
        .unwrap();
    let target = transcript_scope();
    // The entry reader owns metadata identity; a valid JSON value for another
    // conversation is refused by that same codec when reached offline.
    let mut foreign = value(1, false);
    foreign.payload=serde_json::to_vec(&serde_json::json!({"id":"00000000-0000-0000-0000-000000000009","createdAtMs":20,"agent":null,"model":"model","approvalMode":"ask","summary":null})).unwrap();
    cache
        .connection
        .execute(
            "UPDATE catalogue_entries SET payload=?1",
            [&foreign.payload],
        )
        .unwrap();
    assert!(matches!(
        cache.retained_catalogue_page(scope.receiver(), scope.origin(), scope.stream(), None, 2),
        Err(CacheError::CatalogueMetadata)
    ));
    assert_eq!(
        CatalogueStore::progress(&mut cache, &scope).unwrap(),
        before
    );
    assert!(cache
        .retained_transcript_progress(scope.receiver(), scope.origin(), target.stream())
        .unwrap()
        .is_none());
}

/// The first offline show of a checkpoint this build cannot read is not
/// loaded. The discarded rows stay gone, and a second show is the same.
#[test]
fn an_unmarked_checkpoint_is_not_loaded_on_the_first_offline_show() {
    let root = tempfile::tempdir().unwrap();
    let path = cache_path(root.path(), "unmarked-show.sqlite3");
    let scope = transcript_scope();
    let mut writer = cache(&path);
    writer.observe_head(&scope, 0).unwrap();
    writer
        .connection
        .execute(
            "UPDATE transcript_checkpoints SET payload = ?1",
            params![nessa_sdk::infrastructure::session_storage::UNMARKED_SESSION_CHECKPOINT],
        )
        .unwrap();
    writer
        .connection
        .execute(
            "INSERT INTO transcript_records
             (receiver, origin, stream, position, record_id, payload)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                scope.receiver().as_str(),
                scope.origin().as_str(),
                scope.stream().as_str(),
                1u64.to_be_bytes().as_slice(),
                "saved-record",
                b"bytes".as_slice(),
            ],
        )
        .unwrap();
    drop(writer);

    let mut reader = cache(&path);
    let conversation = ConversationId::new(scope.stream().as_str()).unwrap();
    assert!(matches!(
        SavedReads::transcript_view(
            &mut reader,
            scope.receiver(),
            scope.origin(),
            &conversation,
            Uuid::nil(),
        ),
        Ok(SavedTranscript::NotLoaded)
    ));
    for table in [
        "transcript_progress",
        "transcript_checkpoints",
        "transcript_records",
    ] {
        let rows: i64 = reader
            .connection
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(rows, 0, "{table}");
    }
    assert!(matches!(
        SavedReads::transcript_view(
            &mut reader,
            scope.receiver(),
            scope.origin(),
            &conversation,
            Uuid::nil(),
        ),
        Ok(SavedTranscript::NotLoaded)
    ));
}

#[tokio::test]
async fn offline_transcript_selection_preserves_saved_scope_and_deletion() {
    let root = tempfile::tempdir().unwrap();
    let path = cache_path(root.path(), "cache.sqlite3");
    let (scope, records) = source_records(root.path()).await;
    let mut writer = cache(&path);
    writer.apply(plan(&scope, 0, records)).unwrap();
    let before = writer.cached_progress(&scope).unwrap().unwrap();
    drop(writer);
    let mut reader = cache(&path);
    assert_eq!(
        reader
            .retained_transcript_progress(scope.receiver(), scope.origin(), scope.stream())
            .unwrap(),
        Some(before)
    );
    assert!(reader
        .retained_transcript_progress(scope.receiver(), &id("other-origin"), scope.stream())
        .unwrap()
        .is_none());
    let pass = start(&mut reader, 1);
    CatalogueStore::apply_page(&mut reader, page(pass, vec![value(1, true)])).unwrap();
    assert_eq!(
        reader.retained_transcript_progress(scope.receiver(), scope.origin(), scope.stream()),
        Err(CacheError::Fenced)
    );
}

#[cfg(feature = "joined-record-pilot")]
#[tokio::test]
async fn joined_held_scope_snapshot_does_not_repair_checkpoint_and_obeys_delete_fence() {
    let root = tempfile::tempdir().unwrap();
    let path = cache_path(root.path(), "joined-held-scope.sqlite3");
    let (scope, records) = source_records(root.path()).await;
    let mut writer = cache(&path);
    writer.apply(plan(&scope, 0, records)).unwrap();
    let pass = start(&mut writer, 1);
    CatalogueStore::apply_page(&mut writer, page(pass, vec![value(1, false)])).unwrap();

    let invalid = b"not a retained checkpoint".as_slice();
    assert_eq!(
        writer
            .connection
            .execute(
                "UPDATE transcript_checkpoints SET payload=?1",
                params![invalid],
            )
            .unwrap(),
        1
    );
    assert_eq!(
        writer
            .held_joined_record_scope(scope.receiver(), scope.stream())
            .unwrap(),
        Some(scope.clone())
    );
    let same: Vec<u8> = writer
        .connection
        .query_row("SELECT payload FROM transcript_checkpoints", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(same, invalid);

    let pass = start(&mut writer, 2);
    CatalogueStore::apply_page(&mut writer, page(pass, vec![value(2, true)])).unwrap();
    assert_eq!(
        writer
            .held_joined_record_scope(scope.receiver(), scope.stream())
            .unwrap(),
        None
    );
}

#[test]
fn offline_catalogue_bounds_aggregate_before_payload_acquisition() {
    let root = tempfile::tempdir().unwrap();
    let mut cache = cache(&cache_path(root.path(), "cache.sqlite3"));
    let mut first = value(1, false);
    let mut second = value(2, false);
    second.manifest.key.creation = 2;
    second.manifest.key.id = id("00000000-0000-0000-0000-000000000002");
    second.payload = serde_json::to_vec(&serde_json::json!({"id":second.manifest.key.id.as_str(),"createdAtMs":20,"agent":null,"model":"model","approvalMode":"ask","summary":null})).unwrap();
    // Legal whitespace preserves the current metadata representation while
    // making each input bounded and their combined acquisition over budget.
    first
        .payload
        .resize(MAX_CATALOGUE_PAYLOAD_BYTES / 2 + 1, b' ');
    second
        .payload
        .resize(MAX_CATALOGUE_PAYLOAD_BYTES / 2 + 1, b' ');
    let pass = start(&mut cache, 2);
    let first_payload = first.payload.clone();
    let second_payload = second.payload.clone();
    // The core page aggregate ceiling also governs writes, so establish a
    // valid small page then grow only retained raw evidence for this read test.
    first.payload = value(1, false).payload;
    second.payload.truncate(
        second
            .payload
            .iter()
            .rposition(|byte| *byte != b' ')
            .unwrap()
            + 1,
    );
    CatalogueStore::apply_page(&mut cache, page(pass, vec![first, second])).unwrap();
    cache
        .connection
        .execute(
            "UPDATE catalogue_entries SET payload=?1 WHERE creation=?2",
            nessa_local_database::rusqlite::params![first_payload, 1u64.to_be_bytes().as_slice()],
        )
        .unwrap();
    cache
        .connection
        .execute(
            "UPDATE catalogue_entries SET payload=?1 WHERE creation=?2",
            nessa_local_database::rusqlite::params![second_payload, 2u64.to_be_bytes().as_slice()],
        )
        .unwrap();
    let scope = catalogue_scope();
    super::catalogue_rows::PAYLOAD_READS.with(|count| count.set(0));
    assert!(matches!(
        cache.retained_catalogue_page(scope.receiver(), scope.origin(), scope.stream(), None, 2),
        Err(CacheError::Quota)
    ));
    assert_eq!(
        super::catalogue_rows::PAYLOAD_READS.with(|count| count.get()),
        0
    );
    let bounded = cache
        .retained_catalogue_page(scope.receiver(), scope.origin(), scope.stream(), None, 1)
        .unwrap()
        .unwrap();
    assert_eq!(bounded.entries().len(), 1);
    assert!(bounded.next().is_some());
}

#[test]
fn offline_catalogue_bounds_identifier_lookahead_before_text_acquisition() {
    let root = tempfile::tempdir().unwrap();
    let mut cache = cache(&cache_path(root.path(), "cache.sqlite3"));
    let pass = start(&mut cache, 1);
    CatalogueStore::apply_page(&mut cache, page(pass, vec![value(1, false)])).unwrap();
    // Add a malformed next row while retaining the first page's valid value.
    cache.connection.execute("INSERT INTO catalogue_entries SELECT receiver,origin,stream,?1,?2,?2,0,payload FROM catalogue_entries",nessa_local_database::rusqlite::params!["x".repeat(super::rows::MAX_STORED_ID_BYTES+1),2u64.to_be_bytes().as_slice()]).unwrap();
    let scope = catalogue_scope();
    super::rows::IDENTIFIER_TEXT_READS.with(|count| count.set(0));
    super::catalogue_rows::PAYLOAD_READS.with(|count| count.set(0));
    assert!(matches!(
        cache.retained_catalogue_page(scope.receiver(), scope.origin(), scope.stream(), None, 1),
        Err(CacheError::Corrupt)
    ));
    // Three retained-scope fields and the first identifier were admitted.
    assert_eq!(
        super::rows::IDENTIFIER_TEXT_READS.with(|count| count.get()),
        4
    );
    assert_eq!(
        super::catalogue_rows::PAYLOAD_READS.with(|count| count.get()),
        0
    );
}
