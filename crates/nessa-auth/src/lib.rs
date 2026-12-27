//! Identity and access library. No network server, provider SDK, or global state.
//! Domain invariants are independent of serialized application DTOs.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![forbid(unsafe_code)]

pub mod application;
pub mod domain;
pub mod for_stores;

pub mod adapters;
