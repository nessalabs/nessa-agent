use super::*;

pub mod support;
pub use support::*;

#[path = "../app_chats.rs"]
mod app_chats;
#[path = "../companion_calls.rs"]
mod companion_calls;
#[path = "../who_does_what.rs"]
mod who_does_what;

#[cfg(unix)]
mod app_artifacts;
mod app_projects;
mod app_work;
mod coordinator_and_style;
mod defaults_and_moves;
mod home_and_sharing;
mod lifecycle;
#[cfg(unix)]
mod linked_folders;
mod own_branches;
mod saved_starts;
