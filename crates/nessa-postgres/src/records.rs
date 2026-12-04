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
