//! The hub's machine (`machines.getOverview`): what this gateway runs on and how
//! busy it is.
//!
//! ```text
//! machines.getOverview ──▶ Devices::list ──▶ MachineProbe (this machine, read off the runtime)
//! ```
//!
//! Every gateway runs only its own agents (ADR 1417), so the hub is the one
//! machine listed; other machines are gateways of their own.
pub mod application;
pub mod infrastructure;
