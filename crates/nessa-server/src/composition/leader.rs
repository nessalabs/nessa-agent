use crate::core::RunError;
use crate::env::{Environment, LocalLease, MissingNamespace, NamespaceLockError};
use nessa_deployment::application::{
    each_run, DeploymentLease, Job, LeaderRoute, Leadership, LeadershipEnd, Published, Scheduler,
    Term, WorkloadIdentity,
};
use nessa_deployment::infrastructure::{MemoryLease, TermTasks};
use nessa_deployment::{Epoch, RelayAddress, SlotId};
use nessa_github::domain::rfc3339;
use nessa_relay::leader_relay::{relay_endpoint, stand_by, FileIdentity, RelayTiming, Serving};
use nessa_sdk::session_storage::RecordStorage;
use std::{
    path::Path,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const RETRY_SHARE: u32 = 4;

pub(crate) const TERM_ENDED_EXIT: i32 = 75;

pub(crate) struct Leader {
    term: Term,
    tasks: Arc<TermTasks>,
    deposed: TermTasks,
    records: Records,
    relay: Option<Relay>,
    sql: std::collections::BTreeMap<&'static str, OpenedStore>,
    key_wraps: Option<nessa_secrets::application::KeyWraps>,
    accepted_restore: Option<nessa_backup::application::AcceptedBinding>,
}

struct NamedJobs(Arc<TermTasks>);

impl Scheduler for NamedJobs {
    fn once(&self, name: &'static str, job: Job) {
        let named = Box::pin(nessa_telemetry::background(name, job));
        self.0.once(name, named);
    }
}

#[derive(Clone)]
pub(crate) struct OpenedStore {
    pub(crate) store: nessa_data::SqlStore,
    pub(crate) place: std::path::PathBuf,
}

pub(crate) struct SqlStoreSpec {
    pub(crate) name: &'static str,
    file: &'static str,
    schema: nessa_data::SqlSchema,
    opening: fn(&Path, nessa_data::SqlError) -> RunError,
}

pub(crate) const BROWSER_SESSIONS: SqlStoreSpec = SqlStoreSpec {
    name: "browsersessions",
    file: "browser-sessions.sqlite3",
    schema: nessa_browser_session_store::SCHEMA,
    opening: |path, error| super::browser_sessions::not_opened(path, error.into()),
};

pub(crate) const SANDBOXES: SqlStoreSpec = SqlStoreSpec {
    name: "sandboxes",
    file: "sandboxes.sqlite3",
    schema: nessa_sandbox::infrastructure::SQL_SCHEMA,
    opening: |path, error| opening_sql(crate::core::Dataset::Sandboxes, path, error),
};

pub(crate) const TEAM_PROFILES: SqlStoreSpec = SqlStoreSpec {
    name: "teamprofiles",
    file: "team-profiles.sqlite3",
    schema: nessa_conversation_stores::infrastructure::agent_profiles::SCHEMA,
    opening: |path, error| opening_sql(crate::core::Dataset::TeamProfiles, path, error),
};

fn opening_sql(
    dataset: crate::core::Dataset,
    path: &Path,
    error: nessa_data::SqlError,
) -> RunError {
    match error {
        nessa_data::SqlError::Open(error) => RunError::opening(dataset, path, error),
        nessa_data::SqlError::SchemaMismatch { .. }
        | nessa_data::SqlError::Upgrade { .. }
        | nessa_data::SqlError::Conversion(_) => RunError::dataset_refused(dataset, path, error),
        other => RunError::Authentication(format!("{dataset} at {}: {other}", path.display())),
    }
}

pub(crate) const CONNECTOR_CREDENTIALS: SqlStoreSpec = SqlStoreSpec {
    name: "connectorcredentials",
    file: "connector-credentials.sqlite3",
    schema: nessa_mcp_authorization::infrastructure::connector_credentials::SCHEMA,
    opening: |path, error| opening_sql(crate::core::Dataset::ConnectorCredentials, path, error),
};

pub(crate) const SECRETS: SqlStoreSpec = SqlStoreSpec {
    name: "secrets",
    file: "secrets.sqlite3",
    schema: nessa_secrets::infrastructure::SQL_SCHEMA,
    opening: |path, error| opening_sql(crate::core::Dataset::Secrets, path, error),
};

pub(crate) const ARTIFACTS: SqlStoreSpec = SqlStoreSpec {
    name: "artifacts",
    file: "artifacts.sqlite3",
    schema: nessa_artifacts::infrastructure::SCHEMA,
    opening: |path, error| opening_sql(crate::core::Dataset::Artifacts, path, error),
};

pub(crate) const CLOUD_COPIES: SqlStoreSpec = SqlStoreSpec {
    name: "cloudcopies",
    file: "cloud-copies.sqlite3",
    schema: nessa_copies::infrastructure::SCHEMA,
    opening: |path, error| opening_sql(crate::core::Dataset::CloudCopies, path, error),
};

pub(crate) const LIVE_DOCS: SqlStoreSpec = SqlStoreSpec {
    name: "livedocs",
    file: "live-docs.sqlite3",
    schema: nessa_docs::infrastructure::SCHEMA,
    opening: |path, error| opening_sql(crate::core::Dataset::LiveDocs, path, error),
};

pub(crate) const PAGE_BUILDERS: SqlStoreSpec = SqlStoreSpec {
    name: "pagebuilders",
    file: "page-builders.sqlite3",
    schema: nessa_builders::infrastructure::SCHEMA,
    opening: |path, error| opening_sql(crate::core::Dataset::PageBuilders, path, error),
};

fn agent_sql(kind: &str, path: &Path, error: nessa_data::SqlError) -> RunError {
    RunError::Agent(format!("{kind} store at {}: {error}", path.display()))
}

pub(crate) const PAGES: SqlStoreSpec = SqlStoreSpec {
    name: "pages",
    file: "pages.sqlite3",
    schema: nessa_publish::infrastructure::SCHEMA,
    opening: |path, error| agent_sql("pages", path, error),
};

#[cfg(unix)]
pub(crate) const MACHINE_KEYS: SqlStoreSpec = SqlStoreSpec {
    name: "machinekeys",
    file: "machine-keys.sqlite3",
    schema: nessa_machine_keys::SCHEMA,
    opening: |path, error| opening_sql(crate::core::Dataset::MachineKeys, path, error),
};

pub(crate) const ENTERPRISE: SqlStoreSpec = SqlStoreSpec {
    name: "enterprise",
    file: "enterprise-authority.sqlite3",
    schema: nessa_enterprise::infrastructure::sql::SCHEMA,
    opening: |path, error| agent_sql("enterprise", path, error),
};

pub(crate) const ENTERPRISE_OF_ONE: SqlStoreSpec = SqlStoreSpec {
    name: "enterpriseofone",
    file: "enterprise-of-one.sqlite3",
    schema: nessa_enterprise::infrastructure::sql::SCHEMA,
    opening: |path, error| agent_sql("enterprise-of-one", path, error),
};

pub(crate) const ENTERPRISE_LINK: SqlStoreSpec = SqlStoreSpec {
    name: "enterpriselink",
    file: "enterprise-link.sqlite3",
    schema: nessa_enterprise::link::infrastructure::link_store::SCHEMA,
    opening: |path, error| agent_sql("enterprise-link", path, error),
};

const SQL_STORES: &[SqlStoreSpec] = &[
    BROWSER_SESSIONS,
    SANDBOXES,
    TEAM_PROFILES,
    CONNECTOR_CREDENTIALS,
    SECRETS,
    ARTIFACTS,
    CLOUD_COPIES,
    LIVE_DOCS,
    PAGE_BUILDERS,
    PAGES,
    #[cfg(unix)]
    MACHINE_KEYS,
    ENTERPRISE,
    ENTERPRISE_OF_ONE,
    ENTERPRISE_LINK,
];

pub(crate) fn administration(
    shared: &nessa_gateway_host::env::DeploymentDatabase,
) -> Result<nessa_postgres::PostgresAdministration, RunError> {
    let refused = |error: &dyn std::fmt::Display| RunError::Runtime(error.to_string());
    let options = nessa_postgres::PoolOptions::from_env().map_err(|error| refused(&error))?;
    let pool = nessa_postgres::Pool::new(&shared.database_url, options)
        .map_err(|error| refused(&error))?;
    let stores = SQL_STORES
        .iter()
        .map(|spec| {
            let schema = nessa_postgres::DeploymentSchemas::store(&shared.deployment, spec.name)
                .map_err(|error| refused(&error))?;
            nessa_data::postgres_layout(schema, spec.schema).map_err(|error| refused(&error))
        })
        .collect::<Result<Vec<_>, _>>()?;
    nessa_postgres::PostgresAdministration::new(pool, shared.deployment.clone(), stores)
        .map_err(|error| refused(&error))
}

pub(crate) async fn audit(
    shared: &nessa_gateway_host::env::DeploymentDatabase,
) -> Result<nessa_postgres::PostgresAudit, RunError> {
    let refused = |error: &dyn std::fmt::Display| RunError::Runtime(error.to_string());
    let options = nessa_postgres::PoolOptions::from_env().map_err(|error| refused(&error))?;
    let pool = nessa_postgres::Pool::new(&shared.database_url, options)
        .map_err(|error| refused(&error))?;
    nessa_postgres::PostgresAudit::open(pool, &shared.deployment)
        .await
        .map_err(|error| refused(&error))
}

struct Relay {
    product: std::sync::Mutex<Option<tokio::net::TcpListener>>,
    serving: tokio::sync::watch::Sender<Serving>,
    route: Arc<dyn LeaderRoute>,
    address: RelayAddress,
    retry: Duration,
    _tasks: TermTasks,
}

#[cfg_attr(not(unix), allow(dead_code))]
enum Records {
    Local,
    Shared {
        pool: nessa_postgres::Pool,
        schemas: nessa_postgres::DeploymentSchemas,
        registry: Arc<nessa_postgres::PostgresRegistry>,
        database: nessa_postgres::BlockingDatabase,
        deployment: nessa_deployment::DeploymentId,
    },
}

const REGISTRY_POLL: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    UntilFree,
    No,
}

