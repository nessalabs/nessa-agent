#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod program;
mod search;

pub use program::answers_once;
pub use search::{files, text, MOST_NAMES};
