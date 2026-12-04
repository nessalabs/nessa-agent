//! The deployment lease in Postgres. The deadline is the database's own
//! clock (`clock_timestamp()`), so replicas never compare their clocks.
use crate::{ensure_schema, schema::valid_identifier, Pool, PostgresError, SchemaComponent};
use async_trait::async_trait;
use nessa_deployment::application::{DeploymentLease, Held, LeaseError, LeaseGrant};
use nessa_deployment::{Epoch, Incarnation, ReplicaId, SlotId};
use std::time::Duration;

const LEASE: SchemaComponent = SchemaComponent {
    name: "deployment_lease",
    version: 1,
    create: "CREATE TABLE {schema}.deployment_lease(
               singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
               epoch bigint NOT NULL CHECK (epoch >= 0),
               slot text,
               incarnation bigint,
               deadline timestamptz NOT NULL);
             INSERT INTO {schema}.deployment_lease(singleton,epoch,deadline)
               VALUES(true,0,'-infinity');
             CREATE TABLE {schema}.deployment_replicas(
               slot text PRIMARY KEY,
               incarnation bigint NOT NULL CHECK (incarnation > 0));",
};

pub struct PostgresLease {
    pool: Pool,
    ttl: Duration,
    sql: Statements,
}

struct Statements {
    join: String,
    acquire: String,
    keep_alive: String,
    release: String,
}

impl PostgresLease {
    /// The lease of the deployment whose tables live in `schema`, granted for
    /// `ttl` at a time. Creates the tables in an empty schema and refuses one
    /// made by another version.
    pub async fn open(pool: Pool, schema: &str, ttl: Duration) -> Result<Self, PostgresError> {
        if !valid_identifier(schema) {
            return Err(PostgresError::Invalid(format!("schema name {schema:?}")));
        }
        if ttl < Duration::from_millis(10) {
            return Err(PostgresError::Invalid("lease ttl below 10 ms".into()));
        }
        ensure_schema(&pool, schema, LEASE).await?;
        let table = format!("\"{schema}\".deployment_lease");
        let replicas = format!("\"{schema}\".deployment_replicas");
        Ok(Self {
            pool,
            ttl,
            sql: Statements {
                join: format!(
                    "INSERT INTO {replicas}(slot,incarnation) VALUES($1,1)
                     ON CONFLICT(slot) DO UPDATE SET incarnation={replicas}.incarnation+1
                     RETURNING incarnation"
                ),
                acquire: format!(
                    "UPDATE {table} SET epoch=epoch+1, slot=$1, incarnation=$2,
                       deadline=clock_timestamp()+make_interval(secs => $3)
                     WHERE deadline < clock_timestamp() RETURNING epoch"
                ),
                keep_alive: format!(
                    "UPDATE {table} SET deadline=clock_timestamp()+make_interval(secs => $4)
                     WHERE epoch=$1 AND slot=$2 AND incarnation=$3
                       AND deadline >= clock_timestamp() RETURNING epoch"
                ),
                release: format!(
                    "UPDATE {table} SET deadline='-infinity'
                     WHERE epoch=$1 AND slot=$2 AND incarnation=$3"
                ),
            },
        })
    }

    fn seconds(&self) -> f64 {
        self.ttl.as_secs_f64()
    }
}

fn unavailable(error: impl std::fmt::Display) -> LeaseError {
    LeaseError::Unavailable(error.to_string())
}

fn int(value: u64) -> Result<i64, LeaseError> {
    i64::try_from(value).map_err(|_| LeaseError::Corrupt("value out of range".into()))
}

fn identity(grant: &LeaseGrant) -> Result<(i64, String, i64), LeaseError> {
    Ok((
        int(grant.epoch.get())?,
        grant.replica.slot().as_str().to_owned(),
        int(grant.replica.incarnation().get())?,
    ))
}

#[async_trait]
impl DeploymentLease for PostgresLease {
    async fn join(&self, slot: &SlotId) -> Result<ReplicaId, LeaseError> {
        let client = self.pool.get().await.map_err(unavailable)?;
        let row = client
            .query_one(&self.sql.join, &[&slot.as_str()])
            .await
            .map_err(unavailable)?;
        let incarnation: i64 = row.get(0);
        let incarnation = u64::try_from(incarnation)
            .ok()
            .and_then(|value| Incarnation::new(value).ok())
            .ok_or_else(|| LeaseError::Corrupt("incarnation".into()))?;
        Ok(ReplicaId::new(slot.clone(), incarnation))
    }

    async fn acquire(&self, replica: &ReplicaId) -> Result<Option<LeaseGrant>, LeaseError> {
        let client = self.pool.get().await.map_err(unavailable)?;
        let row = client
            .query_opt(
                &self.sql.acquire,
                &[
                    &replica.slot().as_str(),
                    &int(replica.incarnation().get())?,
                    &self.seconds(),
                ],
            )
            .await
            .map_err(unavailable)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let epoch: i64 = row.get(0);
        let epoch = u64::try_from(epoch)
            .ok()
            .and_then(|value| Epoch::new(value).ok())
            .ok_or_else(|| LeaseError::Corrupt("epoch".into()))?;
        Ok(Some(LeaseGrant {
            replica: replica.clone(),
            epoch,
            ttl: self.ttl,
        }))
    }

    async fn keep_alive(&self, grant: &LeaseGrant) -> Result<Held, LeaseError> {
        let (epoch, slot, incarnation) = identity(grant)?;
        let client = self.pool.get().await.map_err(unavailable)?;
        let row = client
            .query_opt(
                &self.sql.keep_alive,
                &[&epoch, &slot, &incarnation, &self.seconds()],
            )
            .await
            .map_err(unavailable)?;
        Ok(if row.is_some() {
            Held::Yours
        } else {
            Held::Lost
        })
    }

    async fn release(&self, grant: &LeaseGrant) -> Result<(), LeaseError> {
        let (epoch, slot, incarnation) = identity(grant)?;
        let client = self.pool.get().await.map_err(unavailable)?;
        client
            .execute(&self.sql.release, &[&epoch, &slot, &incarnation])
            .await
            .map_err(unavailable)?;
        Ok(())
    }
}
