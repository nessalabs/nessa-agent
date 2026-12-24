#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod agent_accounts;
pub mod agent_programs;
pub mod agent_warm_up;
pub mod agents;
pub mod away_keys;
#[cfg(unix)]
mod cloud_accounts;
#[cfg(unix)]
pub mod cloud_boxes;
pub mod compute;
pub mod devices;
mod refusing;
mod rented_machines;
mod team_setup;
mod this_computer;
#[cfg(unix)]
pub mod workspaces;

pub use agent_accounts::AgentAccountsArea;
pub use agent_programs::{AgentProgramsArea, AgentProgramsParts};
pub use away_keys::AwayKeysArea;
#[cfg(unix)]
pub use cloud_accounts::CloudAccountsArea;
pub use rented_machines::RentedMachinesArea;
pub use team_setup::TeamSetupArea;
pub use this_computer::ThisComputerArea;

#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/agents/support.rs"]
pub mod agents_test_support;
