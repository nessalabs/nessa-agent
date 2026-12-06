use crate::{
    lease::{self, LEASE, ROUTE},
    registry::REGISTRY,
    schema::{ensure_in, valid_identifier},
    DeploymentSchemas, Fence, Pool, PostgresError, SchemaComponent,
};
use async_trait::async_trait;
use bytes::Bytes;
use futures_util::{pin_mut, SinkExt, StreamExt};
use nessa_deployment::application::{
    AdminError, DeploymentAdministration, LeaseGrant, RestoreSource, SchemaVersion,
};
use nessa_deployment::{DeploymentId, LeaseTerm, StoreIncarnation};
use std::collections::{BTreeMap, BTreeSet};
use tokio_postgres::{GenericClient, IsolationLevel, Transaction};

const VERSIONS: &str = "nessa_schema_versions";
const LEASE_TABLE: &str = "deployment_lease";
const ROUTE_TABLE: &str = "leader_route";
const LIVENESS: [&str; 3] = [LEASE_TABLE, "deployment_replicas", ROUTE_TABLE];
const RECORDS: &str = "event_stream";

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
            fences: vec![FenceCell {
                table: "registry_fence",
                column: "epoch",
            }],
            liveness: &LIVENESS,
            stamp: None,
        }
    }

    fn records(schemas: &DeploymentSchemas) -> Self {
        Self {
            schema: schemas.records.clone(),
            components: Vec::new(),
            fences: vec![FenceCell {
                table: "es_store",
                column: "fence",
            }],
            liveness: &[],
            stamp: Some(Stamp {
                component: RECORDS,
                table: "es_store",
                column: "format_version",
                expected: event_stream::infrastructure::POSTGRES_FORMAT_VERSION,
            }),
        }
    }

    pub fn schema(&self) -> &str {
        &self.schema
    }
}

pub struct PostgresAdministration {
    pool: Pool,
    deployment: DeploymentId,
    layouts: Vec<SchemaLayout>,
    lease: String,
    route: String,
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
            Refusal::Cell(error) => AdminError::Unavailable(error.to_string()),
            Refusal::Scratch(error) => AdminError::Source(error.to_string()),
        }
    }
}

fn unavailable(error: impl std::fmt::Display) -> AdminError {
    AdminError::Unavailable(error.to_string())
}