pub(crate) async fn lead(config: &Environment) -> Result<Leader, RunError> {
    lead_with(config, Wait::UntilFree).await
}

pub(crate) async fn lead_now(config: &Environment) -> Result<Leader, RunError> {
    lead_with(config, Wait::No).await
}

async fn lead_with(config: &Environment, wait: Wait) -> Result<Leader, RunError> {
    let Some(shared) = config.shared_deployment() else {
        return lead_locally(
            config.namespace(),
            config.auth_directory.as_deref(),
            config.local_lease_ttl(),
        )
        .await;
    };
    let key_wraps = match (wait, config.auth_directory.as_deref()) {
        (Wait::UntilFree, Some(auth)) => {
            let wraps = super::stores::secrets::key_wraps(config, auth)?;
            Some(super::stores::secrets::checked(wraps).await?)
        }
        _ => None,
    };
    let options = nessa_postgres::PoolOptions::from_env()
        .map_err(|error| RunError::Runtime(error.to_string()))?;
    let pool = nessa_postgres::Pool::new(&shared.database_url, options.clone())
        .map_err(|error| RunError::Runtime(error.to_string()))?;
    let schemas = nessa_postgres::DeploymentSchemas::for_deployment(&shared.deployment);
    let lease = Arc::new(
        nessa_postgres::PostgresLease::open(
            nessa_postgres::LeaseConnections::open(&shared.database_url)
                .map_err(|error| RunError::Runtime(error.to_string()))?,
            &schemas.deployment,
            shared.lease_ttl,
        )
        .await
        .map_err(|error| RunError::Runtime(error.to_string()))?,
    );
    let leadership = Leadership::join(lease.clone(), &shared.slot, shared.lease_ttl / RETRY_SHARE)
        .await
        .map_err(|error| RunError::Runtime(error.to_string()))?;
    let standby = match wait {
        Wait::UntilFree => Some(stand_by_for(config, shared, lease.clone()).await?),
        Wait::No => None,
    };
    tracing::info!(
        deployment = shared.deployment.as_str(),
        slot = leadership.replica().slot().as_str(),
        incarnation = leadership.replica().incarnation().get(),
        "waiting for the deployment lease"
    );
    let term = match wait {
        Wait::UntilFree => leadership.lead().await,
        Wait::No => leadership
            .try_lead()
            .await
            .map_err(|error| RunError::Runtime(error.to_string()))?
            .ok_or_else(|| {
                RunError::Runtime(
                    "another replica leads this deployment; run the command there".into(),
                )
            })?,
    };
    tracing::info!(epoch = term.epoch().get(), "leading the deployment");
    let relay = match standby {
        Some((standby, relay)) => {
            let product = standby.stop().await.map_err(RunError::Serve)?;
            *relay
                .product
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(product);
            Some(relay)
        }
        None => None,
    };
    let mut accepted_restore = None;
    if let Some(namespace) = config.namespace() {
        start_older_stores_again(namespace, config.auth_directory.as_deref())?;
        accepted_restore = nessa_server_backup::startup_authority(namespace)?;
    }
    let database = nessa_postgres::BlockingDatabase::open(&shared.database_url, options)
        .map_err(|error| RunError::Runtime(error.to_string()))?;
    let registry = Arc::new(
        nessa_postgres::PostgresRegistry::open(
            database.clone(),
            &schemas.deployment,
            REGISTRY_POLL,
        )
        .map_err(|error| RunError::Runtime(error.to_string()))?,
    );
    let mut leader = Leader::new(
        term,
        Records::Shared {
            pool,
            schemas,
            registry,
            database,
            deployment: shared.deployment.clone(),
        },
    );
    leader.relay = relay;
    leader.key_wraps = key_wraps;
    leader.accepted_restore = accepted_restore;
    leader.open_sql_stores(config.auth_directory.as_deref())?;
    Ok(leader)
}

