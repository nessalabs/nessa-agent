//! Unlocking the vault with a fingerprint instead of typing its passphrase.
//!
//! The gateway only knows passphrases, so the host keeps the person's
//! passphrase in the OS credential store and hands it to the vault child only
//! after the fingerprint check passes. The check, not the store, is the gate:
//! [`BiometricStore::release`] shows the system prompt first and reads the
//! secret only after it succeeds, and it refuses a secret saved under a
//! different set of enrolled fingerprints.
//!
//! What may hold the passphrase follows one rule: only an unlock the gateway
//! just accepted saves it, and only a passphrase change the gateway just made
//! replaces it. Anything the gateway refuses as a wrong passphrase is dropped,
//! so a stale copy costs at most one refused attempt.
use super::{execute, Command, Failure, Operation, VaultConnection};
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Duration};
use zeroize::Zeroizing;

/// Why the fingerprint path did not produce a passphrase. Every one of them
/// leaves the passphrase form as the way in.
/// Only a real fingerprint reader (macOS) can answer cancelled, changed or
/// missing; elsewhere `NoBiometrics` only ever answers unavailable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum BiometricFailure {
    /// No fingerprint reader, none enrolled, locked out, or the store refused.
    #[serde(rename = "biometric_unavailable")]
    Unavailable,
    /// The person dismissed the prompt or chose to type the passphrase.
    #[serde(rename = "biometric_cancelled")]
    Cancelled,
    /// Fingerprints were added or removed since the passphrase was saved; the
    /// saved copy has been dropped. Only a fingerprint reader can tell.
    #[serde(rename = "biometric_changed")]
    Changed,
    /// Nothing is saved.
    #[serde(rename = "biometric_missing")]
    Missing,
}

/// The OS credential store and fingerprint reader, as one port. Composition
/// supplies the macOS Keychain + LocalAuthentication adapter, or a store that
/// is never available; tests substitute it.
pub trait BiometricStore: Send + Sync {
    /// Whether this device can check a fingerprint now. Never prompts.
    fn available(&self) -> bool;
    /// Whether a passphrase is saved. Never prompts and never reads the secret.
    fn saved(&self) -> bool;
    /// Save (or replace) the passphrase, bound to the fingerprints enrolled now.
    fn save(&self, passphrase: &str) -> Result<(), BiometricFailure>;
    /// Show the fingerprint prompt; only once it passes, read the passphrase.
    /// Blocks until the person answers the prompt.
    fn release(&self) -> Result<Zeroizing<String>, BiometricFailure>;
    /// Drop any saved passphrase. Dropping nothing is not a failure.
    fn forget(&self);
}

/// A device without a fingerprint reader, or a platform without this support.
pub struct NoBiometrics;
impl BiometricStore for NoBiometrics {
    fn available(&self) -> bool {
        false
    }
    fn saved(&self) -> bool {
        false
    }
    fn save(&self, _: &str) -> Result<(), BiometricFailure> {
        Err(BiometricFailure::Unavailable)
    }
    fn release(&self) -> Result<Zeroizing<String>, BiometricFailure> {
        Err(BiometricFailure::Unavailable)
    }
    fn forget(&self) {}
}

/// Whether an app at `stage` may keep the passphrase in the OS credential
/// store. The `ci` stage is automation's: its gateways and vaults are thrown
/// away with the run, and its window can run under a home of its own (the
/// demo's does), where the person's login keychain cannot be found and macOS
/// stops on a dialog. So a `ci` app never offers Touch ID and never touches
/// the keychain; every other stage can.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn stage_keeps_passphrases(stage: &str) -> bool {
    stage != "ci"
}

