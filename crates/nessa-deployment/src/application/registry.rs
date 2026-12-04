use crate::Epoch;
use std::fmt;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RegistryScope(String);

impl RegistryScope {
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Revision(u64);

impl Revision {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredDocument {
    pub revision: Revision,
    pub body: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Applied {
    Committed(Revision),
    Conflict,
    Deposed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RegistryError {
    Unavailable(String),
    Deposed,
}

impl fmt::Display for RegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable(detail) => write!(formatter, "registry store unavailable: {detail}"),
            Self::Deposed => formatter.write_str("a newer leader holds the registry store"),
        }
    }
}

impl std::error::Error for RegistryError {}

pub trait RegistryStore: Send + Sync + 'static {
    fn raise(&self, epoch: Epoch) -> Result<(), RegistryError>;

    fn load(&self, scope: &RegistryScope) -> Result<Option<StoredDocument>, RegistryError>;

    fn apply(
        &self,
        epoch: Epoch,
        scope: &RegistryScope,
        expected: Option<Revision>,
        body: &[u8],
    ) -> Result<Applied, RegistryError>;
}

pub trait ChangeNotify: Send + Sync + 'static {
    fn subscribe(&self, scope: &RegistryScope) -> std::sync::mpsc::Receiver<Revision>;
}
