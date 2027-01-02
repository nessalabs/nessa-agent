use async_trait::async_trait;
use nessa_deployment::application::contract_tests::{
    administration_contract, AdministrationHarness,
};
use nessa_deployment::application::{
    DeploymentAdministration, DeploymentLease, LeaderRoute, RestoreSource, SchemaVersion,
};
use nessa_deployment::{DeploymentId, Epoch, Fenced, LeaseTerm};
use nessa_postgres::{
    ensure_schema, record_store, BlockingDatabase, DeploymentSchemas, FenceCell, LeaseConnections,
    Pool, PoolOptions, PostgresAdministration, PostgresLease, PostgresRegistry, SchemaComponent,
    SchemaLayout, SchemaStep,
};
use nessa_session_store::RecordStorage;
use std::{
    sync::{
        atomic::{AtomicU32, Ordering},
        Mutex,
    },
    time::Duration,
};

const TTL: Duration = Duration::from_millis(600);
const SETUP_TTL: Duration = Duration::from_secs(120);
const STORES: [&str; 3] = ["probe", "records", "registry"];

const PROBE: SchemaComponent = SchemaComponent {
    name: "probe",
    version: 1,
    create: "CREATE TABLE {schema}.probe_fence(
               singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
               epoch bigint NOT NULL);
             INSERT INTO {schema}.probe_fence(epoch) VALUES(0);
             CREATE TABLE {schema}.probe_parents(id bigserial PRIMARY KEY, body text NOT NULL);
             CREATE TABLE {schema}.a_children(
               parent bigint NOT NULL REFERENCES {schema}.probe_parents(id),
               width integer GENERATED ALWAYS AS (1) STORED);",
};

fn url() -> Option<String> {
    std::env::var("NESSA_POSTGRES_URL").ok()
}

fn unique(label: &str) -> String {
    use std::hash::{BuildHasher, Hasher};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u8(0);
    format!(
        "{label}{}x{}x{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed),
        hasher.finish() % 1_000_000
    )
}

fn probe_schema(deployment: &DeploymentId) -> String {
    DeploymentSchemas::store(deployment, "probe").unwrap()
}

fn probe_layout(deployment: &DeploymentId) -> SchemaLayout {
    let fence = FenceCell {
        table: "probe_fence",
        column: "epoch",
    };
    SchemaLayout::store(probe_schema(deployment), vec![PROBE], vec![fence]).unwrap()
}

async fn build(url: &str, deployment: &DeploymentId) -> PostgresLease {
    let pool = Pool::new(url, PoolOptions::default()).unwrap();
    let schemas = DeploymentSchemas::for_deployment(deployment);
    let lease = PostgresLease::open(
        LeaseConnections::open(url).unwrap(),
        &schemas.deployment,
        TTL,
    )
    .await
    .unwrap();
    let (registry_url, registry_schema) = (url.to_owned(), schemas.deployment.clone());
    tokio::task::spawn_blocking(move || {
        let database = BlockingDatabase::open(&registry_url, PoolOptions::default()).unwrap();
        drop(PostgresRegistry::open(database, &registry_schema, Duration::from_secs(60)).unwrap());
    })
    .await
    .unwrap();
    let root = tempfile::tempdir().unwrap();
    RecordStorage::shared(root.path().join("sessions"), record_store(&pool, &schemas))
        .unwrap()
        .initialize()
        .await
        .unwrap();
    ensure_schema(&pool, &probe_schema(deployment), PROBE)
        .await
        .unwrap();
    lease
}

