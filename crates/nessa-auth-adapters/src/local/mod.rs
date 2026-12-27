//! Local credential authentication and administration.
//!
//! ```text
//! server composition -> registry -> private registry file
//! authentication -----> registry -> verification snapshots
//! ```
//! Arrows show calls into the registry, which owns the filesystem lock and keeps
//! each read or mutation inside one transaction boundary.

#[cfg(feature = "contract-tests")]
pub mod contract_store;
mod registry;
mod registry_refusal_audit;

pub use registry::{
    AppStore, BootstrapOutcome, BootstrapRequest, DeviceCredentialVerifier, DeviceStore,
    GrantorPeer, GroupStore, HostedBootstrapRequest, LocalCredentialStore, LocalIdentity,
    LocalStoreConfig, OrganizationStore, PeopleStore, RegistryFile, CREDENTIAL_REGISTRY_SCOPE,
};
pub use registry_refusal_audit::DurableCredentialRegistryRefusalAudit;
