use crate::{
    error::detail,
    lease::{self, LEASE, LIVENESS, ROUTE},
    records,
    registry::{self, REGISTRY},
    schema::{self, ensure_in, valid_identifier, VERSIONS},
    DeploymentSchemas, Fence, Pool, PostgresError, SchemaComponent,
};
use async_trait::async_trait;
use bytes::Bytes;
use futures_util::{pin_mut, SinkExt, StreamExt};
use nessa_deployment::application::{
    AdminError, DeploymentAdministration, LeaseGrant, Recreated, RestoreSource, SchemaVersion,
};
use nessa_deployment::{DeploymentId, Fenced, LeaseTerm, StoreIncarnation};
use std::collections::{BTreeMap, BTreeSet};
use tokio_postgres::{GenericClient, IsolationLevel, Transaction};

const RECORDS: &str = "event_stream";
const LOCK_WAIT: &str = "SET LOCAL lock_timeout = '30s'";
const SCRATCH_NAMES: &str = "SET LOCAL search_path = pg_catalog";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FenceCell {
    pub table: &'static str,
    pub column: &'static str,
}

#[derive(Clone, Copy, Debug)]
struct Stamp {
    component: &'static str,
    table: &'static str,
    column: &'static str,
    expected: i32,
}

#[derive(Clone, Debug)]
pub struct SchemaLayout {
    schema: String,
    components: Vec<SchemaComponent>,
    fences: Vec<FenceCell>,
    liveness: &'static [&'static str],
    stamp: Option<Stamp>,
}

impl SchemaLayout {
    pub fn store(
        schema: String,
        components: Vec<SchemaComponent>,
        fences: Vec<FenceCell>,
    ) -> Result<Self, PostgresError> {
        if !valid_identifier(&schema) {
            return Err(PostgresError::Invalid(format!("schema name {schema:?}")));
        }
        Ok(Self {
            schema,
            components,
            fences,
            liveness: &[],
            stamp: None,
        })
    }

    fn deployment(schemas: &DeploymentSchemas) -> Self {
        Self {
            schema: schemas.deployment.clone(),
            components: vec![LEASE, ROUTE, REGISTRY],
            fences: vec![registry::FENCE],
            liveness: &LIVENESS,
            stamp: None,
        }
    }

    fn records(schemas: &DeploymentSchemas) -> Self {
        Self {
            schema: schemas.records.clone(),
            components: Vec::new(),
            fences: vec![records::FENCE],
            liveness: &[],
            stamp: Some(Stamp {
                component: RECORDS,
                table: records::STORE_TABLE,
                column: records::VERSION_COLUMN,
                expected: records::FORMAT,
            }),
        }
    }

    fn fence(&self, cell: &FenceCell) -> (String, String) {
        (quoted(&self.schema, cell.table), name(cell.column))
    }

    pub fn schema(&self) -> &str {
        &self.schema
    }
}

pub struct PostgresAdministration {
    pool: Pool,
    deployment: DeploymentId,
    layouts: Vec<SchemaLayout>,
    home: String,
}

type Shape = Vec<(String, String, String, bool)>;

#[derive(Debug, Eq, PartialEq)]
struct Found {
    versions: Vec<(String, i32)>,
    stamp: Option<i32>,
    shape: Shape,
}

enum Refusal {
    Admin(AdminError),
    Cell(tokio_postgres::Error),
    Scratch(tokio_postgres::Error),
}

impl From<AdminError> for Refusal {
    fn from(error: AdminError) -> Self {
        Self::Admin(error)
    }
}

impl From<tokio_postgres::Error> for Refusal {
    fn from(error: tokio_postgres::Error) -> Self {
        Self::Cell(error)
    }
}

impl From<Refusal> for AdminError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Admin(error) => error,
            Refusal::Cell(error) => failed(&error),
            Refusal::Scratch(error) => AdminError::Source(detail(&error)),
        }
    }
}

