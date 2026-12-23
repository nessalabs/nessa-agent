//! Application use cases and ports for Nessa Cloud account sign-in and storage.
//!
//! ```text
//! NessaCloudConnections ──► CloudAccess (vault unlock generation)
//!                       ──► CloudConnectionStore (generation-fenced vault entry)
//!                       ──► CloudCallbackListener (ephemeral loopback listener)
//!                       ──► CloudTokenVerifier (offline Ed25519 + claim checks)
//!                       ──► CloudAudit (durable private audit sink)
//! phone introductions   ──► AccountDevices (this computer's own device list)
//! ```
//! Arrows point from the application coordinator to the ports it owns.
mod connections;
mod held;
mod ports;
mod sign_ins;

pub use connections::{
    CloudError, CloudSignInView, CloudStatusView, NessaCloudConnections, SIGN_IN_DEADLINE,
};
pub use held::{HeldConnection, HeldConnections};
pub use ports::{
    AccountDevices, AuditUnavailable, BundleProblem, CloudAccess, CloudAudit, CloudAuditEvent,
    CloudAuditRecord, CloudCallbackListener, CloudCallbackPage, CloudCallbackQuery, CloudCaller,
    CloudConnectionStore, CloudConnectionWatcher, CloudDeparture, CloudEndCause, CloudEndpoint,
    CloudTokenVerifier, DevicesUnread, PendingCloudCallback, StoreError,
};
pub use sign_ins::CloudSignIns;
