#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod program;
mod search;

pub use program::answers_once;
pub use search::{files, is_among_nessas_own, text, MOST_NAMES};
