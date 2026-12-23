#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod host_client;
pub mod terminal;
mod terminal_methods;

pub use terminal_methods::{NoPlace, StartsIn, TerminalPlaces, TerminalsArea};
