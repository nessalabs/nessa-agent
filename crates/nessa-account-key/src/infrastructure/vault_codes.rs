use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use nessa_cloud_sealing::SealingSecret;
use nessa_vault::application::{Lease, Vault};
use nessa_vault::domain::{Failure, RecoveryCode, RecoveryPublicKey};
use nessa_vault::infrastructure::RecoveryKey;

use super::sqlite::vault_problem;
use crate::application::{RecoveryCodes, StoreProblem, VaultCode};

#[derive(Clone)]
pub struct VaultCodes {
    vault: Arc<Vault>,
    lease: Arc<Mutex<Option<Lease>>>,
}

impl VaultCodes {
    #[must_use]
    pub fn new(vault: Arc<Vault>) -> Self {
        Self {
            vault,
            lease: Arc::default(),
        }
    }

    pub fn lend(&self, lease: Lease) -> bool {
        if !self.vault.is_open_for(&lease) {
            return false;
        }
        let mut lent = self.lease.lock().unwrap_or_else(PoisonError::into_inner);
        let is_new = !lent
            .as_ref()
            .is_some_and(|held| self.vault.is_open_for(held));
        *lent = Some(lease);
        is_new
    }

    fn lent(&self) -> Option<Lease> {
        let lent = self.lease.lock().unwrap_or_else(PoisonError::into_inner);
        lent.clone().filter(Lease::is_active)
    }

    fn still(&self, generation: u64) -> Result<(), StoreProblem> {
        if self.vault.unlocked_generation() == Some(generation) {
            Ok(())
        } else {
            Err(StoreProblem::Locked)
        }
    }

    fn code(&self, generation: u64) -> Result<Option<VaultCode>, StoreProblem> {
        let lock = self.vault.recovery().map_err(vault_problem)?;
        self.still(generation)?;
        Ok(lock.map(|lock| VaultCode {
            half: lock.public_key.0,
            needs_locking: lock.account_needs_locking,
        }))
    }

    fn takes(&self, generation: u64, half: &[u8; 32]) -> Result<bool, StoreProblem> {
        if self
            .code(generation)?
            .is_some_and(|code| code.half == *half)
        {
            return Ok(true);
        }
        let Some(lease) = self.lent() else {
            return Ok(false);
        };
        match self
            .vault
            .use_persons_code(&lease, generation, RecoveryPublicKey(*half))
        {
            Ok(()) => Ok(true),
            Err(Failure::SessionOwned | Failure::SessionClosed) => Ok(false),
            Err(problem) => Err(vault_problem(problem)),
        }
    }

    async fn run<Value: Send + 'static>(
        &self,
        work: impl FnOnce(&Self) -> Result<Value, StoreProblem> + Send + 'static,
    ) -> Result<Value, StoreProblem> {
        let codes = self.clone();
        tokio::task::spawn_blocking(move || work(&codes))
            .await
            .map_err(|_| StoreProblem::Unavailable)?
    }
}

#[async_trait]
impl RecoveryCodes for VaultCodes {
    async fn current(&self, generation: u64) -> Result<Option<VaultCode>, StoreProblem> {
        self.run(move |codes| codes.code(generation)).await
    }

    async fn locked(&self, generation: u64, half: &[u8; 32]) -> Result<bool, StoreProblem> {
        let half = RecoveryPublicKey(*half);
        self.run(move |codes| {
            codes.still(generation)?;
            codes.vault.account_locked(&half).map_err(vault_problem)
        })
        .await
    }

    async fn take(&self, generation: u64, half: &[u8; 32]) -> Result<bool, StoreProblem> {
        let half = *half;
        self.run(move |codes| codes.takes(generation, &half)).await
    }

    fn read(&self, typed: &str) -> Option<SealingSecret> {
        let code = RecoveryCode::read(typed).ok()?;
        let key = RecoveryKey::of(&code).ok()?;
        SealingSecret::read(key.private_key()).ok()
    }
}
