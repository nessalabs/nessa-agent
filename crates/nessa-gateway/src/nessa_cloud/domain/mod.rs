//! Pure domain types and invariants for Nessa Cloud account enrollment.
//!
//! ```text
//! VerifiedCloudConnection ──► CloudAccount (userId, handle, email, CloudTier, expiresAt)
//!                         ──► GatewayPublicKey (32-byte Ed25519 identity)
//!                         ──► AdmissionToken (redacted signed token text)
//! ```
//! Arrows mean composition of immutable value objects.
mod account;
mod keys;

pub use account::{
    AdmissionToken, CloudAccount, CloudProblem, CloudTier, ConnectEnd, SignInProvider,
    VerifiedCloudConnection,
};
pub use keys::{GatewayPublicKey, IssuerPublicKey, KeyProblem};
