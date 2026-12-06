use nessa_deployment::application::contract_tests::{lease_contract, RestoreWriter};
use nessa_deployment::DeploymentId;
use nessa_postgres::{
    ensure_schema, DeploymentSchemas, LeaseConnections, Pool, PoolOptions, PostgresError,
    PostgresLease, SchemaComponent,
};
use std::time::Duration;

fn url() -> Option<String> {
    std::env::var("NESSA_POSTGRES_URL").ok()
}

fn pool() -> Option<Pool> {
    Some(Pool::new(&url()?, PoolOptions::default()).unwrap())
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
async fn the_postgres_route_keeps_the_contract() {
    let Some(url) = url() else { return };
    let ttl = Duration::from_millis(600);
    let schemas = fresh("route");
    let lease = PostgresLease::open(
        LeaseConnections::open(&url).unwrap(),
        &schemas.deployment,
        ttl,
    )
    .await
    .unwrap();
    nessa_deployment::application::contract_tests::route_contract(&lease, &lease, ttl).await;
}

#[tokio::test]
async fn a_publish_racing_a_new_holder_waits_and_is_refused() {
    use nessa_deployment::application::{DeploymentLease, LeaderRoute, Published};
    let Some(pool) = pool() else { return };
    let schemas = fresh("route-race");
    let lease = std::sync::Arc::new(
        PostgresLease::open(
            LeaseConnections::open(&url().unwrap()).unwrap(),
            &schemas.deployment,
            Duration::from_secs(30),
        )
        .await
        .unwrap(),
    );
    let a = lease
        .join(&nessa_deployment::SlotId::new("a").unwrap())
        .await
        .unwrap();
    let grant = lease.acquire(&a).await.unwrap().unwrap();
    let successor = pool.get().await.unwrap();
    successor
        .batch_execute(&format!(
            "BEGIN; UPDATE \"{}\".deployment_lease SET epoch=epoch+1, slot='b', incarnation=1",
            schemas.deployment
        ))
        .await
        .unwrap();
    let address = nessa_deployment::RelayAddress::new("127.0.0.1:7001").unwrap();
    let publishing = tokio::spawn({
        let lease = lease.clone();
        async move { lease.publish(&grant, &address).await.unwrap() }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        !publishing.is_finished(),
        "a publish waits for a lease change in flight"
    );
    successor.batch_execute("COMMIT").await.unwrap();
    assert_eq!(publishing.await.unwrap(), Published::Refused);
    assert_eq!(lease.route().await.unwrap(), None);
}

#[tokio::test]
async fn a_lower_epoch_never_replaces_a_newer_route() {
    use nessa_deployment::application::{DeploymentLease, LeaderRoute, Published};
    let Some(pool) = pool() else { return };
    let schemas = fresh("route-order");
    let lease = PostgresLease::open(
        LeaseConnections::open(&url().unwrap()).unwrap(),
        &schemas.deployment,
        Duration::from_secs(30),
    )
    .await
    .unwrap();
    let a = lease
        .join(&nessa_deployment::SlotId::new("a").unwrap())
        .await
        .unwrap();
    let grant = lease.acquire(&a).await.unwrap().unwrap();
    pool.get()
        .await
        .unwrap()
        .batch_execute(&format!(
            "INSERT INTO \"{}\".leader_route VALUES(true,'b','127.0.0.1:7002',99)",
            schemas.deployment
        ))
        .await
        .unwrap();
    let address = nessa_deployment::RelayAddress::new("127.0.0.1:7001").unwrap();
    assert_eq!(
        lease.publish(&grant, &address).await.unwrap(),
        Published::Refused
    );
    assert_eq!(lease.route().await.unwrap().unwrap().epoch.get(), 99);
}

#[tokio::test]
async fn the_postgres_lease_keeps_the_contract() {
    let Some(url) = url() else { return };
    let ttl = Duration::from_secs(3);
    let schemas = fresh("lease");
    let lease = PostgresLease::open(
        LeaseConnections::open(&url).unwrap(),
        &schemas.deployment,
        ttl,
    )
    .await
    .unwrap();
    lease_contract(
        &lease,
        ttl,
        &RestoreDouble {
            pool: pool().unwrap(),
            schema: schemas.deployment,
        },
    )
    .await;
}

struct RestoreDouble {
    pool: Pool,
    schema: String,
}

#[async_trait::async_trait]
impl RestoreWriter for RestoreDouble {
    async fn write_fresh_store(&self) {
        self.pool
            .get()
            .await
            .unwrap()
            .batch_execute(&format!(
                "UPDATE \"{}\".deployment_lease SET store_incarnation=gen_random_uuid()",
                self.schema
            ))
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn the_term_reads_the_row_without_holding_the_lease() {
    use nessa_deployment::application::DeploymentLease;
    let Some(url) = url() else { return };
    let ttl = Duration::from_secs(5);
    let schemas = fresh("term");
    let lease = PostgresLease::open(
        LeaseConnections::open(&url).unwrap(),
        &schemas.deployment,
        ttl,
    )
    .await
    .unwrap();
    assert_eq!(lease.read_term().await.unwrap(), None);
    let replica = lease
        .join(&nessa_deployment::SlotId::new("a").unwrap())
        .await
        .unwrap();
    let grant = lease.acquire(&replica).await.unwrap().unwrap();
    assert_eq!(lease.read_term().await.unwrap(), Some(grant.term()));
    lease.release(&grant).await.unwrap();
    assert_eq!(lease.read_term().await.unwrap(), Some(grant.term()));
}

#[tokio::test]
async fn two_replicas_opening_at_once_create_the_tables_once() {
    let Some(url) = url() else { return };
    let schemas = fresh("race");
    let ttl = Duration::from_secs(5);
    let (a, b) = tokio::join!(
        PostgresLease::open(
            LeaseConnections::open(&url).unwrap(),
            &schemas.deployment,
            ttl
        ),
        PostgresLease::open(
            LeaseConnections::open(&url).unwrap(),
            &schemas.deployment,
            ttl
        ),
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

#[test]
fn the_postgres_registry_keeps_the_contract() {
    let Some(url) = std::env::var("NESSA_POSTGRES_URL").ok() else {
        return;
    };
    let schemas = fresh("registry");
    let registry = nessa_postgres::PostgresRegistry::open(
        nessa_postgres::BlockingDatabase::open(&url, PoolOptions::default()).unwrap(),
        &schemas.deployment,
        Duration::from_millis(50),
    )
    .unwrap();
    nessa_deployment::application::contract_tests::registry_contract(&registry, &registry);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_registry_answers_from_inside_an_async_caller() {
    let Some(url) = std::env::var("NESSA_POSTGRES_URL").ok() else {
        return;
    };
    let schemas = fresh("registry-async");
    let registry = nessa_postgres::PostgresRegistry::open(
        nessa_postgres::BlockingDatabase::open(&url, PoolOptions::default()).unwrap(),
        &schemas.deployment,
        Duration::from_secs(1),
    )
    .unwrap();
    use nessa_deployment::application::RegistryStore;
    registry
        .raise(nessa_deployment::Epoch::new(1).unwrap())
        .unwrap();
    let scope = nessa_deployment::application::RegistryScope::new("credentials");
    assert_eq!(registry.load(&scope).unwrap(), None);
    drop(registry);
}

#[test]
fn a_registry_call_from_the_only_worker_does_not_wait_on_that_worker() {
    let Some(url) = std::env::var("NESSA_POSTGRES_URL").ok() else {
        return;
    };
    let worker = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let schemas = fresh("registry-one-worker");
    let (done, finished) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        worker.block_on(async move {
            let lease_pool = Pool::new(&url, PoolOptions::default()).unwrap();
            drop(lease_pool.get().await.unwrap());
            let registry = nessa_postgres::PostgresRegistry::open(
                nessa_postgres::BlockingDatabase::open(&url, PoolOptions::default()).unwrap(),
                &schemas.deployment,
                Duration::from_secs(1),
            )
            .unwrap();
            use nessa_deployment::application::RegistryStore;
            let epoch = nessa_deployment::Epoch::new(1).unwrap();
            registry.raise(epoch).unwrap();
            let scope = nessa_deployment::application::RegistryScope::new("credentials");
            registry.apply(epoch, &scope, None, b"{}").unwrap();
            assert!(registry.load(&scope).unwrap().is_some());
            drop(lease_pool);
            drop(registry);
            done.send(()).unwrap();
        })
    });
    finished
        .recv_timeout(Duration::from_secs(20))
        .expect("a registry call made on the only worker finishes");
    thread.join().unwrap();
}

#[tokio::test]
async fn a_keep_alive_never_waits_for_a_data_connection() {
    use nessa_deployment::application::{DeploymentLease, Held};
    let Some(url) = url() else { return };
    let data = Pool::new(
        &url,
        PoolOptions {
            size: 1,
            ..PoolOptions::default()
        },
    )
    .unwrap();
    let busy = data.get().await.unwrap();
    let schemas = fresh("busy");
    let lease = PostgresLease::open(
        LeaseConnections::open(&url).unwrap(),
        &schemas.deployment,
        Duration::from_secs(30),
    )
    .await
    .unwrap();
    let replica = lease
        .join(&nessa_deployment::SlotId::new("a").unwrap())
        .await
        .unwrap();
    let grant = lease.acquire(&replica).await.unwrap().unwrap();
    for _ in 0..3 {
        let answer = tokio::time::timeout(Duration::from_secs(20), lease.keep_alive(&grant))
            .await
            .expect("a keep-alive waited for the data pool");
        assert_eq!(answer.unwrap(), Held::Yours);
    }
    drop(busy);
}

fn routing_domain() -> nessa_placement::HostName {
    nessa_placement::HostName::new(nessa_placement::application::contract_tests::CONTRACT_DOMAIN)
        .unwrap()
}

#[tokio::test]
async fn the_postgres_placement_keeps_the_contract() {
    let Some(pool) = pool() else { return };
    let schema = fresh("cp").deployment;
    let placement = nessa_postgres::PostgresPlacement::open(
        pool,
        &schema,
        routing_domain(),
        Duration::from_millis(20),
    )
    .await
    .unwrap();
    let last =
        nessa_placement::application::contract_tests::placement_contract(&placement, &placement)
            .await;
    let wire = nessa_placement::infrastructure::wire::WireSnapshot::from(&last);
    assert_eq!(
        nessa_placement::PlacementSnapshot::try_from(&wire).unwrap(),
        last
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_placement_writers_take_distinct_epochs_and_one_wins_each_race() {
    use nessa_placement::application::{PlacementError, PlacementFeed, PlacementStore};
    use nessa_placement::{HostName, PlacementSnapshot, RouteAddress, RouteKey};
    let Some(pool) = pool() else { return };
    let schema = fresh("cp-race").deployment;
    let open = || {
        nessa_postgres::PostgresPlacement::open(
            pool.clone(),
            &schema,
            routing_domain(),
            Duration::from_millis(20),
        )
    };
    let placement = std::sync::Arc::new(open().await.unwrap());
    let other = std::sync::Arc::new(open().await.unwrap());
    let cell = nessa_deployment::CellId::new("eu1").unwrap();
    let slot = nessa_deployment::SlotId::new("a").unwrap();
    let address = RouteAddress::new("10.0.0.1:7443").unwrap();
    let registered = placement
        .replica(&cell, &slot, &address, None)
        .await
        .unwrap();
    let chat = HostName::new("chat.acme.com").unwrap();
    let mut writers = Vec::new();
    for index in 0..24u32 {
        let store = if index % 2 == 0 {
            placement.clone()
        } else {
            other.clone()
        };
        let (cell, slot, chat) = (cell.clone(), slot.clone(), chat.clone());
        writers.push(tokio::spawn(async move {
            let own = DeploymentId::new(format!("d{index}")).unwrap();
            let shared = DeploymentId::new("shared").unwrap();
            let placed = store.place(&own, &cell, None).await.unwrap();
            let raced = store.place(&shared, &cell, None).await;
            let bound = store.alias(&chat, &own).await;
            let keyed = store.register_key(&own, [9; 32]).await;
            let weighed = store.set_weight(&cell, &slot, 7, registered).await;
            (placed, raced, bound, keyed, weighed)
        }));
    }
    let mut epochs = vec![registered];
    let (mut placed_shared, mut bound, mut keyed, mut weighed) = (0, 0, 0, 0);
    let won = |outcome: Result<(), PlacementError>, expected: PlacementError| match outcome {
        Ok(()) => 1,
        Err(error) => {
            assert_eq!(error, expected);
            0
        }
    };
    for writer in writers {
        let (own, raced, alias, key, weight) = writer.await.unwrap();
        epochs.push(own);
        match raced {
            Ok(epoch) => {
                placed_shared += 1;
                epochs.push(epoch);
            }
            Err(PlacementError::Stale { .. }) => {}
            Err(other) => panic!("{other}"),
        }
        bound += won(alias, PlacementError::Taken);
        keyed += won(key, PlacementError::Taken);
        match weight {
            Ok(epoch) => {
                weighed += 1;
                epochs.push(epoch);
            }
            Err(PlacementError::Stale { .. }) => {}
            Err(other) => panic!("{other}"),
        }
    }
    assert_eq!([placed_shared, bound, keyed, weighed], [1, 1, 1, 1]);
    let distinct: std::collections::BTreeSet<_> = epochs.iter().copied().collect();
    assert_eq!(distinct.len(), epochs.len());
    let snapshot: PlacementSnapshot = other.snapshot().await.unwrap();
    assert_eq!(snapshot.deployments.len(), 25);
    assert_eq!(snapshot.keys.len(), 2);
    assert!(snapshot.keys.contains_key(&RouteKey::Host(chat)));
}
