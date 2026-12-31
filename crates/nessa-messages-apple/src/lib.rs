#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod body;
mod contacts;
mod messages;

pub use messages::OnThisMac;
