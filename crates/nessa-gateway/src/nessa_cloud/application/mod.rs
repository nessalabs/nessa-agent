//! Application use cases and ports for Nessa Cloud account sign-in and storage.
//!
//! ```text
//! NessaCloudConnections ──► CloudAccess (vault unlock generation)
//!                       ──► CloudSignInStore (generation-fenced vault entry)
//!                       ──► DeviceIdentities (this computer's id and keys)
//!                       ──► CloudCallbackListener (ephemeral loopback listener)
//!                       ──► CloudClient (the one client for Nessa Cloud)
//!                       ──► CloudAudit (durable private audit sink)
//! ```
//! Arrows point from the application coordinator to the ports it owns.
mod connections;
mod held;
mod ports;
mod records;
mod sign_ins;

pub use connections::{
    CloudError, CloudSignInView, CloudStatusView, ConnectionParts, NessaCloudConnections,
    SIGN_IN_DEADLINE,
};
pub use held::{HeldConnections};
pub use ports::{
    AuditUnavailable, CloudAccess, CloudAudit, CloudAuditEvent, CloudAuditRecord,
    CloudCallbackListener, CloudCallbackPage, CloudCallbackQuery, CloudCaller,
    CloudConnectionWatcher, CloudDeparture, CloudEndCause, CloudSignInStore, Departing,
    DeviceIdentities, DeviceIdentity, PendingCloudCallback, StoreError,
};
pub use sign_ins::CloudSignIns;
