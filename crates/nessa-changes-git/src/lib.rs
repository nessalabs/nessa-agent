#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod reader;

pub use reader::GitRepositoryReader;
