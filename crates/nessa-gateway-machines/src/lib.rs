#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod agent_warm_up;
pub mod agents;
#[cfg(unix)]
mod cloud_accounts;
#[cfg(unix)]
pub mod cloud_boxes;
pub mod compute;
pub mod devices;
mod refusing;
mod rented_machines;
mod team_setup;
#[cfg(unix)]
pub mod workspaces;

#[cfg(unix)]
pub use cloud_accounts::CloudAccountsArea;
pub use rented_machines::RentedMachinesArea;
pub use team_setup::TeamSetupArea;

#[cfg(any(test, feature = "test-support"))]
#[path = "../tests/agents/support.rs"]
pub mod agents_test_support;
