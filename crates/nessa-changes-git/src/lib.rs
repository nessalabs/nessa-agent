#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod base;
mod branch;
mod look;
mod project_folder;
mod reader;
mod room;
mod turns;

pub use reader::GitRepositoryReader;
