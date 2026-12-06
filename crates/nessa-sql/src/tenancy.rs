use async_trait::async_trait;
use nessa_deployment::application::{
    decide, OrgTenancy, Revision, TenancyApplied, TenancyError, TenancyStore,
};
use nessa_deployment::DeploymentId;
use nessa_local_database::rusqlite::{
    self, params, Connection, OptionalExtension, TransactionBehavior,
};
use nessa_local_database::{OpenError, Schema};
use std::{
    path::Path,
    sync::{Mutex, MutexGuard},
};

const SCHEMA: &str = "PRAGMA user_version = 1;
CREATE TABLE org_tenancy(
    deployment TEXT PRIMARY KEY,
    organization TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('serving', 'suspended', 'gone')),
    placement_epoch INTEGER NOT NULL CHECK(placement_epoch > 0),
    revision INTEGER NOT NULL CHECK(revision > 0)) STRICT, WITHOUT ROWID;";

const COLUMNS: &str = "deployment, organization, state, placement_epoch, revision";

pub struct SqliteTenancy {
    connection: Mutex<Connection>,
}

type Stored = (String, String, String, i64, i64);

impl SqliteTenancy {
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let connection = nessa_local_database::open(path, &Schema::new(SCHEMA)?)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn unavailable(error: rusqlite::Error) -> TenancyError {
    TenancyError::Unavailable(error.to_string())
}

fn columns(row: &rusqlite::Row<'_>) -> rusqlite::Result<Stored> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
    ))
}

fn stored(
    (deployment, organization, state, epoch, revision): Stored,
) -> Result<OrgTenancy, TenancyError> {
    OrgTenancy::from_columns(deployment, organization, &state, epoch, revision)
}

fn read_row(
    connection: &Connection,
    deployment: &DeploymentId,
) -> Result<Option<OrgTenancy>, TenancyError> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM org_tenancy WHERE deployment = ?1"),
            params![deployment.as_str()],
            columns,
        )
        .optional()
        .map_err(unavailable)?
        .map(stored)
        .transpose()
}

#[async_trait]
impl TenancyStore for SqliteTenancy {
    async fn read(&self, deployment: &DeploymentId) -> Result<Option<OrgTenancy>, TenancyError> {
        read_row(&self.connection(), deployment)
    }

    async fn list(&self) -> Result<Vec<OrgTenancy>, TenancyError> {
        let connection = self.connection();
        let mut statement = connection
            .prepare(&format!(
                "SELECT {COLUMNS} FROM org_tenancy ORDER BY deployment"
            ))
            .map_err(unavailable)?;
        let rows = statement
            .query_map([], columns)
            .map_err(unavailable)?
            .collect::<rusqlite::Result<Vec<Stored>>>()
            .map_err(unavailable)?;
        rows.into_iter().map(stored).collect()
    }

    async fn put(
        &self,
        expected: Option<Revision>,
        next: OrgTenancy,
    ) -> Result<TenancyApplied, TenancyError> {
        let mut connection = self.connection();
        let transaction = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let held = read_row(&transaction, &next.deployment)?;
        let applied = decide(held.as_ref(), expected, &next);
        let TenancyApplied::Committed(revision) = applied else {
            return Ok(applied);
        };
        let (epoch, revision) = next.counter_columns(revision);
        transaction
            .execute(
                &format!(
                    "INSERT INTO org_tenancy({COLUMNS}) VALUES(?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT(deployment) DO UPDATE SET
                       organization = excluded.organization,
                       state = excluded.state,
                       placement_epoch = excluded.placement_epoch,
                       revision = excluded.revision"
                ),
                params![
                    next.deployment.as_str(),
                    next.organization,
                    next.state.as_str(),
                    epoch,
                    revision
                ],
            )
            .map_err(unavailable)?;
        transaction.commit().map_err(unavailable)?;
        Ok(applied)
    }
}
