#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod gaps;
pub mod life;
pub mod route;
pub mod schedule;
pub mod workflow;

#[cfg(kani)]
mod life_proofs;
#[cfg(kani)]
mod route_proofs;
#[cfg(kani)]
mod schedule_proofs;
