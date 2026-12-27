#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
pub mod application;
pub mod asks_wire;
pub mod attachments;
pub mod changes_wire;
pub mod desktop_runtime;
pub mod domain;
pub mod for_stores;
pub mod limit_log;
pub mod refused_channel;
pub mod refused_command;
pub mod settings;
pub mod timer;

#[allow(unexpected_cfgs)]
#[cfg(test)]
#[path = "../../nessa-conversation-stores/src/shared.rs"]
pub mod stores;
#[cfg(test)]
pub use stores::*;

#[cfg(test)]
#[path = "../tests/conversation/agreement.rs"]
mod agreement_tests;

#[cfg(test)]
#[path = "../tests/conversation/passive_read.rs"]
mod passive_read_tests;
