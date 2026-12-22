#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod carry;
pub mod readers;
pub mod switch;
pub mod waits;

#[cfg(kani)]
mod carry_proofs;
#[cfg(kani)]
mod switch_proofs;
#[cfg(kani)]
mod waits_proofs;