async fn stand_by_for(
    config: &Environment,
    shared: &crate::env::SharedDeployment,
    lease: Arc<nessa_postgres::PostgresLease>,
) -> Result<(nessa_relay::leader_relay::StandbyRelay, Relay), RunError> {
    let bind = |address: String| async move {
        tokio::net::TcpListener::bind(&address)
            .await
            .map_err(|source| RunError::Bind {
                addr: address,
                source,
            })
    };
    let product = bind(config.listen_addr()).await?;
    let relay = bind(shared.relay_listen.clone()).await?;
    let address = match &shared.relay_address {
        Some(address) => address.clone(),
        None => RelayAddress::new(relay.local_addr().map_err(RunError::Serve)?.to_string())
            .map_err(|error| RunError::Runtime(error.to_string()))?,
    };
    let identity: Arc<dyn WorkloadIdentity> = Arc::new(FileIdentity::new(
        shared.identity_directory.clone(),
        shared.deployment.replica_name(),
    ));
    identity
        .credentials()
        .await
        .map_err(|error| RunError::Runtime(error.to_string()))?;
    let timing = RelayTiming::for_lease(shared.lease_ttl);
    let (serving, watching) = tokio::sync::watch::channel(Serving::Standby);
    let relay_tasks = TermTasks::new();
    relay_tasks.spawn_future(relay_endpoint(relay, identity.clone(), watching, timing));
    tracing::info!(
        listen_addr = %product.local_addr().map_err(RunError::Serve)?,
        relay_address = address.as_str(),
        "standing by: relaying sockets to the leader"
    );
    let route: Arc<dyn LeaderRoute> = lease;
    let standby = stand_by(
        product,
        shared.slot.clone(),
        route.clone(),
        identity,
        timing,
    );
    Ok((
        standby,
        Relay {
            product: std::sync::Mutex::new(None),
            serving,
            route,
            address,
            retry: shared.lease_ttl / RETRY_SHARE,
            _tasks: relay_tasks,
        },
    ))
}

