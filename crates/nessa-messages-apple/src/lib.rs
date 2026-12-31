#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod body;
mod contacts;
mod messages;
mod picture;
mod sending;

pub use messages::OnThisMac;
pub use sending::{finished, ThroughMessages, OSASCRIPT, WAITS_FOR_A_YES, WAITS_FOR_MESSAGES};
