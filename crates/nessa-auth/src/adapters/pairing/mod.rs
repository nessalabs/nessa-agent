//! Native pairing cryptography and strict wire representations.
//!
//! ```text
//! local entropy -> one-use code -> OPAQUE registration (gateway only)
//! complete native TLS -> local exporter -> OPAQUE context -> confirmed claim
//! ```
#![deny(missing_docs)]
mod code;
mod context;
mod entropy;
pub use entropy::OsEntropy;
mod opaque;
mod owner_phone;
mod private_state;
mod tls;
pub use owner_phone::verify_owner_phone_request;
// The adapter's existing generic RNG inputs use this exact upstream interface.
pub use code::ManualCode;
pub use context::PairingContext;
pub use opaque::{
    credential_request_fingerprint, ClientAttempt, ConfirmedAttempt, PairingCryptoError,
    ServerAttempt, ServerInvitation,
};
pub use opaque_ke::rand;
pub use opaque_ke::rand::{CryptoRng, RngCore};
#[cfg(test)]
pub(crate) use tls::org_statement_message;
pub use tls::{
    relay_key, spki_of, verify_gateway_proof, verify_guest_relay_proof, verify_org_statement,
    verify_relay_proof, verify_tunnel_origin, verify_visitor_dial, GatewayTrust, NativeIdentity,
    NativeTransport, GATEWAY_PROOF_CONTEXT, GUEST_RELAY_CONTEXT, ORG_STATEMENT_CONTEXT,
    RELAY_PROOF_CONTEXT, TUNNEL_ORIGIN_CONTEXT,
};
/// Maximum raw enrollment cryptographic message consumed by these adapters.
/// Native framing independently validates the encoded envelope, including JSON
/// and base64 overhead. Protected product framing has separate directional bounds.
pub const MAX_ENROLLMENT_MESSAGE_BYTES: usize = 4096;

#[cfg(any(test, feature = "contract-tests"))]
#[allow(missing_docs)]
#[path = "tests/io.rs"]
pub mod test_io;

#[cfg(test)]
pub(crate) mod tests;

pub use private_state::FilePairingState;
