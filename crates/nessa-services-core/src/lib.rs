#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod log;
mod run;
mod start;

#[cfg(kani)]
mod services_proofs;

pub use log::{cut, last_lines, plain};
pub use run::{Event, Run, State};
pub use start::{may_start, Asked, StartAnswer};
