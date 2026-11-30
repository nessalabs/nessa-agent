//! Where issues are kept (`issues.sqlite3`), the wall clock, and Cedar's
//! answer on what a thread may do.
pub mod cedar;
mod clock;
mod outbox;
mod sources;
mod store;

pub use clock::SystemWallClock;
pub use store::LocalIssueStore;
