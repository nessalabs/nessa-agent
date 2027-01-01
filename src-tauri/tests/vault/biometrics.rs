use super::*;
use crate::vault::application::{Command, Failure, Operation, VaultConnection};
use serde_json::json;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{sync_channel, Receiver, SyncSender},
    Arc, Mutex,
};

struct Vault {
    passphrase: Mutex<String>,
    sent: Mutex<Vec<(String, Option<String>)>>,
}
impl Vault {
    fn new(passphrase: &str) -> Arc<Self> {
        Arc::new(Self {
            passphrase: Mutex::new(passphrase.into()),
            sent: Mutex::new(Vec::new()),
        })
    }
}
impl VaultConnection for Vault {
    fn next_request(&self) -> u64 {
        1
    }
    fn command(&self, request: Command, _: u64) -> Result<serde_json::Value, Failure> {
        let given = request.passphrase.as_deref().map(|value| value.to_string());
        self.sent
            .lock()
            .unwrap()
            .push((request.operation().into(), given.clone()));
        Ok(match request.operation {
            Operation::Unlock if given.as_deref() == Some(&*self.passphrase.lock().unwrap()) => {
                json!({"ok": true, "status": {"state": "unlocked"}})
            }
            Operation::Unlock => json!({"ok": false, "code": "vault_wrong_passphrase"}),
            Operation::ChangePassphrase => {
                *self.passphrase.lock().unwrap() = given.unwrap();
                json!({"ok": true, "status": {"state": "locked"}})
            }
            _ => json!({"ok": true, "status": {"state": "locked"}}),
        })
    }
    fn interrupt(&self, _: u64) {}
    fn close(&self) {}
}

struct Store {
    available: bool,
    prompt: Result<(), BiometricFailure>,
    saved: Mutex<Option<String>>,
    prompts: Mutex<u32>,
}
impl Store {
    fn new(
        available: bool,
        prompt: Result<(), BiometricFailure>,
        saved: Option<&str>,
    ) -> Arc<Self> {
        Arc::new(Self {
            available,
            prompt,
            saved: Mutex::new(saved.map(Into::into)),
            prompts: Mutex::new(0),
        })
    }
    fn saved_copy(&self) -> Option<String> {
        self.saved.lock().unwrap().clone()
    }
}
impl BiometricStore for Store {
    fn available(&self) -> bool {
        self.available
    }
    fn saved(&self) -> bool {
        self.saved.lock().unwrap().is_some()
    }
    fn save(&self, passphrase: &str) -> Result<(), BiometricFailure> {
        *self.saved.lock().unwrap() = Some(passphrase.into());
        Ok(())
    }
    fn release(&self) -> Result<Zeroizing<String>, BiometricFailure> {
        *self.prompts.lock().unwrap() += 1;
        self.prompt?;
        self.saved
            .lock()
            .unwrap()
            .clone()
            .map(Zeroizing::new)
            .ok_or(BiometricFailure::Missing)
    }
    fn forget(&self) {
        *self.saved.lock().unwrap() = None;
    }
}

fn run<T>(future: impl std::future::Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}
fn kept(store: &Arc<Store>) -> Arc<KeptPassphrase> {
    Arc::new(KeptPassphrase::new(store.clone()))
}
fn settled(
    store: &Arc<Store>,
    operation: &Operation,
    remember: bool,
    passphrase: Option<Zeroizing<String>>,
    reply: &serde_json::Value,
) {
    let kept = kept(store);
    settle_biometric(&kept, operation, remember, passphrase, reply);
    kept.flush();
}
fn command(operation: &str) -> BiometricCommand {
    serde_json::from_value(json!({ "operation": operation })).unwrap()
}
const WORDS: &str = "disposable test words for the vault";
const DEADLINE: Duration = Duration::from_secs(5);

