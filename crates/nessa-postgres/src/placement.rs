use crate::{ensure_schema, schema::valid_identifier, Pool, PostgresError, SchemaComponent};
use async_trait::async_trait;
use futures_util::{stream, StreamExt};
use nessa_deployment::{CellId, DeploymentId, SlotId};
use nessa_placement::application::{
    PlacementError, PlacementFeed, PlacementStore, PlacementUpdates,
};
use nessa_placement::{
    alias_allowed, apply, CellPlacement, DeploymentPlacement, HostName, PlacementEpoch,
    PlacementSnapshot, PlacementUpdate, ReplicaWeight, RouteAddress, RouteKey, MAX_CELL_REPLICAS,
};
use std::{collections::VecDeque, sync::Arc, time::Duration};
use tokio_postgres::{IsolationLevel, Row, Transaction};

const PLACEMENT: SchemaComponent = SchemaComponent {
    name: "placement",
    version: 1,
    create: "CREATE TABLE {schema}.placement_sequence(
               singleton boolean PRIMARY KEY DEFAULT true CHECK (singleton),
               epoch bigint NOT NULL CHECK (epoch >= 0));
             INSERT INTO {schema}.placement_sequence(singleton,epoch) VALUES(true,0);
             CREATE TABLE {schema}.cells(
               cell text PRIMARY KEY,
               epoch bigint NOT NULL CHECK (epoch > 0));
             CREATE TABLE {schema}.cell_replicas(
               cell text NOT NULL REFERENCES {schema}.cells(cell),
               slot text NOT NULL,
               address text NOT NULL,
               weight integer NOT NULL CHECK (weight BETWEEN 0 AND 65535),
               PRIMARY KEY (cell, slot));
             CREATE TABLE {schema}.deployments(
               deployment text PRIMARY KEY,
               cell text REFERENCES {schema}.cells(cell),
               epoch bigint NOT NULL CHECK (epoch > 0));
             CREATE INDEX deployments_epoch ON {schema}.deployments(epoch);
             CREATE INDEX cells_epoch ON {schema}.cells(epoch);
             CREATE TABLE {schema}.deployment_keys(
               kind text NOT NULL CHECK (kind IN ('host','native')),
               key text NOT NULL,
               deployment text NOT NULL REFERENCES {schema}.deployments(deployment),
               epoch bigint NOT NULL CHECK (epoch > 0),
               PRIMARY KEY (kind, key));
             CREATE INDEX deployment_keys_epoch ON {schema}.deployment_keys(epoch);",
};

pub struct PostgresPlacement {
    shared: Arc<Shared>,
}

struct Shared {
    pool: Pool,
    domain: HostName,
    poll: Duration,
    sql: Statements,
}

struct Statements {
    lock: String,
    read_sequence: String,
    advance: String,
    cell_epoch: String,
    put_cell: String,
    put_replica: String,
    replica_room: String,
    weigh: String,
    deployment: String,
    put_deployment: String,
    unplace: String,
    binding: String,
    bind: String,
    placed_by_key: String,
    placed: String,
    deployments_after: String,
    cells_after: String,
    replicas_after: String,
    keys_after: String,
}

