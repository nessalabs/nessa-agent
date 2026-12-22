use nessa_account_key_core::{next_upkeep_step, StoredRecovery, Upkeep, UpkeepStep};

use super::{keys::Open, line::Recorded, AccountKeys, Action, Initiator, VaultCode};
use crate::domain::{recovery_half, with_recovery, AccountKeyProblem};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upkept {
    Resting,
    MoreToDo,
    NeedsUnlock,
}

const MOST_STEPS: usize = 8;

impl AccountKeys {
    pub async fn keep_up(&self) -> Result<Upkept, AccountKeyProblem> {
        for _ in 0..MOST_STEPS {
            let (step, keys_left) = {
                let _turn = self.turn.lock().await;
                let mut open = self.open().await?;
                let step = self.upkeep_step(&mut open).await;
                (step, open.kept.keys_left())
            };
            match step {
                Ok(UpkeepStep::Rest) => return Ok(Upkept::Resting),
                Ok(UpkeepStep::LockKeysAgain) => self.lock_keys_again().await?,
                Ok(_) => {}
                Err(AccountKeyProblem::NeedsUnlock) => {
                    if keys_left {
                        self.lock_keys_again().await?;
                    }
                    return Ok(Upkept::NeedsUnlock);
                }
                Err(problem) => return Err(problem),
            }
        }
        Ok(Upkept::MoreToDo)
    }

    async fn upkeep_step(&self, open: &mut Open) -> Result<UpkeepStep, AccountKeyProblem> {
        let found = self.refresh(open).await?;
        let code = self.world.codes.current(open.line.generation).await?;
        let stored = match &found {
            Some(now) => recovery_half(&now.record)?,
            None => None,
        };
        let step = next_upkeep_step(Upkeep {
            is_in: found.is_some(),
            vault_has_code: code.is_some(),
            needs_locking: code.is_some_and(|code| code.needs_locking),
            stored: match (stored, code) {
                (None, _) => StoredRecovery::None,
                (Some(stored), Some(code)) if stored == code.half => StoredRecovery::ThisVaults,
                (Some(_), _) => StoredRecovery::Another,
            },
            keys_left: open.kept.keys_left(),
        });
        let session = open.line.session.clone();
        let generation = open.line.generation;
        let line = open.line.clone();
        let codes = &self.world.codes;
        match (step, code, stored) {
            (UpkeepStep::LockForThisVaultsCode, Some(code), _) => {
                self.audited(
                    &session,
                    Initiator::Upkeep,
                    Action::LockForRecoveryCode,
                    async |on| self.lock_for(&on, code, open).await,
                )
                .await?;
            }
            (UpkeepStep::ClearTheMark, Some(code), _) => {
                let work = async |_| {
                    line.still()?;
                    Ok(codes.locked(generation, &code.half).await?)
                };
                self.audited(&session, Initiator::Upkeep, Action::ClearRecoveryMark, work)
                    .await?;
            }
            (UpkeepStep::TakeTheStoredCode, _, Some(stored)) => {
                let work = async |_| {
                    line.still()?;
                    if codes.take(generation, &stored).await? {
                        Ok(())
                    } else {
                        Err(AccountKeyProblem::NeedsUnlock)
                    }
                };
                self.audited(&session, Initiator::Upkeep, Action::TakeRecoveryCode, work)
                    .await?;
            }
            _ => {}
        }
        Ok(step)
    }

    async fn lock_for(
        &self,
        on: &Recorded,
        code: VaultCode,
        open: &mut Open,
    ) -> Result<(), AccountKeyProblem> {
        self.change(on, open, |now, _| {
            if recovery_half(&now.record)? == Some(code.half) {
                return Ok(None);
            }
            Ok(Some(with_recovery(
                &*self.world.entropy,
                &now.record,
                &now.secret,
                &code.half,
            )?))
        })
        .await
        .map(|_| ())
    }
}
