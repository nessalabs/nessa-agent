mod apps;
mod built_in;
mod config_store;
mod grants;
mod http_client;
mod inspector;
mod live_set;
mod relay;
mod relay_command;
mod resource_tickets;
mod settings_audit;
mod stored_servers;
mod team_relay;
mod tool_uis;

#[cfg(all(any(test, feature = "test-support"), unix))]
pub use relay::{opening_refused, said};
#[cfg(any(test, feature = "test-support"))]
#[path = "../../../tests/mcp_servers/settings_support.rs"]
pub mod settings_test_support;
#[cfg(any(test, feature = "test-support"))]
#[path = "../../../tests/mcp_servers/ticket_support.rs"]
pub mod ticket_test_support;

pub use apps::SessionApps;
pub use built_in::{MAX_BUILT_IN_CALLS, MAX_BUILT_IN_LINE_BYTES};
#[cfg(unix)]
pub use config_store::OsConfigFiles;
pub use config_store::{
    ConfigCheck, ConfigFiles, ConfigJson, ConfigJsonStore, ConfigParse, Published, LOCK_WAIT,
};
pub use grants::{ConversationGrants, OsTokens, TokenSource};
pub use http_client::ReqwestExchange;
pub use inspector::McpServerInspector;
pub use live_set::{sdk_server, LaunchSettings, LiveMcpServers};
#[cfg(unix)]
pub use relay::{bind, BoundRelay};
pub use relay::{
    built_in_digest, launch_digest, read_line, team_digest, write_line, Answer, Hello, Refusal,
    Relay, StandInOrigin, TeamSlot, ANSWER_TIMEOUT, HELLO_TIMEOUT, MAX_HELLO_BYTES,
};
#[cfg(unix)]
pub use relay_command::run;
pub use relay_command::{relay, RelayFailure};
pub use resource_tickets::{
    audit_ticket_ends, Redemption, ResourceTicketStore, TicketEvent, TicketEvents,
};
pub use settings_audit::DurableMcpServerAudit;
pub use stored_servers::stored_servers;
pub use team_relay::TeamRelay;
pub use tool_uis::ListedToolUis;
