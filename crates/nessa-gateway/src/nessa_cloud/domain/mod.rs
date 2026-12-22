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
    AccountAccess, AccountToken, AdmissionToken, CloudAccount, CloudProblem, CloudTier, ConnectEnd,
    SignInProvider, VerifiedCloudConnection, MAX_EMAIL_BYTES, MAX_EXPIRES_AT_SECONDS,
    MAX_USERNAME_BYTES, MAX_USER_ID_BYTES, MIN_EXPIRES_AT_SECONDS,
};
pub use keys::{GatewayPublicKey, IssuerPublicKey, KeyProblem};
