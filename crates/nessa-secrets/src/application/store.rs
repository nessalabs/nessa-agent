use std::{fmt, sync::Arc};

use nessa_deployment::Epoch;

use super::{
    seal::{open, seal, SealedRow},
    signer::{reserved, signer_key},
    wrap::{KeyWraps, WrapError},
};
use crate::domain::{SecretApplied, SecretBody, SecretRef, SecretRevision, Stored};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SecretError {
    Wrap(WrapError),
    Reserved(SecretRef),
    Unavailable(String),
    Corrupt(String),
}

impl fmt::Display for SecretError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Wrap(error) => write!(formatter, "secret store: {error}"),
            Self::Reserved(at) => write!(formatter, "secret store: only the signer writes {at}"),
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
    wraps: KeyWraps,
}

impl SecretReader {
    pub fn new(rows: Arc<dyn SealedReads>, wraps: KeyWraps) -> Self {
        Self { rows, wraps }
    }

    pub fn load(&self, at: &SecretRef) -> Result<Option<Stored>, SecretError> {
        if *at == signer_key() {
            return Err(SecretError::Reserved(at.clone()));
        }
        self.sealed(at)
    }

    pub(crate) fn sealed(&self, at: &SecretRef) -> Result<Option<Stored>, SecretError> {
        let Some((revision, row)) = self.rows.load(at)? else {
            return Ok(None);
        };
        Ok(Some(Stored {
            revision,
            body: open(&self.wraps, at, &row)?,
        }))
    }
}

#[derive(Clone)]
pub struct SecretStore {
    rows: Arc<dyn SealedRows>,
    reader: SecretReader,
}

impl SecretStore {
    pub fn new(rows: Arc<dyn SealedRows>, wraps: KeyWraps) -> Self {
        let reader = SecretReader::new(Arc::clone(&rows).reads(), wraps);
        Self { rows, reader }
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
        if reserved(at) {
            return Err(SecretError::Reserved(at.clone()));
        }
        self.create_or_replace(epoch, at, expected, body)
    }

    pub(crate) fn create_or_replace(
        &self,
        epoch: Epoch,
        at: &SecretRef,
        expected: SecretRevision,
        body: &SecretBody,
    ) -> Result<SecretApplied, SecretError> {
        let row = seal(&self.reader.wraps, at, body)?;
        self.rows.apply(epoch, at, expected, Some(&row))
    }

    pub(crate) fn signing_key(&self) -> Result<Option<Stored>, SecretError> {
        self.reader.sealed(&signer_key())
    }

    pub(crate) fn revision(&self, at: &SecretRef) -> Result<SecretRevision, SecretError> {
        Ok(self
            .rows
            .load(at)?
            .map_or(SecretRevision::ABSENT, |(revision, _)| revision))
    }

    pub fn remove(
        &self,
        epoch: Epoch,
        at: &SecretRef,
        expected: SecretRevision,
    ) -> Result<SecretApplied, SecretError> {
        if reserved(at) {
            return Err(SecretError::Reserved(at.clone()));
        }
        self.rows.apply(epoch, at, expected, None)
    }
}