fn failed(error: &tokio_postgres::Error) -> AdminError {
    AdminError::Unavailable(detail(error))
}

fn unavailable(error: impl Into<PostgresError>) -> AdminError {
    AdminError::Unavailable(match error.into() {
        PostgresError::Unavailable(detail) => detail,
        other => other.to_string(),
    })
}

fn corrupt(error: impl std::fmt::Display) -> AdminError {
    AdminError::Unavailable(error.to_string())
}

impl FenceCell {
    fn within(&self, found: &Found) -> bool {
        found
            .shape
            .iter()
            .any(|(table, column, _, _)| table == self.table && column == self.column)
    }
}

fn name(identifier: &str) -> String {
    format!("\"{}\"", identifier.replace('"', "\"\""))
}

fn quoted(schema: &str, table: &str) -> String {
    format!("{}.{}", name(schema), name(table))
}

async fn has_schema(
    client: &impl GenericClient,
    schema: &str,
) -> Result<bool, tokio_postgres::Error> {
    Ok(client
        .query_opt("SELECT 1 FROM pg_namespace WHERE nspname=$1", &[&schema])
        .await?
        .is_some())
}

async fn has_table(
    client: &impl GenericClient,
    schema: &str,
    table: &str,
) -> Result<bool, tokio_postgres::Error> {
    Ok(client
        .query_opt(
            "SELECT 1 FROM pg_class c JOIN pg_namespace n ON n.oid=c.relnamespace
              WHERE n.nspname=$1 AND c.relname=$2 AND c.relkind='r'",
            &[&schema, &table],
        )
        .await?
        .is_some())
}

async fn found(
    client: &impl GenericClient,
    layout: &SchemaLayout,
) -> Result<Option<Found>, tokio_postgres::Error> {
    let schema = layout.schema.as_str();
    if !has_schema(client, schema).await? {
        return Ok(None);
    }
    let versions = if has_table(client, schema, VERSIONS).await? {
        schema::versions_in(client, schema).await?
    } else {
        Vec::new()
    };
    let stamp = match layout.stamp {
        Some(stamp) if has_table(client, schema, stamp.table).await? => client
            .query_opt(
                &format!(
                    "SELECT {} FROM {}",
                    name(stamp.column),
                    quoted(schema, stamp.table)
                ),
                &[],
            )
            .await?
            .map(|row| row.try_get(0))
            .transpose()?,
        _ => None,
    };
    let shape = client
        .query(
            "SELECT c.relname::text, a.attname::text, format_type(a.atttypid, a.atttypmod),
                    a.attgenerated <> ''
               FROM pg_class c
               JOIN pg_namespace n ON n.oid=c.relnamespace
               JOIN pg_attribute a ON a.attrelid=c.oid
              WHERE n.nspname=$1 AND c.relkind='r' AND a.attnum > 0 AND NOT a.attisdropped
              ORDER BY c.relname, a.attnum",
            &[&schema],
        )
        .await?
        .iter()
        .map(|row| {
            Ok((
                row.try_get(0)?,
                row.try_get(1)?,
                row.try_get(2)?,
                row.try_get(3)?,
            ))
        })
        .collect::<Result<_, tokio_postgres::Error>>()?;
    Ok(Some(Found {
        versions,
        stamp,
        shape,
    }))
}

fn report(layout: &SchemaLayout, found: Option<&Found>) -> Vec<SchemaVersion> {
    let version = |component: &str| {
        found.and_then(|found| {
            found
                .versions
                .iter()
                .find(|(name, _)| name == component)
                .map(|(_, version)| *version)
        })
    };
    layout
        .components
        .iter()
        .map(|component| SchemaVersion {
            schema: layout.schema.clone(),
            component: component.name,
            found: version(component.name),
            expected: component.version,
        })
        .chain(layout.stamp.map(|stamp| SchemaVersion {
            schema: layout.schema.clone(),
            component: stamp.component,
            found: found.and_then(|found| found.stamp),
            expected: stamp.expected,
        }))
        .collect()
}

