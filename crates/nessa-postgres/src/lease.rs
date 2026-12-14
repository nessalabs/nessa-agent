use crate::{
    ensure_schema, schema::valid_identifier, LeaseConnections, Pool, PostgresError, SchemaComponent,
};
use async_trait::async_trait;
use nessa_deployment::application::{
    DeploymentLease, Held, LeaderRoute, LeaseError, LeaseGrant, Published, Route,
};
use nessa_deployment::{
    Epoch, Incarnation, LeaseTerm, RelayAddress, ReplicaId, SlotId, StoreIncarnation,
};
use std::time::Duration;

pub(crate) const LEASE: SchemaComponent = SchemaComponent {
    name: "deployment_lease",
    version: 2,
    create: "CREATE TABLE {schema}.deployment_lease(
               singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
               epoch bigint NOT NULL CHECK (epoch >= 0),
               slot text,
               incarnation bigint,
               deadline timestamptz NOT NULL,
               store_incarnation uuid NOT NULL DEFAULT gen_random_uuid());
             INSERT INTO {schema}.deployment_lease(singleton,epoch,deadline)
               VALUES(true,0,'-infinity');
             CREATE TABLE {schema}.deployment_replicas(
               slot text PRIMARY KEY,
               incarnation bigint NOT NULL CHECK (incarnation > 0));",
};

pub(crate) const ROUTE: SchemaComponent = SchemaComponent {
    name: "leader_route",
    version: 1,
    create: "CREATE TABLE {schema}.leader_route(
               singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
               slot text NOT NULL,
               address text NOT NULL,
               epoch bigint NOT NULL CHECK (epoch > 0));",
};

pub(crate) const LEASE_TABLE: &str = "deployment_lease";
const REPLICAS_TABLE: &str = "deployment_replicas";
const ROUTE_TABLE: &str = "leader_route";
pub(crate) const LIVENESS: [&str; 3] = [LEASE_TABLE, REPLICAS_TABLE, ROUTE_TABLE];

type Transaction<'a> = tokio_postgres::Transaction<'a>;

pub(crate) struct Standing {
    pub(crate) held: bool,
    pub(crate) epoch: i64,
    pub(crate) store: String,
}

pub(crate) async fn standing(
    transaction: &Transaction<'_>,
    schema: &str,
) -> Result<Option<Standing>, tokio_postgres::Error> {
    let table = format!("\"{schema}\".{LEASE_TABLE}");
    transaction
        .batch_execute(&format!("LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE"))
        .await?;
    let row = transaction
        .query_opt(
            &format!(
                "SELECT deadline >= clock_timestamp(), epoch, store_incarnation::text FROM {table}"
            ),
            &[],
        )
        .await?;
    row.map(|row| {
        Ok(Standing {
            held: row.try_get(0)?,
            epoch: row.try_get(1)?,
            store: row.try_get(2)?,
        })
    })
    .transpose()
}

pub(crate) async fn begin_at(
    transaction: &Transaction<'_>,
    schema: &str,
    epoch: i64,
) -> Result<String, tokio_postgres::Error> {
    transaction
        .query_one(
            &format!(
                "UPDATE \"{schema}\".{LEASE_TABLE} SET epoch = $1 RETURNING store_incarnation::text"
            ),
            &[&epoch],
        )
        .await?
        .try_get(0)
}

pub(crate) async fn live_store(
    transaction: &Transaction<'_>,
    schema: &str,
    grant: &LeaseGrant,
) -> Result<Option<String>, tokio_postgres::Error> {
    let row = transaction
        .query_opt(
            &format!(
                "SELECT epoch, slot, incarnation, deadline >= clock_timestamp(),
                        store_incarnation::text
                   FROM \"{schema}\".{LEASE_TABLE} FOR UPDATE"
            ),
            &[],
        )
        .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let epoch: i64 = row.try_get(0)?;
    let slot: Option<String> = row.try_get(1)?;
    let incarnation: Option<i64> = row.try_get(2)?;
    let alive: bool = row.try_get(3)?;
    let live = alive
        && u64::try_from(epoch).ok() == Some(grant.epoch.get())
        && slot.as_deref() == Some(grant.replica.slot().as_str())
        && incarnation.and_then(|value| u64::try_from(value).ok())
            == Some(grant.replica.incarnation().get());
    if !live {
        return Ok(None);
    }
    row.try_get(4).map(Some)
}

