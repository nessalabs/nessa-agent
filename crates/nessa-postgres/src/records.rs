use crate::{DeploymentSchemas, Pool};
use std::sync::Arc;

/// Options for the deployment's shared record store, an event-stream Postgres
/// store in the deployment's records schema. The caller sets the fence to its
/// leader epoch before opening it.
pub fn record_store(
    pool: &Pool,
    schemas: &DeploymentSchemas,
) -> event_stream::infrastructure::PostgresOptions {
    event_stream::infrastructure::PostgresOptions::new(
        Arc::new(pool.clone()),
        schemas.records.clone(),
    )
}
