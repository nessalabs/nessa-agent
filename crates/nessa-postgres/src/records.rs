use crate::{DeploymentSchemas, Pool};
use std::sync::Arc;

pub fn record_store(
    pool: &Pool,
    schemas: &DeploymentSchemas,
) -> event_stream::infrastructure::PostgresOptions {
    event_stream::infrastructure::PostgresOptions::new(
        Arc::new(pool.clone()),
        schemas.records.clone(),
    )
}

pub(crate) const STORE_TABLE: &str = "es_store";
pub(crate) const VERSION_COLUMN: &str = "format_version";
pub(crate) const FENCE: crate::FenceCell = crate::FenceCell {
    table: STORE_TABLE,
    column: "fence",
};
pub(crate) const FORMAT: i32 = event_stream::infrastructure::POSTGRES_FORMAT_VERSION;

pub(crate) async fn empty_at(
    transaction: &tokio_postgres::Transaction<'_>,
    schema: &str,
    tables: &std::collections::BTreeSet<&str>,
    epoch: nessa_deployment::Epoch,
) -> Result<(), crate::PostgresError> {
    let name = |identifier: &str| format!("\"{}\"", identifier.replace('"', "\"\""));
    let rest: Vec<String> = tables
        .iter()
        .filter(|table| **table != STORE_TABLE)
        .map(|table| format!("{}.{}", name(schema), name(table)))
        .collect();
    if !rest.is_empty() {
        transaction
            .batch_execute(&format!("TRUNCATE {} RESTART IDENTITY", rest.join(", ")))
            .await?;
    }
    let store = format!("{}.{}", name(schema), name(STORE_TABLE));
    transaction
        .execute(&format!("UPDATE {store} SET revision = 0"), &[])
        .await?;
    crate::Fence::at(&store, &name(FENCE.column))
        .raise(transaction, epoch)
        .await
        .map(drop)
}
