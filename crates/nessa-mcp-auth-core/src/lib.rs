#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod connector_row;
pub mod consent_attempt;
pub mod machine;
pub mod token_material;

#[cfg(kani)]
mod connector_row_proofs;
#[cfg(kani)]
mod consent_attempt_proofs;
#[cfg(kani)]
mod machine_proofs;

pub use connector_row::{
    ConnectorGrant, ConnectorGrantCore, ConnectorRow, ConnectorRowCore, CredentialState,
    RefreshClaim, RefreshOutcome, RefreshOutcomeCore,
};
pub use consent_attempt::{
    Arrival, AttemptKey, AttemptNonce, AttemptPlan, CallbackRefusal, Confirmed, ConsentAttempts,
    Delivery, Dropped, ExchangePlan, Exchanged, RetireTicket, Secret32, StartRefused, Starting,
    ATTEMPT_TTL_MS, MAX_ATTEMPTS, MAX_ATTEMPTS_PER_ORGANIZATION,
};
pub use machine::{
    AcceptedDiscovery, AcceptedDiscoveryCore, Admission, Attempt, AttemptCore, Command,
    CommandCore, DecisionCore, Deletion, Effect, Obligation, Phase, Publication, RefreshActivity,
    Refusal, RemoteObservation, RevokeCause, ServerAuthCore, Settlement, TokenAvailability,
    CONSENT_DEADLINE_MS,
};
pub use token_material::{TokenMaterial, TokenMaterialCore};
