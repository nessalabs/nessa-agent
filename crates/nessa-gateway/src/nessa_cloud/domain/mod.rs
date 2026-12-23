//! Pure domain types and invariants for the sign-in to Nessa Cloud.
//!
//! ```text
//! KeptSignIns ──► CloudSignIn (in use) ──► DeviceToken, CloudAccount
//!             ──► DeviceToken (to be ended)
//! ```
//! Arrows mean composition of immutable value objects.
mod account;
mod keys;
mod names;
mod sign_ins;

pub use account::{
    AdmissionToken, CloudAccount, CloudProblem, CloudTier, ConnectEnd, MAX_ACCOUNT_BYTES,
    MAX_EMAIL_BYTES, MAX_EXPIRES_AT_SECONDS, MAX_NAME_BYTES, MIN_EXPIRES_AT_SECONDS,
};
pub use keys::{GatewayPublicKey, IssuerPublicKey, KeyProblem};
pub use names::listed_name;
pub use sign_ins::{CloudSignIn, KeptSignIns};
