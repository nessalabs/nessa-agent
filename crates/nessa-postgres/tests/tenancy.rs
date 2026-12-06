use nessa_deployment::application::contract_tests::{tenancy_contract, tenancy_replay};
use nessa_deployment::application::{
    OrgTenancy, Revision, TenancyApplied, TenancyState, TenancyStore,
};
use nessa_deployment::{CellId, DeploymentId, Epoch};
use nessa_postgres::{
    ensure_schema, DeploymentRole, DeploymentSchemas, Pool, PoolOptions, PostgresError,
    PostgresTenancy, SchemaComponent,
};
use std::{sync::Arc, time::Duration};

fn url() -> Option<String> {
    std::env::var("NESSA_POSTGRES_URL").ok()
}

fn sized(url: &str, size: usize) -> Pool {
    Pool::new(
        url,
        PoolOptions {
            size,
            ..PoolOptions::default()
        },
    )
    .unwrap()
}

fn unique(label: &str) -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u8(0);
    format!(
        "{label}-{}-{}",
        std::process::id(),
        hasher.finish() % 1_000_000
    )
}

async fn login(admin_url: &str) -> String {
    let admin = sized(admin_url, 1);
    let name = unique("cell").replace('-', "_");
    let client = admin.get().await.unwrap();
    client
        .batch_execute(&format!(
            "CREATE ROLE \"{name}\" LOGIN CREATEROLE PASSWORD 'cell'"
        ))
        .await
        .unwrap();
    client
        .batch_execute(&format!("CREATE DATABASE \"{name}\" OWNER \"{name}\""))
        .await
        .unwrap();
    let (_, rest) = admin_url.split_once("://").unwrap();
    let host = rest.rsplit_once('@').map_or(rest, |(_, host)| host);
    let host = host.split_once('/').map_or(host, |(host, _)| host);
    format!("postgres://{name}:cell@{host}/{name}")
}

const NOTES: SchemaComponent = SchemaComponent {
    name: "notes",
    version: 1,
    create: "CREATE TABLE {schema}.notes(body text NOT NULL);",
};

fn denied(error: PostgresError) -> bool {
    matches!(&error, PostgresError::Unavailable(detail) if detail.contains("permission denied"))
}

#[tokio::test]
async fn the_postgres_tenancy_keeps_the_contract() {
    let Some(url) = url() else { return };
    let cell = CellId::new(unique("contract")).unwrap();
    let store = PostgresTenancy::open(sized(&url, 2), &cell).await.unwrap();
    let other = PostgresTenancy::open(sized(&url, 2), &cell).await.unwrap();
    tenancy_contract(&store, &other).await;
}

