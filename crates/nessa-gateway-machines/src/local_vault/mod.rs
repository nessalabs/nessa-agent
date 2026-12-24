use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use nessa_contract_machines::methods::{
    self, VaultConfirmRecoveryCode, VaultConfirmRecoveryCodeError, VaultCreate, VaultCreateError,
    VaultCreateRecoveryCode, VaultCreateRecoveryCodeError, VaultGetStatusError, VaultLock,
    VaultLockError, VaultSetPassphrase, VaultSetPassphraseError, VaultUnlock, VaultUnlockError,
    VaultUnlockWithRecoveryCode, VaultUnlockWithRecoveryCodeError,
};
use nessa_contract_machines::shapes::{
    VaultPassphraseChangeState, VaultPassphraseChangeStatus, VaultPassphraseParams,
    VaultRecoveryCode, VaultRecoveryCodeParams, VaultState, VaultStatus,
};
use nessa_gateway_frame::{
    Caller, Handle, OnConnection, Opened, PerConnection, Refused, Routes, UntilItEnds,
};
use nessa_github_access::GithubConnections;
use nessa_product_values::NoParams;
use nessa_timer::clock;
use nessa_vault::application::{Lease, Session, Standing, Vault};
use nessa_vault::contract::MAXIMUM_COOLDOWN_SECONDS;
use nessa_vault::domain::{Failure, Passphrase, RecoveryCode, Status};
use tokio::sync::Semaphore;
use zeroize::Zeroizing;

mod device_key;
mod legacy_github;
mod moved;
mod old_secrets;
mod refusals;
mod told_audit;

pub use device_key::SecretDeviceKeys;
pub use legacy_github::LegacyGithubMigration;
pub use old_secrets::{verify_and_retire, Migration, MigrationSnapshot};
pub use told_audit::ToldAudit;

use refusals::{change_refused, NotDone};

const KEY_STORE_ANSWER: Duration = Duration::from_secs(1);

pub trait OnVaultOpened: Send + Sync {
    fn opened(&self, lease: Lease);
}

#[derive(Clone)]
pub struct KeptVault {
    pub vault: Arc<Vault>,
    pub migration: Arc<dyn Migration>,
}

