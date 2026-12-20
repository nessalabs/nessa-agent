#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

pub mod error;
pub mod ids;
pub mod instance;
pub mod lifecycle;
#[cfg(kani)]
mod lifecycle_proofs;
pub mod record;
pub mod run_entry;
#[cfg(kani)]
mod run_entry_proofs;

pub use error::SandboxIdError;
pub use ids::{
    parse_hex, Generation, InstanceKeyCore, InstanceNonce, ProviderInstanceId, RunId, SandboxId,
    SandboxIdentity, SnapshotRef, SnapshotRefCore,
};
pub use instance::{InstanceState, ListedCore, ProviderKind};
pub use record::{SandboxRecordCore, SandboxState};
pub use run_entry::{
    Dropped, EndedCore, EntryKind, LostCore, OutputSeqCore, PhaseCore, Refused, RunEntryCore,
    StopAsk, MAX_ABANDONED, MAX_KEPT_REPORTS, MAX_MCP_CHANNELS, MAX_UNACKED_INPUT_BYTES,
};
