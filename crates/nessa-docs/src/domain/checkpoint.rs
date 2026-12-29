use crate::domain::DocId;
use nessa_docs_core::binary_sync::MAX_FRAME_PAYLOAD;
use std::fmt;

pub const DEFAULT_CHECKPOINT_EVERY_EDITS: usize = 25;
pub const DEFAULT_CHECKPOINT_KEEP_LAST: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CheckpointError {
    InvalidSeq,
    EmptyPayload,
    PayloadTooLarge { size: usize, max: usize },
    InvalidDocId,
    InvalidPolicy,
    Unavailable(String),
}

impl fmt::Display for CheckpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSeq => write!(f, "checkpoint sequence must be non-zero"),
            Self::EmptyPayload => write!(f, "checkpoint payload must not be empty"),
            Self::PayloadTooLarge { size, max } => {
                write!(f, "checkpoint payload {size} bytes exceeds limit {max}")
            }
            Self::InvalidDocId => write!(f, "document id is not a valid checkpoint segment"),
            Self::InvalidPolicy => write!(f, "checkpoint policy values must be at least 1"),
            Self::Unavailable(msg) => write!(f, "checkpoint store unavailable: {msg}"),
        }
    }
}

impl std::error::Error for CheckpointError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckpointRecord {
    seq: u64,
    bytes: Box<[u8]>,
}

impl CheckpointRecord {
    pub fn new(seq: u64, bytes: impl Into<Vec<u8>>) -> Result<Self, CheckpointError> {
        if seq == 0 {
            return Err(CheckpointError::InvalidSeq);
        }
        let bytes = bytes.into();
        if bytes.is_empty() {
            return Err(CheckpointError::EmptyPayload);
        }
        if bytes.len() > MAX_FRAME_PAYLOAD {
            return Err(CheckpointError::PayloadTooLarge {
                size: bytes.len(),
                max: MAX_FRAME_PAYLOAD,
            });
        }
        Ok(Self {
            seq,
            bytes: bytes.into_boxed_slice(),
        })
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CheckpointPolicy {
    every_edits: usize,
    keep_last: usize,
}

impl CheckpointPolicy {
    pub fn new(every_edits: usize, keep_last: usize) -> Result<Self, CheckpointError> {
        if every_edits == 0 || keep_last == 0 {
            return Err(CheckpointError::InvalidPolicy);
        }
        Ok(Self {
            every_edits,
            keep_last,
        })
    }

    pub const fn standard() -> Self {
        Self {
            every_edits: DEFAULT_CHECKPOINT_EVERY_EDITS,
            keep_last: DEFAULT_CHECKPOINT_KEEP_LAST,
        }
    }

    pub const fn every_edits(self) -> usize {
        self.every_edits
    }

    pub const fn keep_last(self) -> usize {
        self.keep_last
    }

    pub const fn should_checkpoint(self, edits_since_checkpoint: usize) -> bool {
        edits_since_checkpoint >= self.every_edits
    }
}

impl Default for CheckpointPolicy {
    fn default() -> Self {
        Self::standard()
    }
}

pub fn checkpoint_file_name(seq: u64) -> Option<String> {
    (seq > 0).then(|| format!("c{seq:020}.yrs"))
}

pub fn parse_checkpoint_seq(file_name: &str) -> Option<u64> {
    let digits = file_name.strip_prefix('c')?.strip_suffix(".yrs")?;
    if digits.len() != 20 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let seq = digits.parse::<u64>().ok()?;
    (seq > 0).then_some(seq)
}

pub fn validate_checkpoint_doc_segment(doc: &DocId) -> Result<&str, CheckpointError> {
    let raw = doc.as_str();
    let valid = !raw.is_empty()
        && raw != "."
        && raw != ".."
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    valid.then_some(raw).ok_or(CheckpointError::InvalidDocId)
}
