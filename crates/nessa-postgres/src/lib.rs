#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod administration;
mod audit;
mod blocking;
mod error;
mod fence;
mod layout;
mod lease;
mod placement;
mod pool;
mod records;
mod registry;
mod roles;
mod schema;
mod tenancy;

pub use administration::PostgresAdministration;
pub use audit::{PostgresAudit, StoredEvent};
pub use blocking::BlockingDatabase;
pub use error::PostgresError;
pub use fence::Fence;
pub use layout::{FenceCell, SchemaLayout};
pub use lease::PostgresLease;
pub use placement::PostgresPlacement;
pub use pool::{LeaseConnections, Pool, PoolOptions, PooledClient};
pub use records::record_store;
pub use registry::PostgresRegistry;
pub use roles::DeploymentRole;
pub use schema::{
    ensure_fenced_schema, ensure_schema, valid_identifier, DeploymentSchemas, SchemaComponent,
    SchemaStep,
};
pub use tenancy::PostgresTenancy;
