//! Adapters of the enterprise ports: the in-memory authority (an
//! enterprise store and feed in one lock, used by tests and by the embedded
//! enterprise of one until E1 adds SQLite and Postgres), the Cedar policy for
//! who may make each enterprise change, and the wire codec of
//! `protocol/enterprise/v1.json`.

pub mod cedar;
pub mod memory;
mod strict_json;
pub mod wire;
