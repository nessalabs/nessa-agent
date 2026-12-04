//! Ports a gateway holds its organization's deployment through (ADR 1705).
//!
//! One process per deployment leads at a time. It holds the
//! [`DeploymentLease`] at an [`Epoch`](crate::Epoch), opens every store with
//! that epoch (each store raises its own fence before it can be read), and
//! runs its background work through a [`Scheduler`] that ends with the term.

mod leadership;
mod lease;
mod scheduler;

#[cfg(feature = "contract-tests")]
pub mod contract_tests;

pub use leadership::{Leadership, LeadershipEnd, Term};
pub use lease::{DeploymentLease, Held, LeaseError, LeaseGrant};
pub use scheduler::{Job, Scheduler};
