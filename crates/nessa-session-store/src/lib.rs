//! Storage adapters retain session history behind exclusive writer leases.
//! Memory storage keeps snapshots for its shared lifetime. Its save binding
//! names the leased session alongside the reset incarnation and revision.
//! Record storage appends unpublished semantic units and save completions to
//! one SQLite runtime. `nessa-session-records` owns what a record says: the
//! lineage codec of a save, the typed facts and the transcript fold. Replay
//! retains the private continuation and exposes only completed saves. The
//! bounded read source maps validated physical frames into sync-engine records
//! without taking the writer lease or repairing an incomplete tail. An
//! identity-only lookup lets the authorized host compare scope before opening a
//! worker; the expected-identity constructor rechecks the stream key. Bounded
//! product reads reuse terminal-discovery metadata/hash in a sixteen-entry
//! cache and return [`nessa_session_records::RecordReadStatus::Preparing`]
//! until a captured tail is validated.
//! [`nessa_session_records::RecordReadStatus::Occupied`] means another owner
//! holds the entry: that call did no validation, and the product read waits
//! instead of counting it. That cache retains no worker or semantic body.
//! `save_batch` arms one save's remaining physical events so their first append
//! commits a bounded chunk in one SQLite transaction. A rolled-back chunk
//! continues one event at a time. `record_changes` publishes payloadless
//! interest only at durable save completion and Reset receipts. Closure
//! preserves actual writer/read physical ownership. Public
//! producer/source/discovery acceptance lives under the external storage
//! integration tests; inherited private codec/allocation fixtures remain
//! limited implementation observations, not public acceptance. The event
//! adapter certifies a captured outer publication before replaying validated
//! decisions through a separate emission fold. It retains one pending unit
//! rather than a whole save, with four observation registrations per store. A
//! committed read cache advances from a fixed head and remains separate from
//! the writer's observed state.
//!
//! ```text
//! SessionStorage::open -> SessionStorageLease <- SessionManager
//!                                      |-> memory snapshot
//!                                      |-> units + completion -> SQLite runtime
//! RecordStorage -> identity metadata -> expected bounded read source -> sync engine
//! RecordStorage -> transcript fold -> committed gateway view
//! RecordStorage -> creation control stream -> principal command lease/receipts
//! RecordStorage -> bounded committed-change watches (no read or permission)
//! RecordStorage -> events certification + emission folds -> semantic pages
//! OwnershipStore -> ownership.sqlite3 snapshot rows
//!                -> ownership::settlement strict proof/Completion codec
//! MessageCommitClock <--------------------- Tokio monotonic clock adapter
//! ```
//! Arrows show calls and representation mapping. A complete outer save publishes
//! its validated snapshot. Pending operations retain the lease until
//! they finish. Erasing a session resets its stream under that lease. `paths`
//! identifies stale JSONL history so the record adapter refuses it unchanged.
//! The append that plants unmarked record fixtures compiles with the
//! `test-support` feature, or with this crate's own tests.
#![deny(missing_docs)]
// Outside tests, time is read only through nessa_timer::clock and a process is
// started only by a process adapter (clippy.toml; CODING_STANDARDS.md gate 9).
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#[cfg(test)]
extern crate self as nessa_session_store;

mod creation;
mod events;
mod history_copy;
mod history_file;
mod memory;
mod ownership;
mod paths;
mod record;
mod record_changes;
mod record_lifecycle;
mod record_source;
mod record_streams;
mod record_writer;
mod save_batch;
mod stream_fact;
mod terminal_discovery;
pub use history_copy::{HistoryCopyError, HistoryMark, HistoryPiece, HistoryReader, HistoryWriter};
pub use history_file::{pack_history, unpack_history, unpack_history_as, HistoryFileError};
pub use memory::InMemoryStorage;
pub use nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock;
use nessa_session_records::{save_group, snapshot};
pub use ownership::SqliteOwnershipStore;
pub use record::{RecordStorage, MAX_STORED_RECORD_BYTES};
pub use record_source::NessaRecordSource;
#[cfg(any(test, feature = "test-support"))]
pub use terminal_discovery::DiscoveryHold;
