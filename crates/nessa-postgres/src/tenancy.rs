use crate::{
    ensure_schema, schema::valid_identifier, DeploymentSchemas, Pool, PostgresError,
    SchemaComponent,
};
use async_trait::async_trait;
use nessa_deployment::application::{
    decide, OrgTenancy, Revision, TenancyApplied, TenancyError, TenancyState, TenancyStore,
};
use nessa_deployment::{CellId, DeploymentId, Epoch};
use tokio_postgres::Row;

const TENANCY: SchemaComponent = SchemaComponent {
    name: "org_tenancy",
    version: 1,
    create: "CREATE TABLE {schema}.org_tenancy(
               deployment text PRIMARY KEY,
               organization text NOT NULL,
               state text NOT NULL CHECK (state IN ('serving','suspended','gone')),
               placement_epoch bigint NOT NULL CHECK (placement_epoch > 0),
               revision bigint NOT NULL CHECK (revision > 0));",
};

pub struct PostgresTenancy {
    pool: Pool,
    sql: Statements,
}

struct Statements {
    read: String,
    hold: String,
    list: String,
    insert: String,
    update: String,
}

const COLUMNS: &str = "deployment, organization, state, placement_epoch, revision";

impl PostgresTenancy {
    pub async fn open(pool: Pool, cell: &CellId) -> Result<Self, PostgresError> {
        if let Some(role) = pool.role() {
            return Err(PostgresError::Invalid(format!(
                "the tenancy table belongs to the cell, not to {role}"
            )));
        }
        let schema = DeploymentSchemas::cell(cell);
        if !valid_identifier(&schema) {
            return Err(PostgresError::Invalid(format!("schema name {schema:?}")));
        }
        ensure_schema(&pool, &schema, TENANCY).await?;
        let table = format!("\"{schema}\".org_tenancy");
        Ok(Self {
            pool,
            sql: Statements {
                read: format!("SELECT {COLUMNS} FROM {table} WHERE deployment=$1"),
                hold: format!("SELECT {COLUMNS} FROM {table} WHERE deployment=$1 FOR UPDATE"),
                list: format!("SELECT {COLUMNS} FROM {table} ORDER BY deployment COLLATE \"C\""),
                insert: format!(
                    "INSERT INTO {table}({COLUMNS}) VALUES($1,$2,$3,$4,1)
                     ON CONFLICT(deployment) DO NOTHING"
                ),
                update: format!(
                    "UPDATE {table} SET organization=$2, state=$3, placement_epoch=$4, revision=$5
                     WHERE deployment=$1"
                ),
            },
        })
    }
}

fn unavailable(error: impl std::fmt::Display) -> TenancyError {
    TenancyError::Unavailable(error.to_string())
}

fn stored(row: &Row) -> Result<OrgTenancy, TenancyError> {
    let deployment: String = row.get(0);
    let state: String = row.get(2);
    let epoch: i64 = row.get(3);
    let revision: i64 = row.get(4);
    let corrupt = |what: &str| TenancyError::Corrupt(format!("{deployment}: {what}"));
    Ok(OrgTenancy {
        deployment: DeploymentId::new(deployment.clone())
            .map_err(|_| corrupt("not a deployment id"))?,
        organization: row.get(1),
        state: TenancyState::parse(&state).ok_or_else(|| corrupt("unknown state"))?,
        placement_epoch: u64::try_from(epoch)
            .ok()
            .and_then(|epoch| Epoch::new(epoch).ok())
            .ok_or_else(|| corrupt("placement epoch out of range"))?,
        revision: u64::try_from(revision)
            .map(Revision::new)
            .map_err(|_| corrupt("revision out of range"))?,
    })
}

fn column(value: u64, what: &str) -> Result<i64, TenancyError> {
    i64::try_from(value).map_err(|_| unavailable(format!("{what} {value} does not fit the store")))
}

#[async_trait]
impl TenancyStore for PostgresTenancy {
    async fn read(&self, deployment: &DeploymentId) -> Result<Option<OrgTenancy>, TenancyError> {
        let client = self.pool.get().await.map_err(unavailable)?;
        client
            .query_opt(&self.sql.read, &[&deployment.as_str()])
            .await
            .map_err(unavailable)?
            .as_ref()
            .map(stored)
            .transpose()
    }

    async fn list(&self) -> Result<Vec<OrgTenancy>, TenancyError> {
        let client = self.pool.get().await.map_err(unavailable)?;
        client
            .query(&self.sql.list, &[])
            .await
            .map_err(unavailable)?
            .iter()
            .map(stored)
            .collect()
    }

    async fn put(
        &self,
        expected: Option<Revision>,
        next: OrgTenancy,
    ) -> Result<TenancyApplied, TenancyError> {
        let epoch = column(next.placement_epoch.get(), "placement epoch")?;
        let mut client = self.pool.get().await.map_err(unavailable)?;
        let transaction = client.transaction().await.map_err(unavailable)?;
        let held = transaction
            .query_opt(&self.sql.hold, &[&next.deployment.as_str()])
            .await
            .map_err(unavailable)?
            .as_ref()
            .map(stored)
            .transpose()?;
        let applied = decide(held.as_ref(), expected, &next);
        let TenancyApplied::Committed(revision) = applied else {
            return Ok(applied);
        };
        let written = match held {
            None => transaction
                .execute(
                    &self.sql.insert,
                    &[
                        &next.deployment.as_str(),
                        &next.organization,
                        &next.state.as_str(),
                        &epoch,
                    ],
                )
                .await
                .map_err(unavailable)?,
            Some(_) => transaction
                .execute(
                    &self.sql.update,
                    &[
                        &next.deployment.as_str(),
                        &next.organization,
                        &next.state.as_str(),
                        &epoch,
                        &column(revision.get(), "revision")?,
                    ],
                )
                .await
                .map_err(unavailable)?,
        };
        if written == 0 {
            return Ok(TenancyApplied::Conflict);
        }
        transaction.commit().await.map_err(unavailable)?;
        Ok(applied)
    }
}
