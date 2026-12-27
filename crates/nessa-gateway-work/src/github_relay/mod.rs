pub mod application;
pub mod domain;
pub mod infrastructure;

#[cfg(test)]
#[path = "../../tests/github_relay/inbox.rs"]
mod inbox_tests;
