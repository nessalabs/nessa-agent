#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod store;
#[cfg(any(test, feature = "test-support"))]
pub use store::journal_fixture;
pub use store::{
    retire_older_journal, JournalOpenError, MemorySessions, PersistentSessions, SCHEMA,
};
