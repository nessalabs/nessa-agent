#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

mod client;
#[cfg(feature = "fake")]
pub mod fake;

pub use client::{Kms, KmsConfig, KmsKeyWrap, DEFAULT_CALL_TIMEOUT};
