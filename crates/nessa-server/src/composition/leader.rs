use crate::core::RunError;
use crate::env::{Environment, LocalLease, MissingNamespace, NamespaceLockError};
use nessa_deployment::application::{DeploymentLease, Leadership, LeadershipEnd, Scheduler, Term};
use nessa_deployment::infrastructure::{MemoryLease, TermTasks};
use nessa_deployment::{Epoch, SlotId};
use nessa_sdk::infrastructure::session_storage::RecordStorage;
use std::{path::Path, sync::Arc, time::Duration};

const RETRY_SHARE: u32 = 4;

pub(crate) const TERM_ENDED_EXIT: i32 = 75;

pub(crate) struct Leader {
    term: Term,
    tasks: Arc<TermTasks>,
    records: Records,
}

#[cfg_attr(not(unix), allow(dead_code))]
enum Records {
    Local,
    Shared {
        pool: nessa_postgres::Pool,
        schemas: nessa_postgres::DeploymentSchemas,
        registry: Arc<nessa_postgres::PostgresRegistry>,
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
        return lead_locally(config.namespace()).await;
    };
    let pool =
        nessa_postgres::Pool::new(&shared.database_url, nessa_postgres::PoolOptions::default())
            .map_err(|error| RunError::Runtime(error.to_string()))?;
    let schemas = nessa_postgres::DeploymentSchemas::for_deployment(&shared.deployment);
    let lease =
        nessa_postgres::PostgresLease::open(pool.clone(), &schemas.deployment, shared.lease_ttl)
            .await
            .map_err(|error| RunError::Runtime(error.to_string()))?;
    let leadership = Leadership::join(
        Arc::new(lease),
        &shared.slot,
        shared.lease_ttl / RETRY_SHARE,
    )
    .await
    .map_err(|error| RunError::Runtime(error.to_string()))?;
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
    if let Some(namespace) = config.namespace() {
        start_older_stores_again(namespace)?;
    }
    let registry = Arc::new(
        nessa_postgres::PostgresRegistry::open(
            &shared.database_url,
            nessa_postgres::PoolOptions::default(),
            &schemas.deployment,
            REGISTRY_POLL,
        )
        .map_err(|error| RunError::Runtime(error.to_string()))?,
    );
    Ok(Leader::new(
        term,
        Records::Shared {
            pool,
            schemas,
            registry,
        },
    ))
}

fn start_older_stores_again(namespace: &Path) -> Result<(), RunError> {
    if crate::conversation::infrastructure::reset_older_stores(
        &super::local_auth::conversation_root(namespace),
    )
    .map_err(|error| RunError::Agent(format!("conversation store reset: {error}")))?
    {
        tracing::warn!("conversation stores were from an older build and were started again");
    }
    Ok(())
}

async fn lead_locally(namespace: Option<&Path>) -> Result<Leader, RunError> {
    let lease: Arc<dyn DeploymentLease> = match namespace {
        Some(namespace) => {
            let lease =
                LocalLease::acquire(namespace, MissingNamespace::Create).map_err(|error| {
                    match error {
                        NamespaceLockError::InUse(lock) => RunError::NamespaceInUse(lock),
                        other => RunError::Serve(std::io::Error::other(other.to_string())),
                    }
                })?;
            start_older_stores_again(namespace)?;
            let fence = RecordStorage::stored_fence(&local_records(namespace))
                .await
                .map_err(|error| RunError::Runtime(error.to_string()))?;
            lease.raise_floor(fence).map_err(RunError::Serve)?;
            Arc::new(lease)
        }
        None => Arc::new(MemoryLease::new(Duration::from_secs(3600))),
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
    Ok(Leader::new(term, Records::Local))
}

pub(crate) fn local_records(namespace: &Path) -> std::path::PathBuf {
    super::local_auth::conversation_root(namespace).join("sessions")
}

impl Leader {
    fn new(term: Term, records: Records) -> Self {
        Self {
            term,
            tasks: Arc::new(TermTasks::new()),
            records,
        }
    }

    pub(crate) fn epoch(&self) -> Epoch {
        self.term.epoch()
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

    pub(crate) async fn release(self) -> Result<(), RunError> {
        self.tasks.end();
        self.term
            .release()
            .await
            .map_err(|error| RunError::Runtime(error.to_string()))
    }

    pub(crate) fn scheduler(&self) -> Arc<dyn Scheduler> {
        self.tasks.clone()
    }

    #[cfg_attr(not(unix), allow(dead_code))]
    pub(crate) fn record_storage(
        &self,
        root: std::path::PathBuf,
    ) -> Result<RecordStorage, nessa_sdk::application::agent_execution::sessions::StorageError>
    {
        let storage = match &self.records {
            Records::Local => RecordStorage::new(root)?,
            Records::Shared { pool, schemas, .. } => {
                RecordStorage::shared(root, nessa_postgres::record_store(pool, schemas))?
            }
        };
        Ok(storage.fenced(self.epoch().get()))
    }

    pub(crate) fn stop_when_deposed(&self) {
        let ended = self.term.ended();
        let tasks = self.tasks.clone();
        let epoch = self.epoch().get();
        tokio::spawn(async move {
            let end = ended.await;
            tasks.end();
            match end {
                LeadershipEnd::Released => return,
                LeadershipEnd::Lost => {
                    tracing::error!(epoch, "another replica leads the deployment; stopping")
                }
                LeadershipEnd::Expired => tracing::error!(
                    epoch,
                    "the deployment lease could not be renewed in time; stopping"
                ),
            }
            std::process::exit(TERM_ENDED_EXIT);
        });
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use nessa_sdk::application::agent_execution::sessions::SessionStorage;

    #[tokio::test]
    async fn a_restored_record_image_from_a_later_epoch_still_opens() {
        let directory = tempfile::tempdir().unwrap();
        let namespace = directory.path().join("namespace");
        nessa_local_storage::create_directory(&namespace).unwrap();
        let restored = RecordStorage::new(local_records(&namespace))
            .unwrap()
            .fenced(5);
        restored.initialize().await.unwrap();
        restored.shutdown().await.unwrap();
        drop(restored);

        let leader = lead_locally(Some(&namespace)).await.unwrap();
        assert_eq!(leader.epoch().get(), 6);
        let records = leader.record_storage(local_records(&namespace)).unwrap();
        records.initialize().await.unwrap();
        records.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn an_older_store_generation_starts_again_before_its_records_are_probed() {
        let directory = tempfile::tempdir().unwrap();
        let namespace = directory.path().join("namespace");
        let conversations = super::super::local_auth::conversation_root(&namespace);
        std::fs::create_dir_all(local_records(&namespace)).unwrap();
        nessa_local_database::rusqlite::Connection::open(
            conversations.join(crate::conversation::infrastructure::METADATA_FILE),
        )
        .unwrap()
        .execute_batch("CREATE TABLE kept (value TEXT); PRAGMA user_version = 1;")
        .unwrap();
        std::fs::write(local_records(&namespace).join("records.sqlite3"), b"old").unwrap();
        let leader = lead_locally(Some(&namespace)).await.unwrap();
        assert!(!local_records(&namespace).join("records.sqlite3").exists());
        let records = leader.record_storage(local_records(&namespace)).unwrap();
        records.initialize().await.unwrap();
        records.shutdown().await.unwrap();
    }
}