pub struct VaultArea {
    kept: Option<KeptVault>,
    github: Option<Arc<GithubConnections>>,
    on_opened: Option<Arc<dyn OnVaultOpened>>,
    leases: PerConnection<Lease>,
    asking_the_key_store: Arc<Semaphore>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Clears {
    WhenSealed,
    Always,
}

impl VaultArea {
    pub fn new(
        kept: Option<KeptVault>,
        github: Option<Arc<GithubConnections>>,
        on_opened: Option<Arc<dyn OnVaultOpened>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            kept,
            github,
            on_opened,
            leases: PerConnection::default(),
            asking_the_key_store: Arc::new(Semaphore::new(1)),
        })
    }

    pub fn routes(self: &Arc<Self>) -> Routes {
        Routes::new()
            .on::<methods::VaultGetStatus, _>(self)
            .on::<VaultCreate, _>(self)
            .on::<VaultUnlock, _>(self)
            .on::<VaultSetPassphrase, _>(self)
            .on::<VaultCreateRecoveryCode, _>(self)
            .on::<VaultConfirmRecoveryCode, _>(self)
            .on::<VaultUnlockWithRecoveryCode, _>(self)
            .on::<VaultLock, _>(self)
    }

    fn kept(&self) -> Result<&KeptVault, NotDone> {
        let kept = self.kept.as_ref();
        kept.ok_or(NotDone::nothing(Failure::Unavailable))
    }

    fn held_by(&self, caller: &Caller) -> Result<(KeptVault, Arc<Lease>), NotDone> {
        let kept = self.kept()?.clone();
        let lease = self.leases.find(caller.connection());
        let lease = lease.ok_or(NotDone::nothing(Failure::SessionClosed))?;
        Ok((kept, lease))
    }

    async fn takes_short_password(&self, vault: &Arc<Vault>) -> bool {
        let (vault, asking) = (vault.clone(), self.asking_the_key_store.clone());
        let asked = async {
            let turn = asking.acquire_owned().await.ok()?;
            let answered = nessa_telemetry::blocking(move || {
                let answer = vault.takes_short_password();
                drop(turn);
                answer
            });
            answered.await.ok()
        };
        let answered = clock::timeout(KEY_STORE_ANSWER, asked).await;
        matches!(answered, Ok(Some(true)))
    }

    async fn told(&self, vault: &Arc<Vault>, standing: Standing) -> VaultStatus {
        VaultStatus {
            state: match standing.status {
                Status::Unconfigured => VaultState::Unconfigured,
                Status::Locked => VaultState::Locked,
                Status::Unlocked => VaultState::Unlocked,
            },
            short_password: self.takes_short_password(vault).await,
            retry_after_seconds: standing
                .retry_after_seconds
                .min(MAXIMUM_COOLDOWN_SECONDS as u64),
            recovery_code_set_at_ms: standing.recovery_code_set_at_unix_ms,
        }
    }

    async fn attempt<Done: Send + 'static>(
        &self,
        caller: &Caller,
        clears: Clears,
        work: impl FnOnce(&KeptVault, &Lease) -> Result<Done, NotDone> + Send + 'static,
    ) -> Result<(Done, Cleaned), NotDone> {
        let (kept, lease) = self.held_by(caller)?;
        let github = self.github.clone();
        let attempted = nessa_telemetry::blocking(move || {
            let done = catch_unwind(AssertUnwindSafe(|| work(&kept, &lease)));
            let done = done.unwrap_or(Err(NotDone::unknown(Failure::Unavailable)));
            let clears = clears == Clears::Always || !kept.vault.is_unlocked();
            let cleaned = catch_unwind(AssertUnwindSafe(|| {
                let mut github = github.iter().filter(|_| clears);
                github.all(|github| github.clear_locked().is_ok())
            }));
            done.map(|done| (done, Cleaned(cleaned.unwrap_or(false))))
        });
        attempted
            .await
            .unwrap_or(Err(NotDone::unknown(Failure::Unavailable)))
    }

    async fn moves(
        &self,
        caller: &Caller,
        work: impl FnOnce(&KeptVault, &Lease) -> Result<Standing, NotDone> + Send + 'static,
    ) -> Result<Standing, NotDone> {
        let (standing, cleaned) = self.attempt(caller, Clears::WhenSealed, work).await?;
        cleaned.or(NotDone::unknown(Failure::AuditUnavailable))?;
        Ok(standing)
    }

    async fn opens(
        &self,
        caller: &Caller,
        work: impl FnOnce(&KeptVault, &Lease) -> Result<Standing, NotDone> + Send + 'static,
    ) -> Result<VaultStatus, NotDone> {
        let (kept, lease) = self.held_by(caller)?;
        let standing = self.moves(caller, work).await?;
        if let Some(on_opened) = &self.on_opened {
            on_opened.opened(Lease::clone(&lease));
        }
        if let Some(github) = &self.github {
            if github.restore().await.is_err() {
                tracing::warn!("vault unlocked; saved GitHub connection could not be restored");
            }
        }
        Ok(self.told(&kept.vault, standing).await)
    }
}

struct Cleaned(bool);

impl Cleaned {
    fn or(&self, failed: NotDone) -> Result<(), NotDone> {
        self.0.then_some(()).ok_or(failed)
    }
}

struct ConnectionVault {
    session: Session,
    github: Option<Arc<GithubConnections>>,
    kept: Option<UntilItEnds>,
}

impl Drop for ConnectionVault {
    fn drop(&mut self) {
        if self.session.close().is_err() {
            tracing::error!("vault key cleared but connection-close audit failed");
        }
        if let Some(github) = &self.github {
            if github.clear_locked().is_err() {
                tracing::error!("vault sealed but GitHub cleanup audit failed");
            }
        }
        drop(self.kept.take());
    }
}

impl OnConnection for VaultArea {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        let Some(kept) = &self.kept else {
            return Box::new(());
        };
        let session = kept.vault.session(
            uuid::Uuid::new_v4().to_string(),
            nessa_vault::application::Caller {
                principal: connection.principal.as_str().to_owned(),
                credential: connection.credential.as_str().to_owned(),
            },
        );
        let lease = self.leases.keep(connection.id, session.lease());
        Box::new(ConnectionVault {
            session,
            github: self.github.clone(),
            kept: Some(lease),
        })
    }
}

fn passphrase(params: VaultPassphraseParams) -> Result<Passphrase, NotDone> {
    Passphrase::new(params.passphrase).map_err(NotDone::nothing)
}