fn load_order(tables: &BTreeSet<String>, edges: &[(String, String)]) -> Option<Vec<String>> {
    let mut waiting: BTreeMap<&str, BTreeSet<&str>> = tables
        .iter()
        .map(|table| (table.as_str(), BTreeSet::new()))
        .collect();
    for (child, parent) in edges {
        if child != parent && tables.contains(parent) {
            waiting.get_mut(child.as_str())?.insert(parent.as_str());
        }
    }
    let mut order = Vec::new();
    while !waiting.is_empty() {
        let ready: Vec<&str> = waiting
            .iter()
            .filter(|(_, parents)| parents.is_empty())
            .map(|(table, _)| *table)
            .collect();
        if ready.is_empty() {
            return None;
        }
        for table in ready {
            waiting.remove(table);
            for parents in waiting.values_mut() {
                parents.remove(table);
            }
            order.push(table.to_owned());
        }
    }
    Some(order)
}

impl PostgresAdministration {
    pub fn new(
        pool: Pool,
        deployment: DeploymentId,
        stores: Vec<SchemaLayout>,
    ) -> Result<Self, PostgresError> {
        pool.require_cell("deployment administration")?;
        let schemas = DeploymentSchemas::for_deployment(&deployment);
        let mut layouts = vec![
            SchemaLayout::deployment(&schemas),
            SchemaLayout::records(&schemas),
        ];
        layouts.extend(stores);
        let names: BTreeSet<&str> = layouts.iter().map(SchemaLayout::schema).collect();
        if names.len() != layouts.len() {
            return Err(PostgresError::Invalid("a schema is listed twice".into()));
        }
        Ok(Self {
            pool,
            home: schemas.deployment,
            deployment,
            layouts,
        })
    }

    async fn owner(
        &self,
        transaction: &Transaction<'_>,
    ) -> Result<Option<String>, tokio_postgres::Error> {
        let role = DeploymentSchemas::role(&self.deployment);
        let made = transaction
            .query_opt("SELECT 1 FROM pg_roles WHERE rolname=$1", &[&role])
            .await?
            .is_some();
        if made {
            Self::act_as(transaction, Some(&role)).await?;
        }
        Ok(made.then_some(role))
    }

    async fn act_as(
        transaction: &Transaction<'_>,
        role: Option<&str>,
    ) -> Result<(), tokio_postgres::Error> {
        let role = role.map_or_else(|| "NONE".to_owned(), name);
        transaction
            .batch_execute(&format!("SET LOCAL ROLE {role}"))
            .await
    }

    async fn make_schema(
        transaction: &Transaction<'_>,
        owner: Option<&str>,
        schema: &str,
    ) -> Result<(), tokio_postgres::Error> {
        let schema = name(schema);
        let Some(owner) = owner else {
            return transaction
                .batch_execute(&format!("CREATE SCHEMA IF NOT EXISTS {schema}"))
                .await;
        };
        Self::act_as(transaction, None).await?;
        transaction
            .batch_execute(&format!(
                "CREATE SCHEMA IF NOT EXISTS {schema} AUTHORIZATION {}",
                name(owner)
            ))
            .await?;
        Self::act_as(transaction, Some(owner)).await
    }

    async fn begin(&self, transaction: &Transaction<'_>) -> Result<(), tokio_postgres::Error> {
        transaction.batch_execute(LOCK_WAIT).await?;
        let names: BTreeSet<&str> = self.layouts.iter().map(SchemaLayout::schema).collect();
        for name in names {
            schema::lock(transaction, name).await?;
        }
        Ok(())
    }

