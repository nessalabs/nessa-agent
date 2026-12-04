//! Who leads this deployment, and what the leader holds (ADR 1705).
//!
//! ```text
//! Environment ─┬─ no shared deployment ─> LocalLease (namespace lock, epoch file)
//!              └─ NESSA_DEPLOYMENT_DATABASE_URL ─> PostgresLease (waits its turn)
//!                                  │
//!                     Leadership::lead() ─> Term at epoch E
//!                                  │
//!   record store opened fenced at E (raise, then replay) ─> product composition
//!   boot sweeps and loops ─> TermTasks (end with the term)
//!   term ends (lost or expired) ─> stop every job, exit the process
//! ```
//!
//! A gateway on one machine leads its namespace for as long as it runs; each
//! start is a new epoch. A replica of a shared deployment waits until the
//! lease is free, and stops the moment it can no longer believe it holds it,
//! so a paused leader that wakes finds its writes refused by every fence.

use crate::core::RunError;
use crate::env::{Environment, LocalLease, MissingNamespace, NamespaceLockError};
use nessa_deployment::application::{DeploymentLease, Leadership, LeadershipEnd, Scheduler, Term};
use nessa_deployment::infrastructure::{MemoryLease, TermTasks};
use nessa_deployment::{Epoch, SlotId};
use nessa_sdk::infrastructure::session_storage::RecordStorage;
use std::{path::Path, sync::Arc, time::Duration};

/// How often a waiting replica asks for the lease again, as a share of the
/// lease's time to live.
const RETRY_SHARE: u32 = 4;

/// The process exit status of a gateway whose term ended: the supervisor
/// starts it again, as a new incarnation that waits its turn.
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
    },
}

/// Become this deployment's leader, waiting for a shared deployment's lease.
pub(crate) async fn lead(config: &Environment) -> Result<Leader, RunError> {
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
    let term = leadership.lead().await;
    tracing::info!(epoch = term.epoch().get(), "leading the deployment");
    if let Some(namespace) = config.namespace() {
        start_older_stores_again(namespace)?;
    }
    Ok(Leader::new(term, Records::Shared { pool, schemas }))
}

/// Before anything opens or probes a file under the conversations folder:
/// alpha keeps no upgrade chain, so chats from an older build start again
/// (docs/state/services/storage/conversation-store-reset.md). The leader owns
/// this step so it runs once a term is held and ahead of every reader.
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
            // A restored record image keeps the epoch it was taken at; this
            // term must start above it, or the store refuses to open.
            let fence = RecordStorage::stored_fence(&local_records(namespace))
                .await
                .map_err(|error| RunError::Runtime(error.to_string()))?;
            lease.raise_floor(fence).map_err(RunError::Serve)?;
            Arc::new(lease)
        }
        // No data root: an isolated process, the only one there can be.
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

/// Where a gateway on one machine keeps its records: the same place the
/// conversation composition opens them.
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

    /// Where the leader runs its boot sweeps and loops.
    pub(crate) fn scheduler(&self) -> Arc<dyn Scheduler> {
        self.tasks.clone()
    }

    /// The record store under `root`, or the deployment's shared one, opened
    /// at this leader's epoch so its fence rises before anything is read.
    #[cfg_attr(not(unix), allow(dead_code))]
    pub(crate) fn record_storage(
        &self,
        root: std::path::PathBuf,
    ) -> Result<RecordStorage, nessa_sdk::application::agent_execution::sessions::StorageError>
    {
        let storage = match &self.records {
            Records::Local => RecordStorage::new(root)?,
            Records::Shared { pool, schemas } => {
                RecordStorage::shared(root, nessa_postgres::record_store(pool, schemas))?
            }
        };
        Ok(storage.fenced(self.epoch().get()))
    }

    /// Watch the term from now on: when it ends, stop every job and exit, so
    /// nothing this process still holds is written under a lost epoch.
    pub(crate) fn stop_when_deposed(&self) {
        let ended = self.term.ended();
        let tasks = self.tasks.clone();
        let epoch = self.epoch().get();
        tokio::spawn(async move {
            let end = ended.await;
            tasks.end();
            match end {
                // The process is already ending for its own reason, with its
                // own exit status.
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