#[tokio::test]
async fn the_postgres_tenancy_agrees_with_the_rule_on_random_puts() {
    let Some(url) = url() else { return };
    for seed in [3, 17] {
        let cell = CellId::new(unique("replay")).unwrap();
        let store = PostgresTenancy::open(sized(&url, 2), &cell).await.unwrap();
        let other = PostgresTenancy::open(sized(&url, 2), &cell).await.unwrap();
        tenancy_replay(&store, &other, seed, 120).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn racing_puts_commit_once_per_revision() {
    let Some(url) = url() else { return };
    let cell = CellId::new(unique("race")).unwrap();
    let store = Arc::new(PostgresTenancy::open(sized(&url, 8), &cell).await.unwrap());
    let deployment = DeploymentId::new("acme").unwrap();
    for round in 0..6u64 {
        let expected = (round > 0).then(|| Revision::new(round));
        let racers = (0..8u64).map(|racer| {
            let store = Arc::clone(&store);
            let next = OrgTenancy {
                deployment: deployment.clone(),
                organization: "org-acme".into(),
                state: TenancyState::ALL[(racer % 2) as usize],
                placement_epoch: Epoch::new(1 + round).unwrap(),
                revision: Revision::new(1),
            };
            tokio::spawn(async move { store.put(expected, next).await.unwrap() })
        });
        let mut committed = 0;
        for racer in racers.collect::<Vec<_>>() {
            match racer.await.unwrap() {
                TenancyApplied::Committed(revision) => {
                    assert_eq!(revision.get(), round + 1);
                    committed += 1;
                }
                applied => assert_eq!(applied, TenancyApplied::Conflict),
            }
        }
        assert_eq!(committed, 1, "round {round}");
    }
}

#[tokio::test]
async fn a_deployment_role_reads_only_its_own_schemas() {
    let Some(admin) = url() else { return };
    let url = login(&admin).await;
    let cell_pool = sized(&url, 1);
    let acme = DeploymentId::new(unique("acme")).unwrap();
    let beta = DeploymentId::new(unique("beta")).unwrap();
    let acme_role = DeploymentRole::ensure(&cell_pool, &acme).await.unwrap();
    let beta_role = DeploymentRole::ensure(&cell_pool, &beta).await.unwrap();
    assert_eq!(
        DeploymentRole::ensure(&cell_pool, &acme).await.unwrap(),
        acme_role,
        "ensuring a role again changes nothing"
    );
    let acme_pool = acme_role.pool(&cell_pool, 1).unwrap();
    let beta_pool = beta_role.pool(&cell_pool, 1).unwrap();
    assert!(matches!(
        DeploymentRole::ensure(&acme_pool, &beta).await,
        Err(PostgresError::Invalid(_))
    ));
    assert!(acme_role.pool(&cell_pool, 0).is_err());
    assert!(beta_role.pool(&acme_pool, 1).is_err());

    let acme_schema = DeploymentSchemas::for_deployment(&acme).deployment;
    let beta_schema = DeploymentSchemas::for_deployment(&beta).deployment;
    ensure_schema(&acme_pool, &acme_schema, NOTES)
        .await
        .unwrap();
    ensure_schema(&beta_pool, &beta_schema, NOTES)
        .await
        .unwrap();
    let insert = |schema: &str| format!("INSERT INTO \"{schema}\".notes(body) VALUES('mine')");
    let select = |schema: &str| format!("SELECT body FROM \"{schema}\".notes");

    for (pool, own, foreign, role) in [
        (&acme_pool, &acme_schema, &beta_schema, &acme_role),
        (&beta_pool, &beta_schema, &acme_schema, &beta_role),
    ] {
        let client = pool.get().await.unwrap();
        let user: String = client
            .query_one("SELECT current_user::text", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(user, role.name());
        client.batch_execute(&insert(own)).await.unwrap();
        assert_eq!(client.query(&select(own), &[]).await.unwrap().len(), 1);
        for statement in [select(foreign), insert(foreign)] {
            let error = client.batch_execute(&statement).await.unwrap_err();
            let error = PostgresError::from(error);
            assert!(denied(error.clone()), "{statement}: {error}");
        }
    }

    let cell = CellId::new(unique("roles")).unwrap();
    let tenancy = PostgresTenancy::open(cell_pool.clone(), &cell)
        .await
        .unwrap();
    assert!(matches!(
        PostgresTenancy::open(acme_pool.clone(), &cell).await,
        Err(PostgresError::Invalid(_))
    ));
    assert_eq!(tenancy.list().await.unwrap(), vec![]);
    let tenancy_table = format!(
        "SELECT deployment FROM \"{}\".org_tenancy",
        DeploymentSchemas::cell(&cell)
    );
    let client = acme_pool.get().await.unwrap();
    let error = client.batch_execute(&tenancy_table).await.unwrap_err();
    assert!(
        denied(error.into()),
        "a deployment cannot read the cell's tenancy"
    );
    drop(client);

    let client = cell_pool.get().await.unwrap();
    let user: String = client
        .query_one("SELECT current_user::text", &[])
        .await
        .unwrap()
        .get(0);
    assert!(
        user.starts_with("cell_"),
        "the one connection is the login role again: {user}"
    );
    client.batch_execute(&tenancy_table).await.unwrap();
    for schema in [&acme_schema, &beta_schema] {
        let error = client.batch_execute(&select(schema)).await.unwrap_err();
        assert!(
            denied(error.into()),
            "the login role has no table rights of its own"
        );
    }
}

#[tokio::test]
async fn a_deployment_at_its_quota_waits_without_holding_others_back() {
    let Some(url) = url() else { return };
    let cell_pool = sized(&url, 4);
    let acme = DeploymentId::new(unique("quota-a")).unwrap();
    let beta = DeploymentId::new(unique("quota-b")).unwrap();
    let acme_pool = DeploymentRole::ensure(&cell_pool, &acme)
        .await
        .unwrap()
        .pool(&cell_pool, 2)
        .unwrap();
    let beta_pool = DeploymentRole::ensure(&cell_pool, &beta)
        .await
        .unwrap()
        .pool(&cell_pool, 2)
        .unwrap();
    let first = acme_pool.get().await.unwrap();
    let second = acme_pool.clone().get().await.unwrap();
    let wait = Duration::from_millis(200);
    assert!(
        tokio::time::timeout(wait, acme_pool.get()).await.is_err(),
        "a third checkout waits for the deployment's quota"
    );
    let other = beta_pool.get().await.unwrap();
    let cell = cell_pool.get().await.unwrap();
    drop(first);
    let third = tokio::time::timeout(Duration::from_secs(5), acme_pool.get())
        .await
        .expect("a returned connection frees the quota")
        .unwrap();
    drop((second, third, other, cell));

    let again = DeploymentRole::ensure(&cell_pool, &acme).await.unwrap();
    assert!(
        matches!(again.pool(&cell_pool, 3), Err(PostgresError::Invalid(_))),
        "one deployment has one quota on a pool"
    );
    let shared = again.pool(&cell_pool, 2).unwrap();
    let held = (shared.get().await.unwrap(), acme_pool.get().await.unwrap());
    assert!(
        tokio::time::timeout(wait, shared.get()).await.is_err(),
        "a second handle for the deployment draws on the same quota"
    );
    drop(held);
}
