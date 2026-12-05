//! Per-server authorization transitions. A call returns the next value and
//! the effects the owner must perform; nothing here waits on the network.
//!
//! ```text
//! Command ──▶ ServerAuth::step ──▶ Decision { auth, effects, refusal }
//! ```
//!
//! The chart is ADR 392. Ready's token availability and refresh activity
//! change together in one step. A stale generation cannot publish.

mod connector_row;
mod consent_attempt;
mod machine;
mod token_material;

pub use connector_row::{
    ConnectorGrant, ConnectorRow, CredentialState, RefreshClaim, RefreshOutcome,
};
pub use consent_attempt::{
    Arrival, AttemptKey, AttemptNonce, AttemptPlan, AttemptsFull, CallbackRefusal, Confirmed,
    ConsentAttempts, Delivery, Exchanged, Secret32, ATTEMPT_TTL_MS, MAX_ATTEMPTS,
};
pub use machine::{
    AcceptedDiscovery, Admission, Attempt, Command, Decision, Deletion, Effect, Obligation, Phase,
    Publication, RefreshActivity, Refusal, RemoteObservation, RevokeCause, ServerAuth, Settlement,
    TokenAvailability, CONSENT_DEADLINE_MS,
};
pub use token_material::TokenMaterial;