async fn write(
    pool: &Pool,
    deployment: &DeploymentId,
    store: &str,
    epoch: u64,
    row: &str,
) -> Fenced {
    let schemas = DeploymentSchemas::for_deployment(deployment);
    let probe = probe_schema(deployment);
    let (fence, inserts): (String, Vec<String>) = match store {
        "registry" => {
            let d = &schemas.deployment;
            (
                format!(
                    "UPDATE \"{d}\".registry_fence SET epoch=greatest(epoch,$1) RETURNING epoch"
                ),
                vec![format!(
                    "INSERT INTO \"{d}\".registry_documents(scope,revision,body)
                     SELECT $1, count(*)+1, ''::bytea FROM \"{d}\".registry_documents"
                )],
            )
        }
        "records" => {
            let r = &schemas.records;
            (
                format!(
                    "UPDATE \"{r}\".es_store SET fence=greatest(fence,$1), revision=revision+1
                     RETURNING fence"
                ),
                vec![
                    format!(
                        "INSERT INTO \"{r}\".es_lifetimes(lifetime,public_id,incarnation)
                         SELECT coalesce(max(lifetime),0)+1, $1, decode(repeat('00',16),'hex')
                           FROM \"{r}\".es_lifetimes"
                    ),
                    format!(
                        "INSERT INTO \"{r}\".es_records(lifetime,\"offset\",event_id,schema_id,schema_version,payload)
                         SELECT max(lifetime), 1, 'e', 's', 1, convert_to($1,'UTF8')
                           FROM \"{r}\".es_lifetimes"
                    ),
                ],
            )
        }
        _ => (
            format!("UPDATE \"{probe}\".probe_fence SET epoch=greatest(epoch,$1) RETURNING epoch"),
            vec![
                format!("INSERT INTO \"{probe}\".probe_parents(body) VALUES($1)"),
                format!(
                    "INSERT INTO \"{probe}\".a_children(parent)
                     SELECT max(id) FROM \"{probe}\".probe_parents WHERE body=$1"
                ),
            ],
        ),
    };
    let mut client = pool.get().await.unwrap();
    let transaction = client.transaction().await.unwrap();
    let stored = i64::try_from(epoch).unwrap();
    let raised: i64 = transaction
        .query_one(&fence, &[&stored])
        .await
        .unwrap()
        .get(0);
    if raised > stored {
        return Fenced::Deposed;
    }
    for insert in inserts {
        transaction.execute(&insert, &[&row]).await.unwrap();
    }
    transaction.commit().await.unwrap();
    Fenced::Holds
}

async fn rows(pool: &Pool, deployment: &DeploymentId, store: &str) -> Vec<String> {
    let schemas = DeploymentSchemas::for_deployment(deployment);
    let probe = probe_schema(deployment);
    let query = match store {
        "registry" => format!(
            "SELECT scope FROM \"{}\".registry_documents ORDER BY revision",
            schemas.deployment
        ),
        "records" => format!(
            "SELECT convert_from(payload,'UTF8') FROM \"{}\".es_records ORDER BY lifetime",
            schemas.records
        ),
        _ => format!(
            "SELECT body FROM \"{probe}\".probe_parents p
               JOIN \"{probe}\".a_children c ON c.parent=p.id ORDER BY id"
        ),
    };
    let client = pool.get().await.unwrap();
    let table = match store {
        "registry" => format!("\"{}\".registry_documents", schemas.deployment),
        "records" => format!("\"{}\".es_records", schemas.records),
        _ => format!("\"{probe}\".probe_parents"),
    };
    let made: bool = client
        .query_one("SELECT to_regclass($1) IS NOT NULL", &[&table])
        .await
        .unwrap()
        .get(0);
    if !made {
        return Vec::new();
    }
    let rows = client.query(&query, &[]).await.unwrap();
    rows.iter().map(|row| row.get(0)).collect()
}

struct Cell {
    url: String,
    pool: Pool,
    deployment: DeploymentId,
    neighbour: DeploymentId,
    lease: PostgresLease,
    admin: PostgresAdministration,
    journal: Mutex<Vec<(String, u64, String)>>,
    scratch: Mutex<Vec<String>>,
}

impl Cell {
    async fn open(url: &str) -> Self {
        let deployment = DeploymentId::new(unique("adm")).unwrap();
        let neighbour = DeploymentId::new(unique("nbr")).unwrap();
        let pool = Pool::new(url, PoolOptions::default()).unwrap();
        let lease = build(url, &deployment).await;
        build(url, &neighbour).await;
        write(&pool, &neighbour, "probe", 1, "theirs").await;
        let admin = PostgresAdministration::new(
            pool.clone(),
            deployment.clone(),
            vec![probe_layout(&deployment)],
        )
        .unwrap();
        Self {
            url: url.to_owned(),
            pool,
            deployment,
            neighbour,
            lease,
            admin,
            journal: Mutex::default(),
            scratch: Mutex::default(),
        }
    }

    async fn lease_lasting(&self, ttl: Duration) -> PostgresLease {
        PostgresLease::open(
            LeaseConnections::open(&self.url).unwrap(),
            &DeploymentSchemas::for_deployment(&self.deployment).deployment,
            ttl,
        )
        .await
        .unwrap()
    }

