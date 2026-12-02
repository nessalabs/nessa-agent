//! The desktop window's built bundle, served by the gateway to a browser
//! (docs/state/services/host/startup/browser-login-claim.md).
//!
//! `<runtime>/web/` on disk -> `WebApp` (page and asset names, read once) -> `GET /`, `GET /assets/*`
pub mod application;
pub mod entrypoint;
pub mod infrastructure;
