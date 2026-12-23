//! What an agent needs from outside, as traits, and the records and errors that
//! cross them.
//!
//! ```text
//! nessa-agent-engine -- calls --> traits here <-- implement -- nessa-acp,
//!                                                 nessa-session-store, ...
//! ```
//! Values keep their own rules beside them. Running an agent is the engine's:
//! nothing here queues a turn, starts a provider or saves a session.
//!
//! The catalog of models is here too, since adapters and the engine both read
//! it. It maps input DTOs to domain objects and projects results back; the
//! domain constructors own the metadata rules:
//!
//! ```text
//! infrastructure --> input DTOs --> mapping --> domain Catalog
//!                                                |
//! caller <-- output DTOs <-- list / select <------+
//! ```
//!
//! `runner` holds what states that the engine did something. nessa-sdk leaves it
//! out, so a host cannot reach it.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#[cfg(test)]
extern crate self as nessa_agent_ports;

pub mod agent_execution;
#[doc(hidden)]
pub mod bounded_json;
pub mod clock;
pub mod dto;
mod mapping;
pub mod model_catalog;
pub mod model_metadata_json;
pub mod runner;
