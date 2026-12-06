use nessa_deployment::application::contract_tests::{tenancy_contract, tenancy_replay};
use nessa_deployment::application::{
    OrgTenancy, Revision, TenancyApplied, TenancyState, TenancyStore,
};
use nessa_deployment::{CellId, DeploymentId, Epoch};
use nessa_postgres::{
    ensure_schema, DeploymentRole, DeploymentSchemas, LeaseConnections, Pool, PoolOptions,
    PostgresError, PostgresLease, PostgresTenancy, SchemaComponent,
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

struct Cell {
    admin: Pool,
    name: String,
    url: String,
    roles: Vec<String>,
}

impl Cell {
    async fn open(admin_url: &str) -> Self {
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
        Self {
            url: format!("postgres://{name}:cell@{host}/{name}"),
            admin,
            name,
            roles: Vec::new(),
        }
    }

    async fn role(&mut self, pool: &Pool, label: &str) -> DeploymentRole {
        let deployment = DeploymentId::new(unique(label)).unwrap();
        let role = DeploymentRole::ensure(pool, &deployment).await.unwrap();
        self.roles.push(role.name().to_owned());
        role
    }

    async fn close(self) {
        let client = self.admin.get().await.unwrap();
        client
            .batch_execute(&format!("DROP DATABASE \"{}\" WITH (FORCE)", self.name))
            .await
            .unwrap();
        for role in self.roles.iter().chain([&self.name]) {
            client
                .batch_execute(&format!("DROP ROLE IF EXISTS \"{role}\""))
                .await
                .unwrap();
        }
    }
}

async fn drop_cell_schema(url: &str, cell: &CellId) {
    sized(url, 1)
        .get()
        .await
        .unwrap()
        .batch_execute(&format!(
            "DROP SCHEMA \"{}\" CASCADE",
            DeploymentSchemas::cell(cell)
        ))
        .await
        .unwrap();
}

const NOTES: SchemaComponent = SchemaComponent {
    name: "notes",
    version: 1,
    create: "CREATE TABLE {schema}.notes(body text NOT NULL);",
};

async fn user(pool: &Pool) -> String {
    let client = pool.get().await.unwrap();
    client
        .query_one("SELECT current_user::text", &[])
        .await
        .unwrap()
        .get(0)
}

async fn run(pool: &Pool, statement: &str) -> Result<(), PostgresError> {
    let client = pool.get().await?;
    Ok(client.batch_execute(statement).await?)
}

#[tokio::test]
async fn spec_tenancy_003_contract_postgres() {
    let Some(url) = url() else { return };
    let cell = CellId::new(unique("contract")).unwrap();
    let store = PostgresTenancy::open(sized(&url, 2), &cell).await.unwrap();
    let other = PostgresTenancy::open(sized(&url, 2), &cell).await.unwrap();
    tenancy_contract(&store, &other).await;
    drop_cell_schema(&url, &cell).await;
}

#[tokio::test]
async fn spec_tenancy_003_replay_postgres() {
    let Some(url) = url() else { return };
    for seed in [3, 17] {
        let cell = CellId::new(unique("replay")).unwrap();
        let store = PostgresTenancy::open(sized(&url, 2), &cell).await.unwrap();
        let other = PostgresTenancy::open(sized(&url, 2), &cell).await.unwrap();
        tenancy_replay(&store, &other, seed, 120).await;
        drop_cell_schema(&url, &cell).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_tenancy_003_racing_puts_postgres() {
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
    drop(store);
    drop_cell_schema(&url, &cell).await;
}

#[tokio::test]
async fn spec_tenancy_004_own_schemas_only() {
    let Some(admin) = url() else { return };
    let mut cell = Cell::open(&admin).await;
    let cell_pool = sized(&cell.url, 2);
    let acme_role = cell.role(&cell_pool, "acme").await;
    let beta_role = cell.role(&cell_pool, "beta").await;
    assert_eq!(
        DeploymentRole::ensure(&cell_pool, acme_role.deployment())
            .await
            .unwrap(),
        acme_role,
        "ensuring a role again changes nothing"
    );
    let acme_pool = acme_role.pool(&cell_pool, 1).unwrap();
    let beta_pool = beta_role.pool(&cell_pool, 1).unwrap();
    assert!(matches!(
        DeploymentRole::ensure(&acme_pool, beta_role.deployment()).await,
        Err(PostgresError::Invalid(_))
    ));
    assert!(beta_role.pool(&acme_pool, 1).is_err());

    let acme_schema = DeploymentSchemas::for_deployment(acme_role.deployment()).deployment;
    let beta_schema = DeploymentSchemas::for_deployment(beta_role.deployment()).deployment;
    assert!(
        matches!(
            ensure_schema(&acme_pool, &beta_schema, NOTES).await,
            Err(PostgresError::Invalid(_))
        ),
        "a deployment handed another deployment's schema name is refused"
    );
    ensure_schema(&acme_pool, &acme_schema, NOTES)
        .await
        .unwrap();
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
        assert_eq!(user(pool).await, role.name());
        run(pool, &insert(own)).await.unwrap();
        run(pool, &select(own)).await.unwrap();
        for statement in [
            select(foreign),
            insert(foreign),
            "CREATE SCHEMA d_made_by_a_deployment".to_owned(),
        ] {
            let refused = run(pool, &statement).await;
            assert!(
                matches!(refused, Err(PostgresError::Denied(_))),
                "{statement}: {refused:?}"
            );
        }
    }

    let tenancy_cell = CellId::new(unique("roles")).unwrap();
    let tenancy = PostgresTenancy::open(cell_pool.clone(), &tenancy_cell)
        .await
        .unwrap();
    assert!(matches!(
        PostgresTenancy::open(acme_pool.clone(), &tenancy_cell).await,
        Err(PostgresError::Invalid(_))
    ));
    assert_eq!(tenancy.list().await.unwrap(), vec![]);
    let tenancy_table = format!(
        "SELECT deployment FROM \"{}\".org_tenancy",
        DeploymentSchemas::cell(&tenancy_cell)
    );
    assert!(
        matches!(
            run(&acme_pool, &tenancy_table).await,
            Err(PostgresError::Denied(_))
        ),
        "a deployment cannot read the cell's tenancy"
    );

    assert_eq!(
        user(&cell_pool).await,
        cell.name,
        "the cell's handle is the login role"
    );
    run(&cell_pool, &tenancy_table).await.unwrap();
    for schema in [&acme_schema, &beta_schema] {
        assert!(
            matches!(
                run(&cell_pool, &select(schema)).await,
                Err(PostgresError::Denied(_))
            ),
            "the login role has no table rights of its own"
        );
    }

    let lease = PostgresLease::open(
        LeaseConnections::open_as(&cell.url, &acme_role).unwrap(),
        &acme_schema,
        Duration::from_secs(30),
    )
    .await
    .unwrap();
    drop(lease);
    assert!(
        matches!(
            PostgresLease::open(
                LeaseConnections::open_as(&cell.url, &beta_role).unwrap(),
                &acme_schema,
                Duration::from_secs(30),
            )
            .await,
            Err(PostgresError::Invalid(_))
        ),
        "a lease under one role cannot sit in another deployment's schema"
    );
    drop((tenancy, acme_pool, beta_pool, cell_pool));
    cell.close().await;
}

#[tokio::test]
async fn spec_tenancy_004_role_not_set_not_handed_out() {
    let Some(admin) = url() else { return };
    let mut cell = Cell::open(&admin).await;
    let cell_pool = sized(&cell.url, 2);
    let role = cell.role(&cell_pool, "dropped").await;
    let pool = role.pool(&cell_pool, 1).unwrap();
    assert_eq!(user(&pool).await, role.name());
    run(&cell_pool, &format!("DROP ROLE \"{}\"", role.name()))
        .await
        .unwrap();
    for _ in 0..3 {
        assert!(
            pool.get().await.is_err(),
            "no connection is handed out under a role that cannot be set"
        );
    }
    for _ in 0..3 {
        assert_eq!(user(&cell_pool).await, cell.name);
    }
    drop((pool, cell_pool));
    cell.close().await;
}

#[tokio::test]
async fn spec_tenancy_004_role_with_more_rights_refused() {
    let Some(admin) = url() else { return };
    let mut cell = Cell::open(&admin).await;
    let cell_pool = sized(&cell.url, 2);
    let victim = cell.role(&cell_pool, "victim").await;
    let mark = "COMMENT ON ROLE \"{name}\" IS 'nessa deployment role'";
    let found = [
        vec!["CREATE ROLE \"{name}\" NOLOGIN NOINHERIT".to_owned()],
        vec![
            "CREATE ROLE \"{name}\" LOGIN NOINHERIT".to_owned(),
            mark.to_owned(),
        ],
        vec![
            "CREATE ROLE \"{name}\" NOLOGIN INHERIT".to_owned(),
            mark.to_owned(),
        ],
        vec![
            "CREATE ROLE \"{name}\" NOLOGIN NOINHERIT".to_owned(),
            mark.to_owned(),
            format!("GRANT \"{}\" TO \"{{name}}\"", victim.name()),
        ],
        vec![
            "CREATE ROLE \"{name}\" NOLOGIN NOINHERIT".to_owned(),
            mark.to_owned(),
            "CREATE ROLE \"{name}_mid\" NOLOGIN".to_owned(),
            "GRANT \"{name}\" TO \"{name}_mid\" WITH INHERIT TRUE".to_owned(),
            "GRANT \"{name}_mid\" TO CURRENT_USER WITH INHERIT TRUE".to_owned(),
        ],
        vec![
            "CREATE ROLE \"{name}\" NOLOGIN NOINHERIT".to_owned(),
            mark.to_owned(),
            "GRANT CREATE ON DATABASE \"{database}\" TO \"{name}\"".to_owned(),
        ],
    ];
    for (index, statements) in found.iter().enumerate() {
        let deployment = DeploymentId::new(unique(&format!("strong{index}"))).unwrap();
        let name = DeploymentSchemas::role(&deployment);
        cell.roles.push(format!("{name}_mid"));
        cell.roles.push(name.clone());
        for statement in statements {
            let statement = statement
                .replace("{name}", &name)
                .replace("{database}", &cell.name);
            run(&cell_pool, &statement).await.unwrap();
        }
        let refused = DeploymentRole::ensure(&cell_pool, &deployment).await;
        assert!(
            matches!(refused, Err(PostgresError::Invalid(_))),
            "{statements:?}: {refused:?}"
        );
    }
    drop(cell_pool);
    cell.close().await;
}

#[tokio::test]
async fn spec_tenancy_004_quota_waits() {
    let Some(admin) = url() else { return };
    let mut cell = Cell::open(&admin).await;
    let cell_pool = sized(&cell.url, 8);
    let acme = cell.role(&cell_pool, "quota-a").await;
    let beta = cell.role(&cell_pool, "quota-b").await;
    assert!(acme.pool(&cell_pool, 0).is_err());
    assert!(
        acme.pool(&cell_pool, 8).is_err(),
        "a quota leaves room for others"
    );
    let acme_pool = acme.pool(&cell_pool, 2).unwrap();
    let beta_pool = beta.pool(&cell_pool, 2).unwrap();
    assert!(
        matches!(acme.pool(&cell_pool, 3), Err(PostgresError::Invalid(_))),
        "one deployment has one quota on a pool"
    );
    let shared = acme.pool(&cell_pool, 2).unwrap();

    let first = acme_pool.get().await.unwrap();
    let second = shared.get().await.unwrap();
    let waiting = acme_pool.clone();
    let third = async move { waiting.get().await };
    tokio::pin!(third);
    for _ in 0..25 {
        tokio::select! {
            biased;
            _ = &mut third => panic!("a third checkout was handed out past the quota"),
            other = user(&beta_pool) => assert_eq!(other, beta.name()),
        }
        tokio::select! {
            biased;
            _ = &mut third => panic!("a third checkout was handed out past the quota"),
            login = user(&cell_pool) => assert_eq!(login, cell.name),
        }
    }
    drop(first);
    let third = third.await.unwrap();
    drop((second, third));

    let held = acme_pool.get().await.unwrap();
    drop((acme_pool, shared));
    assert!(
        matches!(acme.pool(&cell_pool, 3), Err(PostgresError::Invalid(_))),
        "a checked-out connection keeps the deployment's quota alive"
    );
    drop(held);
    let resized = acme.pool(&cell_pool, 3).unwrap();
    let held = (
        resized.get().await.unwrap(),
        resized.get().await.unwrap(),
        resized.get().await.unwrap(),
    );
    drop(held);
    drop((resized, beta_pool, cell_pool));
    cell.close().await;
}