#[test]
fn a_fingerprint_hands_the_saved_passphrase_to_the_vault_as_an_unlock() {
    let vault = Vault::new(WORDS);
    let store = Store::new(true, Ok(()), Some(WORDS));
    let reply = run(execute_biometric(
        vault.clone(),
        kept(&store),
        command("unlock"),
        DEADLINE,
    ));
    assert_eq!(
        reply.unwrap(),
        json!({"ok": true, "status": {"state": "unlocked"}})
    );
    assert_eq!(
        *vault.sent.lock().unwrap(),
        vec![("unlock".to_string(), Some(WORDS.to_string()))]
    );
    assert_eq!(store.saved_copy().as_deref(), Some(WORDS));
}

#[test]
fn a_dismissed_prompt_sends_nothing_and_keeps_the_copy() {
    let vault = Vault::new(WORDS);
    let store = Store::new(true, Err(BiometricFailure::Cancelled), Some(WORDS));
    let reply = run(execute_biometric(
        vault.clone(),
        kept(&store),
        command("unlock"),
        DEADLINE,
    ));
    assert_eq!(
        reply.unwrap_err(),
        BiometricRefusal::Biometric(BiometricFailure::Cancelled)
    );
    assert!(vault.sent.lock().unwrap().is_empty());
    assert_eq!(store.saved_copy().as_deref(), Some(WORDS));
    assert_eq!(
        serde_json::to_value(BiometricRefusal::Biometric(BiometricFailure::Cancelled)).unwrap(),
        "biometric_cancelled"
    );
}

#[test]
fn a_device_without_a_reader_never_prompts() {
    let vault = Vault::new(WORDS);
    let store = Store::new(false, Ok(()), Some(WORDS));
    let reply = run(execute_biometric(
        vault.clone(),
        kept(&store),
        command("unlock"),
        DEADLINE,
    ));
    assert_eq!(
        reply.unwrap_err(),
        BiometricRefusal::Biometric(BiometricFailure::Unavailable)
    );
    assert_eq!(*store.prompts.lock().unwrap(), 0);
    assert_eq!(
        run(execute_biometric(
            vault,
            kept(&store),
            command("status"),
            DEADLINE
        ))
        .unwrap(),
        json!({"available": false, "saved": false})
    );
}

#[test]
fn a_copy_the_vault_refuses_is_dropped() {
    let vault = Vault::new("the passphrase changed elsewhere");
    let store = Store::new(true, Ok(()), Some(WORDS));
    let writer = kept(&store);
    let reply = run(execute_biometric(
        vault,
        writer.clone(),
        command("unlock"),
        DEADLINE,
    ));
    assert_eq!(
        reply.unwrap(),
        json!({"ok": false, "code": "vault_wrong_passphrase"})
    );
    writer.flush();
    assert_eq!(store.saved_copy(), None);
}

#[test]
fn forget_drops_the_copy_and_reports_it() {
    let vault = Vault::new(WORDS);
    let store = Store::new(true, Ok(()), Some(WORDS));
    assert_eq!(
        run(execute_biometric(
            vault.clone(),
            kept(&store),
            command("status"),
            DEADLINE
        ))
        .unwrap(),
        json!({"available": true, "saved": true})
    );
    let writer = kept(&store);
    assert_eq!(
        run(execute_biometric(
            vault,
            writer.clone(),
            command("forget"),
            DEADLINE
        ))
        .unwrap(),
        json!({"available": true, "saved": false})
    );
    writer.flush();
    assert_eq!(store.saved_copy(), None);
}

#[test]
fn only_an_accepted_unlock_that_asked_to_remember_saves_the_passphrase() {
    let unlocked = json!({"ok": true, "status": {"state": "unlocked"}});
    let wrong = json!({"ok": false, "code": "vault_wrong_passphrase"});
    let store = Store::new(true, Ok(()), None);
    let words = || Some(Zeroizing::new(WORDS.to_string()));
    settled(&store, &Operation::Unlock, false, words(), &unlocked);
    assert_eq!(store.saved_copy(), None, "not asked to remember");
    settled(&store, &Operation::Unlock, true, words(), &wrong);
    assert_eq!(store.saved_copy(), None, "refused by the vault");
    settled(&store, &Operation::Unlock, true, words(), &unlocked);
    assert_eq!(store.saved_copy().as_deref(), Some(WORDS));

    let unavailable = Store::new(false, Ok(()), None);
    settled(&unavailable, &Operation::Setup, true, words(), &unlocked);
    assert_eq!(unavailable.saved_copy(), None, "no reader to guard it");
}

