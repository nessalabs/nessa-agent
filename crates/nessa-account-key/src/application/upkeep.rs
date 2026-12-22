use nessa_account_key_core::{next_upkeep_step, StoredRecovery, Upkeep, UpkeepStep};

use super::{keys::Open, AccountKeys, Action, Initiator, VaultCode};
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
            let step = {
                let _turn = self.turn.lock().await;
                let mut open = self.open().await?;
                self.upkeep_step(&mut open).await?
            };
            match step {
                Some(Upkept::MoreToDo) => {}
                Some(done) => return Ok(done),
                None => self.lock_keys_again().await?,
            }
        }
        Ok(Upkept::MoreToDo)
    }

    async fn upkeep_step(&self, open: &mut Open) -> Result<Option<Upkept>, AccountKeyProblem> {
        let found = self.refresh(open).await?;
        let code = self.world.codes.current(open.generation).await?;
        let stored = match &found {
            Some(now) => recovery_half(&now.record)?,
            None => None,
        };
        let step = next_upkeep_step(Upkeep {
            change_waits: false,
            is_in: found.is_some(),
            vault_has_code: code.is_some(),
            needs_locking: code.is_some_and(|code| code.needs_locking),
            stored: match (stored, code) {
                (None, _) => StoredRecovery::None,
                (Some(stored), Some(code)) if stored == code.half => StoredRecovery::ThisVaults,
                (Some(_), _) => StoredRecovery::Another,
            },
            keys_left: open.kept.keys_left,
        });
        let session = open.session.clone();
        match (step, code, stored) {
            (UpkeepStep::LockForThisVaultsCode, Some(code), _) => {
                self.audited(
                    &session,
                    Initiator::Upkeep,
                    Action::LockForRecoveryCode,
                    self.lock_for(open, code),
                )
                .await?;
                Ok(Some(Upkept::MoreToDo))
            }
            (UpkeepStep::ClearTheMark, Some(code), _) => {
                self.world.codes.locked(open.generation, &code.half).await?;
                Ok(Some(Upkept::MoreToDo))
            }
            (UpkeepStep::TakeTheStoredCode, _, Some(stored)) => {
                let took = self
                    .audited(
                        &session,
                        Initiator::Upkeep,
                        Action::TakeRecoveryCode,
                        async { Ok(self.world.codes.take(open.generation, &stored).await?) },
                    )
                    .await?;
                if took {
                    return Ok(Some(Upkept::MoreToDo));
                }
                Ok(if open.kept.keys_left {
                    None
                } else {
                    Some(Upkept::NeedsUnlock)
                })
            }
            (UpkeepStep::LockKeysAgain, ..) => Ok(None),
            _ => Ok(Some(Upkept::Resting)),
        }
    }

    async fn lock_for(&self, open: &mut Open, code: VaultCode) -> Result<(), AccountKeyProblem> {
        self.change(open, |now| {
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
