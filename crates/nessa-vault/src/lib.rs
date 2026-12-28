#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod application;
pub mod domain;
pub mod infrastructure;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod contract {
    include!(concat!(env!("OUT_DIR"), "/vault_contract.rs"));
    pub const fn waits() -> nessa_vault_core::tries::Waits {
        nessa_vault_core::tries::Waits {
            free: FAILED_ATTEMPTS as u32,
            first_wait: COOLDOWN_SECONDS as u32,
            longest_wait: MAXIMUM_COOLDOWN_SECONDS as u32,
        }
    }
}