fn quoted(schema: &str, table: &str) -> String {
    format!("\"{schema}\".\"{table}\"")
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
        client
            .query(
                &format!(
                    "SELECT component, version FROM {} ORDER BY component",
                    quoted(schema, VERSIONS)
                ),
                &[],
            )
            .await?
            .iter()
            .map(|row| (row.get(0), row.get(1)))
            .collect()
    } else {
        Vec::new()
    };
    let stamp = match layout.stamp {
        Some(stamp) if has_table(client, schema, stamp.table).await? => client
            .query_opt(
                &format!(
                    "SELECT \"{}\" FROM {}",
                    stamp.column,
                    quoted(schema, stamp.table)
                ),
                &[],
            )
            .await?
            .map(|row| row.get(0)),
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
        .map(|row| (row.get(0), row.get(1), row.get(2), row.get(3)))
        .collect();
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
            lease: quoted(&schemas.deployment, LEASE_TABLE),
            route: quoted(&schemas.deployment, ROUTE_TABLE),
            deployment,
            layouts,
        })
    }

    async fn lock_schemas(
        &self,
        transaction: &Transaction<'_>,
    ) -> Result<(), tokio_postgres::Error> {
        let names: BTreeSet<&str> = self.layouts.iter().map(SchemaLayout::schema).collect();
        for schema in names {
            transaction
                .execute(
                    "SELECT pg_advisory_xact_lock(hashtextextended($1, 0))",
                    &[&format!("nessa-schema:{schema}")],
                )
                .await?;
        }
        Ok(())
    }

    async fn adopted(
        &self,
        cell: &Transaction<'_>,
        grant: &LeaseGrant,
    ) -> Result<Option<LeaseTerm>, Refusal> {
        self.lock_schemas(cell).await?;
        let schemas = DeploymentSchemas::for_deployment(&self.deployment);
        if !has_table(cell, &schemas.deployment, LEASE_TABLE).await? {
            return Err(AdminError::Deposed.into());
        }
        let Some(store) = lease::live_store(cell, &self.lease, grant).await? else {
            return Err(AdminError::Deposed.into());
        };
        let store = StoreIncarnation::parse(&store).map_err(unavailable)?;
        Ok((store != grant.store).then_some(LeaseTerm {
            store,
            epoch: grant.epoch,
        }))
    }

    async fn copy(
        &self,
        cell: &Transaction<'_>,
        scratch: &Transaction<'_>,
        grant: &LeaseGrant,
    ) -> Result<LeaseTerm, Refusal> {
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

        for (layout, found) in &copied {
            self.replace(cell, scratch, layout, found).await?;
        }
        for (layout, _) in &copied {
            for fence in &layout.fences {
                let column = format!("\"{}\"", fence.column);
                Fence::at(&quoted(&layout.schema, fence.table), &column)
                    .raise(cell, grant.epoch)
                    .await
                    .map_err(unavailable)?;
            }
        }
        let store = lease::restore_term(cell, &self.lease, &self.route).await?;
        Ok(LeaseTerm {
            store: StoreIncarnation::parse(&store).map_err(unavailable)?,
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
                list.push(format!("\"{column}\""));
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
                let home: String = row.get(2);
                (home == schema).then(|| (row.get(0), row.get(1)))
            })
            .collect::<Option<_>>()
            .ok_or_else(|| {
                unavailable(format!("{schema} has a foreign key into another schema"))
            })?;
        let order = load_order(&tables, &edges)
            .ok_or_else(|| unavailable(format!("{schema} has foreign keys in a cycle")))?;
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
        for row in sequences {
            let sequence: String = row.get(0);
            let last: i64 = row.get(1);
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
        let mut versions = Vec::new();
        for layout in &self.layouts {
            let found = found(&transaction, layout).await.map_err(unavailable)?;
            versions.extend(report(layout, found.as_ref()));
        }
        Ok(versions)
    }

    async fn recreate(&self, confirm: &DeploymentId) -> Result<(), AdminError> {
        if *confirm != self.deployment {
            return Err(AdminError::NotThisDeployment);
        }
        let mut client = self.pool.get().await.map_err(unavailable)?;
        let transaction = client.transaction().await.map_err(unavailable)?;
        self.lock_schemas(&transaction).await.map_err(unavailable)?;
        let schemas = DeploymentSchemas::for_deployment(&self.deployment);
        if has_table(&transaction, &schemas.deployment, LEASE_TABLE)
            .await
            .map_err(unavailable)?
        {
            let held = lease::held(&transaction, &self.lease)
                .await
                .map_err(unavailable)?;
            if held {
                return Err(AdminError::Held {
                    until_lease_expiry: true,
                });
            }
        }
        for layout in &self.layouts {
            transaction
                .batch_execute(&format!(
                    "DROP SCHEMA IF EXISTS \"{}\" CASCADE",
                    layout.schema
                ))
                .await
                .map_err(unavailable)?;
        }
        for layout in &self.layouts {
            for component in &layout.components {
                ensure_in(&transaction, &layout.schema, *component)
                    .await
                    .map_err(unavailable)?;
            }
        }
        transaction.commit().await.map_err(unavailable)
    }

    async fn adopt_restore(
        &self,
        grant: &LeaseGrant,
        source: &RestoreSource,
    ) -> Result<LeaseTerm, AdminError> {
        let mut cell = self.pool.get().await.map_err(unavailable)?;
        let cell = cell.transaction().await.map_err(unavailable)?;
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