struct AnotherBuilds(Mutex<bool>);
impl BiometricStore for AnotherBuilds {
    fn available(&self) -> bool {
        true
    }
    fn saved(&self) -> bool {
        false
    }
    fn save(&self, _: &str) -> Result<(), BiometricFailure> {
        Ok(())
    }
    fn release(&self) -> Result<Zeroizing<String>, BiometricFailure> {
        Err(BiometricFailure::Missing)
    }
    fn forget(&self) {
        *self.0.lock().unwrap() = false;
    }
}

#[test]
fn spec_touchid_002_saying_no_to_touch_id_drops_a_copy_this_build_cannot_read() {
    let unlocked = json!({"ok": true, "status": {"state": "unlocked"}});
    let words = || Some(Zeroizing::new(WORDS.to_string()));
    let store = Arc::new(AnotherBuilds(Mutex::new(true)));
    let kept = KeptPassphrase::new(store.clone());
    settle_biometric(&kept, &Operation::Unlock, false, words(), &unlocked);
    kept.flush();
    assert!(!*store.0.lock().unwrap());

    for (available, saved) in [(true, WORDS), (false, WORDS)] {
        let held = Store::new(available, Ok(()), Some(saved));
        settled(&held, &Operation::Unlock, false, words(), &unlocked);
        assert_eq!(held.saved_copy().as_deref(), Some(WORDS));
    }
}

#[test]
fn a_change_replaces_a_saved_copy_and_never_creates_one() {
    let changed = json!({"ok": true, "status": {"state": "locked"}});
    let unchanged = json!({"ok": false, "code": "vault_unchanged"});
    let next = || Some(Zeroizing::new("the next disposable passphrase".to_string()));

    let empty = Store::new(true, Ok(()), None);
    settled(
        &empty,
        &Operation::ChangePassphrase,
        false,
        next(),
        &changed,
    );
    assert_eq!(empty.saved_copy(), None);

    let held = Store::new(true, Ok(()), Some(WORDS));
    settled(
        &held,
        &Operation::ChangePassphrase,
        false,
        next(),
        &unchanged,
    );
    assert_eq!(held.saved_copy().as_deref(), Some(WORDS));
    settled(
        &held,
        &Operation::ChangePassphrase,
        false,
        next(),
        &json!({"ok": false, "code": "vault_changed_unrecorded"}),
    );
    assert_eq!(
        held.saved_copy().as_deref(),
        Some("the next disposable passphrase")
    );
}

#[test]
fn remember_is_accepted_on_the_wire_and_defaults_off() {
    let plain: Command =
        serde_json::from_value(json!({"operation": "unlock", "passphrase": WORDS})).unwrap();
    assert!(!plain.remember);
    let asked: Command = serde_json::from_value(
        json!({"operation": "unlock", "passphrase": WORDS, "remember": true}),
    )
    .unwrap();
    assert!(asked.remember);
}

