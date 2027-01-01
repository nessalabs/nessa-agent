use super::{execute, Command, Failure, Operation, VaultConnection};
use serde::{Deserialize, Serialize};
use std::{
    panic::AssertUnwindSafe,
    sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum BiometricFailure {
    #[serde(rename = "biometric_unavailable")]
    Unavailable,
    #[serde(rename = "biometric_cancelled")]
    Cancelled,
    #[serde(rename = "biometric_changed")]
    Changed,
    #[serde(rename = "biometric_missing")]
    Missing,
}

pub trait BiometricStore: Send + Sync {
    fn available(&self) -> bool;
    fn saved(&self) -> bool;
    fn save(&self, passphrase: &str) -> Result<(), BiometricFailure>;
    fn release(&self) -> Result<Zeroizing<String>, BiometricFailure>;
    fn forget(&self);
}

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
    ForgetUnreadable,
    #[cfg(test)]
    Flush(mpsc::SyncSender<()>),
}

#[derive(Default)]
struct Kept {
    asked: u64,
    written: u64,
    kept: Option<bool>,
}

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
        Write::ForgetUnreadable => {
            let _ = std::panic::catch_unwind(AssertUnwindSafe(|| {
                if store.available() && !store.saved() {
                    store.forget();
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
    fn forget_unreadable(&self) {
        self.ask(lock(&self.state), Write::ForgetUnreadable, None);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum BiometricRefusal {
    Vault(Failure),
    Biometric(BiometricFailure),
}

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
                store.forget_read(read);
            }
            Ok(reply)
        }
    }
}

pub fn settle_biometric(
    store: &KeptPassphrase,
    operation: &Operation,
    remember: bool,
    passphrase: Option<Zeroizing<String>>,
    reply: &serde_json::Value,
) {
    let Some(passphrase) = passphrase else { return };
    let accepted = reply["ok"] == true && reply["status"]["state"] == "unlocked";
    let changed = reply["ok"] == true || refusal_code(reply) == Some("vault_changed_unrecorded");
    if matches!(operation, Operation::Unlock) && accepted && !remember {
        store.forget_unreadable();
    }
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
