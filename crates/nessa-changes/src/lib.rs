#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod application;
pub mod domain;
pub mod infrastructure;

#[cfg(test)]
#[path = "../tests/plain_guides.rs"]
mod plain_guides;
