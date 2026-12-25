use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use async_trait::async_trait;
use keel_rt::{
    ClaimError, Execution, ExecutionId, ExecutionSnapshot, InitializeError, LeaseEpoch, OwnerId,
    StateStore, StoreError, Timestamp, WorkflowDefinition, DEFAULT_LEASE_TTL,
};
use nessa_local_database::rusqlite::{params, Connection, OptionalExtension};

use crate::infrastructure::sql::{signed, unavailable, unsigned, WorkflowDatabase};
use nessa_workflows::{application::StoreProblem, domain::RunId};

struct Lease {
    owner: OwnerId,
    epoch: u64,
    until: Timestamp,
}

#[derive(Clone)]
pub struct KeelState {
    database: WorkflowDatabase,
    leases: Arc<Mutex<HashMap<ExecutionId, Lease>>>,
}

#[derive(Clone, Debug)]
pub struct Begun {
    pub execution: ExecutionId,
    pub tries: u32,
}

enum Written {
    Yes,
    Refused(StoreError),
}

struct Row {
    snapshot: String,
    revision: u64,
    epoch: u64,
}

fn message(problem: StoreProblem) -> StoreError {
    StoreError::Message(format!("{problem:?}"))
}

fn row(connection: &Connection, id: &str) -> Result<Option<Row>, StoreProblem> {
    let found = connection.query_row(
        "SELECT snapshot, revision, epoch FROM engine_runs WHERE execution = ?1",
        [id],
        |row| {
            Ok(Row {
                snapshot: row.get(0)?,
                revision: unsigned(row, 1)?,
                epoch: unsigned(row, 2)?,
            })
        },
    );
    found.optional().map_err(unavailable)
}

fn sent(snapshot: &ExecutionSnapshot) -> Result<String, StoreError> {
    serde_json::to_string(snapshot).map_err(|problem| StoreError::Message(problem.to_string()))
}

impl KeelState {
    pub fn new(database: WorkflowDatabase) -> Self {
        Self {
            database,
            leases: Arc::default(),
        }
    }

    fn leases(&self) -> MutexGuard<'_, HashMap<ExecutionId, Lease>> {
        self.leases.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn begun(&self, run: &RunId) -> Result<Option<Begun>, StoreProblem> {
        let run = run.clone();
        let read = move |connection: &Connection| {
            let found = connection.query_row(
                "SELECT execution, tries FROM engine_runs WHERE run = ?1",
                [run.as_str()],
                |row| Ok((row.get::<_, String>(0)?, row.get(1)?)),
            );
            let Some((execution, tries)) = found.optional().map_err(unavailable)? else {
                return Ok(None);
            };
            let execution = ExecutionId::parse(execution).map_err(unavailable)?;
            Ok(Some(Begun { execution, tries }))
        };
        self.database.read(read).await
    }

    pub async fn tried(&self, run: &RunId, tries: u32) -> Result<(), StoreProblem> {
        let run = run.clone();
        let write = move |connection: &nessa_local_database::rusqlite::Transaction<'_>| {
            let changed = connection.execute(
                "UPDATE engine_runs SET tries = ?2 WHERE run = ?1",
                params![run.as_str(), tries],
            );
            changed.map(drop).map_err(unavailable)
        };
        self.database.write(write).await
    }

    async fn replace(
        &self,
        snapshot: ExecutionSnapshot,
        epoch: Option<u64>,
    ) -> Result<(), StoreError> {
        let body = sent(&snapshot)?;
        let written = self.database.write(move |transaction| {
            let id = snapshot.execution_id.as_str();
            let refused = |refusal| Ok(Written::Refused(refusal));
            let Some(row) = row(transaction, id)? else {
                return refused(StoreError::Message("no such execution".into()));
            };
            if let Some(attempted) = epoch.filter(|epoch| *epoch != row.epoch) {
                let found = row.epoch;
                return refused(StoreError::StaleEpoch { found, attempted });
            }
            let (found, attempted) = (row.revision, snapshot.revision);
            if attempted < found {
                return refused(StoreError::Stale { found, attempted });
            }
            if attempted == found {
                let kept: Result<ExecutionSnapshot, _> = serde_json::from_str(&row.snapshot);
                return if kept.is_ok_and(|kept| kept == snapshot) {
                    Ok(Written::Yes)
                } else {
                    refused(StoreError::Conflict { revision: found })
                };
            }
            let changed = transaction.execute(
                "UPDATE engine_runs SET snapshot = ?2, revision = ?3 WHERE execution = ?1",
                params![id, body, signed(attempted)?],
            );
            changed.map_err(unavailable)?;
            Ok(Written::Yes)
        });
        match written.await.map_err(message)? {
            Written::Yes => Ok(()),
            Written::Refused(refusal) => Err(refusal),
        }
    }
}

#[async_trait]
impl StateStore for KeelState {
    async fn put(&self, snapshot: &ExecutionSnapshot) -> Result<(), StoreError> {
        self.replace(snapshot.clone(), None).await
    }