impl PostgresPlacement {
    pub async fn open(
        pool: Pool,
        schema: &str,
        domain: HostName,
        poll: Duration,
    ) -> Result<Self, PostgresError> {
        if !valid_identifier(schema) {
            return Err(PostgresError::Invalid(format!("schema name {schema:?}")));
        }
        if poll < Duration::from_millis(10) {
            return Err(PostgresError::Invalid("placement poll below 10 ms".into()));
        }
        ensure_schema(&pool, schema, PLACEMENT).await?;
        let table = |name: &str| format!("\"{schema}\".{name}");
        let sequence = table("placement_sequence");
        let cells = table("cells");
        let replicas = table("cell_replicas");
        let deployments = table("deployments");
        let keys = table("deployment_keys");
        Ok(Self {
            shared: Arc::new(Shared {
                pool,
                domain,
                poll,
                sql: Statements {
                    lock: format!("SELECT epoch FROM {sequence} FOR UPDATE"),
                    read_sequence: format!("SELECT epoch FROM {sequence}"),
                    advance: format!("UPDATE {sequence} SET epoch=$1"),
                    cell_epoch: format!("SELECT epoch FROM {cells} WHERE cell=$1"),
                    put_cell: format!(
                        "INSERT INTO {cells}(cell,epoch) VALUES($1,$2)
                         ON CONFLICT(cell) DO UPDATE SET epoch=excluded.epoch"
                    ),
                    put_replica: format!(
                        "INSERT INTO {replicas}(cell,slot,address,weight) VALUES($1,$2,$3,0)
                         ON CONFLICT(cell,slot) DO UPDATE SET address=excluded.address"
                    ),
                    replica_room: format!(
                        "SELECT count(*), count(*) FILTER (WHERE slot=$2) FROM {replicas} WHERE cell=$1"
                    ),
                    weigh: format!("UPDATE {replicas} SET weight=$3 WHERE cell=$1 AND slot=$2"),
                    deployment: format!(
                        "SELECT cell, epoch FROM {deployments} WHERE deployment=$1"
                    ),
                    put_deployment: format!(
                        "INSERT INTO {deployments}(deployment,cell,epoch) VALUES($1,$2,$3)
                         ON CONFLICT(deployment) DO UPDATE
                           SET cell=excluded.cell, epoch=excluded.epoch"
                    ),
                    unplace: format!(
                        "UPDATE {deployments} SET cell=NULL, epoch=$2 WHERE deployment=$1"
                    ),
                    binding: format!("SELECT deployment FROM {keys} WHERE kind=$1 AND key=$2"),
                    bind: format!(
                        "INSERT INTO {keys}(kind,key,deployment,epoch) VALUES($1,$2,$3,$4)"
                    ),
                    placed_by_key: format!(
                        "SELECT d.deployment, d.cell, d.epoch FROM {keys} k
                           JOIN {deployments} d ON d.deployment=k.deployment
                          WHERE k.kind=$1 AND k.key=$2 AND d.cell IS NOT NULL"
                    ),
                    placed: format!(
                        "SELECT deployment, cell, epoch FROM {deployments}
                          WHERE deployment=$1 AND cell IS NOT NULL"
                    ),
                    deployments_after: format!(
                        "SELECT deployment, cell, epoch FROM {deployments}
                          WHERE epoch > $1 ORDER BY epoch"
                    ),
                    cells_after: format!(
                        "SELECT cell, epoch FROM {cells} WHERE epoch > $1 ORDER BY epoch"
                    ),
                    replicas_after: format!(
                        "SELECT r.cell, r.slot, r.address, r.weight FROM {replicas} r
                           JOIN {cells} c ON c.cell=r.cell
                          WHERE c.epoch > $1 ORDER BY r.cell COLLATE \"C\", r.slot COLLATE \"C\""
                    ),
                    keys_after: format!(
                        "SELECT kind, key, deployment FROM {keys} WHERE epoch > $1 ORDER BY epoch"
                    ),
                },
            }),
        })
    }
}

fn unavailable(error: impl std::fmt::Display) -> PlacementError {
    PlacementError::Unavailable(error.to_string())
}

fn corrupt(error: impl std::fmt::Display) -> PlacementError {
    PlacementError::Corrupt(error.to_string())
}

fn stored(epoch: PlacementEpoch) -> Result<i64, PlacementError> {
    i64::try_from(epoch.get()).map_err(corrupt)
}

fn read_epoch(value: i64) -> Result<PlacementEpoch, PlacementError> {
    u64::try_from(value)
        .map_err(corrupt)
        .and_then(|value| PlacementEpoch::new(value).map_err(corrupt))
}

fn stored_key(key: &RouteKey) -> Option<(&'static str, String)> {
    match key {
        RouteKey::Deployment(_) => None,
        RouteKey::Host(host) => Some(("host", host.as_str().to_owned())),
        RouteKey::NativeKey(key) => Some(("native", RouteKey::native_text(key))),
    }
}

fn read_key(kind: &str, key: &str) -> Result<RouteKey, PlacementError> {
    match kind {
        "host" => HostName::new(key).map(RouteKey::Host).map_err(corrupt),
        "native" => RouteKey::native_bytes(key)
            .map(RouteKey::NativeKey)
            .map_err(corrupt),
        other => Err(corrupt(format!("key kind {other:?}"))),
    }
}

fn read_placed(row: &Row) -> Result<DeploymentPlacement, PlacementError> {
    let deployment: String = row.get(0);
    let cell: String = row.get(1);
    Ok(DeploymentPlacement {
        deployment: DeploymentId::new(deployment).map_err(corrupt)?,
        cell: CellId::new(cell).map_err(corrupt)?,
        epoch: read_epoch(row.get(2))?,
    })
}

