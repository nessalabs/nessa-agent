pub mod application;
pub mod domain;
pub mod infrastructure;

#[cfg(test)]
#[path = "../../tests/workspaces/settings.rs"]
mod settings_tests;

#[cfg(test)]
#[path = "../../tests/workspaces/boat_sign_in.rs"]
mod boat_sign_in_tests;

#[cfg(test)]
#[path = "../../tests/workspaces/provider_contract.rs"]
mod provider_contract_tests;

#[cfg(test)]
#[path = "../../tests/workspaces/boat_provider.rs"]
mod boat_provider_tests;

#[cfg(test)]
#[path = "../../tests/workspaces/agent37_provider.rs"]
mod agent37_provider_tests;

#[cfg(test)]
#[path = "../../tests/workspaces/cloud_boxes/mod.rs"]
pub(crate) mod cloud_boxes_tests;
