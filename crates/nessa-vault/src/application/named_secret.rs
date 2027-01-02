use std::sync::Arc;

use zeroize::Zeroizing;

use super::Vault;
use crate::domain::{EntryName, Failure, Status};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecretUnavailable {
    Locked,
    Unavailable,
}

pub trait SecretStore: Send + Sync {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable>;
    fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable>;
    fn delete(&self) -> Result<(), SecretUnavailable>;
    fn asks_the_person(&self) -> bool {
        false
    }
    fn was_ever_set_up(&self) -> bool {
        true
    }
}

pub struct VaultSecret {
    vault: Arc<Vault>,
    name: EntryName,
}

impl VaultSecret {
    pub fn new(vault: Arc<Vault>, name: EntryName) -> Self {
        Self { vault, name }
    }

    pub fn read_in(&self, generation: u64) -> Result<Option<Zeroizing<Vec<u8>>>, Failure> {
        self.vault
            .read_in(generation, &self.name)
            .map(|value| value.map(|secret| secret.into_zeroizing()))
    }

    pub fn write_in(&self, generation: u64, bytes: &[u8]) -> Result<(), Failure> {
        self.vault.write_in(generation, &self.name, bytes)
    }

    pub fn delete_in(&self, generation: u64) -> Result<(), Failure> {
        self.vault.delete_in(generation, &self.name)
    }
}

impl SecretStore for VaultSecret {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
        self.vault
            .read(&self.name)
            .map(|value| value.map(|secret| secret.into_zeroizing()))
            .map_err(secret_failure)
    }
    fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
        self.vault.write(&self.name, bytes).map_err(secret_failure)
    }
    fn delete(&self) -> Result<(), SecretUnavailable> {
        self.vault.delete(&self.name).map_err(secret_failure)
    }
    fn was_ever_set_up(&self) -> bool {
        self.vault.status() != Ok(Status::Unconfigured)
    }
}

fn secret_failure(problem: Failure) -> SecretUnavailable {
    if problem == Failure::Locked {
        SecretUnavailable::Locked
    } else {
        SecretUnavailable::Unavailable
    }
}
