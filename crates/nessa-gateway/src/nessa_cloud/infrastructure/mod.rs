//! Infrastructure adapters for Nessa Cloud configuration, Ed25519 identity,
//! offline token verification, vault persistence, loopback callback, and audit.
mod audit;
mod callback;
mod config;
mod gateway_key;
mod token_verifier;
mod vault_store;

pub use audit::DurableNessaCloudAudit;
pub use callback::{parse_callback_query, parse_get_target, LoopbackCloudCallbacks, CALLBACK_PATH};
pub use config::{
    parse_service_base, ConfiguredCloudEndpoint, NessaCloudConfig, NessaCloudConfigProblem,
};
pub use gateway_key::{CloudGatewayIdentity, IdentityKeyProblem};
pub use token_verifier::Ed25519CloudTokenVerifier;
pub use vault_store::{NessaCloudVaultAccess, VaultCloudConnectionStore};