struct Held {
    inner: Arc<Store>,
    hold_check: bool,
    stopped: SyncSender<()>,
    go: Mutex<Receiver<()>>,
    held: AtomicBool,
}
impl Held {
    fn kept(
        inner: &Arc<Store>,
        hold_check: bool,
    ) -> (Arc<KeptPassphrase>, Receiver<()>, SyncSender<()>) {
        let (stopped, at) = sync_channel(1);
        let (go, held) = sync_channel(1);
        let store = Arc::new(Self {
            inner: inner.clone(),
            hold_check,
            stopped,
            go: Mutex::new(held),
            held: AtomicBool::new(false),
        });
        (Arc::new(KeptPassphrase::new(store)), at, go)
    }
    fn hold_once(&self) {
        if !self.held.swap(true, Ordering::SeqCst) {
            let _ = self.stopped.send(());
            let _ = self.go.lock().unwrap().recv();
        }
    }
}
impl BiometricStore for Held {
    fn available(&self) -> bool {
        self.inner.available()
    }
    fn saved(&self) -> bool {
        let kept = self.inner.saved();
        if self.hold_check && std::thread::current().name() == Some("kept-passphrase") {
            self.hold_once();
        }
        kept
    }
    fn save(&self, passphrase: &str) -> Result<(), BiometricFailure> {
        if !self.hold_check {
            self.hold_once();
        }
        self.inner.save(passphrase)
    }
    fn release(&self) -> Result<Zeroizing<String>, BiometricFailure> {
        self.inner.release()
    }
    fn forget(&self) {
        self.inner.forget()
    }
}

fn forget_on_a_thread(kept: &Arc<KeptPassphrase>) -> std::thread::JoinHandle<serde_json::Value> {
    let kept = kept.clone();
    std::thread::spawn(move || {
        run(execute_biometric(
            Vault::new(WORDS),
            kept,
            command("forget"),
            DEADLINE,
        ))
        .unwrap()
    })
}

#[test]
fn turning_off_during_a_change_is_never_undone_by_its_replacement() {
    let inner = Store::new(true, Ok(()), Some(WORDS));
    let (kept, checking, go) = Held::kept(&inner, true);
    settle_biometric(
        &kept,
        &Operation::ChangePassphrase,
        false,
        Some(Zeroizing::new("the next disposable passphrase".to_string())),
        &json!({"ok": true, "status": {"state": "locked"}}),
    );
    checking.recv().unwrap();
    let turning_off = forget_on_a_thread(&kept);
    go.send(()).unwrap();
    assert_eq!(
        turning_off.join().unwrap(),
        json!({"available": true, "saved": false})
    );
    assert_eq!(
        inner.saved_copy(),
        None,
        "Settings answered before the copy was gone, or the replacement undid it"
    );
}

#[test]
fn nothing_but_a_turn_off_waits_for_a_stuck_keychain() {
    let inner = Store::new(true, Ok(()), None);
    let (kept, saving, go) = Held::kept(&inner, false);
    let unlocked = json!({"ok": true, "status": {"state": "unlocked"}});
    let words = || Some(Zeroizing::new(WORDS.to_string()));
    settle_biometric(&kept, &Operation::Setup, true, words(), &unlocked);
    saving.recv().unwrap();
    settle_biometric(&kept, &Operation::Unlock, true, words(), &unlocked);
    let status = || {
        run(execute_biometric(
            Vault::new(WORDS),
            kept.clone(),
            command("status"),
            DEADLINE,
        ))
        .unwrap()
    };
    assert_eq!(status(), json!({"available": true, "saved": true}));
    let turning_off = forget_on_a_thread(&kept);
    while status() != json!({"available": true, "saved": false}) {
        std::thread::yield_now();
    }
    assert!(
        !turning_off.is_finished(),
        "answered with a save still stuck"
    );
    go.send(()).unwrap();
    assert_eq!(
        turning_off.join().unwrap(),
        json!({"available": true, "saved": false})
    );
    assert_eq!(inner.saved_copy(), None, "the turn-off ran last");
    kept.flush();
    assert_eq!(status(), json!({"available": true, "saved": false}));
}

struct HeldForget {
    inner: Arc<Store>,
    stopped: SyncSender<()>,
    go: Mutex<Receiver<()>>,
}
impl BiometricStore for HeldForget {
    fn available(&self) -> bool {
        true
    }
    fn saved(&self) -> bool {
        self.inner.saved()
    }
    fn save(&self, passphrase: &str) -> Result<(), BiometricFailure> {
        self.inner.save(passphrase)
    }
    fn release(&self) -> Result<Zeroizing<String>, BiometricFailure> {
        self.inner.release()
    }
    fn forget(&self) {
        let _ = self.stopped.send(());
        let _ = self.go.lock().unwrap().recv();
        self.inner.forget()
    }
}

