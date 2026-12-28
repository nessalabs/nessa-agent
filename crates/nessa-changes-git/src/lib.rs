#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod project_folder;
mod reader;

pub use reader::GitRepositoryReader;
