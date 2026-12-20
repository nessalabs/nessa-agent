#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod dial;
pub mod pairing;
pub mod webhooks;

#[cfg(kani)]
mod dial_proofs;
#[cfg(kani)]
mod pairing_proofs;
#[cfg(kani)]
mod webhooks_proofs;