    async fn adopted(
        &self,
        cell: &Transaction<'_>,
        grant: &LeaseGrant,
    ) -> Result<Option<LeaseTerm>, Refusal> {
        self.begin(cell).await?;
        if !has_table(cell, &self.home, lease::LEASE_TABLE).await? {
            return Err(AdminError::Deposed.into());
        }
        let Some(store) = lease::live_store(cell, &self.home, grant).await? else {
            return Err(AdminError::Deposed.into());
        };
        let store = StoreIncarnation::parse(&store).map_err(corrupt)?;
        Ok((store != grant.store).then_some(LeaseTerm {
            store,
            epoch: grant.epoch,
        }))
    }

    async fn apart(cell: &Transaction<'_>, scratch: &Transaction<'_>) -> Result<(), Refusal> {
        let mark = cell
            .query_one(
                "SELECT a, b, pg_advisory_xact_lock(a, b)::text
                   FROM (SELECT (random() * 2000000000)::int AS a,
                                (random() * 2000000000)::int AS b) AS mark",
                &[],
            )
            .await?;
        let (first, second): (i32, i32) = (mark.try_get(0)?, mark.try_get(1)?);
        let seen = scratch
            .query_opt(
                "SELECT 1 FROM pg_locks l JOIN pg_database d ON d.oid = l.database
                  WHERE l.locktype = 'advisory' AND d.datname = current_database()
                    AND l.classid::bigint = $1::bigint AND l.objid::bigint = $2::bigint
                    AND l.objsubid = 2 AND l.granted",
                &[&i64::from(first), &i64::from(second)],
            )
            .await
            .map_err(Refusal::Scratch)?;
        if seen.is_some() {
            return Err(AdminError::Source("the source is the cell's own database".into()).into());
        }
        Ok(())
    }

    async fn gate(
        transaction: &Transaction<'_>,
        standing: &[(&SchemaLayout, &Found)],
    ) -> Result<(), tokio_postgres::Error> {
        for (layout, found) in standing {
            for fence in layout.fences.iter().filter(|fence| fence.within(found)) {
                let (table, _) = layout.fence(fence);
                transaction
                    .batch_execute(&format!("LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE"))
                    .await?;
            }
        }
        Ok(())
    }