fn start_older_stores_again(namespace: &Path, auth: Option<&Path>) -> Result<(), RunError> {
    if let Some(auth) = auth {
        if nessa_browser_session_store::retire_older_journal(auth).map_err(|error| {
            RunError::Authentication(format!("browser session journal: {error}"))
        })? {
            tracing::warn!("browser sessions were from an older build; browsers sign in once");
        }
    }
    if nessa_conversation_stores::infrastructure::reset_older_stores(
        &super::local_auth::conversation_root(namespace),
    )
    .map_err(|error| RunError::Agent(format!("conversation store reset: {error}")))?
    {
        tracing::warn!("conversation stores were from an older build and were started again");
    }
    Ok(())
}

fn local_sql_floor(auth: Option<&Path>) -> Result<u64, RunError> {
    let Some(auth) = auth else {
        return Ok(0);
    };
    SQL_STORES.iter().try_fold(0, |floor, spec| {
        let path = auth.join(spec.file);
        nessa_data::SqlStore::sqlite_fence(&path)
            .map(|fence| floor.max(fence))
            .map_err(|error| (spec.opening)(&path, error))
    })
}

pub(in crate::composition) async fn lead_locally(
    namespace: Option<&Path>,
    auth: Option<&Path>,
    ttl: Duration,
) -> Result<Leader, RunError> {
    let mut accepted_restore = None;
    let lease: Arc<dyn DeploymentLease> = match namespace {
        Some(namespace) => {
            let lease =
                LocalLease::acquire(namespace, MissingNamespace::Create, ttl).map_err(|error| {
                    match error {
                        NamespaceLockError::InUse(lock) => RunError::NamespaceInUse(lock),
                        other => RunError::Serve(std::io::Error::other(other.to_string())),
                    }
                })?;
            start_older_stores_again(namespace, auth)?;
            accepted_restore = nessa_server_backup::startup_authority(namespace)?;
            let fence = RecordStorage::stored_fence(&local_records(namespace))
                .await
                .map_err(|error| RunError::Runtime(error.to_string()))?
                .max(local_sql_floor(auth)?);
            lease.raise_floor(fence).map_err(RunError::Serve)?;
            Arc::new(lease)
        }
        None => Arc::new(MemoryLease::new(ttl)),
    };
    let slot = SlotId::new("local").expect("a valid slot");
    let leadership = Leadership::join(lease, &slot, Duration::from_secs(1))
        .await
        .map_err(|error| RunError::Runtime(error.to_string()))?;
    let term = leadership
        .try_lead()
        .await
        .map_err(|error| RunError::Runtime(error.to_string()))?
        .ok_or_else(|| RunError::Runtime("the local lease was not free".into()))?;
    let mut leader = Leader::new(term, Records::Local);
    leader.accepted_restore = accepted_restore;
    leader.open_sql_stores(auth)?;
    Ok(leader)
}

