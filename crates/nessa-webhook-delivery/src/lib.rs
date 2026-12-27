//! Outbound webhook delivery: admission against current credential and share
//! facts, the canonical record source, and the serial runtime that drives them.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod webhooks;
