#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
mod gateway_methods;
pub mod host_client;
pub mod terminal;
mod terminal_methods;

pub use gateway_methods::{AboutThisGateway, ChatWork, GatewayArea, RunningChats};
pub use terminal_methods::{NoPlace, StartsIn, TerminalPlaces, TerminalsArea};
