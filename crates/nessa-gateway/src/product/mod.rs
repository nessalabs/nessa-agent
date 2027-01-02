mod acting;
mod admission;
mod app_session;
mod app_tabs;
mod areas;
mod artifact_access;
pub mod catalogue_read;
mod event_sequence;
pub(crate) mod operational_limits;
mod owner_phone;
pub mod passive_read;
mod read_access;
pub mod record_read;
mod refusals;
pub(crate) mod request_runs;
mod run_ends;
pub mod schema;
mod send_access;
mod session_journal;
mod session_refresh;
pub mod shared_chat;
pub mod shown_agents;
mod socket;
mod state;
pub mod turn_timing;
pub mod visitor;
pub mod wire;

pub(crate) use app_session::MOST_CALLS_WAITING;
pub use artifact_access::ArtifactAccess;
pub use chat_access::ChatAccess;
pub use chat_views::NotRead;
pub use conversation::wire_summary;
pub(crate) use following::{MOST_ANSWERS_WAITING, MOST_EVENT_READERS};
pub use guest::follow_guests;
pub use guest_bridge_route::{bridge_path, serve_bridge};
pub use issue_access::{BoardAccess, IssueAccess, IssueBoard, LeadRefused};
pub use operational_limits::ConfiguredLimits;
pub use operational_limits::{InvalidOperationalLimits, OperationalLimits};
pub use org_link::ServiceLinks;
pub use socket::handle_socket;
pub use socket::{admission_code, admit_grant, admit_now, RECORD_LANE, RECORD_SLOT, REFUSAL_LANE};
pub use state::{
    GuestRoutes, InvalidSessionSettings, ProductDependencies, ProductRouteState, SessionSettings,
};
pub use tracker_access::{SelectedTracker, TrackerAccess};

#[cfg(test)]
#[path = "../../tests/product/budgets.rs"]
mod budgets;
mod call_access;
mod chat_access;
mod chat_views;
mod conversation;
#[cfg(test)]
#[path = "../../tests/product/groups.rs"]
mod groups;
mod guest;
mod guest_bridge_route;
mod hook_chats;
mod issue_access;
mod issue_slots;
#[cfg(test)]
#[path = "../../tests/product/model_accounts.rs"]
mod model_accounts;
#[cfg(test)]
#[path = "../../tests/product/owners.rs"]
mod owners;
#[cfg(test)]
#[path = "../../tests/product/people.rs"]
mod people;
#[cfg(test)]
#[path = "../../tests/product/usage.rs"]
mod usage;
pub use hook_chats::{ChatClosed, ChatsForHooks};
mod mcp_apps;
pub mod method_list;
#[cfg(test)]
#[path = "../../tests/product/method_list.rs"]
mod method_list_tests;
mod native;
mod org_link;
mod pairing;
mod pairing_waiting;
mod provider_board;
mod provider_connection;
mod provider_probe;
mod provider_slots;
mod second_right;
mod tracker_access;

pub use native::{DeviceCredentials, NativeSessions};

#[cfg(any(test, feature = "test-support"))]
pub use socket::{surface_dispatch_fixture, HostProductFixture};

mod artifacts;
mod file_access;
pub use file_access::FileAccess;
mod follow_access;
pub mod lent_tools;
mod library_door;
pub use library_door::WhoseLibrary;
mod following;

#[cfg(test)]
mod owner_surface_tests;