#[test]
fn a_save_asked_after_a_turn_off_is_kept() {
    let inner = Store::new(true, Ok(()), Some("an older passphrase"));
    let (stopped, forgetting) = sync_channel(1);
    let (go, held) = sync_channel(1);
    let kept = Arc::new(KeptPassphrase::new(Arc::new(HeldForget {
        inner: inner.clone(),
        stopped,
        go: Mutex::new(held),
    })));
    let refused = run(execute_biometric(
        Vault::new(WORDS),
        kept.clone(),
        command("unlock"),
        DEADLINE,
    ))
    .unwrap();
    assert_eq!(
        refused,
        json!({"ok": false, "code": "vault_wrong_passphrase"})
    );
    forgetting.recv().unwrap();
    settle_biometric(
        &kept,
        &Operation::Unlock,
        true,
        Some(Zeroizing::new(WORDS.to_string())),
        &json!({"ok": true, "status": {"state": "unlocked"}}),
    );
    go.send(()).unwrap();
    kept.flush();
    assert_eq!(inner.saved_copy().as_deref(), Some(WORDS));
}

#[test]
fn a_save_that_fails_reads_as_not_kept_once_the_writer_is_done() {
    struct Refusing;
    impl BiometricStore for Refusing {
        fn available(&self) -> bool {
            true
        }
        fn saved(&self) -> bool {
            false
        }
        fn save(&self, _: &str) -> Result<(), BiometricFailure> {
            Err(BiometricFailure::Unavailable)
        }
        fn release(&self) -> Result<Zeroizing<String>, BiometricFailure> {
            Err(BiometricFailure::Missing)
        }
        fn forget(&self) {}
    }
    let kept = Arc::new(KeptPassphrase::new(Arc::new(Refusing)));
    settle_biometric(
        &kept,
        &Operation::Setup,
        true,
        Some(Zeroizing::new(WORDS.to_string())),
        &json!({"ok": true, "status": {"state": "unlocked"}}),
    );
    kept.flush();
    assert_eq!(
        run(execute_biometric(
            Vault::new(WORDS),
            kept,
            command("status"),
            DEADLINE
        ))
        .unwrap(),
        json!({"available": true, "saved": false})
    );
}

#[test]
fn only_a_ci_app_never_keeps_the_passphrase() {
    assert!(!stage_keeps_passphrases("ci"));
    for stage in ["prod", "dev", "staging", "beta"] {
        assert!(stage_keeps_passphrases(stage), "{stage}");
    }
}

#[test]
fn a_copy_saved_under_other_fingerprints_is_dropped() {
    let store = Store::new(true, Err(BiometricFailure::Changed), Some(WORDS));
    let writer = kept(&store);
    let reply = run(execute_biometric(
        Vault::new(WORDS),
        writer.clone(),
        command("unlock"),
        DEADLINE,
    ));
    assert_eq!(
        reply.unwrap_err(),
        BiometricRefusal::Biometric(BiometricFailure::Changed)
    );
    writer.flush();
    assert_eq!(store.saved_copy(), None);
}

#[test]
fn a_save_that_panics_leaves_status_reading_the_store() {
    struct Panicking;
    impl BiometricStore for Panicking {
        fn available(&self) -> bool {
            true
        }
        fn saved(&self) -> bool {
            false
        }
        fn save(&self, _: &str) -> Result<(), BiometricFailure> {
            panic!("the store failed")
        }
        fn release(&self) -> Result<Zeroizing<String>, BiometricFailure> {
            Err(BiometricFailure::Missing)
        }
        fn forget(&self) {}
    }
    let kept = Arc::new(KeptPassphrase::new(Arc::new(Panicking)));
    let unlocked = json!({"ok": true, "status": {"state": "unlocked"}});
    let words = || Some(Zeroizing::new(WORDS.to_string()));
    settle_biometric(&kept, &Operation::Setup, true, words(), &unlocked);
    kept.flush();
    let status = || {
        run(execute_biometric(
            Vault::new(WORDS),
            kept.clone(),
            command("status"),
            DEADLINE,
        ))
        .unwrap()
    };
    assert_eq!(status(), json!({"available": true, "saved": false}));
    settle_biometric(&kept, &Operation::Setup, true, words(), &unlocked);
    kept.flush();
    assert_eq!(
        status(),
        json!({"available": true, "saved": false}),
        "the writer still runs"
    );
}

