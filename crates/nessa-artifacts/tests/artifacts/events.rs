use std::sync::Arc;

use nessa_artifacts::{
    application::{ArtifactRecords, ArtifactStore},
    infrastructure::{MemoryBytes, SqlArtifactRecords},
};
use nessa_data::SqlStore;

use super::support::{by, postgres, publish, revise, sqlite};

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

    assert_eq!(pod_a.poll_remote_events().await.unwrap(), 0);
    assert_eq!(pod_b.poll_remote_events().await.unwrap(), 2);
    assert!(changes_b.has_changed().unwrap());
    changes_b.borrow_and_update();
    assert!(removals_b.try_recv().is_err());

    pod_a
        .delete(created.id, by("delete-1"), 2_000)
        .await
        .unwrap();
    assert_eq!(removals_a.try_recv().unwrap(), created.id);
    assert_eq!(pod_a.poll_remote_events().await.unwrap(), 0);
    assert!(removals_a.try_recv().is_err());

    assert_eq!(pod_b.poll_remote_events().await.unwrap(), 1);
    assert!(changes_b.has_changed().unwrap());
    assert_eq!(removals_b.try_recv().unwrap(), created.id);
    assert!(removals_b.try_recv().is_err());

    let pod_c = ArtifactStore::new(Arc::new(SqlArtifactRecords::new(sql.clone())), bytes);
    let changes_c = pod_c.changes();
    let mut removals_c = pod_c.removals();
    assert_eq!(pod_c.poll_remote_events().await.unwrap(), 0);
    assert!(!changes_c.has_changed().unwrap());
    assert!(removals_c.try_recv().is_err());

    records_a
        .prune_events(2_000 + 2 * 60 * 60 * 1000)
        .await
        .unwrap();
    assert_eq!(records_a.latest_event_seq().await.unwrap(), 0);
}

#[tokio::test]
async fn cross_pod_artifact_events_propagate_on_sqlite() {
    let world = sqlite();
    let sql = world.sql.clone().expect("sqlite world has SqlStore");
    cross_pod_events_propagate_and_skip_local_and_historical(sql).await;
}

#[tokio::test]
async fn cross_pod_artifact_events_propagate_on_postgres() {
    let Some(world) = postgres() else {
        eprintln!("NESSA_POSTGRES_URL is not set; Postgres cross-pod artifact events test skipped");
        return;
    };
    let sql = world.sql.clone().expect("postgres world has SqlStore");
    cross_pod_events_propagate_and_skip_local_and_historical(sql).await;
}
