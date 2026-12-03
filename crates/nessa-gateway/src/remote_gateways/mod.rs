//! The gateways on other machines this laptop's gateway keeps, with their
//! credentials, in its vault (`remote.*`). `nessa host add` writes here; the
//! desktop app reads here to bind one listener per SSH gateway
//! (docs/state/services/desktop/workspace/ssh-forward.md).
pub mod application;
pub mod domain;
pub mod infrastructure;
