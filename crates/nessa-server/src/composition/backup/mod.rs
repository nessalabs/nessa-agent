//! The export sources over the conversation context's stores, its
//! admission lock, and the committed-fence capture.

mod admission;
mod committed;
mod gateway;
mod outbox;

pub use admission::ConversationAdmission;
pub use committed::CommittedInventory;
pub use gateway::capture_namespace;
pub use gateway::installed_restore;

#[cfg(test)]
pub use gateway::open_at_cut;
#[cfg(test)]
pub(crate) use outbox::{OUTBOX_BYTES, OUTBOX_FILES};

#[cfg(test)]
#[path = "../../../tests/backup/export.rs"]
mod export_tests;

#[cfg(test)]
#[path = "../../../tests/backup/deletion.rs"]
mod deletion_tests;

#[cfg(test)]
#[path = "../../../tests/backup/capture.rs"]
mod capture_tests;

#[cfg(test)]
#[path = "../../../tests/backup/files.rs"]
mod file_tests;

#[cfg(test)]
#[path = "../../../tests/backup/lease.rs"]
mod lease_tests;
