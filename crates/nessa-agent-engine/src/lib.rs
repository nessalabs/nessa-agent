//! The application imports model metadata, answers list/select requests, projects
//! capability snapshots, and admits execution through injected agent ports.
//! It translates boundary DTOs into domain objects and projects results back to
//! DTOs. The domain constructors remain the owners of metadata rules.
//!
//! ```text
//! infrastructure --> input DTOs --> mapping --> domain Catalog
//!                                                |
//! caller <-- output DTOs <-- list / select <------+
//! ```
//! ```text
//! caller -> agent_execution::agents::Agent -> injected provider
//! backend -> agent_execution::executions -> domain session
//!                        |
//!                        +-> permissions evidence + tools review input
//! ```
//! Arrows show data flow and calls. Composition supplies the catalog to ModelCatalog;
//! this layer coordinates invocation, session snapshots, and provider calls.
//! Infrastructure owns storage and provider I/O.
//! Execution observations and controls use application-owned types.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#[cfg(test)]
extern crate self as nessa_agent_engine;

pub mod agent_execution;
#[doc(hidden)]
pub mod bounded_json;
pub mod clock;
pub mod dto;
mod mapping;
pub mod model_catalog;
pub mod model_metadata_json;

// The unit tests here need a store, and the store crate is built on this one,
// so its types are not this build's. Its memory adapter is compiled in with a
// stand-in for the codec it hashes each save with.
#[cfg(test)]
#[path = "../tests/support/in_memory_storage.rs"]
mod in_memory_storage;
