mod apps;
mod built_in;
mod config_store;
mod grants;
mod inspector;
mod lent_tools_client;
mod live_set;
mod relay;
mod relay_command;
mod resource_tickets;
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
pub use config_store::{
    ConfigCheck, ConfigFiles, ConfigJson, ConfigJsonStore, ConfigParse, Published, LOCK_WAIT,
};
pub use grants::{
    ConversationGrants, OsTokens, TokenSource, LENT_TOOLS_PASS_VARIABLE, LENT_TOOLS_SOCKET_VARIABLE,
};
pub use inspector::McpServerInspector;
pub use lent_tools_client::ask_lent_tools;
pub use live_set::{sdk_server, LaunchSettings, LiveMcpServers};
pub use relay::{
    built_in_digest, launch_digest, read_line, team_digest, write_line, Answer, Hello, Refusal,
    Relay, StandInOrigin, TeamSlot, ANSWER_TIMEOUT, HELLO_TIMEOUT, MAX_HELLO_BYTES,
};
pub use relay_command::{relay, RelayFailure};
pub use resource_tickets::{
    audit_ticket_ends, ticket_event_channel, BoundedTicketEvents, ResourceTicketStore, TicketEvent,
    TicketEventReceiver, TicketEvents, TICKET_EVENT_CHANNEL_CAPACITY,
};
pub use stored_servers::stored_servers;
pub use team_relay::TeamRelay;
pub use tool_uis::ListedToolUis;
