use std::fmt;

use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SecretScope {
    Cell,
    Deployment,
    Org,
    Person,
    Profile,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ScopeClass {
    Org,
    Cell,
}

impl ScopeClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Org => "org",
            Self::Cell => "cell",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Org, Self::Cell]
            .into_iter()
            .find(|class| class.as_str() == text)
    }
}

impl SecretScope {
    pub const ALL: [Self; 5] = [
        Self::Cell,
        Self::Deployment,
        Self::Org,
        Self::Person,
        Self::Profile,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cell => "cell",
            Self::Deployment => "deployment",
            Self::Org => "org",
            Self::Person => "person",
            Self::Profile => "profile",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scope| scope.as_str() == text)
    }

    pub fn class(self) -> ScopeClass {
        match self {
            Self::Cell => ScopeClass::Cell,
            Self::Deployment | Self::Org | Self::Person | Self::Profile => ScopeClass::Org,
        }
    }
}

impl fmt::Display for SecretScope {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

pub const SUBJECT_MAX_BYTES: usize = 256;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SecretRef {
    scope: SecretScope,
    subject: Box<str>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SecretRefError {
    Empty,
    TooLong,
    Character(char),
}

impl fmt::Display for SecretRefError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("a secret's subject is empty"),
            Self::TooLong => write!(
                formatter,
                "a secret's subject is longer than {SUBJECT_MAX_BYTES} bytes"
            ),
            Self::Character(found) => {
                write!(formatter, "a secret's subject holds {found:?}")
            }
        }
    }
}

impl std::error::Error for SecretRefError {}

impl SecretRef {
    pub fn new(scope: SecretScope, subject: &str) -> Result<Self, SecretRefError> {
        if subject.is_empty() {
            return Err(SecretRefError::Empty);
        }
        if subject.len() > SUBJECT_MAX_BYTES {
            return Err(SecretRefError::TooLong);
        }
        if let Some(found) = subject
            .chars()
            .find(|character| !character.is_ascii_graphic())
        {
            return Err(SecretRefError::Character(found));
        }
        Ok(Self {
            scope,
            subject: subject.into(),
        })
    }

    pub fn scope(&self) -> SecretScope {
        self.scope
    }

    pub fn subject(&self) -> &str {
        &self.subject
    }
}

impl fmt::Display for SecretRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.scope, self.subject)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SecretRevision(u64);

impl SecretRevision {
    pub const ABSENT: Self = Self(0);

    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SecretApplied {
    Applied(SecretRevision),
    Stale(SecretRevision),
    Deposed,
}

#[derive(Clone)]
pub struct SecretBody(Zeroizing<Vec<u8>>);

impl SecretBody {
    pub fn new(bytes: &[u8]) -> Self {
        Self(Zeroizing::new(bytes.to_vec()))
    }

    pub fn expose(&self) -> &[u8] {
        &self.0
    }
}

impl From<Zeroizing<Vec<u8>>> for SecretBody {
    fn from(bytes: Zeroizing<Vec<u8>>) -> Self {
        Self(bytes)
    }
}

impl fmt::Debug for SecretBody {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SecretBody(..)")
    }
}

#[derive(Clone, Debug)]
pub struct Stored {
    pub revision: SecretRevision,
    pub body: SecretBody,
}
