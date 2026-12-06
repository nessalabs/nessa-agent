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

pub(crate) async fn recreate_at(
    transaction: &tokio_postgres::Transaction<'_>,
    schema: &str,
    epoch: nessa_deployment::Epoch,
) -> Result<(), crate::PostgresError> {
    event_stream::infrastructure::PostgresStore::recreate_in(
        transaction,
        schema,
        event_stream::FenceEpoch(epoch.get()),
    )
    .await
    .map_err(|error| crate::PostgresError::Invalid(format!("record store {schema}: {error}")))
}
