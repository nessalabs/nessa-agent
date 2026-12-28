#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod application;
pub mod domain;
pub mod infrastructure;
#[cfg(feature = "stand-in")]
pub mod stand_ins;