pub(crate) fn local_records(namespace: &Path) -> std::path::PathBuf {
    super::local_auth::conversation_root(namespace).join("sessions")
}

impl SqlStoreSpec {
    pub(crate) fn file(&self) -> &'static str {
        self.file
    }
}

impl Leader {
    fn new(term: Term, records: Records) -> Self {
        Self {
            term,
            tasks: Arc::new(TermTasks::new()),
            deposed: TermTasks::new(),
            records,
            relay: None,
            sql: std::collections::BTreeMap::new(),
            key_wraps: None,
            accepted_restore: None,
        }
    }

    fn open_sql_stores(&mut self, auth: Option<&Path>) -> Result<(), RunError> {
        let Some(auth) = auth else {
            return Ok(());
        };
        nessa_local_storage::create_directory(auth).map_err(|error| {
            RunError::Authentication(format!(
                "could not create the private directory {}: {error}",
                auth.display()
            ))
        })?;
        for spec in SQL_STORES {
            let opened = self.open_sql_store(auth, spec)?;
            self.sql.insert(spec.name, opened);
        }
        Ok(())
    }

    pub(crate) fn sql(&self, spec: &SqlStoreSpec) -> Option<OpenedStore> {
        self.sql.get(spec.name).cloned()
    }

    pub(crate) fn accepted_restore(&self) -> Option<&nessa_backup::application::AcceptedBinding> {
        self.accepted_restore.as_ref()
    }

