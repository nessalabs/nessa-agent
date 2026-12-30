//! Typed JSON representations stay at the storage boundary. Semantic facts
//! replay through these mappings and shared application/domain validation.
//!
//! ```text
//! framed fact -> bounded decode preflight -> typed changes -> validated SessionSnapshot
//! ```
//! The arrows mean allocation admission, decoding and explicit inward mapping,
//! never provider replay. `decode` bounds token scratch, decoded fields, collection
//! structure and error trees before an owned fact exists. Its 160 MiB allowance
//! applies to each semantic batch. No previous history is re-encoded during a save.
//! Cancellation maps an undispatched local decision and caller separately from
//! scheduling edges and provider settlement reports. Initiation maps who started
//! a turn back through the domain's constructors. Agent source maps that origin
//! for both initiation and copied handoff history.
mod agent_source;
mod cancellation;
pub mod checkpoint;
mod context;
pub(crate) mod decode;
mod errors;
mod handoffs;
mod initiation;
mod leases;
mod notes;
mod permissions;
mod plans;
mod posts;
mod queue_order;
mod records;
mod scheduling;
mod semantic;
mod settlement;
mod steps;
mod tools;
mod turn_outcomes;
mod views;
pub(crate) use nessa_agent_ports::agent_execution::sessions::validation::validate;
pub use semantic::{decode_batch as decode_semantic_batch, encode_batch as encode_semantic_batch};
pub(crate) use semantic::{read_batch, BatchRead, ReadChange};
