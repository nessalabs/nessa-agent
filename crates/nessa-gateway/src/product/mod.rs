//! Mandatory authenticated product WebSocket profile served at `/session`.
//!
//! `socket` owns authenticated receive admission and a separate bounded writer.
//! Its queue/deadline ordering tests live in `tests/product/socket/writer.rs`.
//! `record_read` and `catalogue_read` dispatch admitted reads; the page codecs,
//! the shared encoded byte ceiling, the generated DTOs and the handshake rules
//! are `nessa_protocol::product`, which a device client reads with too.
//! Conversation application and infrastructure own read authority and SDK
//! source work; this module does not infer that authority.
//!
//! ```text
//! request -> socket -> conversation application -> record source
//! response <- writer <- nessa_protocol passive_read writer <- record_read codec <- page
//! ```
//! Arrows show calls and returned data, not shared ownership of the source.
//!
//! `native` serves the same session over a protected native connection
//! (`device_pairing`'s `openProduct`): only the credential verifier differs,
//! through `socket::SessionProof`.
//!
//! `mcp_servers` translates `mcpServers.list`, `.save`, `.remove` and
//! `.inspect` into `mcp_servers::application::McpServerSettings` (#391).
//!
//! `turn_timing` notes, on this machine only, how long a send waited for the
//! first reply text. `nessa doctor` reads that file; nothing is sent.
//!
//! `shared_chat` reads a peer cache into `conversation.list` and
//! `conversation.read` for the owner's own surface. The cache stays its own
//! database. A write on that chat is refused here; the grantor is not called.

mod acting;
mod admission;
pub(crate) mod agents_describe;
pub mod agents_listing;
mod app_artifacts;
mod app_conversations;
mod app_records;
mod app_references;
mod app_session;
mod app_tabs;
mod areas;
mod artifact_comments;
mod artifact_library;
mod artifact_opened;
mod attachment;
pub mod catalogue_read;
mod event_sequence;
mod operational_limits;
mod owner_phone;
pub mod passive_read;
mod phone;
mod phone_endpoint;
mod read_access;
pub mod record_read;
mod refusals;
pub(crate) mod request_runs;
mod session_journal;
mod session_refresh;
pub mod shared_chat;
mod socket;
mod state;
mod subscription;
pub mod turn_timing;
pub mod visitor;
mod webhook_reset;
pub mod wire;
mod workspace;

pub use chat_access::ChatAccess;
pub(crate) use following::MOST_ANSWERS_WAITING;
pub use guest::follow_guests;
pub use guest_bridge_route::{bridge_path, serve_bridge};
pub use operational_limits::ConfiguredLimits;
pub use operational_limits::{InvalidOperationalLimits, OperationalLimits};
pub use org_link::ServiceLinks;
pub use shares::restore_enterprise_offers;
pub use socket::handle_socket;
pub use socket::{RECORD_LANE, RECORD_SLOT, REFUSAL_LANE};
pub use state::{
    catalog_status, GuestRoutes, InvalidSessionSettings, ProductDependencies, ProductRouteState,
    SessionSettings,
};

mod agent37;
mod boat;
mod budgets;
mod changes;
mod channel;
mod chat_access;
mod cloud;
mod cloud_account;
mod cloud_aws;
mod cloud_boxes;
mod compute;
mod conversation;
mod credential_shapes;
mod directory;
mod github;
mod github_feed;
#[cfg(test)]
#[path = "../../tests/product/groups.rs"]
mod groups;
mod id_page;
mod installed_apps;
#[cfg(test)]
#[path = "../../tests/product/owners.rs"]
mod owners;
#[cfg(test)]
#[path = "../../tests/product/people.rs"]
mod people;
pub use installed_apps::{catalogue_fits, listing_fits};
mod issue_github;
mod issue_source;
mod issues;
mod model_accounts;
pub use budgets::BudgetRoutes;
pub use model_accounts::ModelAccountRoutes;
mod provider_board;
mod provider_probe;
mod provider_slots;
mod remote;
mod team_profiles;
pub use issues::{
    entry_preview as issue_entry_preview, error_code as issue_error_code,
    wire_entry as issue_entry_wire, wire_issue as issue_wire,
};
pub use team_profiles::RegistryPresence;
mod guest;
mod guest_bridge_route;
mod mcp_apps;
pub mod mcp_servers;
pub(crate) mod method_list;
#[cfg(test)]
#[path = "../../tests/product/method_list.rs"]
mod method_list_tests;
mod native;
mod nessa_cloud;
mod nessa_cloud_hooks;
mod org_link;
mod pairing;
mod pairing_waiting;
mod peers;
pub mod preview;
mod second_right;
mod shares;
mod terminal;
mod voice;

pub use github::GithubRoutes;
pub use native::{DeviceCredentials, NativeSessions};

mod agent_accounts;
mod agent_runtime;

#[cfg(test)]
pub use conversation::dispatch as dispatch_conversation;

#[cfg(any(test, feature = "test-support"))]
pub use socket::HostProductFixture;

mod trusted_apps;
mod usage;
pub use usage::UsageRoutes;
mod account_key;
pub use account_key::AccountKeyRoutes;
mod artifacts;
mod cloud_params;
mod cloud_usage;
pub mod copied_chats;
mod copies;
mod docs;
mod library_door;
pub use library_door::WhoseLibrary;
mod following;
mod not_available;
mod page_builds;
pub use page_builds::{PageBuilderRoutes, PageViews};
mod page_people;
mod publish;
pub use publish::PublishedViews;
mod vault;
pub use vault::VaultRoutes;

#[cfg(test)]
mod owner_surface_tests;