    async fn fit<'a>(
        &'a self,
        cell: &Transaction<'_>,
        scratch: &Transaction<'_>,
        grant: &LeaseGrant,
        writing: bool,
    ) -> Result<Vec<(&'a SchemaLayout, Found)>, Refusal> {
        Self::apart(cell, scratch).await?;
        let mut copied = Vec::new();
        let mut conflicts = Vec::new();
        for layout in &self.layouts {
            let here = found(cell, layout).await?;
            let there = found(scratch, layout).await.map_err(Refusal::Scratch)?;
            conflicts.extend(report(layout, here.as_ref()));
            if here != there {
                return Err(AdminError::Source(format!(
                    "schema {} differs from the cell's (versions or tables)",
                    layout.schema
                ))
                .into());
            }
            if let Some(found) = here {
                copied.push((layout, found));
            }
        }
        if conflicts.iter().any(SchemaVersion::conflicts) {
            return Err(AdminError::Mismatch(conflicts).into());
        }
        if writing {
            let standing: Vec<(&SchemaLayout, &Found)> = copied
                .iter()
                .map(|(layout, found)| (*layout, found))
                .collect();
            Self::gate(cell, &standing).await?;
        }
        for (layout, found) in &copied {
            for fence in layout.fences.iter().filter(|fence| fence.within(found)) {
                let (table, column) = layout.fence(fence);
                let theirs = Fence::stored(scratch, &table, &column)
                    .await
                    .map_err(Refusal::Scratch)?;
                if theirs.is_some_and(|epoch| {
                    epoch > i64::try_from(grant.epoch.get()).unwrap_or(i64::MAX)
                }) {
                    return Err(AdminError::Source(format!(
                        "{table} in the source is fenced above epoch {}: it is from another line of this deployment",
                        grant.epoch.get()
                    ))
                    .into());
                }
            }
        }
        Ok(copied)
    }

    async fn copy(
        &self,
        cell: &Transaction<'_>,
        scratch: &Transaction<'_>,
        grant: &LeaseGrant,
    ) -> Result<LeaseTerm, Refusal> {
        let copied = self.fit(cell, scratch, grant, true).await?;
        for (layout, found) in &copied {
            self.replace(cell, scratch, layout, found).await?;
        }
        for (layout, found) in &copied {
            for fence in layout.fences.iter().filter(|fence| fence.within(found)) {
                let (table, column) = layout.fence(fence);
                let raised = Fence::at(&table, &column)
                    .raise(cell, grant.epoch)
                    .await
                    .map_err(|error| AdminError::Source(error.to_string()))?;
                if raised == Fenced::Deposed {
                    return Err(AdminError::Source(format!(
                        "{table} in the source is fenced above epoch {}: it is from another line of this deployment",
                        grant.epoch.get()
                    ))
                    .into());
                }
            }
        }
        let store = lease::restore_term(cell, &self.home, grant.ttl).await?;
        Ok(LeaseTerm {
            store: StoreIncarnation::parse(&store).map_err(corrupt)?,
            epoch: grant.epoch,
        })
    }

    async fn replace(
        &self,
        cell: &Transaction<'_>,
        scratch: &Transaction<'_>,
        layout: &SchemaLayout,
        found: &Found,
    ) -> Result<(), Refusal> {
        let schema = layout.schema.as_str();
        let mut columns: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for (table, column, _, generated) in &found.shape {
            if layout.liveness.contains(&table.as_str()) {
                continue;
            }
            let list = columns.entry(table.clone()).or_default();
            if !generated {
                list.push(name(column));
            }
        }
        if columns.is_empty() {
            return Ok(());
        }
        let tables: BTreeSet<String> = columns.keys().cloned().collect();
        let edges: Vec<(String, String)> = cell
            .query(
                "SELECT child.relname::text, parent.relname::text, home.nspname::text
                   FROM pg_constraint k
                   JOIN pg_class child ON child.oid=k.conrelid
                   JOIN pg_namespace n ON n.oid=child.relnamespace
                   JOIN pg_class parent ON parent.oid=k.confrelid
                   JOIN pg_namespace home ON home.oid=parent.relnamespace
                  WHERE k.contype='f' AND n.nspname=$1",
                &[&schema],
            )
            .await?
            .iter()
            .map(|row| {
                let home: String = row.try_get(2)?;
                Ok((home == schema).then_some((row.try_get(0)?, row.try_get(1)?)))
            })
            .collect::<Result<Option<_>, tokio_postgres::Error>>()?
            .ok_or_else(|| corrupt(format!("{schema} has a foreign key into another schema")))?;
        let order = load_order(&tables, &edges)
            .ok_or_else(|| corrupt(format!("{schema} has foreign keys in a cycle")))?;
        let all: Vec<String> = order.iter().map(|table| quoted(schema, table)).collect();
        cell.batch_execute(&format!("TRUNCATE {} RESTART IDENTITY", all.join(", ")))
            .await?;
        for table in &order {
            let list = columns[table].join(", ");
            if list.is_empty() {
                continue;
            }
            let name = quoted(schema, table);
            let rows = scratch
                .copy_out(&format!("COPY {name}({list}) TO STDOUT (FORMAT binary)"))
                .await
                .map_err(Refusal::Scratch)?;
            let sink = cell
                .copy_in::<_, Bytes>(&format!("COPY {name}({list}) FROM STDIN (FORMAT binary)"))
                .await?;
            pin_mut!(rows, sink);
            while let Some(chunk) = rows.next().await {
                sink.send(chunk.map_err(Refusal::Scratch)?).await?;
            }
            sink.finish().await?;
        }
        let sequences = scratch
            .query(
                "SELECT sequencename::text, last_value FROM pg_sequences
                  WHERE schemaname=$1 AND last_value IS NOT NULL",
                &[&schema],
            )
            .await
            .map_err(Refusal::Scratch)?;
        let ours: BTreeSet<String> = cell
            .query(
                "SELECT sequencename::text FROM pg_sequences WHERE schemaname=$1",
                &[&schema],
            )
            .await?
            .iter()
            .map(|row| row.try_get(0))
            .collect::<Result<_, _>>()?;
        for row in sequences {
            let sequence: String = row.try_get(0).map_err(Refusal::Scratch)?;
            let last: i64 = row.try_get(1).map_err(Refusal::Scratch)?;
            if !ours.contains(&sequence) {
                return Err(AdminError::Source(format!(
                    "the source has a sequence {sequence} in {schema} that the cell does not"
                ))
                .into());
            }
            cell.execute(
                "SELECT setval($1::text::regclass, $2, true)",
                &[&quoted(schema, &sequence), &last],
            )
            .await?;
        }
        Ok(())
    }
}

