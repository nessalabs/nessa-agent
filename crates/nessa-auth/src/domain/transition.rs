//! Evidence of one credential lifecycle change: what it targeted, what it looked
//! like before and after, why it happened, and who caused it.
pub use nessa_auth_core::transition::{
    CredentialLifecycle, CredentialTransition, Initiator, IssuanceCause, RevocationCause,
    Supersession, TransitionCause,
};
