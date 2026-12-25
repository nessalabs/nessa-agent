#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![cfg(unix)]

pub mod application;
pub mod domain;
pub mod infrastructure;
mod lent_key;
