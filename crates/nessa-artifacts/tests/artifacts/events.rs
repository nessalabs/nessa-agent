use std::{
    sync::{mpsc, Arc},
    time::Duration,
};

use nessa_artifacts::{
    application::{ArtifactRecords, ArtifactStore},
    infrastructure::{MemoryBytes, SqlArtifactRecords},
};
use nessa_data::{params, Dialect, SqlError, SqlStore};

use super::support::{by, fresh, postgres, publish, revise, sqlite};

/// Waits until no older transaction, of any database of the server, holds back
/// an event that is already committed.
async fn nothing_held_back(sql: &SqlStore) {
    if sql.dialect() == Dialect::Sqlite {
        return;
    }
    let held_back = || {
        sql.read(|tx| {
            let held: i64 = tx
                .query_one(
                    "SELECT COUNT(*) FROM artifact_events \
                     WHERE xid >= pg_snapshot_xmin(pg_current_snapshot())",
                    params![],
                )?
                .get(0)?;
            Ok::<_, SqlError>(held > 0)
        })
        .unwrap()
    };
    tokio::time::timeout(Duration::from_secs(60), async {
        while held_back() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("another transaction stayed open for a minute");
}

async fn remote_events(pod: &ArtifactStore, sql: &SqlStore) -> usize {
    nothing_held_back(sql).await;
    pod.poll_remote_events().await.unwrap()
}

async fn cross_pod_events_propagate_and_skip_local_and_historical(sql: SqlStore) {
    let bytes = Arc::<MemoryBytes>::default();
    let records_a = Arc::new(SqlArtifactRecords::new(sql.clone()));
    let records_b = Arc::new(SqlArtifactRecords::new(sql.clone()));
    let pod_a = ArtifactStore::new(records_a.clone(), bytes.clone());
    let pod_b = ArtifactStore::new(records_b.clone(), bytes.clone());

    let mut changes_b = pod_b.changes();
    let mut removals_b = pod_b.removals();
    let mut removals_a = pod_a.removals();

    let created = pod_a
        .write(b"v1".to_vec(), publish(1, "plan.md"))
        .await
        .unwrap();
    pod_a
        .write(b"v2".to_vec(), revise(created.id, created.version))
        .await
        .unwrap();

    assert_eq!(remote_events(&pod_a, &sql).await, 0);
    assert_eq!(remote_events(&pod_b, &sql).await, 2);
    assert!(changes_b.has_changed().unwrap());
    changes_b.borrow_and_update();
    assert!(removals_b.try_recv().is_err());

    pod_a
        .delete(created.id, by("delete-1"), 2_000)
        .await
        .unwrap();
    assert_eq!(removals_a.try_recv().unwrap(), created.id);
    assert_eq!(remote_events(&pod_a, &sql).await, 0);
    assert!(removals_a.try_recv().is_err());

    assert_eq!(remote_events(&pod_b, &sql).await, 1);
    assert!(changes_b.has_changed().unwrap());
    assert_eq!(removals_b.try_recv().unwrap(), created.id);
    assert!(removals_b.try_recv().is_err());

    let pod_c = ArtifactStore::new(
        Arc::new(SqlArtifactRecords::new(sql.clone())),
        bytes.clone(),
    );
    let changes_c = pod_c.changes();
    let mut removals_c = pod_c.removals();
    assert_eq!(remote_events(&pod_c, &sql).await, 0);
    assert!(!changes_c.has_changed().unwrap());
    assert!(removals_c.try_recv().is_err());

    let pod_lagging = ArtifactStore::new(
        Arc::new(SqlArtifactRecords::new(sql.clone())),
        bytes.clone(),
    );
    let mut changes_lag = pod_lagging.changes();
    let mut reconciliations_lag = pod_lagging.reconciliations();

    let created_before_prune = pod_a
        .write(b"before-prune".to_vec(), publish(2, "lagged.md"))
        .await
        .unwrap();
    pod_a
        .delete(created_before_prune.id, by("delete-lagged"), 2_500)
        .await
        .unwrap();

    nothing_held_back(&sql).await;
    records_a
        .prune_events(2_500 + 2 * 60 * 60 * 1000)
        .await
        .unwrap();
    assert!(records_a.latest_event_cursor().await.unwrap().seq > 0);

    assert_eq!(remote_events(&pod_lagging, &sql).await, 0);
    assert!(changes_lag.has_changed().unwrap());
    assert!(reconciliations_lag.has_changed().unwrap());
    changes_lag.borrow_and_update();
    reconciliations_lag.borrow_and_update();

    let after_prune = pod_a
        .write(b"after-prune".to_vec(), publish(3, "fresh.md"))
        .await
        .unwrap();
    assert_eq!(remote_events(&pod_lagging, &sql).await, 1);
    assert!(changes_lag.has_changed().unwrap());
    assert!(!reconciliations_lag.has_changed().unwrap());
    assert_eq!(after_prune.version, 1);
}

#[tokio::test]
async fn cross_pod_artifact_events_propagate_on_sqlite() {
    let world = sqlite();
    let sql = world.sql.clone().expect("sqlite world has SqlStore");
    cross_pod_events_propagate_and_skip_local_and_historical(sql).await;
}

static PG_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn cross_pod_artifact_events_propagate_on_postgres() {
    let _guard = PG_LOCK.lock().await;
    let Some(world) = postgres() else {
        eprintln!("NESSA_POSTGRES_URL is not set; Postgres cross-pod artifact events test skipped");
        return;
    };
    let sql = world.sql.clone().expect("postgres world has SqlStore");
    cross_pod_events_propagate_and_skip_local_and_historical(sql).await;
}

#[tokio::test]
async fn postgres_concurrent_out_of_order_xid_seq_never_skips_events() {
    let _guard = PG_LOCK.lock().await;
    let Some(world) = postgres() else {
        eprintln!("NESSA_POSTGRES_URL is not set; Postgres xid/seq interleaving test skipped");
        return;
    };
    let sql = world.sql.clone().expect("postgres world has SqlStore");
    let bytes = Arc::<MemoryBytes>::default();
    let pod_b = ArtifactStore::new(Arc::new(SqlArtifactRecords::new(sql.clone())), bytes);
    let mut changes_b = pod_b.changes();
    let mut removals_b = pod_b.removals();

    let id_a = fresh();
    let id_b = fresh();

    let (a_has_xid_tx, a_has_xid_rx) = mpsc::channel::<()>();
    let (b_inserted_tx, b_inserted_rx) = mpsc::channel::<()>();
    let (release_b_tx, release_b_rx) = mpsc::channel::<()>();

    let sql_a = sql.clone();
    let id_a_text = id_a.to_string();
    let thread_a = std::thread::spawn(move || {
        sql_a
            .write(move |tx| {
                let xid_a: String = tx
                    .query_one("SELECT pg_current_xact_id()::text", params![])?
                    .get(0)?;
                a_has_xid_tx.send(()).unwrap();
                b_inserted_rx.recv().unwrap();
                let seq_a: u64 = tx
                    .query_one(
                        "INSERT INTO artifact_events(origin, kind, artifact_id, created_at_ms) \
                         VALUES('pod-a', 'change', ?1, 1000) RETURNING seq",
                        params![id_a_text],
                    )?
                    .get(0)?;
                Ok::<(String, u64), SqlError>((xid_a, seq_a))
            })
            .unwrap()
    });

    let sql_b = sql.clone();
    let id_b_text = id_b.to_string();
    let thread_b = std::thread::spawn(move || {
        a_has_xid_rx.recv().unwrap();
        sql_b
            .write(move |tx| {
                let xid_b: String = tx
                    .query_one("SELECT pg_current_xact_id()::text", params![])?
                    .get(0)?;
                let seq_b: u64 = tx
                    .query_one(
                        "INSERT INTO artifact_events(origin, kind, artifact_id, created_at_ms) \
                         VALUES('pod-b-writer', 'removed', ?1, 1000) RETURNING seq",
                        params![id_b_text],
                    )?
                    .get(0)?;
                b_inserted_tx.send(()).unwrap();
                release_b_rx.recv().unwrap();
                Ok::<(String, u64), SqlError>((xid_b, seq_b))
            })
            .unwrap()
    });

    let (xid_a, seq_a) = thread_a.join().unwrap();

    assert_eq!(remote_events(&pod_b, &sql).await, 1);
    assert!(changes_b.has_changed().unwrap());
    changes_b.borrow_and_update();
    assert!(removals_b.try_recv().is_err());

    release_b_tx.send(()).unwrap();
    let (xid_b, seq_b) = thread_b.join().unwrap();

    assert!(xid_a.parse::<u64>().unwrap() < xid_b.parse::<u64>().unwrap());
    assert!(seq_b < seq_a);

    assert_eq!(remote_events(&pod_b, &sql).await, 1);
    assert!(changes_b.has_changed().unwrap());
    assert_eq!(removals_b.try_recv().unwrap(), id_b);
    assert!(removals_b.try_recv().is_err());
}

#[tokio::test]
async fn deferred_cursor_initialization_notifies_changes_and_reconciliations() {
    let dir = tempfile::tempdir().unwrap();
    let private = dir.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("deferred.sqlite3");
    let sql = nessa_data::SqlStore::sqlite(
        &path,
        nessa_artifacts::infrastructure::SCHEMA,
        nessa_data::Epoch::new(1).unwrap(),
    )
    .unwrap();
    sql.write(|tx| {
        tx.execute("DROP TABLE artifact_events", params![])?;
        Ok::<(), SqlError>(())
    })
    .unwrap();
    let records = Arc::new(SqlArtifactRecords::new(sql.clone()));
    assert_eq!(records.initial_event_cursor(), None);
    sql.write(|tx| {
        tx.execute(
            "CREATE TABLE artifact_events(\
             seq INTEGER PRIMARY KEY AUTOINCREMENT,\
             origin TEXT NOT NULL,\
             kind TEXT NOT NULL CHECK(kind IN ('change', 'removed')),\
             artifact_id TEXT,\
             created_at_ms INTEGER NOT NULL)",
            params![],
        )?;
        Ok::<(), SqlError>(())
    })
    .unwrap();

    let store = ArtifactStore::new(records, Arc::<MemoryBytes>::default());
    let mut changes = store.changes();
    let mut reconciliations = store.reconciliations();

    assert_eq!(store.poll_remote_events().await.unwrap(), 0);
    assert!(changes.has_changed().unwrap());
    assert!(reconciliations.has_changed().unwrap());
    changes.borrow_and_update();
    reconciliations.borrow_and_update();

    assert_eq!(store.poll_remote_events().await.unwrap(), 0);
    assert!(!changes.has_changed().unwrap());
    assert!(!reconciliations.has_changed().unwrap());
}
