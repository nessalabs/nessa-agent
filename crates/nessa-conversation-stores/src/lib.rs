#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use nessa_conversation::{application, domain, for_stores, limit_log, settings, timer};

#[path = "shared.rs"]
mod shared;
pub use shared::*;

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../tests/conversation/told_facts.rs"]
mod told_facts;
