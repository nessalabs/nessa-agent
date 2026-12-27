//! Host startup, environment loading, CLI, cell supervision, and service
//! installation for the Nessa gateway.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod cell;
pub mod cli;
pub mod core;
pub mod env;
pub mod host_install;