pub(crate) async fn restore_term(
    transaction: &Transaction<'_>,
    schema: &str,
    ttl: Duration,
) -> Result<String, tokio_postgres::Error> {
    transaction
        .execute(&format!("DELETE FROM \"{schema}\".{ROUTE_TABLE}"), &[])
        .await?;
    let row = transaction
        .query_one(
            &format!(
                "UPDATE \"{schema}\".{LEASE_TABLE}
                    SET store_incarnation = gen_random_uuid(),
                        deadline = clock_timestamp() + make_interval(secs => $1)
                 RETURNING store_incarnation::text"
            ),
            &[&ttl.as_secs_f64()],
        )
        .await?;
    row.try_get(0)
}

pub struct PostgresLease {
    pool: Pool,
    ttl: Duration,
    sql: Statements,
}

struct Statements {
    join: String,
    acquire: String,
    keep_alive: String,
    inspect: String,
    release: String,
    publish: String,
    route: String,
    term: String,
}

impl PostgresLease {
    pub async fn open(
        connections: LeaseConnections,
        schema: &str,
        ttl: Duration,
    ) -> Result<Self, PostgresError> {
        if !valid_identifier(schema) {
            return Err(PostgresError::Invalid(format!("schema name {schema:?}")));
        }
        if ttl < Duration::from_millis(10) {
            return Err(PostgresError::Invalid("lease ttl below 10 ms".into()));
        }
        let pool = connections.into_pool();
        ensure_schema(&pool, schema, LEASE).await?;
        ensure_schema(&pool, schema, ROUTE).await?;
        let table = format!("\"{schema}\".{LEASE_TABLE}");
        let route = format!("\"{schema}\".{ROUTE_TABLE}");
        let replicas = format!("\"{schema}\".{REPLICAS_TABLE}");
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
                     WHERE deadline < clock_timestamp()
                     RETURNING epoch, store_incarnation::text"
                ),
                keep_alive: format!(
                    "UPDATE {table} SET deadline=clock_timestamp()+make_interval(secs => $4)
                     WHERE epoch=$1 AND slot=$2 AND incarnation=$3
                       AND deadline >= clock_timestamp() RETURNING epoch"
                ),
                inspect: format!(
                    "SELECT epoch, slot, incarnation,
                       isfinite(deadline),
                       isfinite(deadline) AND deadline >= clock_timestamp(),
                       CASE WHEN isfinite(deadline)
                            THEN GREATEST(EXTRACT(EPOCH FROM (clock_timestamp() - deadline)), 0.0)::double precision
                            ELSE NULL
                       END
                     FROM {table}"
                ),
                release: format!(
                    "UPDATE {table} SET deadline='-infinity'
                     WHERE epoch=$1 AND slot=$2 AND incarnation=$3"
                ),
                publish: format!(
                    "INSERT INTO {route}(singleton,slot,address,epoch)
                     SELECT true,$2,$4,$1 FROM {table}
                      WHERE epoch=$1 AND slot=$2 AND incarnation=$3
                        AND deadline >= clock_timestamp()
                      FOR SHARE
                     ON CONFLICT(singleton) DO UPDATE
                       SET slot=excluded.slot, address=excluded.address, epoch=excluded.epoch
                       WHERE {route}.epoch <= excluded.epoch
                     RETURNING epoch"
                ),
                route: format!("SELECT slot,address,epoch FROM {route}"),
                term: format!("SELECT epoch, store_incarnation::text FROM {table} WHERE epoch > 0"),
            },
        })
    }

    fn seconds(&self) -> f64 {
        self.ttl.as_secs_f64()
    }

    pub async fn read_term(&self) -> Result<Option<LeaseTerm>, LeaseError> {
        let client = self.pool.get().await.map_err(unavailable)?;
        let Some(row) = client
            .query_opt(&self.sql.term, &[])
            .await
            .map_err(unavailable)?
        else {
            return Ok(None);
        };
        term(&row).map(Some)
    }
}

