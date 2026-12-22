#![doc = include_str!("../README.md")]
pub mod protection;
pub mod recovery_code;
pub mod tries;

#[cfg(kani)]
mod protection_proofs;
#[cfg(kani)]
mod recovery_code_proofs;
#[cfg(kani)]
mod tries_proofs;
