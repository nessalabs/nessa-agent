//! Constructs trusted gateway dependencies once per server and the CLI client
//! adapter for online commands. Offline bootstrap is isolated in auth_command.
//! The standalone retained-sync example is composed in `nessa-client-core`.
//! Gateway tests consume its public entry point as a dev-dependency.
//!
//! ```text
//! Environment -> private runtime config -> auth + ConversationService
//!                                   -> receiver authority + owner repository
//!                                   -> fixed providers + OpenCode static profile
//!                                   -> current-agent resolver -> managed adapter + native store
//!                                   -> shared CLI/gateway native installer
//!                                   -> storage / audit
//!                                   -> attachments (one store, shared)
//!                                   -> fixed AgentWarmUp + current OpenCode lane
//!                                                      -> readiness port
//!                                   -> native pairing (only when configured):
//!                                      private key -> GatewayPairing -> listener
//! ProductRouteState -> authenticated HTTP/WebSocket router
//! ```
//! Arrows show construction and injection. Conversations share the service across
//! sockets; shutdown closes its Agents before the process exits. Provider,
//! attachment, installed-launch, and warm-up composition exists only on Unix,
//! where the conversation process stack can run. Configuration parsing and
//! desktop defaults remain portable; non-Unix composition refuses conversations.

mod account_key;
mod account_name;
mod areas;
pub mod backup;
mod backup_output;
mod backup_verification;
mod cloud_area;
mod cloud_copies;
pub mod conversation_receivers;
mod restore_command;
mod restore_planning;
mod root;
mod serving_restore;
mod sessions_area;
mod stress_restore;

pub use backup_verification::run_backup_verifier;
#[cfg(test)]
use leader::{lead_locally, ARTIFACTS};
pub use restore_command::run_backup_restore;
pub(crate) use restore_command::{preparation_for, startup_authority, GatewayDeferredOpen};
pub use restore_planning::run_restore_planner;
#[cfg(test)]
pub(crate) use serving_restore::{
    bind_installed_owner, bind_restored_owner, exclude_deleted_streams, install_serving_stores,
    install_serving_stores_audited, merge_published_session, Merged,
};

pub use root::CompositionRoot;

#[cfg(feature = "eval")]
mod eval_control;
#[cfg(feature = "eval")]
pub use eval_control::eval_control;

mod app_credentials;
mod auth_command;
#[cfg(unix)]
mod away;
mod away_keys;
mod aws;
#[cfg(unix)]
mod cloud_aws;
mod companion_views;
mod credential_registry;
#[cfg(unix)]
mod current_agent;
#[cfg(unix)]
mod github;
mod github_app;
mod github_issue_provider;
#[cfg(unix)]
mod github_live;
mod github_relay;
#[cfg(unix)]
mod github_tools;
#[cfg(unix)]
mod host_adapter;
mod host_command;
mod host_environment;
#[cfg(unix)]
mod host_registry;
mod host_service;
mod installed_apps;
#[cfg(unix)]
mod issue_briefs;
#[cfg(unix)]
mod issue_linked_work;
#[cfg(unix)]
mod issue_notes;
#[cfg(unix)]
mod issue_tools;
mod issues;
#[cfg(unix)]
mod keyed_profile;
mod leader;
mod lent_tools;
mod local_auth;
mod machine_tools;
mod model_offer_audit;
mod named_secrets;
#[cfg(unix)]
mod native_linking;
mod native_pairing;
mod nessa_cloud;
mod pages;
mod peer_discovery;
mod record_tools;
mod relay_command;
mod remote_gateways;
mod secret_tools;
#[cfg(unix)]
mod tunnel;
mod voice;

#[cfg(unix)]
mod cell;
mod compute;
mod deployment_command;
mod deployment_restore;
mod egress;
mod enterprise_command;
mod enterprise_link;
mod hosted;
mod identity;
#[cfg(unix)]
mod local_team;
mod machines_area;
mod operator_secret;
mod profiles;
mod runtime_config;
mod sandbox_audit;
mod sandbox_meter;
mod sandboxes;
mod simulators;
mod stores;
mod team_connectors;
mod team_models;
#[cfg(unix)]
mod team_relay;
// Which sinks telemetry sends to, from config.json; flushed at exit.
pub(crate) mod telemetry;

mod agent;
mod browser_sessions;
mod catalog;

// Where its consumers are: the provider's agent budgets and the conversation
// service's deletion budgets are both built only with Unix process supervision.
#[cfg(unix)]
mod agent_budgets;
mod artifacts;
#[cfg(unix)]
mod attachments;
mod auto_continue;
#[cfg(unix)]
mod live_docs;
#[cfg(unix)]
mod shared_docs;
mod shown_agents;

mod desktop;

#[cfg(unix)]
mod background_tools;
#[cfg(unix)]
mod mcp_servers;
#[cfg(unix)]
mod mcp_transport_authorization;
#[cfg(unix)]
mod thread_machine_tools;

mod previews;
mod provisioning;
mod references;

#[cfg(unix)]
mod warm_up;

#[cfg(test)]
#[path = "../../tests/backup/gateway_restore.rs"]
mod backup_gateway_restore_tests;
#[cfg(test)]
#[path = "../../tests/backup/restore.rs"]
mod backup_restore_tests;
mod cli;
#[cfg(test)]
#[path = "../../tests/composition/peer_reading.rs"]
mod peer_reading_tests;
#[cfg(test)]
#[path = "../../tests/composition/read_only_online.rs"]
mod read_only_online_tests;
#[cfg(test)]
#[path = "../../tests/webhooks/infrastructure/product.rs"]
mod webhook_product_tests;

mod webhooks;

#[cfg(test)]
pub(crate) use root::cleanup_product;
mod vault;

mod desk_area;
mod vault_session;
mod windows;
mod work_area;
mod workflows;
