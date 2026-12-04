#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]
//! Postgres adapters for one organization's deployment (ADR 1705).
//!
//! Each deployment keeps its tables in its own schemas: [`DeploymentSchemas`]
//! names them from the [`DeploymentId`](nessa_deployment::DeploymentId). The
//! core never sees a Postgres type; composition builds these adapters and
//! hands the core the ports.

mod error;
mod lease;
mod pool;
mod records;
mod schema;

pub use error::PostgresError;
pub use lease::PostgresLease;
pub use pool::{Pool, PoolOptions, PooledClient};
pub use records::record_store;
pub use schema::{ensure_schema, DeploymentSchemas, SchemaComponent};