    async fn scratch(&self) -> (String, Pool) {
        let name = unique("scratch");
        let client = self.pool.get().await.unwrap();
        client
            .batch_execute(&format!("CREATE DATABASE {name}"))
            .await
            .unwrap();
        self.scratch.lock().unwrap().push(name.clone());
        let (server, _) = self.url.rsplit_once('/').unwrap();
        let url = format!("{server}/{name}");
        build(&url, &self.deployment).await;
        build(&url, &self.neighbour).await;
        let pool = Pool::new(&url, PoolOptions::default()).unwrap();
        write(
            &pool,
            &self.neighbour,
            "probe",
            1,
            "theirs at the restore point",
        )
        .await;
        let journal = self.journal.lock().unwrap().clone();
        for (store, epoch, row) in journal {
            assert_eq!(
                write(&pool, &self.deployment, &store, epoch, &row).await,
                Fenced::Holds
            );
        }
        (url, pool)
    }

    async fn drop_scratch(&self) {
        let names = std::mem::take(&mut *self.scratch.lock().unwrap());
        let client = self.pool.get().await.unwrap();
        for name in names {
            let _ = client
                .batch_execute(&format!("DROP DATABASE IF EXISTS {name} WITH (FORCE)"))
                .await;
        }
    }
}

#[async_trait]
impl AdministrationHarness for Cell {
    fn deployment(&self) -> DeploymentId {
        self.deployment.clone()
    }
    fn administration(&self) -> &dyn DeploymentAdministration {
        &self.admin
    }
    fn lease(&self) -> &dyn DeploymentLease {
        &self.lease
    }
    fn route(&self) -> &dyn LeaderRoute {
        &self.lease
    }
    fn stores(&self) -> Vec<String> {
        STORES.iter().map(|store| (*store).to_owned()).collect()
    }
    async fn term(&self) -> Option<LeaseTerm> {
        self.lease.read_term().await.ok().flatten()
    }
    async fn write(&self, store: &str, epoch: Epoch, row: &str) -> Fenced {
        let answer = write(&self.pool, &self.deployment, store, epoch.get(), row).await;
        if answer == Fenced::Holds {
            self.journal
                .lock()
                .unwrap()
                .push((store.to_owned(), epoch.get(), row.to_owned()));
        }
        answer
    }
    async fn rows(&self, store: &str) -> Vec<String> {
        rows(&self.pool, &self.deployment, store).await
    }
    async fn snapshot(&self) -> RestoreSource {
        RestoreSource {
            database_url: self.scratch().await.0,
        }
    }
    async fn snapshot_of_another_version(&self) -> RestoreSource {
        let (database_url, pool) = self.scratch().await;
        let client = pool.get().await.unwrap();
        client
            .execute(
                &format!(
                    "UPDATE \"{}\".nessa_schema_versions SET version=version+1 WHERE component='probe'",
                    probe_schema(&self.deployment)
                ),
                &[],
            )
            .await
            .unwrap();
        RestoreSource { database_url }
    }
    async fn neighbour_rows(&self) -> Vec<String> {
        rows(&self.pool, &self.neighbour, "probe").await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_dadm_001_postgres_contract() {
    let Some(url) = url() else { return };
    let cell = Cell::open(&url).await;
    administration_contract(&cell, TTL).await;
    cell.drop_scratch().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_dadm_002_a_new_deployment_reports_nothing_and_creates_nothing() {
    let Some(url) = url() else { return };
    let pool = Pool::new(&url, PoolOptions::default()).unwrap();
    let deployment = DeploymentId::new(unique("new")).unwrap();
    let admin = PostgresAdministration::new(
        pool.clone(),
        deployment.clone(),
        vec![probe_layout(&deployment)],
    )
    .unwrap();
    let report = admin.schema_report().await.unwrap();
    let components: Vec<&str> = report.iter().map(|version| version.component).collect();
    assert_eq!(
        components,
        [
            "deployment_lease",
            "leader_route",
            "registry_documents",
            "event_stream",
            "probe"
        ]
    );
    assert!(report.iter().all(|version| version.found.is_none()));
    assert!(!report.iter().any(SchemaVersion::conflicts));
    let schemas = DeploymentSchemas::for_deployment(&deployment);
    let client = pool.get().await.unwrap();
    let made: i64 = client
        .query_one(
            "SELECT count(*) FROM pg_namespace WHERE nspname = ANY($1)",
            &[&vec![
                schemas.deployment,
                schemas.records,
                probe_schema(&deployment),
            ]],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(made, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_dadm_002_another_version_is_reported_and_refuses_a_restore() {
    use nessa_deployment::application::AdminError;
    let Some(url) = url() else { return };
    let cell = Cell::open(&url).await;
    let source = cell.snapshot().await;
    let (_, scratch) = {
        let name = cell.scratch.lock().unwrap().last().cloned().unwrap();
        let (server, _) = url.rsplit_once('/').unwrap();
        let url = format!("{server}/{name}");
        (
            url.clone(),
            Pool::new(&url, PoolOptions::default()).unwrap(),
        )
    };
    let bump = format!(
        "UPDATE \"{}\".nessa_schema_versions SET version=7 WHERE component='probe'",
        probe_schema(&cell.deployment)
    );
    for pool in [&cell.pool, &scratch] {
        pool.get().await.unwrap().execute(&bump, &[]).await.unwrap();
    }
    let report = cell.admin.schema_report().await.unwrap();
    let conflicts: Vec<&SchemaVersion> = report.iter().filter(|v| v.conflicts()).collect();
    assert_eq!(conflicts.len(), 1);
    assert_eq!(
        (conflicts[0].component, conflicts[0].found),
        ("probe", Some(7))
    );
    let replica = cell
        .lease
        .join(&nessa_deployment::SlotId::new("admin").unwrap())
        .await
        .unwrap();
    let grant = cell.lease.acquire(&replica).await.unwrap().unwrap();
    assert!(matches!(
        cell.admin.adopt_restore(&grant, &source).await,
        Err(AdminError::Mismatch(_))
    ));
    cell.drop_scratch().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_data_002_check_accepts_upgradable_schema_and_restore_still_refuses_it() {
    use nessa_deployment::application::AdminError;
    let Some(url) = url() else { return };
    let cell = Cell::open(&url).await;
    let source = cell.snapshot().await;
    let fence = FenceCell {
        table: "probe_fence",
        column: "epoch",
    };
    let probe_v2 = SchemaComponent {
        name: "probe",
        version: 2,
        create: PROBE.create,
    };
    let step = SchemaStep {
        from: 1,
        statements: "ALTER TABLE {schema}.probe_parents ADD COLUMN note text;",
    };
    let upgradable_layout = SchemaLayout::store_with_steps(
        probe_schema(&cell.deployment),
        vec![(probe_v2, vec![step])],
        vec![fence],
    )
    .unwrap();
    let upgradable_admin = PostgresAdministration::new(
        cell.pool.clone(),
        cell.deployment.clone(),
        vec![upgradable_layout],
    )
    .unwrap();
    let report = upgradable_admin.schema_report().await.unwrap();
    let probe = report
        .iter()
        .find(|version| version.component == "probe")
        .unwrap();
    assert_eq!(
        (probe.found, probe.expected, probe.upgradable),
        (Some(1), 2, true)
    );
    assert!(probe.needs_upgrade());
    assert!(!probe.conflicts());
    assert!(probe.differs());
    assert!(!report.iter().any(SchemaVersion::conflicts));

    let replica = cell
        .lease
        .join(&nessa_deployment::SlotId::new("upgrade-restore").unwrap())
        .await
        .unwrap();
    let grant = cell.lease.acquire(&replica).await.unwrap().unwrap();
    assert!(matches!(
        upgradable_admin.adopt_restore(&grant, &source).await,
        Err(AdminError::Mismatch(_))
    ));

    let unupgradable_layout = SchemaLayout::store_with_steps(
        probe_schema(&cell.deployment),
        vec![(probe_v2, Vec::new())],
        vec![fence],
    )
    .unwrap();
    let unupgradable_admin = PostgresAdministration::new(
        cell.pool.clone(),
        cell.deployment.clone(),
        vec![unupgradable_layout],
    )
    .unwrap();
    let report = unupgradable_admin.schema_report().await.unwrap();
    let probe = report
        .iter()
        .find(|version| version.component == "probe")
        .unwrap();
    assert_eq!(
        (probe.found, probe.expected, probe.upgradable),
        (Some(1), 2, false)
    );
    assert!(!probe.needs_upgrade());
    assert!(probe.conflicts());
    cell.drop_scratch().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_dadm_001_a_source_that_is_the_cell_or_another_line_is_refused() {
    use nessa_deployment::application::AdminError;
    let Some(url) = url() else { return };
    let cell = Cell::open(&url).await;
    let lease = cell.lease_lasting(SETUP_TTL).await;
    let replica = lease
        .join(&nessa_deployment::SlotId::new("admin").unwrap())
        .await
        .unwrap();
    let grant = lease.acquire(&replica).await.unwrap().unwrap();
    assert_eq!(
        AdministrationHarness::write(&cell, "probe", grant.epoch, "kept").await,
        Fenced::Holds
    );

    let itself = RestoreSource {
        database_url: url.clone(),
    };
    assert!(matches!(
        cell.admin.adopt_restore(&grant, &itself).await,
        Err(AdminError::Source(_))
    ));

    let (other_line, scratch) = cell.scratch().await;
    write(
        &scratch,
        &cell.deployment,
        "probe",
        50,
        "from a longer line",
    )
    .await;
    let refused = cell
        .admin
        .adopt_restore(
            &grant,
            &RestoreSource {
                database_url: other_line,
            },
        )
        .await;
    assert!(matches!(refused, Err(AdminError::Source(_))), "{refused:?}");
    assert_eq!(rows(&cell.pool, &cell.deployment, "probe").await, ["kept"]);
    assert_eq!(lease.read_term().await.unwrap(), Some(grant.term()));
    cell.drop_scratch().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_dadm_001_the_grant_outlives_a_copy_longer_than_its_ttl() {
    use nessa_deployment::application::Held;
    let Some(url) = url() else { return };
    let cell = Cell::open(&url).await;
    let replica = cell
        .lease
        .join(&nessa_deployment::SlotId::new("admin").unwrap())
        .await
        .unwrap();
    let source = cell.snapshot().await;
    let grant = cell.lease.acquire(&replica).await.unwrap().unwrap();
    tokio::time::sleep(TTL - Duration::from_millis(150)).await;
    cell.admin.adopt_restore(&grant, &source).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(cell.lease.keep_alive(&grant).await.unwrap(), Held::Yours);
    cell.drop_scratch().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_dadm_003_the_old_epoch_cannot_open_or_write_any_store_before_the_new_leader_does() {
    let Some(url) = url() else { return };
    let cell = Cell::open(&url).await;
    let replica = cell
        .lease
        .join(&nessa_deployment::SlotId::new("old").unwrap())
        .await
        .unwrap();
    let old = cell.lease.acquire(&replica).await.unwrap().unwrap();
    for store in STORES {
        assert_eq!(cell.write(store, old.epoch, "before").await, Fenced::Holds);
    }
    cell.lease.release(&old).await.unwrap();
    cell.admin.recreate(&cell.deployment).await.unwrap();
    let term = cell.term().await.unwrap();
    assert!(term.epoch > old.epoch);

    let schemas = DeploymentSchemas::for_deployment(&cell.deployment);
    let root = tempfile::tempdir().unwrap();
    let opened = RecordStorage::shared(
        root.path().join("sessions"),
        record_store(&cell.pool, &schemas),
    )
    .unwrap()
    .fenced(old.epoch.get())
    .initialize()
    .await;
    assert!(
        opened.is_err(),
        "the old epoch opened the recreated record store"
    );
    for store in STORES {
        assert_eq!(
            cell.write(store, old.epoch, "zombie").await,
            Fenced::Deposed,
            "store {store}"
        );
        assert!(cell.rows(store).await.is_empty(), "store {store}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_dadm_005_audit_records_outlive_a_recreate_and_a_restore() {
    use nessa_deployment::application::{
        AuditEvent, AuditSink, Initiator, DEPLOYMENT_RECREATED, DEPLOYMENT_RESTORED,
    };
    let Some(url) = url() else { return };
    let cell = Cell::open(&url).await;
    let audit = nessa_postgres::PostgresAudit::open(cell.pool.clone(), &cell.deployment)
        .await
        .unwrap();
    audit
        .record(
            &AuditEvent::new(DEPLOYMENT_RECREATED, Initiator::operator("dana").unwrap())
                .with("epoch", "4"),
        )
        .await
        .unwrap();
    let source = cell.snapshot().await;
    cell.admin.recreate(&cell.deployment).await.unwrap();
    let replica = cell
        .lease
        .join(&nessa_deployment::SlotId::new("admin").unwrap())
        .await
        .unwrap();
    let grant = cell.lease.acquire(&replica).await.unwrap().unwrap();
    cell.admin.adopt_restore(&grant, &source).await.unwrap();
    audit
        .record(
            &AuditEvent::new(DEPLOYMENT_RESTORED, Initiator::operator("lee").unwrap())
                .with("epoch", "9")
                .with("store", "s"),
        )
        .await
        .unwrap();
    let stored = |kind: &str, initiator: &str, fields: &str| nessa_postgres::StoredEvent {
        kind: kind.to_owned(),
        initiator: initiator.to_owned(),
        database_user: "postgres".to_owned(),
        fields: fields.to_owned(),
    };
    assert_eq!(
        audit.events().await.unwrap(),
        [
            stored(DEPLOYMENT_RECREATED, "operator:dana", r#"{"epoch": "4"}"#),
            stored(
                DEPLOYMENT_RESTORED,
                "operator:lee",
                r#"{"epoch": "9", "store": "s"}"#
            ),
        ]
    );
    let report = cell.admin.schema_report().await.unwrap();
    assert!(!report.iter().any(SchemaVersion::conflicts), "{report:?}");
    cell.drop_scratch().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_dadm_003_a_recreate_waits_for_a_write_in_flight_instead_of_deadlocking() {
    let Some(url) = url() else { return };
    let cell = std::sync::Arc::new(Cell::open(&url).await);
    let schemas = DeploymentSchemas::for_deployment(&cell.deployment);
    let records = schemas.records.clone();
    let mut writer = cell.pool.get().await.unwrap();
    let write = writer.transaction().await.unwrap();
    write
        .execute(
            &format!("UPDATE \"{records}\".es_store SET revision=revision+1"),
            &[],
        )
        .await
        .unwrap();
    let recreating = {
        let cell = cell.clone();
        tokio::spawn(async move { cell.admin.recreate(&cell.deployment).await })
    };
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(
        !recreating.is_finished(),
        "recreate did not wait for the writer"
    );
    write
        .execute(
            &format!(
                "INSERT INTO \"{records}\".es_lifetimes(lifetime,public_id,incarnation)
                 VALUES(1,'late',decode(repeat('00',16),'hex'))"
            ),
            &[],
        )
        .await
        .unwrap();
    write.commit().await.unwrap();
    recreating.await.unwrap().unwrap();
    assert!(cell.rows("records").await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_dadm_003_a_deployment_under_its_own_role_is_reported_recreated_reopened_and_restored()
{
    use nessa_postgres::DeploymentRole;
    let Some(url) = url() else { return };
    let admin = Pool::new(&url, PoolOptions::default()).unwrap();
    let login = unique("cell");
    let client = admin.get().await.unwrap();
    client
        .batch_execute(&format!(
            "CREATE ROLE \"{login}\" LOGIN CREATEROLE PASSWORD 'cell'"
        ))
        .await
        .unwrap();
    client
        .batch_execute(&format!("CREATE DATABASE \"{login}\" OWNER \"{login}\""))
        .await
        .unwrap();
    drop(client);
    let (_, rest) = url.split_once("://").unwrap();
    let host = rest.rsplit_once('@').map_or(rest, |(_, host)| host);
    let host = host.split_once('/').map_or(host, |(host, _)| host);
    let cell_url = format!("postgres://{login}:cell@{host}/{login}");
    let cell = Pool::new(&cell_url, PoolOptions::default()).unwrap();
    let deployment = DeploymentId::new(unique("owned")).unwrap();
    let role = DeploymentRole::ensure(&cell, &deployment).await.unwrap();
    let tenant = role.pool(&cell, 2).unwrap();
    let probe = probe_schema(&deployment);
    ensure_schema(&tenant, &probe, PROBE).await.unwrap();
    let insert = format!("INSERT INTO \"{probe}\".probe_parents(body) VALUES('before')");
    tenant
        .get()
        .await
        .unwrap()
        .batch_execute(&insert)
        .await
        .unwrap();
    assert!(
        cell.get()
            .await
            .unwrap()
            .batch_execute(&insert)
            .await
            .is_err(),
        "the cell's login must not reach the deployment's tables as itself"
    );

    let administration = PostgresAdministration::new(
        cell.clone(),
        deployment.clone(),
        vec![probe_layout(&deployment)],
    )
    .unwrap();
    let report = administration.schema_report().await.unwrap();
    assert!(report
        .iter()
        .any(|part| part.component == "probe" && part.matches()));
    let recreated = administration.recreate(&deployment).await.unwrap();
    assert_eq!(recreated.before, None);
    let report = administration.schema_report().await.unwrap();
    assert!(report.iter().all(SchemaVersion::matches), "{report:?}");

    let schemas = DeploymentSchemas::for_deployment(&deployment);
    let client = cell.get().await.unwrap();
    for schema in [&schemas.deployment, &schemas.records, &probe] {
        let owner: String = client
            .query_one(
                "SELECT pg_get_userbyid(nspowner)::text FROM pg_namespace WHERE nspname=$1",
                &[schema],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(owner, role.name(), "schema {schema}");
        let strangers: i64 = client
            .query_one(
                "SELECT count(*) FROM pg_tables WHERE schemaname=$1 AND tableowner<>$2",
                &[schema, &role.name()],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(strangers, 0, "tables of {schema}");
    }
    drop(client);

    ensure_schema(&tenant, &probe, PROBE).await.unwrap();
    let rows: i64 = tenant
        .get()
        .await
        .unwrap()
        .query_one(
            &format!("SELECT count(*) FROM \"{probe}\".probe_parents"),
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(rows, 0);
    tenant
        .get()
        .await
        .unwrap()
        .batch_execute(&insert)
        .await
        .unwrap();

    let scratch_name = unique("scratch");
    admin
        .get()
        .await
        .unwrap()
        .batch_execute(&format!(
            "CREATE DATABASE \"{scratch_name}\" OWNER \"{login}\""
        ))
        .await
        .unwrap();
    let scratch_url = format!("postgres://{login}:cell@{host}/{scratch_name}");
    let scratch = Pool::new(&scratch_url, PoolOptions::default()).unwrap();
    PostgresAdministration::new(
        scratch.clone(),
        deployment.clone(),
        vec![probe_layout(&deployment)],
    )
    .unwrap()
    .recreate(&deployment)
    .await
    .unwrap();
    role.pool(&scratch, 2)
        .unwrap()
        .get()
        .await
        .unwrap()
        .batch_execute(&format!(
            "INSERT INTO \"{probe}\".probe_parents(body) VALUES('restored')"
        ))
        .await
        .unwrap();
    drop(scratch);

    let lease = PostgresLease::open(
        LeaseConnections::open_as(&cell_url, &role).unwrap(),
        &schemas.deployment,
        TTL,
    )
    .await
    .unwrap();
    let replica = lease
        .join(&nessa_deployment::SlotId::new("restorer").unwrap())
        .await
        .unwrap();
    let grant = lease.acquire(&replica).await.unwrap().unwrap();
    let term = administration
        .adopt_restore(
            &grant,
            &RestoreSource {
                database_url: scratch_url,
            },
        )
        .await
        .unwrap();
    assert_eq!(term.epoch, grant.epoch);
    let bodies: Vec<String> = tenant
        .get()
        .await
        .unwrap()
        .query(&format!("SELECT body FROM \"{probe}\".probe_parents"), &[])
        .await
        .unwrap()
        .iter()
        .map(|row| row.get(0))
        .collect();
    assert_eq!(bodies, ["restored"]);
    lease.release(&grant).await.unwrap();

    drop((tenant, administration, cell, lease));
    let client = admin.get().await.unwrap();
    client
        .batch_execute(&format!(
            "DROP DATABASE IF EXISTS \"{scratch_name}\" WITH (FORCE)"
        ))
        .await
        .unwrap();
    client
        .batch_execute(&format!("DROP DATABASE IF EXISTS \"{login}\" WITH (FORCE)"))
        .await
        .unwrap();
    client
        .batch_execute(&format!(
            "DROP ROLE IF EXISTS \"{}\"; DROP ROLE IF EXISTS \"{login}\"",
            role.name()
        ))
        .await
        .unwrap();
}
