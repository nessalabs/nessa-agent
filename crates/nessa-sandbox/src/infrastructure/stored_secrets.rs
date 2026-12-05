use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    application::{SandboxError, SandboxSecrets, SecretSource, SecretValue},
    domain::SecretRef,
};

pub struct StoredSecrets(pub Arc<dyn SandboxSecrets>);

#[async_trait]
impl SecretSource for StoredSecrets {
    async fn reveal(&self, secret: &SecretRef) -> Result<SecretValue, SandboxError> {
        let bytes = self
            .0
            .read(secret)
            .map_err(|error| SandboxError::Unavailable(error.0))?
            .ok_or_else(|| SandboxError::InvalidSpec(format!("no secret {}", secret.name)))?;
        let text = std::str::from_utf8(&bytes).map_err(|_| {
            SandboxError::InvalidSpec(format!("secret {} is not text", secret.name))
        })?;
        Ok(SecretValue::new(text))
    }
}