    pub(crate) fn is_local(&self) -> bool {
        matches!(self.records, Records::Local)
    }

    pub(crate) fn key_wraps(&self) -> Option<nessa_secrets::application::KeyWraps> {
        self.key_wraps.clone()
    }

    pub(crate) fn epoch(&self) -> Epoch {
        self.term.epoch()
    }

    pub(crate) fn leading(&self) -> impl Fn() -> bool + Send + Sync + 'static {
        let standing = self.term.standing();
        move || standing.leading_at().is_some()
    }

    pub(crate) fn grant(&self) -> &nessa_deployment::application::LeaseGrant {
        self.term.grant()
    }

    pub(crate) fn store_incarnation(&self) -> nessa_deployment::StoreIncarnation {
        self.term.grant().store
    }

    #[cfg(unix)]
    pub(crate) fn slot(&self) -> &SlotId {
        self.term.grant().replica.slot()
    }

    pub(crate) fn registry_source(&self) -> super::credential_registry::RegistrySource {
        match &self.records {
            Records::Local => super::credential_registry::RegistrySource::File,
            Records::Shared { registry, .. } => {
                super::credential_registry::RegistrySource::Shared {
                    store: registry.clone(),
                    epoch: self.epoch(),
                }
            }
        }
    }

    fn open_sql_store(&self, auth: &Path, spec: &SqlStoreSpec) -> Result<OpenedStore, RunError> {
        let local = auth.join(spec.file);
        let (place, store) = match &self.records {
            Records::Local => {
                let store = nessa_data::SqlStore::sqlite(&local, spec.schema, self.epoch());
                (local, store)
            }
            Records::Shared {
                database,
                deployment,
                ..
            } => {
                let schema = nessa_postgres::DeploymentSchemas::store(deployment, spec.name)
                    .map_err(|error| (spec.opening)(&local, error.into()))?;
                let place = std::path::PathBuf::from(format!("postgres:{schema}"));
                let target = nessa_data::PostgresTarget {
                    database: database.clone(),
                    schema,
                };
                (
                    place,
                    nessa_data::SqlStore::postgres(&target, spec.schema, self.epoch()),
                )
            }
        };
        match store {
            Ok(store) => {
                #[cfg(feature = "eval")]
                let store = store.with_eval_hooks(super::eval_control::data_eval_hooks());
                Ok(OpenedStore { store, place })
            }
            Err(error) => Err((spec.opening)(&place, error)),
        }
    }

    pub(crate) async fn release(self) -> Result<(), RunError> {
        self.tasks.end();
        self.term
            .release()
            .await
            .map_err(|error| RunError::Runtime(error.to_string()))
    }

    pub(crate) fn scheduler(&self) -> Arc<dyn Scheduler> {
        Arc::new(NamedJobs(self.tasks.clone()))
    }

    pub(crate) fn tasks(&self) -> Arc<TermTasks> {
        self.tasks.clone()
    }

    #[cfg_attr(not(unix), allow(dead_code))]
    pub(crate) fn record_storage(
        &self,
        root: std::path::PathBuf,
    ) -> Result<RecordStorage, nessa_sdk::sessions::StorageError> {
        let storage = match &self.records {
            Records::Local => RecordStorage::new(root)?,
            Records::Shared { pool, schemas, .. } => {
                RecordStorage::shared(root, nessa_postgres::record_store(pool, schemas))?
            }
        };
        Ok(storage.fenced(self.epoch().get()))
    }

    pub(crate) fn take_listener(&self) -> Option<tokio::net::TcpListener> {
        self.relay.as_ref().and_then(|relay| {
            relay
                .product
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .take()
        })
    }

    pub(crate) fn serve_relayed(&self, router: axum::Router) {
        let Some(relay) = &self.relay else { return };
        relay.serving.send_replace(Serving::Leading {
            standing: self.term.standing(),
            router,
        });
        let retry = relay.retry;
        let published = (
            relay.route.clone(),
            relay.address.clone(),
            self.term.grant().clone(),
        );
        self.scheduler().keep(
            "publish_route",
            each_run(published, move |(route, address, grant)| async move {
                loop {
                    match route.publish(&grant, &address).await {
                        Ok(Published::Landed) => {
                            tracing::info!(
                                epoch = grant.epoch.get(),
                                relay_address = address.as_str(),
                                "published the leader route"
                            );
                            return;
                        }
                        Ok(Published::Refused) => {
                            tracing::warn!(
                                epoch = grant.epoch.get(),
                                "the lease store refused the leader route: no longer the holder"
                            );
                            return;
                        }
                        Err(error) => {
                            tracing::warn!(%error, "the leader route could not be published yet");
                            nessa_timer::clock::sleep(retry).await;
                        }
                    }
                }
            }),
        );
    }

    pub(crate) fn stop_when_deposed(&self) {
        let ended = self.term.ended();
        let tasks = self.tasks.clone();
        let epoch = self.epoch().get();
        self.deposed.spawn_future(async move {
            let end = ended.await;
            tasks.end();
            let Some(message) = format_lease_end(&end) else {
                return;
            };
            match &end {
                LeadershipEnd::Expired(expiry) => match expiry.overdue {
                    Some(overdue) => tracing::error!(
                        epoch,
                        overdue_ms = u64::try_from(overdue.as_millis()).unwrap_or(u64::MAX),
                        "{message}"
                    ),
                    None => tracing::error!(epoch, "{message}"),
                },
                LeadershipEnd::Lost {
                    holder: Some(holder),
                } => tracing::error!(
                    epoch,
                    holder_slot = holder.slot().as_str(),
                    holder_incarnation = holder.incarnation().get(),
                    "{message}"
                ),
                LeadershipEnd::Lost { holder: None } => tracing::error!(epoch, "{message}"),
                LeadershipEnd::Released => return,
            }
            std::process::exit(TERM_ENDED_EXIT);
        });
    }
}

