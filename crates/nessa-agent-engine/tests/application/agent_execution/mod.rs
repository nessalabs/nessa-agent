//! Application sessions, execution projections, and attributed permission decisions.
//!
//! ```text
//! application tests -> substituted backends -> application contracts
//! ```
//! Arrows show which test layer exercises each feature.

mod agents;
mod executions;
mod fates;
mod handles;
mod hooks;
mod permissions;
mod providers;
mod scheduling;
mod subagents;
mod support;
