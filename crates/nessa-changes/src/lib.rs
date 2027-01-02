#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod application;
pub mod domain;

#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/plain_guides.rs"]
pub mod plain_guides;

#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/plain_turns.rs"]
pub mod plain_turns;
