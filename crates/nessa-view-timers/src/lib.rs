#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod application;
pub mod domain;
#[cfg(feature = "test-support")]
pub mod test_support;
