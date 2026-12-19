#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod error;
pub mod ids;
pub mod instance;
pub mod lifecycle;
#[cfg(kani)]
mod lifecycle_proofs;
pub mod record;

pub use error::SandboxIdError;
pub use ids::{
    parse_hex, Generation, InstanceKeyCore, InstanceNonce, ProviderInstanceId, RunId, SandboxId,
    SandboxIdentity, SnapshotRef, SnapshotRefCore,
};
pub use instance::{InstanceState, ListedCore, ProviderKind};
pub use record::{SandboxRecordCore, SandboxState};
