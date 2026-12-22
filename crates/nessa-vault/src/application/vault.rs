use super::{Audit, AuditRecord, Caller, Clock, Repository, Tries, TriesChange};
use crate::{
    contract,
    domain::{
        ChangePublication, DeviceKey, EntryName, Failure, Passphrase, RecoveryChange, RecoveryCode,
        RecoveryLock, RecoveryPublicKey, RecoveryPublication, Secret, Status, VaultKey,
    },
};
use nessa_vault_core::protection::Protection;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    Arc, Mutex, MutexGuard, PoisonError, Weak,
};
/// Observation of a connection's lifetime. Clones do not retain its right to unlock.
#[derive(Clone)]
pub struct Lease(Arc<LeaseState>);
impl Lease {
    /// Whether the owning connection still permits publication. A clone cannot
    /// keep this true after its unique Session closes.
    pub fn is_active(&self) -> bool {
        self.0.alive.load(Ordering::SeqCst)
    }
}
struct LeaseState {
    id: String,
    caller: Caller,
    alive: AtomicBool,
    /// A code made on this connection that locks nothing yet.
    code: Mutex<Option<MadeCode>>,
}
struct MadeCode {
    code: RecoveryCode,
    typed_back: bool,
}
impl LeaseState {
    fn code(&self) -> Result<MutexGuard<'_, Option<MadeCode>>, Failure> {
        self.code.lock().map_err(|_| Failure::Unavailable)
    }
    fn forget_code(&self) {
        *self.code.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}