#[async_trait]
impl DeploymentAdministration for PostgresAdministration {
    async fn schema_report(&self) -> Result<Vec<SchemaVersion>, AdminError> {
        let mut client = self.pool.get().await.map_err(unavailable)?;
        let transaction = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(unavailable)?;
        self.owner(&transaction).await.map_err(unavailable)?;
        let mut versions = Vec::new();
        for layout in &self.layouts {
            let found = found(&transaction, layout).await.map_err(unavailable)?;
            versions.extend(report(layout, found.as_ref()));
        }
        Ok(versions)
    }

    async fn recreate(&self, confirm: &DeploymentId) -> Result<Recreated, AdminError> {
        if *confirm != self.deployment {
            return Err(AdminError::NotThisDeployment);
        }
        let mut client = self.pool.get().await.map_err(unavailable)?;
        let transaction = client.transaction().await.map_err(unavailable)?;
        self.begin(&transaction).await.map_err(unavailable)?;
        let owner = self.owner(&transaction).await.map_err(unavailable)?;
        let owner = owner.as_deref();
        let mut floor = 0;
        let mut before = None;
        if has_table(&transaction, &self.home, lease::LEASE_TABLE)
            .await
            .map_err(unavailable)?
        {
            if let Some(standing) = lease::standing(&transaction, &self.home)
                .await
                .map_err(unavailable)?
            {
                if standing.held {
                    return Err(AdminError::Held {
                        until_lease_expiry: true,
                    });
                }
                floor = standing.epoch;
                before = u64::try_from(standing.epoch)
                    .ok()
                    .and_then(|epoch| nessa_deployment::Epoch::new(epoch).ok())
                    .map(|epoch| {
                        Ok::<_, AdminError>(LeaseTerm {
                            store: StoreIncarnation::parse(&standing.store).map_err(corrupt)?,
                            epoch,
                        })
                    })
                    .transpose()?;
            }
        }
        let mut standing = Vec::new();
        for layout in &self.layouts {
            let found = found(&transaction, layout).await.map_err(unavailable)?;
            if let Some(found) = &found {
                Self::gate(&transaction, &[(layout, found)])
                    .await
                    .map_err(unavailable)?;
                for fence in layout.fences.iter().filter(|fence| fence.within(found)) {
                    let (table, column) = layout.fence(fence);
                    let stored = Fence::stored(&transaction, &table, &column)
                        .await
                        .map_err(unavailable)?;
                    floor = floor.max(stored.unwrap_or(0));
                }
            }
            standing.push(found);
        }
        let seed = floor.checked_add(1);
        let next = seed
            .and_then(|next| u64::try_from(next).ok())
            .and_then(|next| nessa_deployment::Epoch::new(next).ok())
            .ok_or_else(|| corrupt("the deployment's epoch cannot go further"))?;
        for layout in &self.layouts {
            if layout.stamp.is_some() {
                Self::make_schema(&transaction, owner, &layout.schema)
                    .await
                    .map_err(unavailable)?;
                records::recreate_at(&transaction, &layout.schema, next)
                    .await
                    .map_err(unavailable)?;
                continue;
            }
            transaction
                .batch_execute(&format!(
                    "DROP SCHEMA IF EXISTS {} CASCADE",
                    name(&layout.schema)
                ))
                .await
                .map_err(unavailable)?;
        }
        for layout in &self.layouts {
            if !layout.components.is_empty() {
                Self::make_schema(&transaction, owner, &layout.schema)
                    .await
                    .map_err(unavailable)?;
            }
            for component in &layout.components {
                ensure_in(&transaction, &layout.schema, *component, &[], false)
                    .await
                    .map_err(unavailable)?;
            }
            if layout.components.is_empty() {
                continue;
            }
            for fence in &layout.fences {
                let (table, column) = layout.fence(fence);
                Fence::at(&table, &column)
                    .raise(&transaction, next)
                    .await
                    .map_err(unavailable)?;
            }
        }
        let store = lease::begin_at(&transaction, &self.home, seed.unwrap_or(i64::MAX))
            .await
            .map_err(unavailable)?;
        let term = LeaseTerm {
            store: StoreIncarnation::parse(&store).map_err(corrupt)?,
            epoch: next,
        };
        transaction.commit().await.map_err(unavailable)?;
        Ok(Recreated {
            before,
            after: term,
        })
    }

