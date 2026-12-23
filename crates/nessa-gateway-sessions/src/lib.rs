#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

#[cfg(feature = "contract-tests")]
pub mod contract_tests;
mod conversation_service;
mod door;
#[cfg(feature = "contract-tests")]
pub mod stand_ins;
mod upkeep;

pub use conversation_service::ServiceUpkeep;
pub use door::{ChatDoor, Opened, Purpose, Shut};
pub use upkeep::{ChatUpkeep, Failed, UpkeepArea};