fn term(row: &tokio_postgres::Row) -> Result<LeaseTerm, LeaseError> {
    let epoch: i64 = row.get(0);
    let store: String = row.get(1);
    Ok(LeaseTerm {
        epoch: u64::try_from(epoch)
            .ok()
            .and_then(|value| Epoch::new(value).ok())
            .ok_or_else(|| LeaseError::Corrupt("epoch".into()))?,
        store: StoreIncarnation::parse(&store)
            .map_err(|error| LeaseError::Corrupt(error.to_string()))?,
    })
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
        let term = term(&row)?;
        Ok(Some(LeaseGrant {
            replica: replica.clone(),
            epoch: term.epoch,
            ttl: self.ttl,
            store: term.store,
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
        if row.is_some() {
            return Ok(Held::Yours);
        }
        let Some(observed) = client
            .query_opt(&self.sql.inspect, &[])
            .await
            .map_err(unavailable)?
        else {
            return Ok(Held::Lost { holder: None });
        };
        let row_epoch: i64 = observed.get(0);
        let row_slot: Option<String> = observed.get(1);
        let row_incarnation: Option<i64> = observed.get(2);
        let finite_deadline: bool = observed.get(3);
        let active: bool = observed.get(4);
        let overdue_secs: Option<f64> = observed.get(5);
        if row_epoch == epoch
            && row_slot.as_deref() == Some(slot.as_str())
            && row_incarnation == Some(incarnation)
        {
            if finite_deadline {
                let overdue = overdue_secs
                    .and_then(|secs| Duration::try_from_secs_f64(secs).ok())
                    .unwrap_or(Duration::ZERO);
                return Ok(Held::Expired { overdue });
            }
            return Ok(Held::Lost { holder: None });
        }
        let holder = if active {
            match (row_slot, row_incarnation) {
                (Some(holder_slot), Some(holder_incarnation)) => {
                    SlotId::new(holder_slot).ok().and_then(|parsed_slot| {
                        u64::try_from(holder_incarnation)
                            .ok()
                            .and_then(|value| Incarnation::new(value).ok())
                            .map(|parsed_incarnation| {
                                ReplicaId::new(parsed_slot, parsed_incarnation)
                            })
                    })
                }
                _ => None,
            }
        } else {
            None
        };
        Ok(Held::Lost { holder })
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

#[async_trait]
impl LeaderRoute for PostgresLease {
    async fn publish(
        &self,
        grant: &LeaseGrant,
        address: &RelayAddress,
    ) -> Result<Published, LeaseError> {
        let (epoch, slot, incarnation) = identity(grant)?;
        let client = self.pool.get().await.map_err(unavailable)?;
        let row = client
            .query_opt(
                &self.sql.publish,
                &[&epoch, &slot, &incarnation, &address.as_str()],
            )
            .await
            .map_err(unavailable)?;
        Ok(if row.is_some() {
            Published::Landed
        } else {
            Published::Refused
        })
    }

    async fn route(&self) -> Result<Option<Route>, LeaseError> {
        let client = self.pool.get().await.map_err(unavailable)?;
        let Some(row) = client
            .query_opt(&self.sql.route, &[])
            .await
            .map_err(unavailable)?
        else {
            return Ok(None);
        };
        let corrupt = |field: &str| LeaseError::Corrupt(format!("route {field}"));
        let slot: String = row.get(0);
        let address: String = row.get(1);
        let epoch: i64 = row.get(2);
        Ok(Some(Route {
            slot: SlotId::new(slot).map_err(|_| corrupt("slot"))?,
            address: RelayAddress::new(address).map_err(|_| corrupt("address"))?,
            epoch: u64::try_from(epoch)
                .ok()
                .and_then(|value| Epoch::new(value).ok())
                .ok_or_else(|| corrupt("epoch"))?,
        }))
    }
}
