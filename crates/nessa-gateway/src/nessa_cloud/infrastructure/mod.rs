//! Infrastructure adapters for Nessa Cloud configuration, Ed25519 identity,
//! offline token verification, vault persistence, loopback callback, and audit.
mod audit;
mod callback;
mod config;
mod gateway_key;
mod known_credential;
mod phone_introduction;
mod service_http;
mod token_verifier;
mod vault_store;

pub use audit::DurableNessaCloudAudit;
pub use callback::{parse_callback_query, parse_get_target, LoopbackCloudCallbacks, CALLBACK_PATH};
pub use config::{
    parse_service_base, ConfiguredCloudEndpoint, NessaCloudConfig, NessaCloudConfigProblem,
};
pub use gateway_key::{CloudGatewayIdentity, IdentityKeyProblem};
pub(crate) use known_credential::KnownCredential;
pub use phone_introduction::{
    refusal_slug, CloudIntroductionAudit, CloudIntroductionVerifier, INTRODUCTION_CLOCK_SKEW_MS,
};
pub(crate) use service_http::{bounded_body, service_client, UnreadBody, SERVICE_ANSWERS_WITHIN};
pub use token_verifier::Ed25519CloudTokenVerifier;
pub use vault_store::{NessaCloudVaultAccess, VaultCloudConnectionStore};