fn format_utc(time: SystemTime) -> String {
    match time.duration_since(UNIX_EPOCH) {
        Ok(elapsed) => {
            let secs = i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX);
            rfc3339(secs).unwrap_or_else(|| format!("unix:{}", elapsed.as_secs()))
        }
        Err(_) => "1970-01-01T00:00:00Z".to_owned(),
    }
}

fn format_overdue(overdue: Duration) -> String {
    if overdue >= Duration::from_secs(1) {
        format!("{:.1}s", overdue.as_secs_f64())
    } else {
        format!("{}ms", overdue.as_millis())
    }
}

fn format_lease_end(end: &LeadershipEnd) -> Option<String> {
    match end {
        LeadershipEnd::Released => None,
        LeadershipEnd::Expired(expiry) => {
            let last = format_utc(expiry.last_renewal);
            let deadline = format_utc(expiry.deadline);
            let message = match expiry.overdue {
                Some(overdue) => format!(
                    "the lease expired before it was renewed (last renewal {last}, deadline {deadline}, {} late); stopping",
                    format_overdue(overdue),
                ),
                None => format!(
                    "the lease expired before it was renewed (last renewal {last}, deadline {deadline}); stopping",
                ),
            };
            Some(message)
        }
        LeadershipEnd::Lost {
            holder: Some(holder),
        } => Some(format!(
            "replica {}/{} now holds the lease; stopping",
            holder.slot().as_str(),
            holder.incarnation().get(),
        )),
        LeadershipEnd::Lost { holder: None } => {
            Some("the deployment lease is no longer held; stopping".to_owned())
        }
    }
}

#[cfg(all(test, unix))]
#[path = "../../tests/composition/leader.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/composition/leader_format.rs"]
mod format_tests;
