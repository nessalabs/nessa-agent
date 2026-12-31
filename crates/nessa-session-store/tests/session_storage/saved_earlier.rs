use super::{fixtures::sql, opened, save_group::emitted_records};
use nessa_agent_domain::agent_execution::{
    executions::ExecutionOutcome,
    sessions::{ExecutionSessionId, SessionId},
};
use nessa_agent_ports::agent_execution::{
    executions::{ExecutionUpdate, SubmissionMode},
    sessions::{ProviderContext, SessionChange, SessionSaveUnit, SessionStorage, StorageError},
};
use nessa_session_records::TranscriptFold;
use nessa_session_store::RecordStorage;
use rusqlite::{types::Value, Connection};

const SAVED: &str = include_str!("fixtures/saved_at_record_version_5.sql");

fn records(database: &Connection) -> Vec<Vec<Value>> {
    let mut rows = database
        .prepare("SELECT * FROM event_records ORDER BY offset")
        .unwrap();
    let columns = rows.column_count();
    let records = rows
        .query_map([], |row| (0..columns).map(|at| row.get(at)).collect())
        .unwrap();
    records.map(Result::unwrap).collect()
}

fn versions(database: &Connection) -> Vec<u64> {
    let mut rows = database
        .prepare("SELECT payload FROM event_records ORDER BY offset")
        .unwrap();
    let payloads = rows.query_map([], |row| row.get::<_, Vec<u8>>(0)).unwrap();
    payloads
        .filter_map(|payload| {
            let payload = payload.unwrap();
            let start = payload.windows(2).position(|pair| pair == b"{\"")?;
            let record: serde_json::Value = serde_json::from_slice(&payload[start..]).ok()?;
            record["schemaVersion"].as_u64()
        })
        .collect()
}

#[tokio::test]
async fn spec_saved_005_a_chat_saved_at_version_5_opens_shows_and_goes_on() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("sessions");
    drop(RecordStorage::new(&root).unwrap());
    sql(&root, &format!("PRAGMA foreign_keys=OFF;{SAVED}"));
    let database = Connection::open(root.join("records.sqlite3")).unwrap();
    let saved = records(&database);
    assert_eq!(saved.len(), 7);
    assert_eq!(versions(&database), [5; 5]);

    let storage = RecordStorage::new(&root).unwrap();
    let id = SessionId::new("saved-earlier").unwrap();
    let lease = storage.open_existing(id.clone()).await.unwrap().unwrap();
    let loaded = lease.load().await.unwrap();
    let state = loaded.snapshot().unwrap().clone();
    assert_eq!(state.provider, opened(&id).1.provider);
    let context = ProviderContext::recorded_after(ExecutionSessionId::new("remote").unwrap(), 0);
    assert_eq!(state.provider_context, context);
    let [first, second] = state.invocations.as_slice() else {
        panic!("two turns were saved: {:?}", state.invocations)
    };
    assert_eq!(first.request.execution_id.as_str(), "first");
    assert_eq!(first.submission, SubmissionMode::Queued);
    assert_eq!(first.result, Some(Ok(ExecutionOutcome::Completed)));
    assert!(matches!(
        first.events.as_slice(),
        [event] if matches!(event.update(), ExecutionUpdate::Message(text) if text.as_str() == "an answer")
    ));
    assert_eq!(second.request.execution_id.as_str(), "second");
    assert!(second.events.is_empty());

    let after = ProviderContext::recorded_after(ExecutionSessionId::new("later").unwrap(), 0);
    let moved = SessionChange::ProviderContext {
        before: context,
        after: after.clone(),
    };
    lease
        .save_changes(
            loaded.binding().clone(),
            vec![SessionSaveUnit::new(vec![moved]).unwrap()],
        )
        .await
        .unwrap();
    let loaded = lease.load().await.unwrap();
    assert_eq!(loaded.snapshot().unwrap().provider_context, after);
    assert_eq!(loaded.snapshot().unwrap().invocations, state.invocations);
    let (scope, emitted) = emitted_records(&storage, &id).await;
    let mut shown = TranscriptFold::new(scope).unwrap();
    shown.apply(&emitted).unwrap();
    assert_eq!(shown.snapshot(), loaded.snapshot());
    drop(lease);
    storage.shutdown().await.unwrap();
    assert_eq!(records(&database)[..7], saved);
    assert_eq!(
        versions(&database),
        [5, 5, 5, 5, 5, StorageError::SCHEMA_VERSION]
    );
}