    async fn restorable(
        &self,
        grant: &LeaseGrant,
        source: &RestoreSource,
    ) -> Result<(), AdminError> {
        self.with_source(grant, source, false).await.map(|_| ())
    }

    async fn adopt_restore(
        &self,
        grant: &LeaseGrant,
        source: &RestoreSource,
    ) -> Result<LeaseTerm, AdminError> {
        self.with_source(grant, source, true).await
    }
}

impl PostgresAdministration {
    async fn with_source(
        &self,
        grant: &LeaseGrant,
        source: &RestoreSource,
        writing: bool,
    ) -> Result<LeaseTerm, AdminError> {
        let mut cell = self.pool.get().await.map_err(unavailable)?;
        let cell = cell.transaction().await.map_err(unavailable)?;
        self.owner(&cell).await.map_err(unavailable)?;
        if let Some(term) = self.adopted(&cell, grant).await? {
            return Ok(term);
        }
        let refused = |error: PostgresError| AdminError::Source(error.to_string());
        let scratch = Pool::single(&source.database_url).map_err(refused)?;
        let mut scratch = scratch.get().await.map_err(refused)?;
        let scratch = scratch
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|error| AdminError::Source(error.to_string()))?;
        self.owner(&scratch)
            .await
            .map_err(|error| AdminError::Source(detail(&error)))?;
        scratch
            .batch_execute(SCRATCH_NAMES)
            .await
            .map_err(|error| AdminError::Source(error.to_string()))?;
        if !writing {
            self.fit(&cell, &scratch, grant, false).await?;
            return Ok(grant.term());
        }
        let term = self.copy(&cell, &scratch, grant).await?;
        cell.commit().await.map_err(unavailable)?;
        Ok(term)
    }
}

#[cfg(test)]
mod tests {
    use super::load_order;

    fn set(names: &[&str]) -> std::collections::BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn edge(child: &str, parent: &str) -> (String, String) {
        (child.to_owned(), parent.to_owned())
    }

    #[test]
    fn parents_load_before_their_children_and_a_cycle_is_refused() {
        let tables = set(&["a", "b", "c"]);
        assert_eq!(
            load_order(&tables, &[edge("a", "b"), edge("b", "c"), edge("c", "c")]),
            Some(vec!["c".to_owned(), "b".to_owned(), "a".to_owned()])
        );
        assert_eq!(load_order(&tables, &[edge("a", "b"), edge("b", "a")]), None);
        assert_eq!(
            load_order(&tables, &[]),
            Some(vec!["a".to_owned(), "b".to_owned(), "c".to_owned()])
        );
    }
}