    async fn persist(&self, exec: &Execution) -> Result<(), StoreError> {
        let epoch = exec.fence_epoch().unwrap_or(0);
        self.replace(exec.snapshot(), Some(epoch)).await
    }

    async fn get(&self, id: &ExecutionId) -> Result<Option<ExecutionSnapshot>, StoreError> {
        let id = id.as_str().to_owned();
        let found = self.database.read(move |connection| row(connection, &id));
        let Some(row) = found.await.map_err(message)? else {
            return Ok(None);
        };
        let read = serde_json::from_str(&row.snapshot);
        read.map(Some)
            .map_err(|problem| StoreError::Message(problem.to_string()))
    }

    async fn workflow_definition(
        &self,
        id: &ExecutionId,
    ) -> Result<Option<WorkflowDefinition>, StoreError> {
        let id = id.as_str().to_owned();
        let read = move |connection: &Connection| {
            let found = connection.query_row(
                "SELECT definition FROM engine_runs WHERE execution = ?1",
                [id],
                |row| row.get::<_, Vec<u8>>(0),
            );
            found.optional().map_err(unavailable)
        };
        let Some(body) = self.database.read(read).await.map_err(message)? else {
            return Ok(None);
        };
        let read = WorkflowDefinition::from_durable_bytes(&body);
        read.map(Some)
            .map_err(|problem| StoreError::Message(problem.to_string()))
    }

    async fn initialize(
        &self,
        exec: &Execution,
        owner: &OwnerId,
        now: Timestamp,
    ) -> Result<LeaseEpoch, InitializeError> {
        let definition = exec.definition();
        let run = definition.id().as_str().to_owned();
        let (definition, snapshot) = (definition.durable_bytes(), exec.snapshot());
        let body = sent(&snapshot)?;
        let id = exec.id().clone();
        let written = self.database.write(move |transaction| {
            let written = transaction.execute(
                "INSERT INTO engine_runs (run, execution, definition, snapshot, revision, epoch,
                                          tries)
                 SELECT id, ?2, ?3, ?4, ?5, 1, tries FROM runs WHERE id = ?1
                 ON CONFLICT (run) DO NOTHING",
                params![
                    run,
                    snapshot.execution_id.as_str(),
                    definition,
                    body,
                    signed(snapshot.revision)?
                ],
            );
            written.map_err(unavailable)
        });
        let written = written.await.map_err(message)?;
        if written == 0 {
            return Err(InitializeError::AlreadyExists);
        }
        let lease = Lease {
            owner: owner.clone(),
            epoch: 1,
            until: now.saturating_add(DEFAULT_LEASE_TTL),
        };
        self.leases().insert(id, lease);
        Ok(LeaseEpoch(1))
    }

    async fn claim(
        &self,
        id: &ExecutionId,
        owner: &OwnerId,
        now: Timestamp,
    ) -> Result<LeaseEpoch, ClaimError> {
        let until = now.saturating_add(DEFAULT_LEASE_TTL);
        if let Some(lease) = self.leases().get_mut(id).filter(|lease| lease.until > now) {
            if lease.owner != *owner {
                return Err(ClaimError::ClaimedElsewhere);
            }
            lease.until = until;
            return Ok(LeaseEpoch(lease.epoch));
        }
        let name = id.as_str().to_owned();
        let claimed = self.database.write(move |transaction| {
            let next = transaction.query_row(
                "UPDATE engine_runs SET epoch = epoch + 1 WHERE execution = ?1 RETURNING epoch",
                [name],
                |row| unsigned(row, 0),
            );
            next.optional().map_err(unavailable)
        });
        let epoch = claimed.await.map_err(message)?;
        let epoch = epoch.ok_or_else(|| StoreError::Message("no such execution".into()))?;
        let owner = owner.clone();
        let lease = Lease {
            owner,
            epoch,
            until,
        };
        self.leases().insert(id.clone(), lease);
        Ok(LeaseEpoch(epoch))
    }

    async fn heartbeat(
        &self,
        id: &ExecutionId,
        epoch: LeaseEpoch,
        now: Timestamp,
    ) -> Result<(), ClaimError> {
        let mut leases = self.leases();
        let held = leases.get_mut(id).filter(|lease| lease.epoch == epoch.0);
        let lease = held.ok_or(ClaimError::ClaimedElsewhere)?;
        lease.until = now.saturating_add(DEFAULT_LEASE_TTL);
        Ok(())
    }

    async fn release(&self, id: &ExecutionId, epoch: LeaseEpoch) -> Result<(), StoreError> {
        self.release_now(id, epoch);
        Ok(())
    }

    fn release_now(&self, id: &ExecutionId, epoch: LeaseEpoch) {
        let mut leases = self.leases();
        if leases.get(id).is_some_and(|lease| lease.epoch == epoch.0) {
            leases.remove(id);
        }
    }

    fn release_owner_now(&self, owner: &OwnerId) {
        self.leases().retain(|_, lease| lease.owner != *owner);
    }
}
