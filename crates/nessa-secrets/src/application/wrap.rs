use std::{fmt, sync::Arc};

use zeroize::Zeroizing;

use crate::domain::{ScopeClass, SecretRef, SecretScope};

pub const DATA_KEY_BYTES: usize = 32;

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

const LENGTH_BYTES: usize = 8;

pub(crate) fn bound(fields: &[&[u8]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for field in fields {
        bytes.extend_from_slice(&(field.len() as u64).to_be_bytes());
        bytes.extend_from_slice(field);
    }
    bytes
}

pub(crate) fn unbound(mut bytes: &[u8]) -> Option<Vec<&[u8]>> {
    let mut fields = Vec::new();
    while !bytes.is_empty() {
        let (length, rest) = bytes.split_first_chunk::<LENGTH_BYTES>()?;
        let length = usize::try_from(u64::from_be_bytes(*length)).ok()?;
        let (field, rest) = rest.split_at_checked(length)?;
        fields.push(field);
        bytes = rest;
    }
    Some(fields)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WrapContext<'a> {
    class: ScopeClass,
    principal: &'a str,
    scope: SecretScope,
    subject: &'a str,
}

impl<'a> WrapContext<'a> {
    pub fn new(principal: &'a str, at: &'a SecretRef) -> Self {
        Self {
            class: at.scope().class(),
            principal,
            scope: at.scope(),
            subject: at.subject(),
        }
    }

    pub fn class(&self) -> ScopeClass {
        self.class
    }

    pub fn pairs(&self) -> [(&'static str, &'a str); 3] {
        [
            (self.class.as_str(), self.principal),
            ("scope", self.scope.as_str()),
            ("subject", self.subject),
        ]
    }

    pub fn bound(&self) -> Vec<u8> {
        bound(&[
            self.class.as_str().as_bytes(),
            self.principal.as_bytes(),
            self.scope.as_str().as_bytes(),
            self.subject.as_bytes(),
        ])
    }

    pub fn admitted_by(&self, key: ScopeClass) -> Result<(), WrapError> {
        if self.class == key {
            Ok(())
        } else {
            Err(WrapError::WrongClass {
                key,
                scope: self.scope,
            })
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
            Self::Damaged(detail) => write!(formatter, "the sealed secret did not open: {detail}"),
            Self::Unavailable(detail) => {
                write!(formatter, "the key service is unavailable: {detail}")
            }
        }
    }
}

impl std::error::Error for WrapError {}

pub trait KeyWrap: Send + Sync + 'static {
    fn class(&self) -> ScopeClass;

    fn wrap(&self, context: &WrapContext<'_>, key: &DataKey) -> Result<Vec<u8>, WrapError>;

    fn unwrap(&self, context: &WrapContext<'_>, wrapped: &[u8]) -> Result<DataKey, WrapError>;
}

const CHECK_SUBJECT: &str = "key-service-check";

#[derive(Clone)]
pub struct KeyWraps {
    org: (Arc<str>, Arc<dyn KeyWrap>),
    cell: (Arc<str>, Arc<dyn KeyWrap>),
}

impl KeyWraps {
    pub fn new(
        organization: &str,
        org: Arc<dyn KeyWrap>,
        cell_id: &str,
        cell: Arc<dyn KeyWrap>,
    ) -> Result<Self, WrapError> {
        for (wrap, class) in [(&org, ScopeClass::Org), (&cell, ScopeClass::Cell)] {
            if wrap.class() != class {
                return Err(WrapError::Refused(format!(
                    "a {} key was given where the {} key belongs",
                    wrap.class().as_str(),
                    class.as_str()
                )));
            }
        }
        if organization.is_empty() || cell_id.is_empty() {
            return Err(WrapError::Refused(
                "a key needs the organization or cell it belongs to".into(),
            ));
        }
        Ok(Self {
            org: (organization.into(), org),
            cell: (cell_id.into(), cell),
        })
    }

    pub fn check(&self) -> Result<(), WrapError> {
        for scope in [SecretScope::Deployment, SecretScope::Cell] {
            let at = SecretRef::new(scope, CHECK_SUBJECT)
                .map_err(|error| WrapError::Refused(error.to_string()))?;
            let (context, wrap) = self.of(&at);
            let key = DataKey::generate()?;
            let wrapped = wrap.wrap(&context, &key)?;
            if wrap.unwrap(&context, &wrapped)?.expose() != key.expose() {
                return Err(WrapError::Damaged(format!(
                    "the {} key did not give back the key it wrapped",
                    wrap.class().as_str()
                )));
            }
        }
        Ok(())
    }

    pub(crate) fn of<'a>(&'a self, at: &'a SecretRef) -> (WrapContext<'a>, &'a dyn KeyWrap) {
        let (principal, wrap) = match at.scope().class() {
            ScopeClass::Org => &self.org,
            ScopeClass::Cell => &self.cell,
        };
        (WrapContext::new(principal, at), wrap.as_ref())
    }
}
