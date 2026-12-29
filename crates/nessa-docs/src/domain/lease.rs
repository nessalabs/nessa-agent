use super::DocId;
use std::{
    fmt::{Display, Formatter},
    num::NonZeroU64,
};

pub const MAX_WORKER_ID_BYTES: usize = 128;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkerIdError {
    Empty,
    TooLong { len: usize, max: usize },
    ControlChar,
}

impl Display for WorkerIdError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => f.write_str("worker id must not be empty"),
            Self::TooLong { len, max } => write!(f, "worker id length {len} exceeds max {max}"),
            Self::ControlChar => f.write_str("worker id must not contain control characters"),
        }
    }
}

impl std::error::Error for WorkerIdError {}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct WorkerId(Box<str>);

impl WorkerId {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, WorkerIdError> {
        let trimmed = raw.as_ref().trim();
        if trimmed.is_empty() {
            return Err(WorkerIdError::Empty);
        }
        if trimmed.len() > MAX_WORKER_ID_BYTES {
            return Err(WorkerIdError::TooLong {
                len: trimmed.len(),
                max: MAX_WORKER_ID_BYTES,
            });
        }
        if trimmed.chars().any(char::is_control) {
            return Err(WorkerIdError::ControlChar);
        }
        Ok(Self(trimmed.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for WorkerId {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct LeaseEpoch(NonZeroU64);

impl LeaseEpoch {
    pub const FIRST: Self = Self(NonZeroU64::MIN);

    pub fn new(value: u64) -> Option<Self> {
        NonZeroU64::new(value).map(Self)
    }

    pub fn get(self) -> u64 {
        self.0.get()
    }

    pub fn next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }
}

impl Display for LeaseEpoch {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocLeaseGrant {
    doc: DocId,
    owner: WorkerId,
    epoch: LeaseEpoch,
    expires_at_ms: u64,
}

impl DocLeaseGrant {
    pub fn new(doc: DocId, owner: WorkerId, epoch: LeaseEpoch, expires_at_ms: u64) -> Self {
        Self {
            doc,
            owner,
            epoch,
            expires_at_ms,
        }
    }

    pub fn doc(&self) -> &DocId {
        &self.doc
    }

    pub fn owner(&self) -> &WorkerId {
        &self.owner
    }

    pub fn epoch(&self) -> LeaseEpoch {
        self.epoch
    }

    pub fn expires_at_ms(&self) -> u64 {
        self.expires_at_ms
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LeaseRefusal {
    HeldByOther { owner: WorkerId, expires_at_ms: u64 },
    Fenced,
    InvalidTtl,
    Unavailable(String),
}

pub fn lease_expiry(now_ms: u64, ttl_ms: u64) -> Result<u64, LeaseRefusal> {
    if ttl_ms == 0 {
        return Err(LeaseRefusal::InvalidTtl);
    }
    now_ms
        .checked_add(ttl_ms)
        .filter(|&expires| expires <= i64::MAX as u64)
        .ok_or(LeaseRefusal::InvalidTtl)
}
