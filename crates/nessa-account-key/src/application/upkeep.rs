use nessa_account_key_core::{
    new_code_waits, next_upkeep_step, StoredRecovery, Upkeep, UpkeepStep,
};

use super::{keys::Open, AccountKeys, Action, Initiator, VaultCode};
use crate::domain::{AccountKeyProblem, CodeHalves};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upkept {
    Resting,
    MoreToDo,
    NeedsUnlock,
}

const MOST_STEPS: usize = 8;

fn stored_recovery(code: Option<VaultCode>, stored: CodeHalves) -> StoredRecovery {
    if code.is_some_and(|code| code.halves == stored) {
        StoredRecovery::ThisVaults
    } else {
        StoredRecovery::Another
    }
}

pub(super) fn code_waits(code: Option<VaultCode>, stored: CodeHalves) -> bool {
    let needs_locking = code.is_some_and(|code| code.needs_locking);
    new_code_waits(code.is_some(), needs_locking, stored_recovery(code, stored))
}

impl AccountKeys {
    pub async fn keep_up(&self) -> Result<Upkept, AccountKeyProblem> {
        let holding = self.holds().await?;
        for _ in 0..MOST_STEPS {
            holding.may_go_on()?;
            let (step, keys_left) = {
                let _turn = self.turn.lock().await;
                let mut open = self.open(&holding).await?;
                let step = self.upkeep_step(&mut open).await;
                (step, open.kept.keys_left())
            };
            match step {
                Ok(UpkeepStep::Rest) => return Ok(Upkept::Resting),
                Ok(UpkeepStep::LockKeysAgain) => self.lock_keys_again(&holding).await?,
                Ok(_) => {}
                Err(AccountKeyProblem::NeedsUnlock) => {
                    if keys_left {
                        self.lock_keys_again(&holding).await?;
                    }
                    return Ok(Upkept::NeedsUnlock);
                }
                Err(problem) => return Err(problem),
            }
        }
        Ok(Upkept::MoreToDo)
    }

    async fn upkeep_step(&self, open: &mut Open) -> Result<UpkeepStep, AccountKeyProblem> {
        let Some(now) = self.refresh(open).await? else {
            return Ok(UpkeepStep::Rest);
        };
        let code = self.vault_code(&open.line).await?;
        let stored = now.code();
        let step = next_upkeep_step(Upkeep {
            is_in: true,
            vault_has_code: code.is_some(),
            needs_locking: code.is_some_and(|code| code.needs_locking),
            stored: stored_recovery(code, stored),
            keys_left: open.kept.keys_left(),
        });
        let generation = open.line.generation();
        let line = open.line.clone();
        let codes = &self.world.codes;
        match step {
            UpkeepStep::ClearTheMark => {
                let work = async |_| line.store(codes.locked(generation, &stored)).await;
                self.audited(&line, Initiator::Upkeep, Action::ClearRecoveryMark, work)
                    .await?;
            }
            UpkeepStep::TakeTheStoredCode => {
                let work = async |_| {
                    if line.store(codes.take(generation, &stored)).await? {
                        Ok(())
                    } else {
                        Err(AccountKeyProblem::NeedsUnlock)
                    }
                };
                self.audited(&line, Initiator::Upkeep, Action::TakeRecoveryCode, work)
                    .await?;
            }
            UpkeepStep::LockKeysAgain | UpkeepStep::Rest => {}
        }
        Ok(step)
    }
}