#[test]
fn an_unlock_never_drops_a_copy_saved_after_what_it_read() {
    let unlock = |kept: &Arc<KeptPassphrase>, vault: &str| {
        run(execute_biometric(
            Vault::new(vault),
            kept.clone(),
            command("unlock"),
            DEADLINE,
        ))
    };
    let unlocked = json!({"ok": true, "status": {"state": "unlocked"}});

    let empty = Store::new(true, Ok(()), None);
    let (kept, saving, go) = Held::kept(&empty, false);
    settle_biometric(
        &kept,
        &Operation::Setup,
        true,
        Some(Zeroizing::new(WORDS.to_string())),
        &unlocked,
    );
    saving.recv().unwrap();
    assert_eq!(
        unlock(&kept, WORDS).unwrap_err(),
        BiometricRefusal::Biometric(BiometricFailure::Missing)
    );
    go.send(()).unwrap();
    kept.flush();
    assert_eq!(
        empty.saved_copy().as_deref(),
        Some(WORDS),
        "a save stuck on a dialog was dropped by an unlock that ran before it"
    );

    let next = "the next disposable passphrase";
    let old = Store::new(true, Ok(()), Some(WORDS));
    let (kept, checking, go) = Held::kept(&old, true);
    settle_biometric(
        &kept,
        &Operation::ChangePassphrase,
        false,
        Some(Zeroizing::new(next.to_string())),
        &json!({"ok": true, "status": {"state": "locked"}}),
    );
    checking.recv().unwrap();
    assert_eq!(
        unlock(&kept, next).unwrap(),
        json!({"ok": false, "code": "vault_wrong_passphrase"})
    );
    go.send(()).unwrap();
    kept.flush();
    assert_eq!(
        old.saved_copy().as_deref(),
        Some(next),
        "the refused old copy's drop took the replacement with it"
    );
}

#[test]
fn status_reads_not_kept_as_soon_as_an_unlock_finds_the_copy_stale() {
    let inner = Store::new(true, Err(BiometricFailure::Changed), Some(WORDS));
    let (stopped, forgetting) = sync_channel(1);
    let (go, held) = sync_channel(1);
    let kept = Arc::new(KeptPassphrase::new(Arc::new(HeldForget {
        inner: inner.clone(),
        stopped,
        go: Mutex::new(held),
    })));
    let ask = |operation: &str| {
        run(execute_biometric(
            Vault::new(WORDS),
            kept.clone(),
            command(operation),
            DEADLINE,
        ))
    };
    assert_eq!(
        ask("unlock").unwrap_err(),
        BiometricRefusal::Biometric(BiometricFailure::Changed)
    );
    forgetting.recv().unwrap();
    assert_eq!(
        ask("status").unwrap(),
        json!({"available": true, "saved": false})
    );
    go.send(()).unwrap();
    kept.flush();
    assert_eq!(inner.saved_copy(), None);
}

#[test]
fn with_nothing_queued_status_reads_the_item_itself() {
    let inner = Store::new(true, Ok(()), Some(WORDS));
    let kept = kept(&inner);
    let status = || {
        run(execute_biometric(
            Vault::new(WORDS),
            kept.clone(),
            command("status"),
            DEADLINE,
        ))
        .unwrap()
    };
    assert_eq!(status(), json!({"available": true, "saved": true}));
    inner.forget();
    assert_eq!(
        status(),
        json!({"available": true, "saved": false}),
        "a copy removed outside the app still read as kept"
    );
}
