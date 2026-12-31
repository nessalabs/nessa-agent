#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod decide;

#[cfg(kani)]
mod decide_proofs;

pub use decide::{decide, Ask, Before, Full, Outcome, Reminder, MAX_REMINDERS};
