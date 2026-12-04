//! The conversation record store on the deployment's shared Postgres: two
//! replicas see the same records, and a writer of an older epoch is refused
//! once a newer leader has opened the store. Needs `NESSA_POSTGRES_URL`, like
//! the other tests here; without it they pass without running.
use nessa_deployment::DeploymentId;
use nessa_postgres::{record_store, DeploymentSchemas, Pool, PoolOptions};
use nessa_sdk::{
    application::agent_execution::{
        providers::ProviderIdentity,
        sessions::{ProviderContext, SessionChange, SessionSaveUnit, SessionStorage, StorageError},
    },
    domain::agent_execution::sessions::SessionId,
    infrastructure::session_storage::RecordStorage,
};

fn pool() -> Option<Pool> {
    let url = std::env::var("NESSA_POSTGRES_URL").ok()?;
    Some(Pool::new(&url, PoolOptions::default()).unwrap())
}

fn fresh(label: &str) -> DeploymentSchemas {
    let nanos = std::time::SystemTime::UNIX_EPOCH
        .elapsed()
        .unwrap()
        .subsec_nanos();
    DeploymentSchemas::for_deployment(
        &DeploymentId::new(format!("{label}-{}-{nanos}", std::process::id())).unwrap(),
    )
}

fn opened(id: &SessionId) -> SessionChange {
    SessionChange::Opened {
        id: id.clone(),
        provider: ProviderIdentity::new("fixture", "model", "workspace").unwrap(),
        context: ProviderContext::Absent,
    }
}

async fn save_opened(storage: &RecordStorage, id: &SessionId) -> Result<(), StorageError> {
    let lease = storage.open(id.clone()).await?;
    let binding = lease.load().await?.binding().clone();
    lease
        .save_changes(
            binding,
            vec![SessionSaveUnit::new(vec![opened(id)]).unwrap()],
        )
        .await
        .map(drop)
}

#[tokio::test]
async fn a_newer_leader_reads_the_records_and_the_older_one_is_refused() {
    let Some(pool) = pool() else { return };
    let schemas = fresh("records");
    let first_root = tempfile::tempdir().unwrap();
    let second_root = tempfile::tempdir().unwrap();

    let first = RecordStorage::shared(
        first_root.path().join("sessions"),
        record_store(&pool, &schemas),
    )
    .unwrap()
    .fenced(1);
    first.initialize().await.unwrap();
    let before = SessionId::new("before").unwrap();
    save_opened(&first, &before).await.unwrap();

    let second = RecordStorage::shared(
        second_root.path().join("sessions"),
        record_store(&pool, &schemas),
    )
    .unwrap()
    .fenced(2);
    second.initialize().await.unwrap();
    let carried = second.open_existing(before).await.unwrap().unwrap();
    assert!(carried.load().await.unwrap().snapshot().is_some());
    drop(carried);

    let late = SessionId::new("late").unwrap();
    assert!(
        save_opened(&first, &late).await.is_err(),
        "the deposed writer must not add records"
    );
    assert!(second.open_existing(late.clone()).await.unwrap().is_none());
    save_opened(&second, &late).await.unwrap();
}
