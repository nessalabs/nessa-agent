//! Authenticated vault control. No command returns a secret value or encryption key.
use super::{
    socket::{failure, success},
    state::ProductRouteState,
};
use crate::vault::application::{verify_and_retire, Migration, MigrationSnapshot};
use nessa_auth::application::session::AuthenticatedSession;
use nessa_protocol::{
    product::generated::{
        VaultPassphraseChangeState, VaultPassphraseChangeStatus, VaultPassphraseParams,
        VaultRecoveryCode, VaultRecoveryCodeParams, VaultState, VaultStatus,
    },
    protocol::{OutgoingMessage, RequestFrame},
};
use nessa_vault::{
    application::{Caller, ChangeReceipt, Lease, Session, Standing, Vault},
    domain::{ChangePublication, Failure, Passphrase, RecoveryCode, Status},
};
use serde_json::{json, Value};
use std::sync::Arc;
use zeroize::Zeroizing;
/// Composed before providers so onboarding can create the vault independently.
pub struct VaultRoutes {
    pub vault: Arc<Vault>,
    pub migration: Arc<dyn Migration>,
    pub key_store: KeyStoreProbe,
}
/// Asks the key store whether it answers, one question at a time.
pub struct KeyStoreProbe(Arc<tokio::sync::Semaphore>);
impl Default for KeyStoreProbe {
    fn default() -> Self {
        Self(Arc::new(tokio::sync::Semaphore::new(1)))
    }
}
/// A key store that takes longer than this has none to offer now.
const KEY_STORE_ANSWER: std::time::Duration = std::time::Duration::from_secs(1);
/// The answer only offers a choice, so a stalled store reads as none. Its one
/// blocked worker keeps the permit, and no other piles up behind it.
async fn takes_short_password(routes: &VaultRoutes) -> bool {
    let vault = routes.vault.clone();
    let asked = async {
        let permit = routes.key_store.0.clone().acquire_owned().await.ok()?;
        tokio::task::spawn_blocking(move || {
            let answer = vault.takes_short_password();
            drop(permit);
            answer
        })
        .await
        .ok()
    };
    matches!(
        nessa_timer::clock::timeout(KEY_STORE_ANSWER, asked).await,
        Ok(Some(true))
    )
}
/// Unique connection-owner guard. Request state contains only its non-owning lease.
pub(super) struct ConnectionVault {
    session: Session,
    github: Option<Arc<super::GithubRoutes>>,
}
impl ConnectionVault {
    pub(super) fn attach(
        state: &mut ProductRouteState,
        session: &AuthenticatedSession,
    ) -> Option<Self> {
        let vault = state.accounts.vault.as_ref()?;
        let context = session.context();
        let owner = vault.vault.session(
            uuid::Uuid::new_v4().to_string(),
            Caller {
                principal: context.principal_id().as_str().to_owned(),
                credential: context.credential_id().as_str().to_owned(),
            },
        );
        state.accounts.vault_lease = Some(owner.lease());
        Some(Self {
            session: owner,
            github: state.accounts.github.clone(),
        })
    }
    pub(super) fn close(&mut self) {
        if self.session.close().is_err() {
            tracing::error!("vault key cleared but connection-close audit failed");
        }
        if let Some(github) = &self.github {
            if github.connections.clear_locked().is_err() {
                tracing::error!("vault sealed but GitHub cleanup audit failed");
            }
        }
    }
}
impl Drop for ConnectionVault {
    fn drop(&mut self) {
        self.close();
    }
}
pub(super) async fn dispatch(
    state: &ProductRouteState,
    mut frame: RequestFrame,
) -> OutgoingMessage {
    let Some(routes) = state.accounts.vault.as_ref() else {
        return failure(&frame.id, "vault_unavailable");
    };
    let Some(lease) = state.accounts.vault_lease.clone() else {
        return failure(&frame.id, "vault_session_closed");
    };
    if frame.method == "vault.changePassphrase" {
        return change_passphrase(state, routes.clone(), lease, frame).await;
    }
    let operation = match Operation::read(&mut frame) {
        Ok(operation) => operation,
        Err(problem) => return failure(&frame.id, problem),
    };
    let opens = operation.opens();
    let asks = matches!(operation, Operation::Status);
    let vault = routes.clone();
    // Whatever left the vault locked, what it had opened is forgotten with it.
    let (result, sealed) = tokio::task::spawn_blocking(move || {
        let result = run(&vault, &lease, operation);
        (result, !asks && !vault.vault.is_unlocked())
    })
    .await
    .unwrap_or((Err(Failure::Unavailable), true));
    let cleanup = state
        .accounts
        .github
        .as_ref()
        .filter(|_| sealed)
        .map(|github| github.connections.clear_locked())
        .transpose();
    if cleanup.is_err() && result.is_ok() {
        return failure(&frame.id, "vault_audit_unavailable");
    }
    match result {
        Ok(Reply::Code(made)) => success(&frame.id, &made),
        Ok(Reply::Standing(standing)) => {
            if opens {
                if let Some(github) = &state.accounts.github {
                    if github.connections.restore().await.is_err() {
                        tracing::warn!(
                            "vault unlocked; saved GitHub connection could not be restored"
                        );
                    }
                }
            }
            let short_password = takes_short_password(routes).await;
            success(&frame.id, &status(&standing, short_password))
        }
        Err(problem) => failure(&frame.id, code(problem)),
    }
}
fn status(standing: &Standing, short_password: bool) -> VaultStatus {
    VaultStatus {
        state: match standing.status {
            Status::Unconfigured => VaultState::Unconfigured,
            Status::Locked => VaultState::Locked,
            Status::Unlocked => VaultState::Unlocked,
        },
        short_password,
        retry_after_seconds: standing
            .retry_after_seconds
            .min(nessa_vault::contract::MAXIMUM_COOLDOWN_SECONDS as u64),
        recovery_code_set_at: standing.recovery_code_set_at_unix_ms,
    }
}
/// Cleanup belongs to the blocking attempt, so dropping its response future does
/// not leave an admitted change's old GitHub cache awaiting another request.
async fn change_passphrase(
    state: &ProductRouteState,
    routes: Arc<VaultRoutes>,
    lease: Lease,
    mut frame: RequestFrame,
) -> OutgoingMessage {
    let Ok(params) = serde_json::from_value::<VaultPassphraseParams>(std::mem::replace(
        &mut frame.params,
        json!({}),
    )) else {
        return failure(&frame.id, "invalid_request");
    };
    let passphrase = match Passphrase::new(params.passphrase) {
        Ok(value) => value,
        Err(problem) => return failure(&frame.id, code(problem)),
    };
    let github = state.accounts.github.clone();
    let result = tokio::task::spawn_blocking(move || {
        let changed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            routes.vault.change_passphrase(&lease, passphrase)
        }));
        let cleanup_failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            github
                .as_ref()
                .is_some_and(|github| github.connections.clear_locked().is_err())
        }))
        .unwrap_or(true);
        match changed {
            Ok(Ok(receipt)) => change_result(&receipt, cleanup_failed),
            Ok(Err(problem)) => Err(code(problem)),
            Err(_) => Err(if cleanup_failed {
                "vault_change_not_confirmed_audit_unavailable"
            } else {
                "vault_change_not_confirmed"
            }),
        }
    })
    .await
    .unwrap_or(Err("vault_change_not_confirmed"));
    match result {
        Ok(()) => success(
            &frame.id,
            &VaultPassphraseChangeStatus {
                state: VaultPassphraseChangeState::Locked,
            },
        ),
        Err(code) => failure(&frame.id, code),
    }
}
fn change_result(receipt: &ChangeReceipt, cleanup_failed: bool) -> Result<(), &'static str> {
    match (
        receipt.publication(),
        receipt.audit_failed() || cleanup_failed,
    ) {
        (ChangePublication::Committed, false) => Ok(()),
        (ChangePublication::Committed, true) => Err("vault_changed_audit_unavailable"),
        (ChangePublication::Unchanged(_), false) => Err("vault_change_unchanged"),
        (ChangePublication::Unchanged(_), true) => Err("vault_change_unchanged_audit_unavailable"),
        (ChangePublication::Uncertain(_), false) => Err("vault_change_not_confirmed"),
        (ChangePublication::Uncertain(_), true) => {
            Err("vault_change_not_confirmed_audit_unavailable")
        }
    }
}
enum Operation {
    Status,
    Lock,
    Setup(Passphrase),
    Unlock(Passphrase),
    UnlockWithCode(RecoveryCode),
    MakeCode,
    ConfirmCode(RecoveryCode),
}
impl Operation {
    fn read(frame: &mut RequestFrame) -> Result<Self, &'static str> {
        let params = std::mem::replace(&mut frame.params, json!({}));
        let empty = |operation| {
            if params == json!({}) {
                Ok(operation)
            } else {
                Err("invalid_request")
            }
        };
        match frame.method.as_str() {
            "vault.status" => empty(Self::Status),
            "vault.lock" => empty(Self::Lock),
            "vault.makeRecoveryCode" => empty(Self::MakeCode),
            "vault.setup" => typed_password(params).map(Self::Setup),
            "vault.unlock" => typed_password(params).map(Self::Unlock),
            "vault.unlockWithRecoveryCode" => typed_code(params).map(Self::UnlockWithCode),
            "vault.confirmRecoveryCode" => typed_code(params).map(Self::ConfirmCode),
            _ => Err("unknown_method"),
        }
    }
    fn opens(&self) -> bool {
        matches!(
            self,
            Self::Setup(_) | Self::Unlock(_) | Self::UnlockWithCode(_)
        )
    }
}
fn typed_password(params: Value) -> Result<Passphrase, &'static str> {
    let params: VaultPassphraseParams =
        serde_json::from_value(params).map_err(|_| "invalid_request")?;
    Passphrase::new(params.passphrase).map_err(code)
}
fn typed_code(params: Value) -> Result<RecoveryCode, &'static str> {
    let params: VaultRecoveryCodeParams =
        serde_json::from_value(params).map_err(|_| "invalid_request")?;
    RecoveryCode::read(&Zeroizing::new(params.code)).map_err(code)
}
enum Reply {
    Standing(Standing),
    Code(VaultRecoveryCode),
}
fn run(routes: &VaultRoutes, lease: &Lease, operation: Operation) -> Result<Reply, Failure> {
    let vault = &routes.vault;
    let unread = match operation {
        Operation::ConfirmCode(_) => Failure::RecoveryCodeNotConfirmed,
        _ => Failure::Unavailable,
    };
    let moved = match operation {
        Operation::Status => {
            return vault.standing().map(Reply::Standing);
        }
        Operation::Lock => vault.lock(lease),
        Operation::MakeCode => {
            return vault.make_recovery_code(lease).map(|code| {
                Reply::Code(VaultRecoveryCode {
                    code: code.written().to_string(),
                })
            })
        }
        Operation::ConfirmCode(code) => vault.confirm_recovery_code(lease, &code),
        Operation::Setup(passphrase) => open(routes, lease, |snapshot| {
            if snapshot
                .required()
                .iter()
                .any(|name| !snapshot.entries().iter().any(|(entry, _)| entry == name))
            {
                return Err(Failure::MigrationUnavailable);
            }
            vault.create(lease, passphrase, snapshot.entries())
        }),
        Operation::Unlock(passphrase) => open(routes, lease, |_| vault.unlock(lease, passphrase)),
        Operation::UnlockWithCode(code) => {
            open(routes, lease, |_| vault.unlock_with_code(lease, code))
        }
    };
    moved?;
    // What was done stands. When its answer can't be read, the vault is left locked,
    // which is what the refusal means.
    vault.standing().map(Reply::Standing).map_err(|_| {
        let _ = vault.lock(lease);
        unread
    })
}
fn open(
    routes: &VaultRoutes,
    lease: &Lease,
    prove: impl FnOnce(&dyn MigrationSnapshot) -> Result<Status, Failure>,
) -> Result<Status, Failure> {
    let snapshot = routes.migration.capture()?;
    let opened = prove(snapshot.as_ref())?;
    if let Err(problem) = verify_and_retire(&routes.vault, snapshot.as_ref()) {
        let _ = routes.vault.lock(lease);
        return Err(problem);
    }
    Ok(opened)
}
pub fn code(problem: Failure) -> &'static str {
    match problem {
        Failure::Locked => "vault_locked",
        Failure::PassphrasePolicy => "vault_passphrase_policy",
        Failure::WrongPassphrase => "vault_wrong_passphrase",
        Failure::Busy => "vault_busy",
        Failure::Cooldown => "vault_cooldown",
        Failure::SessionClosed => "vault_session_closed",
        Failure::SessionOwned => "vault_session_owned",
        Failure::AlreadyConfigured => "vault_already_configured",
        Failure::Capacity => "vault_capacity",
        Failure::AuditUnavailable => "vault_audit_unavailable",
        Failure::MigrationUnavailable => "vault_migration_unavailable",
        Failure::DeviceKeyMissing => "vault_device_key_missing",
        Failure::DeviceKeyUnavailable => "vault_device_key_unavailable",
        Failure::RecoveryCodeNeeded => "vault_recovery_code_needed",
        Failure::RecoveryCodeMistyped => "vault_recovery_code_invalid",
        Failure::WrongRecoveryCode => "vault_wrong_recovery_code",
        Failure::RecoveryCodeNotConfirmed => "vault_recovery_code_not_confirmed",
        Failure::PasswordChangeNeeded => "vault_password_change_needed",
        Failure::InvalidEntry | Failure::Unavailable => "vault_unavailable",
    }
}
