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
use std::{
    panic::AssertUnwindSafe,
    sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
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
    /// Fingerprints were added or removed since the passphrase was saved. Only
    /// a fingerprint reader can tell.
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

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn stage_keeps_passphrases(stage: &str) -> bool {
    stage != "ci"
}

enum Write {
    Save {
        passphrase: Zeroizing<String>,
        only_if_kept: bool,
    },
    Forget {
        gone: Option<mpsc::SyncSender<()>>,
    },
    #[cfg(test)]
    Flush(mpsc::SyncSender<()>),
}

#[derive(Default)]
struct Kept {
    asked: u64,
    written: u64,
    kept: Option<bool>,
}

/// The one owner of whether a copy is kept, and of every write to it. See
/// `docs/state/services/gateway/local-vault.md`, Touch ID unlock.
pub struct KeptPassphrase {
    store: Arc<dyn BiometricStore>,
    writes: mpsc::Sender<(u64, Write)>,
    state: Arc<Mutex<Kept>>,
}

fn lock(state: &Mutex<Kept>) -> MutexGuard<'_, Kept> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn write(store: &dyn BiometricStore, state: &Mutex<Kept>, turn: u64, write: Write) {
    let gone = match write {
        Write::Save {
            passphrase,
            only_if_kept,
        } => {
            let _ = std::panic::catch_unwind(AssertUnwindSafe(|| {
                if store.available() && (!only_if_kept || store.saved()) {
                    let _ = store.save(&passphrase);
                }
            }));
            None
        }
        Write::Forget { gone } => {
            let _ = std::panic::catch_unwind(AssertUnwindSafe(|| store.forget()));
            gone
        }
        #[cfg(test)]
        Write::Flush(done) => {
            let _ = done.send(());
            return;
        }
    };
    let held = std::panic::catch_unwind(AssertUnwindSafe(|| store.saved())).ok();
    {
        let mut now = lock(state);
        now.written = turn;
        if now.asked == turn {
            now.kept = held;
        }
    }
    if let Some(gone) = gone {
        let _ = gone.send(());
    }
}

impl KeptPassphrase {
    pub fn new(store: Arc<dyn BiometricStore>) -> Self {
        let (writes, asked) = mpsc::channel::<(u64, Write)>();
        let state = Arc::new(Mutex::new(Kept::default()));
        let writer = (store.clone(), state.clone());
        let spawned = std::thread::Builder::new()
            .name("kept-passphrase".into())
            .spawn(move || {
                let (store, state) = writer;
                for (turn, asked) in asked {
                    write(&*store, &state, turn, asked);
                }
            });
        let store: Arc<dyn BiometricStore> = match spawned {
            Ok(_) => store,
            Err(error) => {
                tracing::warn!(%error, "the kept passphrase writer did not start; Touch ID is off");
                if let Err(error) = std::thread::Builder::new()
                    .name("kept-passphrase-off".into())
                    .spawn(move || store.forget())
                {
                    tracing::warn!(%error, "a kept passphrase may be left in the keychain");
                }
                Arc::new(NoBiometrics)
            }
        };
        Self {
            store,
            writes,
            state,
        }
    }
    fn available(&self) -> bool {
        self.store.available()
    }
    fn release(&self) -> (Result<Zeroizing<String>, BiometricFailure>, Option<u64>) {
        let read = {
            let now = lock(&self.state);
            (now.written == now.asked).then_some(now.asked)
        };
        (self.store.release(), read)
    }
    fn ask(&self, mut now: MutexGuard<'_, Kept>, write: Write, leaves: Option<bool>) -> bool {
        let turn = now.asked + 1;
        if self.writes.send((turn, write)).is_err() {
            return false;
        }
        now.asked = turn;
        if leaves.is_some() {
            now.kept = leaves;
        }
        true
    }
    fn forget_read(&self, read: Option<u64>) {
        let now = lock(&self.state);
        if read.is_some_and(|read| now.asked == read) {
            self.ask(now, Write::Forget { gone: None }, Some(false));
        }
    }
    fn forget_and_wait(&self) {
        let (gone, dropped) = mpsc::sync_channel(1);
        let now = lock(&self.state);
        if self.ask(now, Write::Forget { gone: Some(gone) }, Some(false)) {
            let _ = dropped.recv();
        }
    }
    fn save(&self, passphrase: Zeroizing<String>, only_if_kept: bool) {
        self.ask(
            lock(&self.state),
            Write::Save {
                passphrase,
                only_if_kept,
            },
            (!only_if_kept).then_some(true),
        );
    }
    fn status(&self) -> serde_json::Value {
        let available = self.store.available();
        let (pending, asked) = {
            let now = lock(&self.state);
            (
                (now.written != now.asked).then(|| now.kept.unwrap_or(false)),
                now.asked,
            )
        };
        let saved = pending.unwrap_or_else(|| {
            let held = self.store.saved();
            let mut now = lock(&self.state);
            if now.asked == asked && now.written == asked {
                now.kept = Some(held);
            }
            held
        });
        serde_json::json!({ "available": available, "saved": available && saved })
    }
    #[cfg(test)]
    pub fn flush(&self) {
        let (done, flushed) = mpsc::sync_channel(1);
        if self.writes.send((0, Write::Flush(done))).is_ok() {
            let _ = flushed.recv();
        }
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
                pending.forget_and_wait();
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
            let (released, read) = tokio::task::spawn_blocking(move || pending.release())
                .await
                .map_err(|_| BiometricRefusal::Biometric(BiometricFailure::Unavailable))?;
            let passphrase = match released {
                Ok(passphrase) => passphrase,
                Err(failure) => {
                    if matches!(
                        failure,
                        BiometricFailure::Changed | BiometricFailure::Missing
                    ) {
                        store.forget_read(read);
                    }
                    return Err(BiometricRefusal::Biometric(failure));
                }
            };
            let reply = execute(
                vault,
                Command {
                    operation: Operation::Unlock,
                    passphrase: Some(passphrase),
                    code: None,
                    remember: false,
                },
                deadline,
            )
            .await
            .map_err(BiometricRefusal::Vault)?;
            if refusal_code(&reply) == Some("vault_wrong_passphrase") {
                // Changed elsewhere (another app session, a lost change
                // reply): the copy can never unlock again.
                store.forget_read(read);
            }
            Ok(reply)
        }
    }
}

/// After a typed-passphrase command: save on a requested, accepted unlock or
/// setup; replace on a change the gateway made while a copy is saved. Only
/// asks the writer, so the window's answer does not wait for the OS store
/// (`nothing_but_a_turn_off_waits_for_a_stuck_keychain`). A
/// store failure never turns the vault's answer into a failure; the next
/// status read after the writer is done simply says nothing is saved.
pub fn settle_biometric(
    store: &KeptPassphrase,
    operation: &Operation,
    remember: bool,
    passphrase: Option<Zeroizing<String>>,
    reply: &serde_json::Value,
) {
    let Some(passphrase) = passphrase else { return };
    let accepted = reply["ok"] == true && reply["status"]["state"] == "unlocked";
    let changed =
        reply["ok"] == true || refusal_code(reply) == Some("vault_changed_audit_unavailable");
    let save = match operation {
        Operation::Unlock | Operation::Setup => remember && accepted,
        Operation::ChangePassphrase => changed,
        Operation::Status
        | Operation::Lock
        | Operation::MakeRecoveryCode
        | Operation::ConfirmRecoveryCode
        | Operation::UnlockWithRecoveryCode => false,
    };
    if save {
        store.save(passphrase, matches!(operation, Operation::ChangePassphrase));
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
