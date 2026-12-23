//! Infrastructure adapters for Nessa Cloud configuration, a phone's
//! introduction, vault persistence, loopback callback, and audit.
mod audit;
mod callback;
mod config;
mod known_credential;
mod phone_introduction;
mod vault_store;

pub use audit::DurableNessaCloudAudit;
pub use callback::{parse_callback_form, LoopbackCloudCallbacks, CALLBACK_PATH};
pub use config::{parse_service_base, NessaCloudConfig, NessaCloudConfigProblem};
pub(crate) use known_credential::KnownCredential;
pub use phone_introduction::{
    refusal_slug, CloudIntroductionAudit, CloudIntroductionVerifier, INTRODUCTION_CLOCK_SKEW_MS,
};
pub use vault_store::{NessaCloudVaultAccess, VaultDeviceIdentities, VaultSignIns};