struct Change<'a> {
    transaction: Transaction<'a>,
    next: PlacementEpoch,
    sql: &'a Statements,
}

impl Change<'_> {
    async fn commit(self) -> Result<PlacementEpoch, PlacementError> {
        self.transaction
            .execute(&self.sql.advance, &[&stored(self.next)?])
            .await
            .map_err(unavailable)?;
        self.transaction.commit().await.map_err(unavailable)?;
        Ok(self.next)
    }

    async fn cell_epoch(&self, cell: &CellId) -> Result<Option<PlacementEpoch>, PlacementError> {
        self.transaction
            .query_opt(&self.sql.cell_epoch, &[&cell.as_str()])
            .await
            .map_err(unavailable)?
            .map(|row| read_epoch(row.get(0)))
            .transpose()
    }

    async fn cell_at(
        &self,
        cell: &CellId,
        expected: Option<PlacementEpoch>,
    ) -> Result<(), PlacementError> {
        match (self.cell_epoch(cell).await?, expected) {
            (known, expected) if known == expected => Ok(()),
            (Some(epoch), _) => Err(PlacementError::Stale { epoch }),
            (None, _) => Err(PlacementError::NotFound),
        }
    }

    async fn deployment(
        &self,
        deployment: &DeploymentId,
    ) -> Result<Option<(bool, PlacementEpoch)>, PlacementError> {
        self.transaction
            .query_opt(&self.sql.deployment, &[&deployment.as_str()])
            .await
            .map_err(unavailable)?
            .map(|row| {
                let cell: Option<String> = row.get(0);
                Ok((cell.is_some(), read_epoch(row.get(1))?))
            })
            .transpose()
    }
}

impl Shared {
    async fn change<T, F>(&self, work: F) -> Result<T, PlacementError>
    where
        F: for<'a> FnOnce(
            Change<'a>,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<T, PlacementError>> + Send + 'a>,
        >,
    {
        let mut client = self.pool.get().await.map_err(unavailable)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::ReadCommitted)
            .start()
            .await
            .map_err(unavailable)?;
        let row = transaction
            .query_one(&self.sql.lock, &[])
            .await
            .map_err(unavailable)?;
        let sequence: i64 = row.get(0);
        let next = u64::try_from(sequence)
            .ok()
            .and_then(|value| value.checked_add(1))
            .ok_or_else(|| corrupt("placement sequence"))
            .and_then(|value| PlacementEpoch::new(value).map_err(corrupt))?;
        work(Change {
            transaction,
            next,
            sql: &self.sql,
        })
        .await
    }

    async fn bind(&self, key: RouteKey, deployment: &DeploymentId) -> Result<(), PlacementError> {
        let Some((kind, text)) = stored_key(&key) else {
            return Err(PlacementError::Taken);
        };
        let deployment = deployment.clone();
        self.change(move |change| {
            Box::pin(async move {
                match change.deployment(&deployment).await? {
                    Some((true, _)) => {}
                    _ => return Err(PlacementError::NotFound),
                }
                let owner: Option<String> = change
                    .transaction
                    .query_opt(&change.sql.binding, &[&kind, &text])
                    .await
                    .map_err(unavailable)?
                    .map(|row| row.get(0));
                match owner {
                    Some(owner) if owner == deployment.as_str() => Ok(()),
                    Some(_) => Err(PlacementError::Taken),
                    None => {
                        change
                            .transaction
                            .execute(
                                &change.sql.bind,
                                &[&kind, &text, &deployment.as_str(), &stored(change.next)?],
                            )
                            .await
                            .map_err(unavailable)?;
                        change.commit().await.map(|_| ())
                    }
                }
            })
        })
        .await
    }

    async fn changes(&self, after: u64) -> Result<(u64, Vec<PlacementUpdate>), PlacementError> {
        let after = i64::try_from(after).map_err(corrupt)?;
        let mut client = self.pool.get().await.map_err(unavailable)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(unavailable)?;
        let sequence: i64 = transaction
            .query_one(&self.sql.read_sequence, &[])
            .await
            .map_err(unavailable)?
            .get(0);
        let sequence = u64::try_from(sequence).map_err(corrupt)?;
        let mut updates = Vec::new();
        let mut replicas: Vec<(String, ReplicaWeight)> = Vec::new();
        for row in transaction
            .query(&self.sql.replicas_after, &[&after])
            .await
            .map_err(unavailable)?
        {
            let slot: String = row.get(1);
            let address: String = row.get(2);
            let weight: i32 = row.get(3);
            replicas.push((
                row.get(0),
                ReplicaWeight {
                    replica: SlotId::new(slot).map_err(corrupt)?,
                    address: RouteAddress::new(address).map_err(corrupt)?,
                    weight: u16::try_from(weight).map_err(corrupt)?,
                },
            ));
        }
        for row in transaction
            .query(&self.sql.cells_after, &[&after])
            .await
            .map_err(unavailable)?
        {
            let cell: String = row.get(0);
            updates.push(PlacementUpdate::Cell(CellPlacement {
                epoch: read_epoch(row.get(1))?,
                replicas: replicas
                    .iter()
                    .filter(|(owner, _)| owner == &cell)
                    .map(|(_, replica)| replica.clone())
                    .collect(),
                cell: CellId::new(cell).map_err(corrupt)?,
            }));
        }
        for row in transaction
            .query(&self.sql.deployments_after, &[&after])
            .await
            .map_err(unavailable)?
        {
            let cell: Option<String> = row.get(1);
            updates.push(match cell {
                Some(_) => PlacementUpdate::Deployment(read_placed(&row)?),
                None => PlacementUpdate::Removed {
                    deployment: DeploymentId::new(row.get::<_, String>(0)).map_err(corrupt)?,
                    epoch: read_epoch(row.get(2))?,
                },
            });
        }
        for row in transaction
            .query(&self.sql.keys_after, &[&after])
            .await
            .map_err(unavailable)?
        {
            let kind: String = row.get(0);
            let key: String = row.get(1);
            updates.push(PlacementUpdate::Key {
                key: read_key(&kind, &key)?,
                deployment: DeploymentId::new(row.get::<_, String>(2)).map_err(corrupt)?,
            });
        }
        Ok((sequence, updates))
    }
}

