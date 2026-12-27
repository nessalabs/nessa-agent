//! Immutable values that identify and advertise one bound local gateway.
//!
//! `endpoint` validates the listener and process identity. `advertisement` keeps
//! optional desktop-managed identity consistent with that endpoint.

mod advertisement;
mod endpoint;
mod listen_record;

pub use advertisement::{GatewayEndpointAdvertisement, ManagedRuntimeIdentity};
pub use endpoint::{EndpointIdentity, GatewayEndpoint};
pub use listen_record::ListenRecord;