fn code(params: VaultRecoveryCodeParams) -> Result<RecoveryCode, NotDone> {
    RecoveryCode::read(&Zeroizing::new(params.code)).map_err(NotDone::nothing)
}

#[async_trait]
impl Handle<methods::VaultGetStatus> for VaultArea {
    async fn handle(
        &self,
        _: &Caller,
        NoParams {}: NoParams,
    ) -> Result<VaultStatus, Refused<VaultGetStatusError>> {
        let vault = self.kept()?.vault.clone();
        let asked = vault.clone();
        let standing = nessa_telemetry::blocking(move || asked.standing()).await;
        let standing = standing.unwrap_or(Err(Failure::Unavailable));
        let standing = standing.map_err(NotDone::nothing)?;
        Ok(self.told(&vault, standing).await)
    }
}

#[async_trait]
impl Handle<VaultCreate> for VaultArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: VaultPassphraseParams,
    ) -> Result<VaultStatus, Refused<VaultCreateError>> {
        let passphrase = passphrase(params)?;
        let opened = self.opens(caller, |kept, lease| moved::setup(kept, lease, passphrase));
        Ok(opened.await?)
    }
}

#[async_trait]
impl Handle<VaultUnlock> for VaultArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: VaultPassphraseParams,
    ) -> Result<VaultStatus, Refused<VaultUnlockError>> {
        let passphrase = passphrase(params)?;
        let opened = self.opens(caller, |kept, lease| moved::unlock(kept, lease, passphrase));
        Ok(opened.await?)
    }
}

#[async_trait]
impl Handle<VaultUnlockWithRecoveryCode> for VaultArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: VaultRecoveryCodeParams,
    ) -> Result<VaultStatus, Refused<VaultUnlockWithRecoveryCodeError>> {
        let code = code(params)?;
        let opened = self.opens(caller, |kept, lease| {
            moved::unlock_with_code(&kept.vault, lease, code)
        });
        Ok(opened.await?)
    }
}

#[async_trait]
impl Handle<VaultCreateRecoveryCode> for VaultArea {
    async fn handle(
        &self,
        caller: &Caller,
        NoParams {}: NoParams,
    ) -> Result<VaultRecoveryCode, Refused<VaultCreateRecoveryCodeError>> {
        let made = self.attempt(caller, Clears::WhenSealed, |kept, lease| {
            let made = kept.vault.make_recovery_code(lease);
            made.map_err(NotDone::nothing)
        });
        let (made, cleaned) = made.await?;
        cleaned.or(NotDone::nothing(Failure::AuditUnavailable))?;
        Ok(VaultRecoveryCode {
            code: made.written().to_string(),
        })
    }
}

#[async_trait]
impl Handle<VaultConfirmRecoveryCode> for VaultArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: VaultRecoveryCodeParams,
    ) -> Result<VaultStatus, Refused<VaultConfirmRecoveryCodeError>> {
        let code = code(params)?;
        let confirmed = self.moves(caller, move |kept, lease| {
            moved::confirm_code(&kept.vault, lease, &code)
        });
        let standing = confirmed.await?;
        Ok(self.told(&self.kept()?.vault, standing).await)
    }
}

#[async_trait]
impl Handle<VaultLock> for VaultArea {
    async fn handle(
        &self,
        caller: &Caller,
        NoParams {}: NoParams,
    ) -> Result<VaultStatus, Refused<VaultLockError>> {
        let locked = self.moves(caller, |kept, lease| moved::lock(&kept.vault, lease));
        let standing = locked.await?;
        Ok(self.told(&self.kept()?.vault, standing).await)
    }
}

#[async_trait]
impl Handle<VaultSetPassphrase> for VaultArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: VaultPassphraseParams,
    ) -> Result<VaultPassphraseChangeStatus, Refused<VaultSetPassphraseError>> {
        let passphrase = passphrase(params)?;
        let changed = self.attempt(caller, Clears::Always, |kept, lease| {
            Ok(moved::change_passphrase(&kept.vault, lease, passphrase))
        });
        let (changed, cleaned) = changed.await?;
        match change_refused(changed, !cleaned.0) {
            Some(refused) => Err(refused),
            None => Ok(VaultPassphraseChangeStatus {
                state: VaultPassphraseChangeState::Locked,
            }),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/local_vault/migration.rs"]
mod migration_tests;