#[async_trait]
impl PlacementStore for PostgresPlacement {
    async fn replica(
        &self,
        cell: &CellId,
        replica: &SlotId,
        address: &RouteAddress,
        expected: Option<PlacementEpoch>,
    ) -> Result<PlacementEpoch, PlacementError> {
        let (cell, replica, address) = (cell.clone(), replica.clone(), address.clone());
        self.shared
            .change(move |change| {
                Box::pin(async move {
                    change.cell_at(&cell, expected).await?;
                    let room = change
                        .transaction
                        .query_one(
                            &change.sql.replica_room,
                            &[&cell.as_str(), &replica.as_str()],
                        )
                        .await
                        .map_err(unavailable)?;
                    let (held, known): (i64, i64) = (room.get(0), room.get(1));
                    if known == 0 && held >= MAX_CELL_REPLICAS as i64 {
                        return Err(PlacementError::Full);
                    }
                    let next = stored(change.next)?;
                    change
                        .transaction
                        .execute(&change.sql.put_cell, &[&cell.as_str(), &next])
                        .await
                        .map_err(unavailable)?;
                    change
                        .transaction
                        .execute(
                            &change.sql.put_replica,
                            &[&cell.as_str(), &replica.as_str(), &address.as_str()],
                        )
                        .await
                        .map_err(unavailable)?;
                    change.commit().await
                })
            })
            .await
    }

    async fn set_weight(
        &self,
        cell: &CellId,
        replica: &SlotId,
        weight: u16,
        expected: PlacementEpoch,
    ) -> Result<PlacementEpoch, PlacementError> {
        let (cell, replica) = (cell.clone(), replica.clone());
        self.shared
            .change(move |change| {
                Box::pin(async move {
                    change.cell_at(&cell, Some(expected)).await?;
                    let weighed = change
                        .transaction
                        .execute(
                            &change.sql.weigh,
                            &[&cell.as_str(), &replica.as_str(), &i32::from(weight)],
                        )
                        .await
                        .map_err(unavailable)?;
                    if weighed == 0 {
                        return Err(PlacementError::NotFound);
                    }
                    let next = stored(change.next)?;
                    change
                        .transaction
                        .execute(&change.sql.put_cell, &[&cell.as_str(), &next])
                        .await
                        .map_err(unavailable)?;
                    change.commit().await
                })
            })
            .await
    }

