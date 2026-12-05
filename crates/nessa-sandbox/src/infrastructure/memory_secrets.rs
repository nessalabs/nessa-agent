use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard},
};

use zeroize::Zeroizing;

use crate::{
    application::{SandboxSecrets, SecretError},
    domain::SecretRef,
};

type Values = BTreeMap<SecretRef, Zeroizing<Vec<u8>>>;

#[derive(Clone, Default)]
pub struct MemorySandboxSecrets {
    values: Arc<Mutex<Values>>,
}

impl MemorySandboxSecrets {
    pub fn new() -> Self {
        Self::default()
    }

    fn values(&self) -> MutexGuard<'_, Values> {
        self.values
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl SandboxSecrets for MemorySandboxSecrets {
    fn read(&self, at: &SecretRef) -> Result<Option<Zeroizing<Vec<u8>>>, SecretError> {
        Ok(self.values().get(at).cloned())
    }

    fn write(&self, at: &SecretRef, value: &[u8]) -> Result<(), SecretError> {
        self.values()
            .insert(at.clone(), Zeroizing::new(value.to_vec()));
        Ok(())
    }

    fn delete(&self, at: &SecretRef) -> Result<(), SecretError> {
        self.values().remove(at);
        Ok(())
    }
}
