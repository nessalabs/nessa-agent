use nessa_data::{
    params, postgres_layout, BlockingDatabase, Epoch, PoolOptions, PostgresTarget, SqlError,
    SqlSchema, SqlStore,
};
use nessa_deployment::application::{DeploymentAdministration, DeploymentLease, RestoreSource};
use nessa_deployment::{DeploymentId, SlotId};
use nessa_postgres::{
    DeploymentSchemas, LeaseConnections, Pool, PostgresAdministration, PostgresLease,
};
use std::time::Duration;

const SCHEMA: SqlSchema = SqlSchema {
    name: "restore_items",
    sqlite: "PRAGMA user_version = 1;
CREATE TABLE items(id TEXT PRIMARY KEY);",
    postgres: "CREATE TABLE items(id text PRIMARY KEY);",
    steps: &[],
};
const TTL: Duration = Duration::from_millis(400);

fn ids(store: &SqlStore) -> Vec<String> {
    store
        .read(|tx| {
            tx.query("SELECT id FROM items ORDER BY id", params![])?
                .iter()
                .map(|row| row.get::<String>(0))
                .collect::<Result<Vec<_>, SqlError>>()
        })
        .unwrap()
}

fn insert(store: &SqlStore, id: &str) -> Result<(), SqlError> {
    store.write(|tx| {
        tx.execute("INSERT INTO items(id) VALUES(?1)", params![id])
            .map(drop)
    })
}

#[test]
fn spec_dadm_001_a_real_sql_store_is_restored_and_refuses_the_older_epoch() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the restore of a real store did not run");
        return;
    };
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let unique = format!(
        "{}x{}",
        std::process::id(),
        std::time::SystemTime::UNIX_EPOCH
            .elapsed()
            .unwrap()
            .subsec_nanos()
    );
    let deployment = DeploymentId::new(format!("sqlrestore{unique}")).unwrap();
    let schemas = DeploymentSchemas::for_deployment(&deployment);
    let schema = DeploymentSchemas::store(&deployment, "items").unwrap();
    let scratch_name = format!("sqlscratch{unique}");
    let scratch_url = format!("{}/{scratch_name}", url.rsplit_once('/').unwrap().0);
    let pool = Pool::new(&url, PoolOptions::default()).unwrap();

    let open_lease = |url: &str| {
        runtime
            .block_on(PostgresLease::open(
                LeaseConnections::open(url).unwrap(),
                &schemas.deployment,
                TTL,
            ))
            .unwrap()
    };
    let open_store = |url: &str, epoch: u64| {
        let target = PostgresTarget {
            database: BlockingDatabase::open(url, PoolOptions::default()).unwrap(),
            schema: schema.clone(),
        };
        SqlStore::postgres(&target, SCHEMA, Epoch::new(epoch).unwrap()).unwrap()
    };

    let lease = open_lease(&url);
    let leader = runtime
        .block_on(lease.join(&SlotId::new("a").unwrap()))
        .unwrap();
    let before = runtime.block_on(lease.acquire(&leader)).unwrap().unwrap();
    let old = open_store(&url, before.epoch.get());
    insert(&old, "after-the-point").unwrap();

    runtime.block_on(async {
        let client = pool.get().await.unwrap();
        client
            .batch_execute(&format!("CREATE DATABASE {scratch_name}"))
            .await
            .unwrap();
    });
    drop(open_lease(&scratch_url));
    insert(&open_store(&scratch_url, 1), "at-the-point").unwrap();

    std::thread::sleep(TTL * 2);
    let operator = runtime
        .block_on(lease.join(&SlotId::new("admin").unwrap()))
        .unwrap();
    let grant = runtime.block_on(lease.acquire(&operator)).unwrap().unwrap();
    let administration = PostgresAdministration::new(
        pool.clone(),
        deployment.clone(),
        vec![postgres_layout(schema.clone(), SCHEMA).unwrap()],
    )
    .unwrap();
    let report = runtime.block_on(administration.schema_report()).unwrap();
    let store_parts: Vec<_> = report.iter().filter(|part| part.schema == schema).collect();
    assert_eq!(store_parts.len(), 2);
    assert!(store_parts.iter().all(|part| part.matches()), "{report:?}");

    let source = RestoreSource {
        database_url: scratch_url,
    };
    runtime
        .block_on(administration.adopt_restore(&grant, &source))
        .unwrap();

    assert!(matches!(insert(&old, "zombie"), Err(SqlError::Deposed)));
    let restored = open_store(&url, grant.epoch.get());
    assert_eq!(ids(&restored), ["at-the-point"]);
    insert(&restored, "new").unwrap();

    runtime.block_on(async {
        let client = pool.get().await.unwrap();
        let _ = client
            .batch_execute(&format!(
                "DROP DATABASE IF EXISTS {scratch_name} WITH (FORCE)"
            ))
            .await;
    });
}