/// The kept copy, with one ordering boundary for every write to it. A change
/// replacing the copy checks "is one kept?" and saves under the same lock a
/// Settings "turn off" takes, so a forget that lands between them cannot be
/// undone by the save that follows. A status read takes it too, so it never
/// answers from before a save that was already under way.
pub struct KeptPassphrase {
    store: Arc<dyn BiometricStore>,
    writes: Arc<tokio::sync::Mutex<()>>,
}
impl KeptPassphrase {
    pub fn new(store: Arc<dyn BiometricStore>) -> Self {
        Self {
            store,
            writes: Arc::new(tokio::sync::Mutex::new(())),
        }
    }
    fn available(&self) -> bool {
        self.store.available()
    }
    fn release(&self) -> Result<Zeroizing<String>, BiometricFailure> {
        self.store.release()
    }
    /// Blocking: call from a blocking task only.
    fn forget(&self) {
        let _order = self.writes.blocking_lock();
        self.store.forget();
    }
    /// Save where a reader can guard it; `only_if_kept` replaces and never
    /// creates. The caller already holds the write order.
    fn save_ordered(&self, passphrase: &str, only_if_kept: bool) {
        if self.store.available() && (!only_if_kept || self.store.saved()) {
            let _ = self.store.save(passphrase);
        }
    }
    /// Blocking: call from a blocking task only.
    fn status(&self) -> serde_json::Value {
        let _order = self.writes.blocking_lock();
        let available = self.store.available();
        serde_json::json!({ "available": available, "saved": available && self.store.saved() })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BiometricOperation {
    Status,
    Unlock,
    Forget,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BiometricCommand {
    pub operation: BiometricOperation,
}

/// What the window learns: a vault refusal, or why no fingerprint unlock ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum BiometricRefusal {
    Vault(Failure),
    Biometric(BiometricFailure),
}

/// `status` and `forget` answer `{available, saved}`; `unlock` answers the
/// vault's own reply, exactly as `vault_command` would for a typed passphrase.
pub async fn execute_biometric(
    vault: Arc<dyn VaultConnection>,
    store: Arc<KeptPassphrase>,
    command: BiometricCommand,
    deadline: Duration,
) -> Result<serde_json::Value, BiometricRefusal> {
    match command.operation {
        BiometricOperation::Status => {
            let pending = store.clone();
            tokio::task::spawn_blocking(move || pending.status())
                .await
                .map_err(|_| BiometricRefusal::Vault(Failure::VaultUnavailable))
        }
        BiometricOperation::Forget => {
            let pending = store.clone();
            tokio::task::spawn_blocking(move || {
                pending.forget();
                pending.status()
            })
            .await
            .map_err(|_| BiometricRefusal::Vault(Failure::VaultUnavailable))
        }
        BiometricOperation::Unlock => {
            if !store.available() {
                return Err(BiometricRefusal::Biometric(BiometricFailure::Unavailable));
            }
            // The prompt waits on the person, so it is outside the vault
            // deadline, which ends the child connection when it expires.
            let pending = store.clone();
            let passphrase = tokio::task::spawn_blocking(move || pending.release())
                .await
                .map_err(|_| BiometricRefusal::Biometric(BiometricFailure::Unavailable))?
                .map_err(BiometricRefusal::Biometric)?;
            let reply = execute(
                vault,
                Command {
                    operation: Operation::Unlock,
                    passphrase: Some(passphrase),
                    remember: false,
                },
                deadline,
            )
            .await
            .map_err(BiometricRefusal::Vault)?;
            if refusal_code(&reply) == Some("vault_wrong_passphrase") {
                // Changed elsewhere (another app session, a lost change
                // reply): the copy can never unlock again.
                let pending = store.clone();
                let _ = tokio::task::spawn_blocking(move || pending.forget()).await;
            }
            Ok(reply)
        }
    }
}

/// After a typed-passphrase command: save on a requested, accepted unlock or
/// setup; replace on a change the gateway made while a copy is saved. A store
/// failure never turns the vault's answer into a failure; the next status
/// read simply says nothing is saved. Begins and finishes in one go, as a
/// test reads it; the command splits the two around its reply.
#[cfg(test)]
pub async fn settle_biometric(
    store: Arc<KeptPassphrase>,
    operation: &Operation,
    remember: bool,
    passphrase: Option<Zeroizing<String>>,
    reply: &serde_json::Value,
) {
    if let Some(settling) = begin_settle(store, operation, remember, passphrase, reply).await {
        settling.finish().await
    }
}

/// A save the vault's answer asked for, its place in the write order already
/// taken. The OS store can stop on a dialog of its own (a locked login
/// keychain, an item another build of the app saved, no keychain at all), so
/// the window's answer never waits for [`Settling::finish`]: the caller takes
/// the place, replies, and finishes after (`infrastructure/command.rs`). Any
/// status read or turn-off that comes after the reply queues behind it.
pub struct Settling {
    store: Arc<KeptPassphrase>,
    order: tokio::sync::OwnedMutexGuard<()>,
    passphrase: Zeroizing<String>,
    replace_only: bool,
}

/// Decides whether the reply calls for a save and, when it does, takes its
/// place in the write order. Waits only for a write already under way.
pub async fn begin_settle(
    store: Arc<KeptPassphrase>,
    operation: &Operation,
    remember: bool,
    passphrase: Option<Zeroizing<String>>,
    reply: &serde_json::Value,
) -> Option<Settling> {
    let passphrase = passphrase?;
    let accepted = reply["ok"] == true && reply["status"]["state"] == "unlocked";
    let changed =
        reply["ok"] == true || refusal_code(reply) == Some("vault_changed_audit_unavailable");
    let save = match operation {
        Operation::Unlock | Operation::Setup => remember && accepted,
        Operation::ChangePassphrase => changed,
        Operation::Status | Operation::Lock => false,
    };
    if !save {
        return None;
    }
    let order = store.writes.clone().lock_owned().await;
    Some(Settling {
        store,
        order,
        passphrase,
        replace_only: matches!(operation, Operation::ChangePassphrase),
    })
}

impl Settling {
    /// Runs the save, however long the OS store takes, then gives up the place.
    pub async fn finish(self) {
        let Self {
            store,
            order,
            passphrase,
            replace_only,
        } = self;
        let _ = tokio::task::spawn_blocking(move || {
            store.save_ordered(&passphrase, replace_only);
            drop(order);
        })
        .await;
    }
}

fn refusal_code(reply: &serde_json::Value) -> Option<&str> {
    if reply["ok"] == false {
        reply["code"].as_str()
    } else {
        None
    }
}

#[cfg(test)]
#[path = "../../../tests/vault/biometrics.rs"]
mod tests;
