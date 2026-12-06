use std::{fmt, sync::Arc};

use nessa_deployment::Epoch;

use super::{
    seal::{open, seal, SealedRow},
    wrap::{KeyWraps, WrapError},
};
use crate::domain::{SecretApplied, SecretBody, SecretRef, SecretRevision, Stored, StoredPublic};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SecretError {
    Wrap(WrapError),
    Unavailable(String),
    Corrupt(String),
}

impl fmt::Display for SecretError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wrap(error) => write!(formatter, "secret store: {error}"),
            Self::Unavailable(detail) => write!(formatter, "secret store unavailable: {detail}"),
            Self::Corrupt(detail) => {
                write!(formatter, "secret store holds a damaged row: {detail}")
            }
        }
    }
}

impl std::error::Error for SecretError {}

impl From<WrapError> for SecretError {
    fn from(error: WrapError) -> Self {
        Self::Wrap(error)
    }
}

pub trait SealedReads: Send + Sync + 'static {
    fn load(&self, at: &SecretRef) -> Result<Option<(SecretRevision, SealedRow)>, SecretError>;
}

pub trait SealedRows: SealedReads {
    fn apply(
        &self,
        epoch: Epoch,
        at: &SecretRef,
        expected: SecretRevision,
        row: Option<&SealedRow>,
    ) -> Result<SecretApplied, SecretError>;

    fn reads(self: Arc<Self>) -> Arc<dyn SealedReads>;
}

#[derive(Clone)]
pub struct SecretReader {
    rows: Arc<dyn SealedReads>,
    wraps: Option<KeyWraps>,
}

impl SecretReader {
    pub fn new(rows: Arc<dyn SealedReads>, wraps: KeyWraps) -> Self {
        Self {
            rows,
            wraps: Some(wraps),
        }
    }

    pub fn public_only(rows: Arc<dyn SealedReads>) -> Self {
        Self { rows, wraps: None }
    }

    pub fn load(&self, at: &SecretRef) -> Result<Option<Stored>, SecretError> {
        let Some(wraps) = &self.wraps else {
            return Err(SecretError::Wrap(WrapError::Refused(
                "this handle reads public halves only".into(),
            )));
        };
        let Some((revision, row)) = self.rows.load(at)? else {
            return Ok(None);
        };
        Ok(Some(Stored {
            revision,
            body: open(wraps.of(at.scope()), at, &row)?,
        }))
    }

    pub fn public(&self, at: &SecretRef) -> Result<Option<StoredPublic>, SecretError> {
        Ok(self.rows.load(at)?.map(|(revision, row)| StoredPublic {
            revision,
            public: row.public,
        }))
    }
}

#[derive(Clone)]
pub struct SecretStore {
    rows: Arc<dyn SealedRows>,
    wraps: KeyWraps,
    reader: SecretReader,
}

impl SecretStore {
    pub fn new(rows: Arc<dyn SealedRows>, wraps: KeyWraps) -> Self {
        let reader = SecretReader::new(Arc::clone(&rows).reads(), wraps.clone());
        Self {
            rows,
            wraps,
            reader,
        }
    }

    pub fn reader(&self) -> SecretReader {
        self.reader.clone()
    }

    pub fn load(&self, at: &SecretRef) -> Result<Option<Stored>, SecretError> {
        self.reader.load(at)
    }

    pub fn apply(
        &self,
        epoch: Epoch,
        at: &SecretRef,
        expected: SecretRevision,
        body: &SecretBody,
    ) -> Result<SecretApplied, SecretError> {
        let row = seal(self.wraps.of(at.scope()), at, body)?;
        self.rows.apply(epoch, at, expected, Some(&row))
    }

    pub fn remove(
        &self,
        epoch: Epoch,
        at: &SecretRef,
        expected: SecretRevision,
    ) -> Result<SecretApplied, SecretError> {
        self.rows.apply(epoch, at, expected, None)
    }
}
