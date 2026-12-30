#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod error_names;
pub mod events;
pub mod limits;
pub mod methods;
mod names;
pub mod shapes;

pub const THREAD_MACHINE: &str = "NESSA_THREAD_MACHINE";
