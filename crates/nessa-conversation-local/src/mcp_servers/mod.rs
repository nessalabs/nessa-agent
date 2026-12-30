#[cfg(unix)]
mod config_files;
mod http;
pub mod infrastructure;
#[cfg(unix)]
pub mod lent_tools;
#[cfg(unix)]
pub mod relay_socket;
mod settings_audit;

#[cfg(unix)]
pub use config_files::OsConfigFiles;
pub use http::{NetworkScope, ReqwestExchange};
pub use settings_audit::DurableMcpServerAudit;

#[cfg(all(test, unix))]
#[path = "../../tests/mcp_servers/mod.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "../../tests/mcp_servers/settings.rs"]
mod settings_tests;