/// Unique close guard owned by the connection loop, independently of request clones.
pub struct Session {
    vault: Arc<Vault>,
    lease: Lease,
    closed: bool,
}
impl Session {
    /// Observe this owner without extending its right to keep the vault open.
    pub fn lease(&self) -> Lease {
        self.lease.clone()
    }
    /// Invalidate admission before clearing its retained key. Audit failure is
    /// returned after cleanup; repeated close does not repeat the transition.
    pub fn close(&mut self) -> Result<(), Failure> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        self.lease.0.alive.store(false, Ordering::SeqCst);
        self.lease.0.forget_code();
        self.vault.close_lease(&self.lease, "connection_closed")
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        if self.close().is_err() { /* Keys are already cleared; explicit close reports the audit failure. */
        }
    }
}
struct Unlocked {
    key: VaultKey,
    lease: Weak<LeaseState>,
}
/// The wait owed for the count this process last saw. A count it did not know,
/// after a restart or from another process, starts its whole wait.
#[derive(Default)]
struct Wait {
    counted: Option<Tries>,
    ends_at: u64,
}
impl Wait {
    fn start(&mut self, counted: Tries, now: u64) {
        self.counted = Some(counted);
        self.ends_at = match contract::waits().seconds(counted.wrong) {
            0 => 0,
            seconds => now.saturating_add(u64::from(seconds)),
        };
    }
    fn remaining(&mut self, counted: Tries, now: u64) -> u64 {
        if self.counted != Some(counted) {
            self.start(counted, now);
        }
        match self.ends_at {
            // A saturated monotonic deadline cannot be proven elapsed.
            u64::MAX => u64::MAX,
            ends_at => ends_at.saturating_sub(now),
        }
    }
}
struct State {
    unlocked: Option<Unlocked>,
    pending: Option<Weak<LeaseState>>,
    /// Whose password waits for the key store.
    asking: Option<Weak<LeaseState>>,
    wait: Wait,
    generation: u64,
}
// Dropped before the derivation permit, including on early refusal or unwind.
// The permit ensures that this reservation cannot belong to another opening.
struct PendingOpening<'a>(&'a Mutex<State>);
impl Drop for PendingOpening<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.0.lock() {
            state.pending = None;
        }
    }
}
/// A password waiting for the key store. No other connection can cancel it, and
/// it opens nothing once the vault was opened or locked meanwhile.
struct Asking<'a> {
    generation: u64,
    state: &'a Mutex<State>,
    _only: MutexGuard<'a, ()>,
}
impl Drop for Asking<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.state.lock() {
            state.asking = None;
        }
    }
}
struct Admitted<'a> {
    generation: u64,
    counted: Option<Tries>,
    _pending: PendingOpening<'a>,
}
/// Receipt for an admitted passphrase change. Shared key state has been sealed;
/// publication truth and audit availability remain independent facts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChangeReceipt {
    publication: ChangePublication,
    audit_failed: bool,
}
impl ChangeReceipt {
    /// Whether replacement was unchanged, committed or not confirmed.
    pub fn publication(&self) -> ChangePublication {
        self.publication
    }
    /// Whether required evidence delivery failed independently of file publication.
    pub fn audit_failed(&self) -> bool {
        self.audit_failed
    }
}
/// What a person is told before they type anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    pub status: Status,
    /// When the recovery code was set, if there is one.
    pub recovery_code_set_at_unix_ms: Option<u64>,
    /// Seconds until another password is taken.
    pub retry_after_seconds: u64,
}
/// The computer's key, `None` when the password needs none, or why it is absent.
type FetchedKey = Result<Option<DeviceKey>, Failure>;
enum Proof {
    /// With the computer's key it needs, fetched before anything was held.
    Password(Passphrase, FetchedKey),
    Code(RecoveryCode),
}
struct Setup<'a> {
    entries: &'a [(EntryName, Secret)],
    code: Option<RecoveryCode>,
}
/// Session-scoped unlock and reusable secret access; no process-global store.
pub struct Vault {
    repository: Arc<dyn Repository>,
    audit: Arc<dyn Audit>,
    clock: Arc<dyn Clock>,
    state: Mutex<State>,
    derivation: Mutex<()>,
    /// One question to the key store at a time, asked before anything else is
    /// held, so a store that stalls holds up only passwords that need it.
    asking: Mutex<()>,
    sequence: AtomicU64,
}
impl Vault {
    /// Construct one independent unlock scope. Construction performs no IO;
    /// repository/audit work is blocking and belongs on a bounded worker.
    pub fn new(
        repository: Arc<dyn Repository>,
        audit: Arc<dyn Audit>,
        clock: Arc<dyn Clock>,
    ) -> Arc<Self> {
        Arc::new(Self {
            repository,
            audit,
            clock,
            state: Mutex::new(State {
                unlocked: None,
                pending: None,
                asking: None,
                wait: Wait::default(),
                generation: 0,
            }),
            derivation: Mutex::new(()),
            asking: Mutex::new(()),
            sequence: AtomicU64::new(0),
        })
    }
    /// `id` is minted by transport composition, never read from request parameters.
    pub fn session(self: &Arc<Self>, id: String, caller: Caller) -> Session {
        Session {
            vault: self.clone(),
            lease: Lease(Arc::new(LeaseState {
                id,
                caller,
                alive: AtomicBool::new(true),
                code: Mutex::new(None),
            })),
            closed: false,
        }
    }
    fn state(&self) -> Result<MutexGuard<'_, State>, Failure> {
        self.state.lock().map_err(|_| Failure::Unavailable)
    }
    fn live(state: &mut State) -> Option<Arc<LeaseState>> {
        let lease = state
            .unlocked
            .as_ref()
            .and_then(|u| u.lease.upgrade())
            .filter(|lease| lease.alive.load(Ordering::SeqCst));
        lease
    }
    /// The key of a vault this connection has open.
    fn held<'a>(state: &'a mut State, lease: &Lease) -> Result<&'a VaultKey, Failure> {
        if !lease.is_active() {
            return Err(Failure::SessionClosed);
        }
        let owner = Self::live(state).ok_or(Failure::Locked)?;
        if !Arc::ptr_eq(&owner, &lease.0) {
            return Err(Failure::SessionOwned);
        }
        Ok(&state.unlocked.as_ref().ok_or(Failure::Locked)?.key)
    }
    /// In-memory cryptographic availability; this does not read a file or authorize a caller.
    pub fn is_unlocked(&self) -> bool {
        self.unlocked_generation().is_some()
    }
    /// Identity of the currently live unlock, for fencing consumer work across locks.
    pub fn unlocked_generation(&self) -> Option<u64> {
        let mut state = self.state().ok()?;
        Self::live(&mut state)?;
        Some(state.generation)
    }
    /// Read lifecycle only. A sealed vault checks bounded repository metadata;
    /// malformed storage is unavailable, rather than an empty vault.
    pub fn status(&self) -> Result<Status, Failure> {
        let mut state = self.state()?;
        if Self::live(&mut state).is_some() {
            return Ok(Status::Unlocked);
        }
        drop(state);
        Ok(if self.repository.configured()? {
            Status::Locked
        } else {
            Status::Unconfigured
        })
    }
    /// `status`, and what the next step needs. An open vault owes no wait.
    pub fn standing(&self) -> Result<Standing, Failure> {
        let status = self.status()?;
        let retry_after_seconds = match status {
            Status::Locked => {
                let counted = self.repository.tries()?;
                self.state()?.wait.remaining(counted, self.clock.seconds())
            }
            Status::Unconfigured | Status::Unlocked => 0,
        };
        Ok(Standing {
            status,
            recovery_code_set_at_unix_ms: self.repository.recovery_set_at()?,
            retry_after_seconds,
        })
    }
    /// Whether this computer can keep the key a password under 15 characters
    /// needs. The key store can stall, and nothing else here waits for it.
    pub fn takes_short_password(&self) -> bool {
        self.repository.keeps_device_keys()
    }
    fn evidence(
        &self,
        lease: &Lease,
        action: &'static str,
        transition: (Status, Status),
        cause: &'static str,
        result: &'static str,
        target: Option<&EntryName>,
    ) -> Result<(), Failure> {
        let record = AuditRecord {
            operation: self.sequence.fetch_add(1, Ordering::Relaxed),
            lease: lease.0.id.clone(),
            caller: lease.0.caller.clone(),
            action,
            before: transition.0,
            after: transition.1,
            target: target.cloned(),
            cause,
            result,
        };
        debug_assert!(record.is_known(), "no journal keeps {record:?}");
        self.audit
            .record(&record)
            .map_err(|_| Failure::AuditUnavailable)
    }
    /// Nobody opens a vault that another connection has open.
    fn may_open(state: &State, lease: &Lease) -> Result<(), Failure> {
        if !lease.is_active() {
            return Err(Failure::SessionClosed);
        }
        match state.unlocked.as_ref().and_then(|u| u.lease.upgrade()) {
            Some(owner) if !Arc::ptr_eq(&owner, &lease.0) => Err(Failure::SessionOwned),
            _ => Ok(()),
        }
    }
    fn ask(&self, lease: &Lease) -> Result<Asking<'_>, Failure> {
        let only = self.asking.try_lock().map_err(|_| Failure::Busy)?;
        let _derivation = self.derivation.try_lock().map_err(|_| Failure::Busy)?;
        let mut state = self.state()?;
        Self::may_open(&state, lease)?;
        state.asking = Some(Arc::downgrade(&lease.0));
        Ok(Asking {
            generation: state.generation,
            state: &self.state,
            _only: only,
        })
    }
    /// A running change keeps the state to itself, so this answers `Busy` instead
    /// of waiting for it.
    fn idle_generation(&self) -> Result<u64, Failure> {
        let _derivation = self.derivation.try_lock().map_err(|_| Failure::Busy)?;
        Ok(self.state()?.generation)
    }
    /// Which unlock this may publish over, and the count a password try starts from.
    fn admit(&self, lease: &Lease, waits: bool) -> Result<Admitted<'_>, Failure> {
        let mut state = self.state()?;
        Self::may_open(&state, lease)?;
        let counted = waits.then(|| self.repository.tries()).transpose()?;
        if let Some(counted) = counted {
            if state.wait.remaining(counted, self.clock.seconds()) > 0 {
                return Err(Failure::Cooldown);
            }
        }
        state.pending = Some(Arc::downgrade(&lease.0));
        Ok(Admitted {
            generation: state.generation,
            counted,
            _pending: PendingOpening(&self.state),
        })
    }
    /// Publish a new encrypted repository and retain its key for this live owner.
    /// Existing storage is not replaced. Busy, ownership, policy, capacity and
    /// audit failures are explicit; an uncertain durable create can be unlocked.
    pub fn create(
        &self,
        lease: &Lease,
        passphrase: Passphrase,
        initial: &[(EntryName, Secret)],
    ) -> Result<Status, Failure> {
        let typed_back = lease
            .0
            .code()?
            .as_ref()
            .filter(|made| made.typed_back)
            .map(|made| made.code.clone());
        let (device, asking) = self.device_for(lease, &passphrase, typed_back.is_some())?;
        self.open(
            lease,
            Proof::Password(passphrase, device),
            asking,
            Some(Setup {
                entries: initial,
                code: typed_back,
            }),
        )
    }
    /// The computer's key a new password needs. A password this computer or vault
    /// can't take is refused before anything is sealed.
    fn device_for(
        &self,
        lease: &Lease,
        passphrase: &Passphrase,
        has_code: bool,
    ) -> Result<(FetchedKey, Option<Asking<'_>>), Failure> {
        if passphrase.protection()? == Protection::Alone {
            return Ok((Ok(None), None));
        }
        let asking = self.ask(lease)?;
        if has_code {
            return Ok((self.repository.key_to_lock(passphrase), Some(asking)));
        }
        Err(if self.repository.keeps_device_keys() {
            Failure::RecoveryCodeNeeded
        } else {
            Failure::DeviceKeyUnavailable
        })
    }
    /// Derive/verify a key with bounded KDF admission and a growing wait after
    /// wrong passwords.
    /// Publication rechecks the owning connection and explicit-lock generation.
    pub fn unlock(&self, lease: &Lease, passphrase: Passphrase) -> Result<Status, Failure> {
        let asking = self.ask(lease)?;
        let device = self.repository.key_to_open();
        self.open(
            lease,
            Proof::Password(passphrase, device),
            Some(asking),
            None,
        )
    }
    /// Open with the person's recovery code. It never waits: 128 random bits
    /// can't be guessed, and a wrong code changes no count.
    pub fn unlock_with_code(&self, lease: &Lease, code: RecoveryCode) -> Result<Status, Failure> {
        self.open(lease, Proof::Code(code), None, None)
    }
    /// Make a code for the person to write down. It opens nothing until
    /// `confirm_recovery_code`, and is forgotten when the vault locks or this
    /// connection closes.
    pub fn make_recovery_code(&self, lease: &Lease) -> Result<RecoveryCode, Failure> {
        let status = self.may_set_code(lease)?;
        let code = self.repository.make_code()?;
        self.evidence(
            lease,
            "recovery_code_made",
            (status, status),
            "explicit_request",
            "not_in_use",
            None,
        )?;
        *lease.0.code()? = Some(MadeCode {
            code: code.clone(),
            typed_back: false,
        });
        if !lease.is_active() {
            lease.0.forget_code();
            return Err(Failure::SessionClosed);
        }
        Ok(code)
    }
    fn may_set_code(&self, lease: &Lease) -> Result<Status, Failure> {
        if !lease.is_active() {
            return Err(Failure::SessionClosed);
        }
        if self.status()? == Status::Unconfigured {
            return Ok(Status::Unconfigured);
        }
        let mut state = self.state()?;
        if Self::held(&mut state, lease)?.keeps_its_password() {
            Ok(Status::Unlocked)
        } else {
            Err(Failure::PasswordChangeNeeded)
        }
    }
    /// The person typed the made code back. An open vault is locked to it now,
    /// under a new data key; a vault not made yet is when it is made.
    pub fn confirm_recovery_code(
        &self,
        lease: &Lease,
        typed: &RecoveryCode,
    ) -> Result<Status, Failure> {
        let _derivation = self.derivation.try_lock().map_err(|_| Failure::Busy)?;
        let status = self.may_set_code(lease)?;
        {
            let mut made = lease.0.code()?;
            let made = made.as_mut().ok_or(Failure::RecoveryCodeNeeded)?;
            if !made.code.is(typed) {
                return Err(Failure::WrongRecoveryCode);
            }
            if status == Status::Unconfigured {
                self.evidence(
                    lease,
                    "recovery_code_changed",
                    (status, status),
                    "typed_back",
                    "ready_for_setup",
                    None,
                )?;
                made.typed_back = true;
                return Ok(status);
            }
        }
        let changed = self.change_recovery(lease, RecoveryChange::New(typed));
        if matches!(changed, Ok(()) | Err(Failure::RecoveryCodeNotConfirmed)) {
            lease.0.forget_code();
        }
        changed.map(|()| Status::Unlocked)
    }
    /// Lock this vault to the person's one code, set on another computer. See
    /// `RecoveryChange::Shared` for where the public half may come from.
    pub fn use_persons_code(
        &self,
        lease: &Lease,
        public_key: RecoveryPublicKey,
    ) -> Result<(), Failure> {
        let _derivation = self.derivation.try_lock().map_err(|_| Failure::Busy)?;
        if self.owned(lease)?.map(|lock| lock.public_key) == Some(public_key) {
            return Ok(());
        }
        self.change_recovery(lease, RecoveryChange::Shared(public_key))
    }
    fn change_recovery(&self, lease: &Lease, change: RecoveryChange<'_>) -> Result<(), Failure> {
        let cause = match change {
            RecoveryChange::New(_) => "typed_back",
            RecoveryChange::Shared(_) => "set_on_another_computer",
        };
        let row = |transition, result| {
            self.evidence(
                lease,
                "recovery_code_changed",
                transition,
                cause,
                result,
                None,
            )
        };
        let open = (Status::Unlocked, Status::Unlocked);
        row(open, "requested")?;
        let mut state = self.state()?;
        let owns = Self::live(&mut state).is_some_and(|owner| Arc::ptr_eq(&owner, &lease.0));
        let Some(unlocked) = state.unlocked.as_mut().filter(|_| owns) else {
            drop(state);
            row((Status::Locked, Status::Locked), "not_published")?;
            return Err(Failure::Locked);
        };
        let publication = catch_unwind(AssertUnwindSafe(|| {
            self.repository.change_recovery(&unlocked.key, change)
        }))
        .unwrap_or(RecoveryPublication::Uncertain);
        match publication {
            RecoveryPublication::Unchanged(problem) => {
                drop(state);
                row(open, "unchanged")?;
                return Err(problem);
            }
            RecoveryPublication::Committed(key) => {
                unlocked.key = key;
                if row(open, "committed").is_ok() {
                    return Ok(());
                }
            }
            RecoveryPublication::Uncertain => {}
        }
        // The held key may no longer open the file, and either code may; or the
        // change has no record. The vault locks, as the answer says.
        Self::seal(&mut state);
        drop(state);
        let _ = row((Status::Unlocked, Status::Locked), "not_confirmed");
        Err(Failure::RecoveryCodeNotConfirmed)
    }
    fn seal(state: &mut State) {
        state.unlocked = None;
        state.generation = state.generation.wrapping_add(1);
    }
    /// The open vault's recovery lock, for the account key that has to follow it.
    pub fn recovery(&self) -> Result<Option<RecoveryLock>, Failure> {
        self.access(None, |key| self.repository.recovery(key))
    }
    /// The recovery lock of a vault this connection has open.
    fn owned(&self, lease: &Lease) -> Result<Option<RecoveryLock>, Failure> {
        let mut state = self.state()?;
        self.repository.recovery(Self::held(&mut state, lease)?)
    }
    /// The cloud confirmed that the account key is locked to `public_key` and to
    /// no other code. The vault's mark is cleared only if that is its own code,
    /// which is what the answer says.
    pub fn account_locked(&self, public_key: &RecoveryPublicKey) -> Result<bool, Failure> {
        let mut state = self.state()?;
        let lease = Lease(Self::live(&mut state).ok_or(Failure::Locked)?);
        let key = &state.unlocked.as_ref().ok_or(Failure::Locked)?.key;
        let row = |result| {
            self.evidence(
                &lease,
                "account_locked",
                (Status::Unlocked, Status::Unlocked),
                "cloud_receipt",
                result,
                None,
            )
        };
        row("requested")?;
        let followed = self.repository.account_locked(key, public_key)?;
        row(if followed {
            "committed"
        } else {
            "another_code"
        })?;
        Ok(followed)
    }
    /// Change only the encrypted file's passphrase, then require explicit unlock.
    /// Errors are pre-admission refusals; every returned receipt means the shared
    /// key was sealed, including unchanged and uncertain storage outcomes. An
    /// already-admitted change may finish after connection close. Never replay.
    pub fn change_passphrase(
        &self,
        lease: &Lease,
        new_passphrase: Passphrase,
    ) -> Result<ChangeReceipt, Failure> {
        // Asking the key store and recording the intent are both pre-admission:
        // an explicit lock must be able to fence this generation while either stalls.
        let generation = self.idle_generation()?;
        Self::held(&mut *self.state()?, lease)?;
        let (device, asking) = self.device_for(
            lease,
            &new_passphrase,
            self.repository.recovery_set_at()?.is_some(),
        )?;
        let device = device?;
        drop(asking);
        let _derivation = self.derivation.try_lock().map_err(|_| Failure::Busy)?;
        // A substituted effect may unwind. Keep its typed failure inside this
        // operation so shared state is not poisoned while holding key authority.
        let evidence = |action, transition, cause, result| {
            catch_unwind(AssertUnwindSafe(|| {
                self.evidence(lease, action, transition, cause, result, None)
            }))
            .unwrap_or(Err(Failure::AuditUnavailable))
        };
        evidence(
            "passphrase_change",
            (Status::Unlocked, Status::Unlocked),
            "explicit_request",
            "requested",
        )?;
        let mut state = self.state()?;
        if !lease.is_active() {
            return Err(Failure::SessionClosed);
        }
        if state.generation != generation {
            return Err(Failure::Locked);
        }
        Self::held(&mut state, lease)?;
        let key = state.unlocked.take().ok_or(Failure::Locked)?.key;
        state.generation = state.generation.wrapping_add(1);
        lease.0.forget_code();
        let seal_audit_failed = evidence(
            "lock",
            (Status::Unlocked, Status::Locked),
            "explicit_request",
            "key_cleared",
        )
        .is_err();
        let publication = if seal_audit_failed {
            ChangePublication::Unchanged(Failure::AuditUnavailable)
        } else {
            catch_unwind(AssertUnwindSafe(|| {
                self.repository
                    .change_passphrase(&key, &new_passphrase, device.as_ref())
            }))
            .unwrap_or(ChangePublication::Uncertain(Failure::Unavailable))
        };
        drop(key);
        let (cause, result) = match publication {
            ChangePublication::Committed => ("encrypted_receipt", "committed"),
            ChangePublication::Unchanged(_) if seal_audit_failed => ("audit_refused", "unchanged"),
            ChangePublication::Unchanged(_) => ("storage_refused", "unchanged"),
            ChangePublication::Uncertain(_) => ("storage_unavailable", "not_confirmed"),
        };
        // Terminal evidence is attempted even if the sink rejected sealing.
        let terminal_audit_failed = evidence(
            "passphrase_change",
            (Status::Locked, Status::Locked),
            cause,
            result,
        )
        .is_err();
        Ok(ChangeReceipt {
            publication,
            audit_failed: seal_audit_failed || terminal_audit_failed,
        })
    }
    fn open(
        &self,
        lease: &Lease,
        proof: Proof,
        asking: Option<Asking<'_>>,
        setup: Option<Setup<'_>>,
    ) -> Result<Status, Failure> {
        let _derivation = self.derivation.try_lock().map_err(|_| Failure::Busy)?;
        let guess = setup.is_none() && matches!(proof, Proof::Password(..));
        let admitted = self.admit(lease, guess)?;
        if asking.is_some_and(|asking| asking.generation != admitted.generation) {
            return Err(Failure::Busy);
        }
        let before = self.status()?;
        let action = match (&proof, &setup) {
            (_, Some(_)) => "setup",
            (Proof::Password(..), None) => "unlock",
            (Proof::Code(_), None) => "recovery_unlock",
        };
        self.evidence(
            lease,
            action,
            (before, before),
            "explicit_request",
            "requested",
            None,
        )?;
        let derived = match (&proof, setup) {
            (Proof::Password(passphrase, device), Some(Setup { entries, code })) => {
                device.as_ref().map_err(|problem| *problem).and_then(|key| {
                    self.repository
                        .create(passphrase, key.as_ref(), code.as_ref(), entries)
                })
            }
            (Proof::Password(passphrase, device), None) => {
                device.as_ref().map_err(|problem| *problem).and_then(|key| {
                    let counted = admitted.counted.unwrap_or_default();
                    self.guess(passphrase, key.as_ref(), counted)
                })
            }
            (Proof::Code(code), _) => self
                .repository
                .unlock_with_code(code)
                .inspect(|_| self.clear_tries()),
        };
        let key = match derived {
            Ok(key) => key,
            Err(problem) => {
                self.evidence(
                    lease,
                    action,
                    (before, self.status()?),
                    "verification_failed",
                    refusal(problem),
                    None,
                )?;
                return Err(problem);
            }
        };
        // Publication is conditional on the actual connection owner, not any request Arc.
        let mut state = self.state()?;
        if !lease.is_active() {
            drop(state);
            self.evidence(
                lease,
                action,
                (before, self.status()?),
                "connection_closed",
                "not_published",
                None,
            )?;
            return Err(Failure::SessionClosed);
        }
        if state.generation != admitted.generation {
            drop(state);
            self.evidence(
                lease,
                action,
                (before, self.status()?),
                "explicit_lock",
                "not_published",
                None,
            )?;
            return Err(Failure::Locked);
        }
        if state
            .unlocked
            .as_ref()
            .and_then(|u| u.lease.upgrade())
            .is_some_and(|current| !Arc::ptr_eq(&current, &lease.0))
        {
            return Err(Failure::SessionOwned);
        }
        state.generation = state.generation.wrapping_add(1);
        state.unlocked = Some(Unlocked {
            key,
            lease: Arc::downgrade(&lease.0),
        });
        if let Err(problem) = self.evidence(
            lease,
            action,
            (before, Status::Unlocked),
            "verified_receipt",
            "published",
            None,
        ) {
            state.unlocked = None;
            return Err(problem);
        }
        if !lease.is_active() {
            state.unlocked = None;
            drop(state);
            self.evidence(
                lease,
                "lock",
                (Status::Unlocked, Status::Locked),
                "connection_closed",
                "key_cleared",
                None,
            )?;
            return Err(Failure::SessionClosed);
        }
        if action == "setup" {
            lease.0.forget_code();
        }
        Ok(Status::Unlocked)
    }
    /// One counted try. The count goes up before the password is judged, and
    /// only a judged wrong password leaves it there. A count that another process
    /// moved since `admitted` may owe a wait, so nothing is tried.
    fn guess(
        &self,
        passphrase: &Passphrase,
        device: Option<&DeviceKey>,
        admitted: Tries,
    ) -> Result<VaultKey, Failure> {
        let expected = Tries {
            wrong: admitted.wrong.saturating_add(1),
            ..admitted
        };
        let added = {
            let mut state = self.state()?;
            let added = self.repository.change_tries(TriesChange::Add)?;
            if added == expected {
                state.wait.counted = Some(added);
            } else {
                state.wait.start(added, self.clock.seconds());
            }
            added
        };
        let judged = if added == expected {
            self.repository.unlock(passphrase, device)
        } else {
            Err(Failure::Busy)
        };
        match &judged {
            Ok(_) => self.clear_tries(),
            Err(Failure::WrongPassphrase) => {
                self.state()?.wait.start(added, self.clock.seconds());
            }
            Err(_) => {
                let left = self.repository.change_tries(TriesChange::GiveBack(added));
                let mut state = self.state()?;
                if left == Ok(admitted) {
                    state.wait.counted = Some(admitted);
                } else {
                    state
                        .wait
                        .start(left.unwrap_or(added), self.clock.seconds());
                }
            }
        }
        judged
    }
    /// The vault was opened. A count that can't be cleared only waits longer.
    fn clear_tries(&self) {
        if let Ok(counted) = self.repository.change_tries(TriesChange::Clear) {
            if let Ok(mut state) = self.state() {
                state.wait.start(counted, self.clock.seconds());
            }
        }
    }
    /// Locking erases the retained key before reporting an audit failure.
    pub fn lock(&self, lease: &Lease) -> Result<Status, Failure> {
        if !lease.is_active() {
            return Err(Failure::SessionClosed);
        }
        let cleared = {
            let mut state = self.state()?;
            // An opening on its way is protected from other connections, but never
            // keeps the one that has the vault open from locking it.
            let owner = state.unlocked.as_ref().and_then(|u| u.lease.upgrade());
            let refused = match owner {
                Some(owner) => !Arc::ptr_eq(&owner, &lease.0),
                None => [&state.pending, &state.asking]
                    .into_iter()
                    .filter_map(|opener| opener.as_ref()?.upgrade())
                    .any(|opener| !Arc::ptr_eq(&opener, &lease.0)),
            };
            if refused {
                return Err(Failure::SessionOwned);
            }
            // Fencing pending publication and clearing a retained key are one
            // state change. No observer can obtain a new generation for the old key.
            state.generation = state.generation.wrapping_add(1);
            state.unlocked.take().is_some()
        };
        lease.0.forget_code();
        if cleared {
            self.evidence(
                lease,
                "lock",
                (Status::Unlocked, Status::Locked),
                "explicit_request",
                "key_cleared",
                None,
            )?;
        }
        self.status()
    }
    fn close_lease(&self, lease: &Lease, cause: &'static str) -> Result<(), Failure> {
        let mut state = self.state()?;
        let owned = state
            .unlocked
            .as_ref()
            .and_then(|value| value.lease.upgrade())
            .is_some_and(|current| Arc::ptr_eq(&current, &lease.0));
        if !owned {
            return Ok(());
        }
        state.unlocked = None;
        drop(state);
        self.evidence(
            lease,
            "lock",
            (Status::Unlocked, Status::Locked),
            cause,
            "key_cleared",
            None,
        )
    }
    fn access<T>(
        &self,
        generation: Option<u64>,
        work: impl FnOnce(&VaultKey) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let mut state = self.state()?;
        Self::live(&mut state).ok_or(Failure::Locked)?;
        if generation.is_some_and(|expected| expected != state.generation) {
            return Err(Failure::Locked);
        }
        let unlocked = state.unlocked.as_ref().ok_or(Failure::Locked)?;
        work(&unlocked.key)
    }
    /// Run a short synchronous commit while the admitted unlock cannot change.
    /// A stale consumer's transaction can roll back before any effect is durable.
    pub fn within_generation<T>(
        &self,
        generation: u64,
        commit: impl FnOnce() -> T,
    ) -> Result<T, Failure> {
        self.access(Some(generation), |_| Ok(commit()))
    }
    /// Blocking internal entry read. The caller owns the returned zeroizing value;
    /// no caller authorization is implied by cryptographic availability.
    pub fn read(&self, name: &EntryName) -> Result<Option<Secret>, Failure> {
        self.access(None, |key| self.repository.read(key, name))
    }
    /// Commit a bounded encrypted entry and its metadata evidence. An already
    /// admitted repository write may finish while its owner is closing.
    pub fn write(&self, name: &EntryName, value: &[u8]) -> Result<(), Failure> {
        self.change_entry(name, Some(value), None)
    }
    /// Remove one encrypted entry without deleting the vault or other entries.
    pub fn delete(&self, name: &EntryName) -> Result<(), Failure> {
        self.change_entry(name, None, None)
    }
    /// Read only in the exact unlock generation that admitted consumer work.
    pub fn read_in(&self, generation: u64, name: &EntryName) -> Result<Option<Secret>, Failure> {
        self.access(Some(generation), |key| self.repository.read(key, name))
    }
    /// A stale consumer cannot overwrite a later session's entry.
    pub fn write_in(&self, generation: u64, name: &EntryName, value: &[u8]) -> Result<(), Failure> {
        self.change_entry(name, Some(value), Some(generation))
    }
    /// A stale rollback cannot delete a later session's entry.
    pub fn delete_in(&self, generation: u64, name: &EntryName) -> Result<(), Failure> {
        self.change_entry(name, None, Some(generation))
    }
    fn change_entry(
        &self,
        name: &EntryName,
        value: Option<&[u8]>,
        generation: Option<u64>,
    ) -> Result<(), Failure> {
        let mut state = self.state()?;
        let current = Self::live(&mut state).ok_or(Failure::Locked)?;
        if generation.is_some_and(|expected| expected != state.generation) {
            return Err(Failure::Locked);
        }
        let lease = Lease(current);
        let action = if value.is_some() {
            "entry_saved"
        } else {
            "entry_deleted"
        };
        self.evidence(
            &lease,
            action,
            (Status::Unlocked, Status::Unlocked),
            "internal_consumer",
            "requested",
            Some(name),
        )?;
        let key = &state.unlocked.as_ref().ok_or(Failure::Locked)?.key;
        match value {
            Some(value) => self.repository.write(key, name, value)?,
            None => self.repository.delete(key, name)?,
        }
        self.evidence(
            &lease,
            action,
            (Status::Unlocked, Status::Unlocked),
            "encrypted_receipt",
            "committed",
            Some(name),
        )
    }
}
fn refusal(problem: Failure) -> &'static str {
    match problem {
        Failure::WrongPassphrase => "wrong_passphrase_or_ciphertext",
        Failure::AlreadyConfigured => "already_configured",
        Failure::Capacity => "capacity",
        Failure::DeviceKeyMissing => "device_key_missing",
        Failure::DeviceKeyUnavailable => "device_key_unavailable",
        Failure::WrongRecoveryCode => "wrong_recovery_code",
        _ => "unavailable",
    }
}
