use std::{fmt, sync::Arc};

use zeroize::Zeroizing;

use crate::domain::{ScopeClass, SecretRef, SecretScope};

pub const DATA_KEY_BYTES: usize = 32;

#[derive(Clone)]
pub struct DataKey(Zeroizing<[u8; DATA_KEY_BYTES]>);

impl DataKey {
    pub fn generate() -> Result<Self, WrapError> {
        let mut bytes = Zeroizing::new([0u8; DATA_KEY_BYTES]);
        getrandom::fill(bytes.as_mut())
            .map_err(|error| WrapError::Unavailable(error.to_string()))?;
        Ok(Self(bytes))
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, WrapError> {
        let mut key = Zeroizing::new([0u8; DATA_KEY_BYTES]);
        if bytes.len() != DATA_KEY_BYTES {
            return Err(WrapError::Damaged("a data key of the wrong length".into()));
        }
        key.copy_from_slice(bytes);
        Ok(Self(key))
    }

    pub fn expose(&self) -> &[u8; DATA_KEY_BYTES] {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WrapContext<'a> {
    pub scope: SecretScope,
    pub subject: &'a str,
}

impl<'a> WrapContext<'a> {
    pub fn of(at: &'a SecretRef) -> Self {
        Self {
            scope: at.scope(),
            subject: at.subject(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WrapError {
    WrongClass { key: ScopeClass, scope: SecretScope },
    Refused(String),
    Damaged(String),
    Unavailable(String),
}

impl fmt::Display for WrapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongClass { key, scope } => write!(
                formatter,
                "the {} key does not seal {scope} secrets",
                key.as_str()
            ),
            Self::Refused(detail) => write!(formatter, "the key service refused: {detail}"),
            Self::Damaged(detail) => write!(formatter, "the wrapped key did not open: {detail}"),
            Self::Unavailable(detail) => {
                write!(formatter, "the key service is unavailable: {detail}")
            }
        }
    }
}

impl std::error::Error for WrapError {}

pub trait KeyWrap: Send + Sync + 'static {
    fn class(&self) -> ScopeClass;

    fn principal(&self) -> &str;

    fn wrap(&self, context: &WrapContext<'_>, key: &DataKey) -> Result<Vec<u8>, WrapError>;

    fn unwrap(&self, context: &WrapContext<'_>, wrapped: &[u8]) -> Result<DataKey, WrapError>;
}

pub fn admit(wrap: &dyn KeyWrap, context: &WrapContext<'_>) -> Result<(), WrapError> {
    if context.scope.class() == wrap.class() {
        Ok(())
    } else {
        Err(WrapError::WrongClass {
            key: wrap.class(),
            scope: context.scope,
        })
    }
}

#[derive(Clone)]
pub struct KeyWraps {
    org: Arc<dyn KeyWrap>,
    cell: Arc<dyn KeyWrap>,
}

impl KeyWraps {
    pub fn new(org: Arc<dyn KeyWrap>, cell: Arc<dyn KeyWrap>) -> Result<Self, WrapError> {
        for (wrap, class) in [(&org, ScopeClass::Org), (&cell, ScopeClass::Cell)] {
            if wrap.class() != class {
                return Err(WrapError::Refused(format!(
                    "a {} key was given where the {} key belongs",
                    wrap.class().as_str(),
                    class.as_str()
                )));
            }
        }
        Ok(Self { org, cell })
    }

    pub fn of(&self, scope: SecretScope) -> &dyn KeyWrap {
        match scope.class() {
            ScopeClass::Org => self.org.as_ref(),
            ScopeClass::Cell => self.cell.as_ref(),
        }
    }
}
