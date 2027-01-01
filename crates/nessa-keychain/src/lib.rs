#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod keychain;
pub use keychain::KeychainSecret;

#[cfg(any(target_os = "macos", test))]
pub mod quiet;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::{
    delete as delete_macos, read as read_macos, write as write_macos, SecretReadFailure,
};

#[cfg(target_os = "linux")]
mod linux;
