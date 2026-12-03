#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod domain;
#[cfg(unix)]
pub mod infrastructure;
