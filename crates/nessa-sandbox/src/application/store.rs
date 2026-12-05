use std::fmt;

use nessa_deployment::{
    application::{Applied, Revision},
    Epoch, Fenced,
};

use super::SandboxRecord;
use crate::domain::SandboxId;

pub trait SandboxStore: Send + Sync + 'static {
    fn raise(&self, epoch: Epoch) -> Result<Fenced, SandboxStoreError>;
    fn load(&self, sandbox: &SandboxId) -> Result<Option<Stored>, SandboxStoreError>;
    fn list(&self) -> Result<Vec<Stored>, SandboxStoreError>;
    fn apply(
        &self,
        epoch: Epoch,
        sandbox: &SandboxId,
        expected: Option<Revision>,
        record: &SandboxRecord,
    ) -> Result<Applied, SandboxStoreError>;
    fn remove(
        &self,
        epoch: Epoch,
        sandbox: &SandboxId,
        expected: Revision,
    ) -> Result<Applied, SandboxStoreError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stored {
    pub revision: Revision,
    pub record: SandboxRecord,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SandboxStoreError {
    Unavailable(String),
    Corrupt(String),
}

impl fmt::Display for SandboxStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(detail) => write!(formatter, "sandbox store unavailable: {detail}"),
            Self::Corrupt(detail) => write!(formatter, "sandbox record unreadable: {detail}"),
        }
    }
}

impl std::error::Error for SandboxStoreError {}
