use uuid::Uuid;

pub use nessa_mcp_auth_core::{
    AcceptedDiscovery, Admission, Arrival, Attempt, AttemptKey, AttemptNonce, AttemptPlan,
    CallbackRefusal, Command, Confirmed, ConnectorGrant, ConnectorRow, ConsentAttempts,
    CredentialState, Deletion, Delivery, Dropped, Effect, ExchangePlan, Exchanged, Obligation,
    Phase, Publication, RefreshActivity, RefreshClaim, RefreshOutcome, Refusal, RemoteObservation,
    RetireTicket, RevokeCause, Secret32, Settlement, StartRefused, Starting, TokenAvailability,
    TokenMaterial, ATTEMPT_TTL_MS, CONSENT_DEADLINE_MS, MAX_ATTEMPTS,
    MAX_ATTEMPTS_PER_ORGANIZATION,
};

pub type ServerAuth = nessa_mcp_auth_core::ServerAuthCore<Uuid>;
pub type Decision = nessa_mcp_auth_core::DecisionCore<Uuid>;
