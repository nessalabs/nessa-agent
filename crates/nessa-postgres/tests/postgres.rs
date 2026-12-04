//! Runs against a real Postgres named by `NESSA_POSTGRES_URL` (for example
//! `postgres://postgres@localhost:5432/postgres`). Without it the tests pass
//! without running, so `cargo test` needs no database; CI's store-contract
//! job sets it.
use nessa_deployment::application::contract_tests::lease_contract;
use nessa_deployment::DeploymentId;
use nessa_postgres::{
    ensure_schema, DeploymentSchemas, Pool, PoolOptions, PostgresError, PostgresLease,
    SchemaComponent,
};
use std::time::Duration;

fn pool() -> Option<Pool> {
    let url = std::env::var("NESSA_POSTGRES_URL").ok()?;
    Some(Pool::new(&url, PoolOptions::default()).unwrap())
}

fn fresh(label: &str) -> DeploymentSchemas {
    let unique = format!(
        "{label}-{}",
        std::process::id() as u64 * 1_000_000 + u64::from(rand_suffix())
    );
    DeploymentSchemas::for_deployment(&DeploymentId::new(unique).unwrap())
}

fn rand_suffix() -> u32 {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u8(0);
    (hasher.finish() % 1_000_000) as u32
}

#[tokio::test]
async fn the_postgres_lease_keeps_the_contract() {
    let Some(pool) = pool() else { return };
    let ttl = Duration::from_millis(600);
    let schemas = fresh("lease");
    let lease = PostgresLease::open(pool, &schemas.deployment, ttl)
        .await
        .unwrap();
    lease_contract(&lease, ttl).await;
}

#[tokio::test]
async fn two_replicas_opening_at_once_create_the_tables_once() {
    let Some(pool) = pool() else { return };
    let schemas = fresh("race");
    let ttl = Duration::from_secs(5);
    let (a, b) = tokio::join!(
        PostgresLease::open(pool.clone(), &schemas.deployment, ttl),
        PostgresLease::open(pool.clone(), &schemas.deployment, ttl),
    );
    a.unwrap();
    b.unwrap();
}

#[tokio::test]
async fn a_schema_from_another_version_is_refused() {
    let Some(pool) = pool() else { return };
    let schemas = fresh("version");
    let v1 = SchemaComponent {
        name: "probe",
        version: 1,
        create: "CREATE TABLE {schema}.probe(x integer);",
    };
    ensure_schema(&pool, &schemas.deployment, v1).await.unwrap();
    ensure_schema(&pool, &schemas.deployment, v1).await.unwrap();
    let v2 = SchemaComponent { version: 2, ..v1 };
    assert!(matches!(
        ensure_schema(&pool, &schemas.deployment, v2).await,
        Err(PostgresError::SchemaMismatch {
            found: 1,
            expected: 2,
            ..
        })
    ));
}
