//! How one committed session's physical records are named and read by position.
//! The identity and schema a reader compares before it reads, the size limit of
//! one record, and the answer of a bounded read. Opening a store is not here.
#![deny(missing_docs)]

use crate::stream_fact;
use event_stream::{Record as StreamRecord, StreamKey};
use nessa_sync::replication::{
    application::SourceError,
    domain::{Id, Scope},
};

const SCHEMA: &str = "nessa.physical-frame.v1";

/// Result of bounded discovery without replacing committed heads with raw tails.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordReadStatus<T> {
    /// The requested operation completed using validated terminal evidence.
    Ready(T),
    /// This call validated one step and the tail is not ready. Call again
    /// with the same scope for the next step; a host may make several calls
    /// within one authorized read and reauthorizes before a later one.
    Preparing,
    /// Another owner holds this stream's cache entry, or every cache entry
    /// is checked out. This call did no validation. It is not a discovery
    /// step: the caller waits until an owner returns an entry or its own
    /// work budget elapses, then calls again.
    Occupied,
}

/// Largest tagged physical frame a source returns: one tag, the piece
/// framing header, and a full body piece. The real maximum is exercised by
/// `head_hides_partial_attempt_until_seal_and_pages_remain_bounded`.
pub const MAX_PHYSICAL_RECORD_PAYLOAD_BYTES: usize =
    1 + stream_fact::PIECE_HEADER_BYTES + stream_fact::MAX_PIECE_BYTES;

/// Physical stream identity observed before opening a record worker. This is
/// a metadata snapshot, not an open source or lease. The host obtains it only
/// after receiver admission and compares the full scope before source creation.
/// Opening the source checks the stream key again and reports a reset found
/// during that check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordStreamIdentity {
    stream: StreamKey,
    origin: Id,
}

impl RecordStreamIdentity {
    /// What a store found for a session, under the host's stable `origin`.
    #[doc(hidden)]
    pub fn observed(stream: StreamKey, origin: Id) -> Self {
        Self { stream, origin }
    }

    /// The physical stream this identity names.
    #[doc(hidden)]
    pub fn stream(&self) -> &StreamKey {
        &self.stream
    }

    /// The host's stable origin.
    #[doc(hidden)]
    pub fn origin(&self) -> &Id {
        &self.origin
    }

    /// Build the receiver's exact physical scope from this observed identity.
    /// `receiver` and `access_epoch` are host-verified sync IDs; this value does
    /// not itself authorize a read. No I/O or worker construction occurs.
    pub fn scope(&self, receiver: Id, access_epoch: Id) -> Scope {
        Scope::new(
            receiver,
            self.origin.clone(),
            Id::new(self.stream.id.as_str()).expect("session ID fits sync identity"),
            incarnation_id(&self.stream),
            physical_record_schema(),
            access_epoch,
        )
    }
}

/// The sync schema for physical Nessa frame payloads. The first payload byte
/// identifies start (1), piece (2), seal (3), or abort (4); the remaining bytes
/// are the exact persisted frame. Semantic application uses a separate cursor.
pub fn physical_record_schema() -> Id {
    Id::new(SCHEMA).expect("the fixed schema ID is valid")
}

#[doc(hidden)]
pub fn incarnation_id(stream: &StreamKey) -> Id {
    let mut value = String::with_capacity(32);
    for byte in stream.incarnation.0 {
        use std::fmt::Write;
        write!(value, "{byte:02x}").expect("writing to a String cannot fail");
    }
    Id::new(&value).expect("the fixed-size incarnation is valid")
}

#[doc(hidden)]
pub fn frame_payload(record: &StreamRecord) -> Result<Vec<u8>, SourceError> {
    let tag = stream_fact::frame_tag(&record.event).map_err(|_| SourceError::Unavailable)?;
    let mut payload = Vec::with_capacity(record.event.payload.len() + 1);
    payload.push(tag);
    payload.extend_from_slice(record.event.payload.as_bytes());
    Ok(payload)
}
