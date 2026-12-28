//! What the saved records of one agent session say.
//! A session is kept as semantic facts, each cut into small physical records.
//! This crate owns that format, the limits that hold before anything is
//! allocated, and the fold from records to a transcript. It opens no database,
//! file or process, so a phone or a second computer can read a session it was
//! sent. `nessa-session-store` decides where records are kept and who may write.
//!
//! ```text
//! physical records -> stream_fact -> save_group -> snapshot -> transcript fold
//!  (physical_record)   one fact      one save      typed facts   -> checkpoint
//! ```
//! Arrows show reading. Writing runs the first three the other way.
//!
//! `physical_record` names a session's record stream and the largest record.
//! `stream_fact` cuts one fact into records and puts it together again.
//! `save_group` binds the units of one save to the stream and to each other.
//! `snapshot` maps typed facts to JSON, and bounds decoding before it allocates.
//! `transcript` folds records from any position. A record that can't be read is
//! one remembered gap, past 32 gaps the fold says the list was cut, and the
//! chat still opens. A checkpoint continues the same fold later.
//!
//! The modules marked hidden are for `nessa-session-store`, which writes what
//! this crate reads. Unmarked record fixtures compile with the `test-support`
//! feature, or with this crate's own tests.
#![deny(missing_docs)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#[cfg(test)]
extern crate self as nessa_session_records;

#[cfg(any(test, feature = "test-support"))]
mod fixtures;
mod physical_record;
mod record_streams;
#[doc(hidden)]
pub mod save_group;
#[doc(hidden)]
pub mod snapshot;
#[doc(hidden)]
pub mod stream_fact;
mod stream_incarnation;
mod transcript;

#[cfg(any(test, feature = "test-support"))]
pub use fixtures::{
    ROLE_COPYING_SESSION_BATCH, UNMARKED_SESSION_BATCH, UNMARKED_SESSION_CHECKPOINT,
};
pub use physical_record::{
    frame_payload, incarnation_id, physical_record_schema, RecordReadStatus, RecordStreamIdentity,
    MAX_PHYSICAL_RECORD_PAYLOAD_BYTES,
};
pub use record_streams::{CommittedChanges, OpenRecordStream, RecordStreamFuture, RecordStreams};
#[doc(hidden)]
pub use stream_incarnation::stream_incarnation;
pub use transcript::{
    FoldEvent, TranscriptCheckpoint, TranscriptError, TranscriptFold, TranscriptTransaction,
    MAX_TRANSCRIPT_CHECKPOINT_CHUNK_BYTES,
};

#[cfg(test)]
#[path = "../../../verification/agents/golden.rs"]
mod golden;
