use std::fmt;

use zeroize::Zeroizing;

use crate::domain::SecretRef;

pub trait SandboxSecrets: Send + Sync + 'static {
    fn read(&self, at: &SecretRef) -> Result<Option<Zeroizing<Vec<u8>>>, SecretError>;
    fn write(&self, at: &SecretRef, value: &[u8]) -> Result<(), SecretError>;
    fn delete(&self, at: &SecretRef) -> Result<(), SecretError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SecretError(pub String);

impl fmt::Display for SecretError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "sandbox secret store: {}", self.0)
    }
}

impl std::error::Error for SecretError {}

pub fn sandbox_root_ca() -> SecretRef {
    SecretRef {
        scope: "cell".to_owned(),
        name: "sandbox-root-ca".to_owned(),
    }
}

pub fn bootstrap_token(instance: &str) -> SecretRef {
    SecretRef {
        scope: "deployment".to_owned(),
        name: format!("sandbox-bootstrap:{instance}"),
    }
}
