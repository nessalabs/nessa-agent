#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

#[cfg(unix)]
pub mod application;
#[cfg(unix)]
pub mod domain;
#[cfg(unix)]
pub mod infrastructure;
mod lent_key;
#[cfg(unix)]
pub mod presentation;

pub use lent_key::LentKey;
