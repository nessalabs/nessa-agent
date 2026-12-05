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

/// One write, run by the writer in the order it was asked.
enum Write {
    /// `only_if_kept` replaces a copy and never creates one.
    Save {
        passphrase: Zeroizing<String>,
        only_if_kept: bool,
    },
    /// `seen` is the save count of the copy a fingerprint unlock read: the
    /// drop is for that copy only, so any save asked since skips it. `gone`
    /// hears back once the drop has run.
    Forget {
        seen: Option<u64>,
        gone: Option<mpsc::SyncSender<()>>,
    },
    #[cfg(test)]
    Flush(mpsc::SyncSender<()>),
}

/// What the writes still to run will leave.
#[derive(Default)]
struct Queued {
    count: usize,
    /// Kept or not once they all run; `None` when they leave it as it is.
    kept: Option<bool>,
    saves: u64,
}

/// The kept copy. One writer thread owns every write to the OS store, saves
/// and turn-offs alike, and runs them in the order they were asked, so a
/// turn-off is never undone by a save asked before it and never undoes one
/// asked after it. A fingerprint unlock reads the store outside that order,
/// so a drop it leads to names the copy it read, and the writer skips it once
/// any save was asked since. The OS store can stop on a dialog of its own (a
/// locked login keychain, an item another build of the app saved, no keychain
/// at all) for as long as the person leaves it, and that dialog holds any
/// write to the item, so only the person turning Touch ID off waits for the
/// writer: Settings answers once the copy is gone. Everything else asks and
/// returns at once, and a status read answers from what the queued writes
/// will leave. A save that fails, or is still queued when the app quits,
/// reads as not kept on the next read of the store.
pub struct KeptPassphrase {
    store: Arc<dyn BiometricStore>,
    writes: mpsc::Sender<Write>,
    queued: Arc<Mutex<Queued>>,
}

fn lock(queued: &Mutex<Queued>) -> MutexGuard<'_, Queued> {
    queued.lock().unwrap_or_else(PoisonError::into_inner)
}

fn run(store: &dyn BiometricStore, queued: &Mutex<Queued>, write: Write) {
    match write {
        Write::Save {
            passphrase,
            only_if_kept,
        } => {
            if store.available() && (!only_if_kept || store.saved()) {
                let _ = store.save(&passphrase);
            }
        }
        Write::Forget { seen, .. } => {
            if seen.is_none_or(|seen| lock(queued).saves == seen) {
                store.forget();
            }
        }
        #[cfg(test)]
        Write::Flush(done) => {
            let _ = done.send(());
        }
    }
}

/// Runs one write and counts it done, even when it panics. Its waiter hears
/// back only once it is counted, and only when it ran to the end.
fn run_counted(store: &dyn BiometricStore, queued: &Mutex<Queued>, mut write: Write) {
    let counted = matches!(write, Write::Forget { .. } | Write::Save { .. });
    let gone = match &mut write {
        Write::Forget { gone, .. } => gone.take(),
        _ => None,
    };
    let ran = std::panic::catch_unwind(AssertUnwindSafe(|| run(store, queued, write))).is_ok();
    if counted {
        let mut now = lock(queued);
        now.count = now.count.saturating_sub(1);
        if now.count == 0 {
            now.kept = None;
        }
    }
    if let (true, Some(gone)) = (ran, gone) {
        let _ = gone.send(());
    }
}

impl KeptPassphrase {
    pub fn new(store: Arc<dyn BiometricStore>) -> Self {
        let (writes, asked) = mpsc::channel::<Write>();
        let queued = Arc::new(Mutex::new(Queued::default()));
        let writer = (store.clone(), queued.clone());
        let spawned = std::thread::Builder::new()
            .name("kept-passphrase".into())
            .spawn(move || {
                let (store, queued) = writer;
                for write in asked {
                    run_counted(&*store, &queued, write);
                }
            });
        if let Err(error) = spawned {
            tracing::warn!(%error, "the kept passphrase writer did not start; writes run inline");
        }
        Self {
            store,
            writes,
            queued,
        }
    }
    fn available(&self) -> bool {
        self.store.available()
    }
    /// The fingerprint prompt and read, and the save count of the copy it
    /// read: `None` while any write is queued, since the read may predate it.
    fn release(&self) -> (Result<Zeroizing<String>, BiometricFailure>, Option<u64>) {
        let seen = {
            let now = lock(&self.queued);
            (now.count == 0).then_some(now.saves)
        };
        let released = self.store.release();
        let seen = seen.filter(|seen| {
            let now = lock(&self.queued);
            now.count == 0 && now.saves == *seen
        });
        (released, seen)
    }
    /// Without a writer, runs the write here.
    fn ask(&self, write: Write, leaves: Option<bool>) {
        let mut now = lock(&self.queued);
        now.count += 1;
        if leaves.is_some() {
            now.kept = leaves;
        }
        if matches!(write, Write::Save { .. }) {
            now.saves += 1;
        }
        if let Err(mpsc::SendError(write)) = self.writes.send(write) {
            drop(now);
            run_counted(&*self.store, &self.queued, write);
        }
    }
    /// Drops the copy a fingerprint unlock read, unless a save was asked
    /// since. Returns at once.
    fn forget_seen(&self, seen: Option<u64>) {
        if let Some(seen) = seen {
            self.ask(
                Write::Forget {
                    seen: Some(seen),
                    gone: None,
                },
                None,
            );
        }
    }
    /// Blocks until the writer has dropped the copy: run it off the async
    /// workers.
    fn forget_and_wait(&self) {
        let (gone, dropped) = mpsc::sync_channel(1);
        self.ask(
            Write::Forget {
                seen: None,
                gone: Some(gone),
            },
            Some(false),
        );
        let _ = dropped.recv();
    }
    /// Returns at once; the writer saves in its turn, where a reader can
    /// guard it. A replacement leaves "kept" as the writes before it leave it.
    fn save(&self, passphrase: Zeroizing<String>, only_if_kept: bool) {
        self.ask(
            Write::Save {
                passphrase,
                only_if_kept,
            },
            (!only_if_kept).then_some(true),
        );
    }
    /// Never waits for the writer: while writes are running it answers what
    /// they will leave, else what the store holds.
    fn status(&self) -> serde_json::Value {
        let available = self.store.available();
        let queued = lock(&self.queued).kept;
        let saved = available && queued.unwrap_or_else(|| self.store.saved());
        serde_json::json!({ "available": available, "saved": saved })
    }
    /// Waits until every write asked so far has run.
    #[cfg(test)]
    pub fn flush(&self) {
        let (done, flushed) = mpsc::sync_channel(1);
        if self.writes.send(Write::Flush(done)).is_ok() {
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
            let (released, seen) = tokio::task::spawn_blocking(move || pending.release())
                .await
                .map_err(|_| BiometricRefusal::Biometric(BiometricFailure::Unavailable))?;
            let passphrase = match released {
                Ok(passphrase) => passphrase,
                Err(failure) => {
                    if matches!(
                        failure,
                        BiometricFailure::Changed | BiometricFailure::Missing
                    ) {
                        store.forget_seen(seen);
                    }
                    return Err(BiometricRefusal::Biometric(failure));
                }
            };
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
                store.forget_seen(seen);
            }
            Ok(reply)
        }
    }
}

/// After a typed-passphrase command: save on a requested, accepted unlock or
/// setup; replace on a change the gateway made while a copy is saved. Only
/// asks the writer, so the window's answer never waits for the OS store. A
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
        Operation::Status | Operation::Lock => false,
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
