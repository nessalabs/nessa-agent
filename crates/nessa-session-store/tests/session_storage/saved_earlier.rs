//! A session saved by the build before the record format left this crate
//! (commit 21c2061d). It holds two finished saves and one cut off after its
//! first unit.

use super::{fixtures::sql, opened};
use nessa_agent_domain::agent_execution::sessions::{ExecutionSessionId, SessionId};
use nessa_agent_engine::agent_execution::{
    executions::ExecutionUpdate,
    sessions::{ProviderContext, SessionChange, SessionSaveUnit, SessionStorage},
};
use nessa_session_store::RecordStorage;
use rusqlite::{types::Value, Connection};

const SAVED: &str = include_str!("fixtures/saved_before_the_records_crate.sql");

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

#[tokio::test]
async fn a_session_saved_before_the_records_crate_opens_and_goes_on() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("sessions");
    drop(RecordStorage::new(&root).unwrap());
    sql(&root, &format!("PRAGMA foreign_keys=OFF;{SAVED}"));
    let database = Connection::open(root.join("records.sqlite3")).unwrap();
    let saved = records(&database);
    assert_eq!(saved.len(), 6);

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
    drop(lease);
    storage.shutdown().await.unwrap();
    assert_eq!(records(&database)[..6], saved);
}
