//! Out-of-band TCP relay (`relay`) and HA leader relay (`leader_relay`) adapters.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod leader_relay;
pub mod relay;
