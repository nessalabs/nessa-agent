//! One protected native connection; operation deadlines cover each physical syscall.
//! The shared `crate::protected` channel owns framing, cancellation, first typed
//! failure and checks after I/O; this reader uses terminal Operation deadlines.
//! Enrollment uses `nessa_protocol::pairing::socket` instead: its phase/wake loop
//! retries tick-sized reads and transfers to buffered I/O for the gateway.
//! These distinct policies share the monotonic clock port, not a second owner.
//! `held_files` reads `artifacts.read` ranges on the same connection, one
//! operation per range.
mod grant_follow;
pub(crate) use grant_follow::GrantDelivery;
mod held_files;
pub(crate) use held_files::read_named;
mod phone;
mod session;
#[cfg(feature = "joined-record-pilot")]
pub(crate) use session::select_native;
pub(crate) use session::{CommandExchange, DeviceEvidence, LocalConnector, Session};
mod sources;
mod view_follow;
pub(crate) use sources::{
    CatalogueReader, GatewayAuthorizer, GatewayConnection, RecordGatewaySource,
};
pub(crate) use view_follow::ViewDelivery;

// The native peer harness is also what composition's `fetch` tests dial.
#[cfg(test)]
#[path = "../../../../tests/read_only_sync/gateway.rs"]
pub(crate) mod tests;
