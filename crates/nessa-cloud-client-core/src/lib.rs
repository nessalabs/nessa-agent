#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod call;
mod service_time;

pub use call::{Applied, Call, End, Heard, Next, Patience, LONGEST_WAIT_MS, SHORTEST_WAIT_MS};
pub use service_time::ServiceTime;

#[cfg(kani)]
mod call_proofs;
#[cfg(kani)]
mod service_time_proofs;