    async fn place(
        &self,
        deployment: &DeploymentId,
        cell: &CellId,
        expected: Option<PlacementEpoch>,
    ) -> Result<PlacementEpoch, PlacementError> {
        let (deployment, cell) = (deployment.clone(), cell.clone());
        self.shared
            .change(move |change| {
                Box::pin(async move {
                    let known = change
                        .deployment(&deployment)
                        .await?
                        .map(|(_, epoch)| epoch);
                    match (known, expected) {
                        (known, expected) if known == expected => {}
                        (Some(epoch), _) => return Err(PlacementError::Stale { epoch }),
                        (None, _) => return Err(PlacementError::NotFound),
                    }
                    if change.cell_epoch(&cell).await?.is_none() {
                        return Err(PlacementError::NotFound);
                    }
                    let next = stored(change.next)?;
                    change
                        .transaction
                        .execute(
                            &change.sql.put_deployment,
                            &[&deployment.as_str(), &cell.as_str(), &next],
                        )
                        .await
                        .map_err(unavailable)?;
                    change.commit().await
                })
            })
            .await
    }

    async fn remove(
        &self,
        deployment: &DeploymentId,
        expected: PlacementEpoch,
    ) -> Result<PlacementEpoch, PlacementError> {
        let deployment = deployment.clone();
        self.shared
            .change(move |change| {
                Box::pin(async move {
                    match change.deployment(&deployment).await? {
                        Some((true, epoch)) if epoch == expected => {}
                        Some((true, epoch)) => return Err(PlacementError::Stale { epoch }),
                        _ => return Err(PlacementError::NotFound),
                    }
                    let next = stored(change.next)?;
                    change
                        .transaction
                        .execute(&change.sql.unplace, &[&deployment.as_str(), &next])
                        .await
                        .map_err(unavailable)?;
                    change.commit().await
                })
            })
            .await
    }

    async fn register_key(
        &self,
        deployment: &DeploymentId,
        public_key: [u8; 32],
    ) -> Result<(), PlacementError> {
        self.shared
            .bind(RouteKey::NativeKey(public_key), deployment)
            .await
    }

    async fn alias(
        &self,
        alias: &HostName,
        deployment: &DeploymentId,
    ) -> Result<(), PlacementError> {
        if !alias_allowed(alias, &self.shared.domain) {
            return Err(PlacementError::Taken);
        }
        self.shared
            .bind(RouteKey::Host(alias.clone()), deployment)
            .await
    }
}

struct Watch {
    shared: Arc<Shared>,
    cursor: u64,
    ready: VecDeque<PlacementUpdate>,
    polled: bool,
}

#[async_trait]
impl PlacementFeed for PostgresPlacement {
    async fn snapshot(&self) -> Result<PlacementSnapshot, PlacementError> {
        let (_, updates) = self.shared.changes(0).await?;
        let mut snapshot = PlacementSnapshot::default();
        for update in updates {
            apply(&mut snapshot, update);
        }
        Ok(snapshot)
    }

    fn watch(&self) -> PlacementUpdates {
        let watch = Watch {
            shared: Arc::clone(&self.shared),
            cursor: 0,
            ready: VecDeque::new(),
            polled: false,
        };
        stream::unfold(watch, |mut watch| async move {
            loop {
                if let Some(update) = watch.ready.pop_front() {
                    return Some((update, watch));
                }
                if watch.polled {
                    nessa_timer::clock::sleep(watch.shared.poll).await;
                }
                watch.polled = true;
                if let Ok((sequence, updates)) = watch.shared.changes(watch.cursor).await {
                    watch.cursor = sequence;
                    watch.ready.extend(updates);
                }
            }
        })
        .boxed()
    }

    async fn resolve(
        &self,
        key: &RouteKey,
        at_least: PlacementEpoch,
    ) -> Result<Option<DeploymentPlacement>, PlacementError> {
        let sql = &self.shared.sql;
        let mut client = self.shared.pool.get().await.map_err(unavailable)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(unavailable)?;
        let sequence: i64 = transaction
            .query_one(&sql.read_sequence, &[])
            .await
            .map_err(unavailable)?
            .get(0);
        if u64::try_from(sequence).map_err(corrupt)? < at_least.get() {
            return Err(
                read_epoch(sequence).map_or(PlacementError::NotFound, |epoch| {
                    PlacementError::Stale { epoch }
                }),
            );
        }
        let row = match stored_key(key) {
            Some((kind, text)) => transaction
                .query_opt(&sql.placed_by_key, &[&kind, &text])
                .await
                .map_err(unavailable)?,
            None => {
                let RouteKey::Deployment(deployment) = key else {
                    return Ok(None);
                };
                transaction
                    .query_opt(&sql.placed, &[&deployment.as_str()])
                    .await
                    .map_err(unavailable)?
            }
        };
        row.as_ref().map(read_placed).transpose()
    }
}
