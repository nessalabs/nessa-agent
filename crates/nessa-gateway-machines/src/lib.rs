#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod account_sign_in;
mod agent_accounts;
pub mod agent_programs;
pub mod agent_warm_up;
pub mod agents;
pub mod away_keys;
#[cfg(unix)]
mod browser_returns;
mod budgets;
#[cfg(unix)]
mod cloud_accounts;
#[cfg(unix)]
mod cloud_box_methods;
#[cfg(unix)]
pub mod cloud_boxes;
pub mod compute;
mod device_linking;
pub mod devices;
mod kept_remotes;
pub mod local_vault;
pub mod machine_folders;
mod model_accounts;
pub mod named_secrets;
mod peers;
mod refusing;
pub mod remote_gateways;
mod rented_machines;
mod simulators;
mod team_setup;
mod this_computer;
mod usage_summary;
#[cfg(unix)]
pub mod workspaces;

pub use account_sign_in::AwsSignInArea;
pub use agent_accounts::AgentAccountsArea;
pub use agent_programs::{AgentProgramsArea, AgentProgramsParts, AgentsFollow};
pub use away_keys::AwayKeysArea;
#[cfg(unix)]
pub use browser_returns::AwsBrowserReturns;
pub use budgets::{BudgetsArea, Ledger};
#[cfg(unix)]
pub use cloud_accounts::CloudAccountsArea;
#[cfg(unix)]
pub use cloud_box_methods::CloudBoxesArea;
pub use device_linking::{DeviceLinkingArea, Invited, OwnersPairing};
pub use kept_remotes::KeptRemotesArea;
pub use local_vault::VaultArea;
pub use machine_folders::MachineFoldersArea;
pub use model_accounts::{ModelAccountsArea, ModelKeys};
pub use named_secrets::NamedSecretsArea;
pub use peers::{OwnersPeers, PeersArea};
pub use rented_machines::RentedMachinesArea;
pub use simulators::{DurableSimulatorAudit, SimulatorsArea};
pub use team_setup::TeamSetupArea;
pub use this_computer::ThisComputerArea;
pub use usage_summary::{UsageSummaryArea, WorkedOn};

#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/agents/support.rs"]
pub mod agents_test_support;
