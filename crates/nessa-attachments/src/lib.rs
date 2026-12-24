// The one clock rule nessa-server holds (clippy.toml), kept here since this
// code moved out of it.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod application;
pub mod domain;
pub mod entrypoint;
pub mod infrastructure;

#[cfg(test)]
#[path = "../tests/agreement.rs"]
mod agreement_tests;

/// Fixtures for attachment tests, here and in nessa-server's.
#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/support.rs"]
pub mod test_support;
