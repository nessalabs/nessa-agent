//! A local passphrase vault, independent of any provider or desktop framework.
//! `application` owns session lifetime and entry access through injected ports;
//! `infrastructure` seals private files with Argon2id and authenticated encryption.
//! No operation returns the vault key or exposes stored entries over a wire API.
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod application;
pub mod domain;
pub mod infrastructure;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
/// Published bounds shared by native code and UI from one checked-in contract.
pub mod contract {
    include!(concat!(env!("OUT_DIR"), "/vault_contract.rs"));
    /// What wrong passwords cost.
    pub const fn waits() -> nessa_vault_core::tries::Waits {
        nessa_vault_core::tries::Waits {
            free: FAILED_ATTEMPTS as u32,
            first_wait: COOLDOWN_SECONDS as u32,
            longest_wait: MAXIMUM_COOLDOWN_SECONDS as u32,
        }
    }
}
