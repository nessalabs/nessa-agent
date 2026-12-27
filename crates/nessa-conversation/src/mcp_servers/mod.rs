pub mod application;
pub mod domain;
pub mod infrastructure;

#[cfg(all(test, unix))]
#[path = "../../tests/mcp_servers/mod.rs"]
mod tests;
