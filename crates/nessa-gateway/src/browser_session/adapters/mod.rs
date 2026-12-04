//! Private storage retains opaque browser sessions and transition audit.
//! The memory adapter runs the same transition validation for tests.
mod store;
#[cfg(test)]
pub(crate) use store::journal_fixture;
pub use store::{
    retire_older_journal, JournalOpenError, MemorySessions, PersistentSessions, SCHEMA,
};
