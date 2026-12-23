#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod groups;

pub use groups::{GroupsArea, WhoReaches};
