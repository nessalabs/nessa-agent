#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

mod blocking;
mod error;
mod fence;
mod lease;
mod pool;
mod records;
mod registry;
mod schema;

pub use blocking::BlockingDatabase;
pub use error::PostgresError;
pub use fence::{Fence, Standing};
pub use lease::PostgresLease;
pub use pool::{Pool, PoolOptions, PooledClient};
pub use records::record_store;
pub use registry::PostgresRegistry;
pub use schema::{ensure_schema, store_schema, DeploymentSchemas, SchemaComponent};
