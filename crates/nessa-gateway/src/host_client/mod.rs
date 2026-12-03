//! `nessa host`: install, update, check, open and forget a Nessa gateway on
//! a machine the person reaches with ssh, from the laptop
//! (docs/state/services/host/remote/remote-operation.md). Each remote step is
//! one `nessa service` call on the host (`crate::host_install`); the laptop's
//! own gateway keeps the result (`remote.*`, `crate::remote_gateways`).
pub mod application;
pub mod domain;
pub mod entrypoint;
#[cfg(unix)]
pub mod infrastructure;
