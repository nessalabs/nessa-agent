use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use nessa_cloud_client::{stand_in::StandInCloud, DeviceCard, DeviceToken};
use nessa_cloud_contract::{
    AccountKey, AccountKeyHolder, AccountKeyLock, AccountKeyOpening, AccountKeyOpenings,
    AccountPublicKey, AnswerApprovalRequest, Approval, ApprovalAnswer, ApprovalShown, ArtifactKey,
    AskForApprovalRequest, ChangeArtifactKeyRequest, CloseApprovalRequest, DeviceKind,
    DeviceTokenClaims, KeyHolder, KeyRef, KeyUse, LockForServersRequest, LockedKey,
    MakeArtifactKeyRequest, NessaKey, OpenAccountKeyRequest, OpenedAccountKey, OwnedKey,
    OwnedKeyPage, RemoveArtifactKeyRequest, SaveAccountKeyRequest, ServerAccess, ServerLock,
    ShowApprovalRequest,
};
use nessa_cloud_sealing::{
    account_key_statement, approval_promise, artifact_key_statement, can_be_locked_for, from_text,
    from_text_32, lock_account_secret, open_account_secret, public_half, signed_by, to_text,
    AccountSecretFor, AccountSecretLock, ApprovalNonce, Asking, Entropy, SealingSecret,
    SigningSecret,
};
use ring::digest::{digest, SHA256};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore};
use zeroize::Zeroizing;

use nessa_timer::clock;

use crate::application::{
    Clock, Holding, KeyDirectory, KeyServices, Session, SignIn, SignIns, StoreProblem,
};
use crate::domain::{
    code_of, device_of, DeviceKeys, KeyServiceProblem, KnownKey, APPROVAL_LASTS_MS,
};

type Answer<Value> = Result<Value, KeyServiceProblem>;

const PAGE: usize = 2;

pub const SLOWED_SECONDS: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Offline,
    AnswerLost,
    Malformed,
    SlowDown,
    NotYet,
    SignedOut,
}

#[derive(Clone, Debug, Default)]
pub enum Lie {
    #[default]
    None,
    OldAccountKey(u64),
    AccountKey(Box<AccountKey>),
    ApprovedAccountKey(Box<AccountKey>),
    NoAccountKey,
    NoArtifactKeyOnce,
    ArtifactKey(Box<ArtifactKey>),
    Answer(ApprovalAnswer),
    Promise(String),
    Shown(ApprovalShown),
    Approvals(Vec<Approval>),
    NoServersListed,
    NewestPerson(Box<AccountPublicKey>),
}

#[derive(Clone)]
struct StoredApproval {
    account: String,
    device: String,
    revision: u64,
    expires_at_ms: u64,
    promise: String,
    answer: Option<ApprovalAnswer>,
    shown: Option<ApprovalShown>,
    closed: bool,
}

#[derive(Default)]
struct Stored {
    accounts: BTreeMap<String, Vec<AccountKey>>,
    approvals: BTreeMap<String, StoredApproval>,
    keys: BTreeMap<String, Vec<ArtifactKey>>,
    used: BTreeMap<String, u32>,
    requests: BTreeMap<String, (Value, Value)>,
    made: u64,
    in_use: Vec<KeyRef>,
    holds_back: bool,
    held_back: Vec<AccountKey>,
    nessa: Option<SealingSecret>,
    openings: BTreeMap<String, Vec<AccountKeyOpening>>,
}

pub struct StandInKeyService {
    stored: Mutex<Stored>,
    clock: Arc<dyn Clock>,
    entropy: Arc<dyn Entropy>,
}

pub struct StandInDirectory {
    service: Arc<StandInKeyService>,
    account: String,
    device: Mutex<String>,
    faults: Mutex<VecDeque<Fault>>,
    lie: Mutex<Lie>,
    gate: Arc<Semaphore>,
    line: Mutex<Duration>,
    waiting: Notify,
    answers_given: AtomicUsize,
    saves_sent: AtomicUsize,
    server_locks: AtomicUsize,
    calls: AtomicUsize,
    pause: Mutex<Option<Arc<Pause>>>,
    pause_read: Mutex<Option<Arc<Pause>>>,
    pause_account_key: Mutex<Option<Arc<Pause>>>,
    at_read: Mutex<Option<Hook>>,
    after_save: Mutex<Option<Hook>>,
}

type Hook = Box<dyn FnOnce() + Send>;

#[derive(Default)]
pub struct Pause {
    pub reached: Notify,
    pub go_on: Notify,
}

pub struct Held {
    _permit: OwnedSemaphorePermit,
}

fn hold<Value>(of: &Mutex<Value>) -> MutexGuard<'_, Value> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl StandInKeyService {
    pub fn new(clock: Arc<dyn Clock>, entropy: Arc<dyn Entropy>) -> Arc<Self> {
        Arc::new(Self {
            stored: Mutex::default(),
            clock,
            entropy,
        })
    }

    pub fn directory(self: &Arc<Self>, account: &str) -> Arc<StandInDirectory> {
        Arc::new(StandInDirectory {
            service: self.clone(),
            account: account.to_owned(),
            device: Mutex::default(),
            faults: Mutex::default(),
            lie: Mutex::default(),
            gate: Arc::new(Semaphore::new(1)),
            line: Mutex::default(),
            waiting: Notify::new(),
            answers_given: AtomicUsize::new(0),
            saves_sent: AtomicUsize::new(0),
            server_locks: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
            pause: Mutex::default(),
            pause_read: Mutex::default(),
            pause_account_key: Mutex::default(),
            at_read: Mutex::default(),
            after_save: Mutex::default(),
        })
    }

    pub fn history(&self, account: &str) -> Vec<AccountKey> {
        hold(&self.stored)
            .accounts
            .get(account)
            .cloned()
            .unwrap_or_default()
    }

    pub fn replace_account(&self, account: &str, history: Vec<AccountKey>) {
        hold(&self.stored)
            .accounts
            .insert(account.to_owned(), history);
    }

    pub fn versions(&self, key: &str) -> Vec<ArtifactKey> {
        hold(&self.stored)
            .keys
            .get(key)
            .cloned()
            .unwrap_or_default()
    }

    pub fn replace_key(&self, key: &str, versions: Vec<ArtifactKey>) {
        hold(&self.stored).keys.insert(key.to_owned(), versions);
    }

    pub fn helps(&self, with: Option<SealingSecret>) {
        hold(&self.stored).nessa = with;
    }

    pub fn nessas_locks(&self, account: &str) -> usize {
        let newest = self.history(account).pop();
        let locks = newest.map(|record| record.locks).unwrap_or_default();
        let nessas = |one: &&AccountKeyLock| matches!(one.holder, AccountKeyHolder::Nessa { .. });
        locks.iter().filter(nessas).count()
    }

    pub fn hold_back_saves(&self, holds_back: bool) {
        hold(&self.stored).holds_back = holds_back;
    }

    pub fn held_back(&self) -> Vec<AccountKey> {
        hold(&self.stored).held_back.clone()
    }

    pub fn nothing_is_in_use(&self) {
        hold(&self.stored).in_use.clear();
    }

    pub fn use_versions(&self, in_use: Vec<KeyRef>) {
        hold(&self.stored).in_use = in_use;
    }
}

impl StandInDirectory {
    pub fn fail_next(&self, faults: impl IntoIterator<Item = Fault>) {
        hold(&self.faults).extend(faults);
    }

    pub fn asks_as(&self, device: &str) {
        device.clone_into(&mut hold(&self.device));
    }

    pub fn no_more_faults(&self) {
        hold(&self.faults).clear();
    }

    pub fn tell(&self, lie: Lie) {
        *hold(&self.lie) = lie;
    }

    pub fn answers_given(&self) -> usize {
        self.answers_given.load(Ordering::SeqCst)
    }

    pub fn pause_at_make(&self) -> Arc<Pause> {
        let pause = Arc::new(Pause::default());
        *hold(&self.pause) = Some(pause.clone());
        pause
    }

    pub fn at_next_read(&self, hook: impl FnOnce() + Send + 'static) {
        *hold(&self.at_read) = Some(Box::new(hook));
    }

    pub fn after_next_save(&self, hook: impl FnOnce() + Send + 'static) {
        *hold(&self.after_save) = Some(Box::new(hook));
    }

    fn reads(&self) {
        let hook = hold(&self.at_read).take();
        if let Some(hook) = hook {
            hook();
        }
    }

    pub fn pause_at_read(&self) -> Arc<Pause> {
        let pause = Arc::new(Pause::default());
        *hold(&self.pause_read) = Some(pause.clone());
        pause
    }

    pub fn pause_at_account_key(&self) -> Arc<Pause> {
        let pause = Arc::new(Pause::default());
        *hold(&self.pause_account_key) = Some(pause.clone());
        pause
    }

    pub fn server_locks(&self) -> usize {
        self.server_locks.load(Ordering::SeqCst)
    }

    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    pub fn saves_sent(&self) -> usize {
        self.saves_sent.load(Ordering::SeqCst)
    }

    pub fn each_way_takes(&self, time: Duration) {
        *hold(&self.line) = time;
    }

    async fn travels(&self) {
        let time = *hold(&self.line);
        if !time.is_zero() {
            clock::sleep(time).await;
        }
    }

    pub async fn hold_answers(&self) -> Held {
        Held {
            _permit: self
                .gate
                .clone()
                .acquire_owned()
                .await
                .expect("the gate is never closed"),
        }
    }

    pub async fn somebody_waits(&self) {
        self.waiting.notified().await;
    }

    async fn answers<Out: Serialize + DeserializeOwned + Send>(
        &self,
        work: impl FnOnce(&mut Stored, u64) -> Answer<Out> + Send,
    ) -> Answer<Out> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.gate.available_permits() == 0 {
            self.waiting.notify_one();
        }
        let _permit = self
            .gate
            .acquire()
            .await
            .map_err(|_| KeyServiceProblem::Unavailable)?;
        self.travels().await;
        let fault = hold(&self.faults).pop_front();
        match fault {
            Some(Fault::Offline) => return Err(KeyServiceProblem::Unavailable),
            Some(Fault::Malformed) => return Err(KeyServiceProblem::Malformed),
            Some(Fault::SlowDown) => {
                return Err(KeyServiceProblem::SlowDown {
                    seconds: SLOWED_SECONDS,
                })
            }
            Some(Fault::SignedOut) => return Err(KeyServiceProblem::SignInRequired),
            Some(Fault::AnswerLost | Fault::NotYet) | None => {}
        }
        let now = self.service.clock.now_ms();
        let answer = work(&mut hold(&self.service.stored), now);
        self.travels().await;
        if fault == Some(Fault::AnswerLost) {
            return Err(KeyServiceProblem::Unavailable);
        }
        answer
    }

    async fn once<Body: Serialize + Sync, Out: Serialize + DeserializeOwned + Send>(
        &self,
        at: &str,
        request: &str,
        body: &Body,
        work: impl FnOnce(&mut Stored, u64) -> Answer<Out> + Send,
    ) -> Answer<Out> {
        let body = serde_json::to_value((at, body)).map_err(|_| KeyServiceProblem::Refused)?;
        let request = format!("{} {request}", self.account);
        self.answers(move |stored, now| {
            if let Some((before, answer)) = stored.requests.get(&request) {
                return if *before == body {
                    serde_json::from_value(answer.clone()).map_err(|_| KeyServiceProblem::Malformed)
                } else {
                    Err(KeyServiceProblem::RequestReused)
                };
            }
            let answer = work(stored, now)?;
            let kept = serde_json::to_value(&answer).map_err(|_| KeyServiceProblem::Malformed)?;
            stored.requests.insert(request, (body, kept));
            Ok(answer)
        })
        .await
    }
}

async fn waits(at: &Mutex<Option<Arc<Pause>>>) {
    let pause = hold(at).take();
    if let Some(pause) = pause {
        pause.reached.notify_one();
        pause.go_on.notified().await;
    }
}

fn refused<Problem>(_: Problem) -> KeyServiceProblem {
    KeyServiceProblem::Refused
}

fn found(id: &str, one: &StoredApproval) -> Approval {
    let (approval, device, revision, expires_at_ms) = (
        id.to_owned(),
        one.device.clone(),
        one.revision,
        one.expires_at_ms,
    );
    match (&one.answer, &one.shown) {
        _ if one.closed => Approval::Closed {
            approval,
            device,
            revision,
            expires_at_ms,
        },
        (_, Some(shown)) => Approval::Shown {
            approval,
            device,
            revision,
            expires_at_ms,
            shown: shown.clone(),
        },
        (Some(answer), None) => Approval::Answered {
            approval,
            device,
            revision,
            expires_at_ms,
            answer: answer.clone(),
        },
        (None, None) => Approval::Asked {
            approval,
            device,
            revision,
            expires_at_ms,
            promise: one.promise.clone(),
        },
    }
}

fn approved_in(history: &[AccountKey]) -> Option<&AccountKey> {
    let (first, later) = history.split_first()?;
    Some(later.iter().fold(first, |approved, one| {
        let version = approved.public_key.version;
        let goes_on = one
            .public_key
            .follows
            .as_ref()
            .is_none_or(|follows| follows.version == version && follows.approved.is_some());
        if one.public_key.version == version || goes_on {
            one
        } else {
            approved
        }
    }))
}

fn follows_one_of<'a>(
    newest: &'a AccountKey,
    approved: &'a AccountKey,
    key: &AccountPublicKey,
) -> Answer<&'a AccountKey> {
    let follows = key.follows.as_ref().ok_or(KeyServiceProblem::KeyInUse)?;
    let before = [newest, approved]
        .into_iter()
        .find(|one| one.public_key.version == follows.version)
        .ok_or(KeyServiceProblem::ProofRefused)?;
    let step = KnownKey::read(&before.public_key)
        .and_then(|before| before.step_to(key))
        .map_err(refused)?;
    let is_newest = follows.version == newest.public_key.version;
    let is_proven = if follows.approved.is_some() {
        step.approved
    } else {
        is_newest
    };
    if step.continues && is_proven {
        Ok(before)
    } else {
        Err(KeyServiceProblem::ProofRefused)
    }
}

fn save_account_key(
    stored: &mut Stored,
    account: &str,
    request: &SaveAccountKeyRequest,
) -> Answer<AccountKey> {
    let owns_keys = stored
        .keys
        .values()
        .flatten()
        .any(|one| one.owner == account);
    let history = stored.accounts.entry(account.to_owned()).or_default();
    let current = history.last();
    match (current, request.revision) {
        (Some(current), base) if base != Some(current.revision) => {
            return Err(KeyServiceProblem::Changed {
                current: current.revision,
            })
        }
        (None, Some(_)) => return Err(KeyServiceProblem::NotFound),
        _ => {}
    }
    let key = &request.public_key;
    if key.account != account || request.locks.is_empty() {
        return Err(KeyServiceProblem::Refused);
    }
    let mut names: Vec<_> = request
        .locks
        .iter()
        .map(|lock| match &lock.holder {
            AccountKeyHolder::Device { device, .. } => device.as_str(),
            AccountKeyHolder::Recovery { .. } => "recovery",
            AccountKeyHolder::Password { .. } => "password",
            AccountKeyHolder::Nessa { .. } => "nessa",
        })
        .collect();
    names.sort_unstable();
    if names.windows(2).any(|two| two[0] == two[1]) {
        return Err(KeyServiceProblem::Refused);
    }
    let code = code_of(&AccountKey {
        public_key: key.clone(),
        revision: 0,
        server_access: request.server_access,
        earlier: request.earlier.clone(),
        locks: request.locks.clone(),
        signature: request.signature.clone(),
    })
    .map_err(refused)?;
    let versions = |one: &AccountKey| one.earlier.iter().map(|one| one.version).collect();
    let mut earlier: Vec<u32> = current.map(versions).unwrap_or_default();
    match current {
        None if key.version != 1 => return Err(KeyServiceProblem::Refused),
        Some(current) if key.version == current.public_key.version => {
            let keeps = |one: &AccountKeyLock| {
                device_of(one).is_none_or(|name| {
                    request
                        .locks
                        .iter()
                        .filter_map(device_of)
                        .any(|one| one == name)
                })
            };
            if *key != current.public_key
                || code_of(current).map_err(refused)? != code
                || !current.locks.iter().all(keeps)
            {
                return Err(KeyServiceProblem::Refused);
            }
        }
        Some(current) if key.version == current.public_key.version + 1 => {
            if key.follows.is_none() {
                if owns_keys {
                    return Err(KeyServiceProblem::KeyInUse);
                }
                earlier.clear();
            } else {
                let approved = approved_in(history).ok_or(KeyServiceProblem::Refused)?;
                let before = follows_one_of(current, approved, key)?;
                earlier = versions(before);
                earlier.push(before.public_key.version);
            }
        }
        Some(_) => return Err(KeyServiceProblem::Refused),
        None => {}
    }
    if !request.earlier.iter().map(|one| one.version).eq(earlier) {
        return Err(KeyServiceProblem::Refused);
    }
    let revision = request.revision.unwrap_or(0) + 1;
    let statement = account_key_statement(
        key,
        revision,
        request.server_access,
        &request.earlier,
        &request.locks,
    )
    .map_err(refused)?;
    let signing = from_text_32(&key.signing).map_err(refused)?;
    if !signed_by(
        &signing,
        &statement,
        &from_text(&request.signature).map_err(refused)?,
    ) {
        return Err(KeyServiceProblem::ProofRefused);
    }
    let record = AccountKey {
        public_key: key.clone(),
        revision,
        server_access: request.server_access,
        earlier: request.earlier.clone(),
        locks: request.locks.clone(),
        signature: request.signature.clone(),
    };
    if stored.holds_back {
        stored.held_back.push(record);
        return Err(KeyServiceProblem::SlowDown { seconds: 1 });
    }
    history.push(record.clone());
    Ok(record)
}

fn check_holders(
    stored: &Stored,
    owner: &str,
    key: &KeyRef,
    made_for: KeyUse,
    revision: u64,
    holders: &[LockedKey],
    signature: &str,
) -> Answer<()> {
    let account = stored
        .accounts
        .get(owner)
        .and_then(|history| history.last())
        .ok_or(KeyServiceProblem::NotFound)?;
    let mut names: Vec<_> = holders
        .iter()
        .map(|one| match &one.holder {
            KeyHolder::Account { account, .. } => format!("account {account}"),
            KeyHolder::Server { .. } => "server".to_owned(),
        })
        .collect();
    names.sort_unstable();
    if names.windows(2).any(|two| two[0] == two[1]) {
        return Err(KeyServiceProblem::Refused);
    }
    let version = holders
        .iter()
        .find_map(|one| match &one.holder {
            KeyHolder::Account {
                account,
                account_key_version,
                ..
            } if account == owner => Some(*account_key_version),
            _ => None,
        })
        .ok_or(KeyServiceProblem::Refused)?;
    let newest = account.public_key.version;
    if version != newest {
        return Err(KeyServiceProblem::AccountKeyReplaced { newest });
    }
    let statement =
        artifact_key_statement(owner, key, made_for, revision, holders).map_err(refused)?;
    let signing = from_text_32(&account.public_key.signing).map_err(refused)?;
    if signed_by(
        &signing,
        &statement,
        &from_text(signature).map_err(refused)?,
    ) {
        Ok(())
    } else {
        Err(KeyServiceProblem::ProofRefused)
    }
}

fn servers_in(holders: &[LockedKey]) -> bool {
    holders
        .iter()
        .any(|one| matches!(one.holder, KeyHolder::Server { .. }))
}

fn reads(record: &ArtifactKey, account: &str) -> bool {
    record.owner == account
        || record.holders.iter().any(
            |one| matches!(&one.holder, KeyHolder::Account { account: held, .. } if held == account),
        )
}

fn owned(record: &ArtifactKey) -> OwnedKey {
    OwnedKey {
        key: record.key.clone(),
        r#use: record.r#use,
        revision: record.revision,
        server_access: if servers_in(&record.holders) {
            ServerAccess::On
        } else {
            ServerAccess::Off
        },
        account_key_version: record
            .holders
            .iter()
            .find_map(|one| match &one.holder {
                KeyHolder::Account {
                    account,
                    account_key_version,
                    ..
                } if *account == record.owner => Some(*account_key_version),
                _ => None,
            })
            .unwrap_or_default(),
    }
}

impl Stored {
    fn moves(
        &mut self,
        account: &str,
        approval: &str,
        revision: u64,
        now: u64,
        change: impl FnOnce(&mut StoredApproval) -> Answer<()>,
    ) -> Answer<Approval> {
        let one = self
            .approvals
            .get_mut(approval)
            .filter(|one| one.account == account && now < one.expires_at_ms)
            .ok_or(KeyServiceProblem::NotFound)?;
        if one.revision != revision || one.closed {
            return Err(KeyServiceProblem::Changed {
                current: one.revision,
            });
        }
        change(one)?;
        one.revision += 1;
        Ok(found(approval, one))
    }
}

#[must_use]
pub fn keys_of(device: &str) -> DeviceKeys {
    let secret = |of: &str| {
        let hash = digest(&SHA256, format!("{of} of {device}").as_bytes());
        let mut bytes = Zeroizing::new([0; 32]);
        bytes.copy_from_slice(hash.as_ref());
        bytes
    };
    DeviceKeys {
        signing: SigningSecret::from_bytes(secret("signing")),
        sealing: SealingSecret::from_bytes(secret("sealing")),
    }
}

#[must_use]
pub fn token_of(account: &str, device: &str) -> DeviceToken {
    let claims = DeviceTokenClaims {
        account: account.to_owned(),
        device: device.to_owned(),
        sign_in: format!("sign_in_{:032x}", 1),
        issued_at_ms: 1,
    };
    let claims = serde_json::to_vec(&claims).expect("claims are JSON");
    let token = format!("{}.{}", to_text(&claims), to_text(&[0; 64]));
    DeviceToken::read(token).expect("a token of the right form")
}

#[must_use]
pub fn sign_in_of(account: &str, device: &str) -> SignIn {
    SignIn {
        session: Session {
            account: account.to_owned(),
            device: device.to_owned(),
        },
        person: "person".to_owned(),
        token: token_of(account, device),
        keys: keys_of(device),
    }
}

#[must_use]
pub fn signs_in_at(cloud: &StandInCloud, account: &str, device: &str) -> SignIn {
    let own = keys_of(device).card(device).expect("two usable keys");
    let card = DeviceCard {
        device: own.device,
        kind: DeviceKind::Computer,
        name: "A computer".to_owned(),
        signing: own.signing,
        sealing: own.sealing,
    };
    SignIn {
        token: cloud.sign_in(account, &card),
        ..sign_in_of(account, device)
    }
}

pub struct StandInSignIns {
    generation: Mutex<Option<u64>>,
    sign_in: Mutex<Option<SignIn>>,
    refused: Mutex<Vec<DeviceToken>>,
}

impl StandInSignIns {
    #[must_use]
    pub fn of(sign_in: Option<SignIn>) -> Self {
        Self {
            generation: Mutex::new(Some(1)),
            sign_in: Mutex::new(sign_in),
            refused: Mutex::default(),
        }
    }

    pub fn refusals(&self) -> Vec<DeviceToken> {
        hold(&self.refused).clone()
    }

    pub fn opens(&self, generation: Option<u64>) {
        *hold(&self.generation) = generation;
    }

    pub fn now(&self, sign_in: Option<SignIn>) {
        *hold(&self.sign_in) = sign_in;
    }
}

#[async_trait]
impl SignIns for StandInSignIns {
    fn generation(&self) -> Option<u64> {
        *hold(&self.generation)
    }

    async fn read(&self) -> Result<Option<(u64, SignIn)>, StoreProblem> {
        let generation = self.generation().ok_or(StoreProblem::Locked)?;
        let sign_in = hold(&self.sign_in).clone();
        Ok(sign_in.map(|sign_in| (generation, sign_in)))
    }

    async fn keeps(&self, generation: u64, renewed: &DeviceToken) -> Result<(), StoreProblem> {
        if self.generation() != Some(generation) {
            return Err(StoreProblem::Locked);
        }
        if let Some(sign_in) = &mut *hold(&self.sign_in) {
            sign_in.token = renewed.clone();
        }
        Ok(())
    }

    fn refused(&self, _: u64, token: &DeviceToken) {
        hold(&self.refused).push(token.clone());
    }
}

pub struct AlwaysTo(pub Arc<dyn KeyDirectory>);

impl KeyServices for AlwaysTo {
    fn of(&self, _: &Arc<Holding>) -> Arc<dyn KeyDirectory> {
        self.0.clone()
    }
}

#[async_trait]
impl KeyDirectory for StandInDirectory {
    async fn account_key(&self) -> Answer<Option<AccountKey>> {
        waits(&self.pause_account_key).await;
        let lie = hold(&self.lie).clone();
        self.answers(|stored, _| {
            let history = stored.accounts.get(&self.account);
            Ok(match lie {
                Lie::NoAccountKey => None,
                Lie::AccountKey(record) => Some(*record),
                Lie::OldAccountKey(revision) => history
                    .and_then(|history| history.iter().find(|one| one.revision == revision))
                    .cloned(),
                _ => history.and_then(|history| history.last()).cloned(),
            })
        })
        .await
    }

    async fn approved_account_key(&self) -> Answer<Option<AccountKey>> {
        let lie = hold(&self.lie).clone();
        self.answers(|stored, _| {
            if let Lie::ApprovedAccountKey(record) = lie {
                return Ok(Some(*record));
            }
            let history = stored.accounts.get(&self.account);
            Ok(history.and_then(|history| approved_in(history)).cloned())
        })
        .await
    }

    async fn save_account_key(&self, request: &SaveAccountKeyRequest) -> Answer<AccountKey> {
        self.saves_sent.fetch_add(1, Ordering::SeqCst);
        let saved = self
            .once("account", &request.request_id, request, |stored, _| {
                save_account_key(stored, &self.account, request)
            })
            .await;
        let hook = hold(&self.after_save).take();
        if let Some(hook) = hook {
            hook();
        }
        saved
    }

    async fn nessa_key(&self) -> Answer<Option<NessaKey>> {
        self.answers(|stored, _| {
            let half = stored.nessa.as_ref().map(public_half).transpose();
            Ok(half.map_err(refused)?.map(|half| NessaKey {
                sealing: to_text(&half),
            }))
        })
        .await
    }

    async fn open_account_key(&self, request: &OpenAccountKeyRequest) -> Answer<OpenedAccountKey> {
        let device = hold(&self.device).clone();
        self.answers(|stored, now| {
            let newest = stored.accounts.get(&self.account);
            let newest = newest.and_then(|history| history.last());
            let newest = newest.ok_or(KeyServiceProblem::NotFound)?;
            if newest.revision != request.revision {
                let current = newest.revision;
                return Err(KeyServiceProblem::Changed { current });
            }
            let nessas =
                |one: &&AccountKeyLock| matches!(one.holder, AccountKeyHolder::Nessa { .. });
            let lock = newest.locks.iter().find(nessas);
            let (Some(lock), Some(nessa)) = (lock, &stored.nessa) else {
                return Err(KeyServiceProblem::Forbidden);
            };
            let version = newest.public_key.version;
            let lock_for = |holder| AccountSecretLock {
                account: &self.account,
                version,
                holder,
            };
            let secret =
                open_account_secret(nessa, lock_for(AccountSecretFor::Nessa), &lock.locked);
            let half = from_text_32(&request.sealing).map_err(refused)?;
            let holder = AccountSecretFor::Device(&device);
            let entropy = &*self.service.entropy;
            let locked = secret
                .and_then(|secret| lock_account_secret(entropy, &secret, lock_for(holder), &half))
                .map_err(refused)?;
            let opening = AccountKeyOpening {
                device: device.clone(),
                version,
                at_ms: now,
            };
            let openings = stored.openings.entry(self.account.clone()).or_default();
            openings.insert(0, opening);
            Ok(OpenedAccountKey {
                device,
                version,
                revision: request.revision,
                locked,
            })
        })
        .await
    }

    async fn account_key_openings(&self) -> Answer<AccountKeyOpenings> {
        self.answers(|stored, _| {
            let openings = stored.openings.get(&self.account).cloned();
            Ok(AccountKeyOpenings {
                openings: openings.unwrap_or_default(),
            })
        })
        .await
    }

    async fn account_public_key(
        &self,
        account: &str,
        version: Option<u32>,
    ) -> Answer<Option<AccountPublicKey>> {
        self.reads();
        if let (Lie::NewestPerson(key), None) = (hold(&self.lie).clone(), version) {
            return Ok(Some(*key));
        }
        self.answers(|stored, _| {
            Ok(stored.accounts.get(account).and_then(|history| {
                history
                    .iter()
                    .rev()
                    .find(|one| version.is_none_or(|version| one.public_key.version == version))
                    .map(|one| one.public_key.clone())
            }))
        })
        .await
    }

    async fn approvals(&self) -> Answer<Vec<Approval>> {
        let lie = hold(&self.lie).clone();
        if let Lie::Approvals(listed) = lie {
            return Ok(listed);
        }
        self.answers(|stored, now| {
            Ok(stored
                .approvals
                .iter()
                .filter(|(_, one)| one.account == self.account && now < one.expires_at_ms)
                .map(|(id, one)| {
                    let mut told = one.clone();
                    match &lie {
                        Lie::Promise(promise) => told.promise.clone_from(promise),
                        Lie::Shown(shown) if one.shown.is_some() => {
                            told.shown = Some(shown.clone());
                        }
                        _ => {}
                    }
                    found(id, &told)
                })
                .collect())
        })
        .await
    }

    async fn approval(&self, approval: &str) -> Answer<Option<Approval>> {
        let lie = hold(&self.lie).clone();
        self.answers(|stored, now| {
            Ok(stored
                .approvals
                .get(approval)
                .filter(|one| one.account == self.account && now < one.expires_at_ms)
                .map(|one| {
                    let mut told = one.clone();
                    if let Lie::Answer(answer) = lie {
                        told.answer = Some(answer);
                    }
                    found(approval, &told)
                }))
        })
        .await
    }

    async fn ask_for_approval(&self, request: &AskForApprovalRequest) -> Answer<Approval> {
        self.once("approvals", &request.request_id, request, |stored, now| {
            for one in stored.approvals.values_mut() {
                if one.account == self.account && one.device == request.device {
                    one.closed = true;
                }
            }
            stored.made += 1;
            let id = format!("approval_{:032x}", stored.made);
            let one = StoredApproval {
                account: self.account.clone(),
                device: request.device.clone(),
                revision: 1,
                expires_at_ms: now + APPROVAL_LASTS_MS,
                promise: request.promise.clone(),
                answer: None,
                shown: None,
                closed: false,
            };
            let asked = found(&id, &one);
            stored.approvals.insert(id, one);
            Ok(asked)
        })
        .await
    }

    async fn answer_approval(
        &self,
        approval: &str,
        request: &AnswerApprovalRequest,
    ) -> Answer<Approval> {
        self.answers_given.fetch_add(1, Ordering::SeqCst);
        self.once(approval, &request.request_id, request, |stored, now| {
            stored.moves(&self.account, approval, request.revision, now, |one| {
                if one.device == request.answer.by {
                    return Err(KeyServiceProblem::Forbidden);
                }
                if one.answer.is_some() {
                    return Err(KeyServiceProblem::Changed {
                        current: one.revision,
                    });
                }
                one.answer = Some(request.answer.clone());
                Ok(())
            })
        })
        .await
    }

    async fn show_approval(
        &self,
        approval: &str,
        request: &ShowApprovalRequest,
    ) -> Answer<Approval> {
        self.once(approval, &request.request_id, request, |stored, now| {
            stored.moves(&self.account, approval, request.revision, now, |one| {
                if one.answer.is_none() || one.shown.is_some() {
                    return Err(KeyServiceProblem::Changed {
                        current: one.revision,
                    });
                }
                let nonce = ApprovalNonce::read(&from_text(&request.shown.nonce).map_err(refused)?)
                    .map_err(refused)?;
                let sealing = from_text_32(&request.shown.sealing).map_err(refused)?;
                if !can_be_locked_for(&*self.service.entropy, &sealing).map_err(refused)? {
                    return Err(KeyServiceProblem::Refused);
                }
                let promise = approval_promise(Asking {
                    account: &one.account,
                    device: &one.device,
                    sealing: &sealing,
                    signing: &from_text_32(&request.shown.signing).map_err(refused)?,
                    nonce: &nonce,
                });
                if promise != one.promise {
                    return Err(KeyServiceProblem::ProofRefused);
                }
                one.shown = Some(request.shown.clone());
                Ok(())
            })
        })
        .await
    }

    async fn close_approval(&self, approval: &str, request: &CloseApprovalRequest) -> Answer<()> {
        self.once(approval, &request.request_id, request, |stored, now| {
            stored.moves(&self.account, approval, request.revision, now, |one| {
                one.closed = true;
                Ok(())
            })
        })
        .await
        .map(|_| ())
    }

    async fn artifact_keys(&self, after: Option<&str>) -> Answer<OwnedKeyPage> {
        let hides = matches!(*hold(&self.lie), Lie::NoServersListed);
        self.answers(|stored, _| {
            let all: Vec<_> = stored
                .keys
                .values()
                .flatten()
                .filter(|one| one.owner == self.account)
                .collect();
            let name = |one: &ArtifactKey| format!("{}.{:010}", one.key.key, one.key.version);
            let mut rest = all
                .into_iter()
                .filter(|one| after.is_none_or(|after| name(one).as_str() > after));
            let page: Vec<_> = rest.by_ref().take(PAGE).collect();
            let next = rest.next().and(page.last()).map(|one| name(one));
            Ok(OwnedKeyPage {
                items: page
                    .into_iter()
                    .map(owned)
                    .map(|one| OwnedKey {
                        server_access: if hides {
                            ServerAccess::Off
                        } else {
                            one.server_access
                        },
                        ..one
                    })
                    .collect(),
                next,
            })
        })
        .await
    }

    async fn artifact_key(&self, key: &str, version: Option<u32>) -> Answer<Option<ArtifactKey>> {
        self.reads();
        waits(&self.pause_read).await;
        let lie = hold(&self.lie).clone();
        let hides = matches!(lie, Lie::NoArtifactKeyOnce);
        if hides {
            self.tell(Lie::None);
        }
        self.answers(|stored, _| {
            if hides {
                return Ok(None);
            }
            if let Lie::ArtifactKey(record) = lie {
                return Ok(Some(*record));
            }
            let Some(versions) = stored.keys.get(key) else {
                return Ok(None);
            };
            if !versions.last().is_some_and(|one| reads(one, &self.account)) {
                return Ok(None);
            }
            Ok(versions
                .iter()
                .rev()
                .find(|one| version.is_none_or(|version| one.key.version == version))
                .cloned())
        })
        .await
    }

    async fn make_artifact_key(&self, request: &MakeArtifactKeyRequest) -> Answer<ArtifactKey> {
        waits(&self.pause).await;
        self.once("artifacts", &request.request_id, request, |stored, _| {
            let newest = stored
                .keys
                .get(&request.key.key)
                .and_then(|versions| versions.last())
                .cloned();
            if let Some(newest) = &newest {
                if newest.owner != self.account {
                    return Err(if reads(newest, &self.account) {
                        KeyServiceProblem::Forbidden
                    } else {
                        KeyServiceProblem::NotFound
                    });
                }
                if request.previous_revision != Some(newest.revision)
                    || request.key.version <= newest.key.version
                {
                    return Err(KeyServiceProblem::Changed {
                        current: newest.revision,
                    });
                }
            }
            if newest.is_some_and(|newest| newest.r#use != request.r#use) {
                return Err(KeyServiceProblem::Refused);
            }
            let used = stored.used.get(&request.key.key).copied().unwrap_or(0);
            if request.key.version != used + 1 {
                return Err(KeyServiceProblem::Refused);
            }
            check_holders(
                stored,
                &self.account,
                &request.key,
                request.r#use,
                1,
                &request.holders,
                &request.signature,
            )?;
            let record = ArtifactKey {
                owner: self.account.clone(),
                r#use: request.r#use,
                key: request.key.clone(),
                revision: 1,
                holders: request.holders.clone(),
                signature: request.signature.clone(),
            };
            stored
                .used
                .insert(request.key.key.clone(), request.key.version);
            stored
                .keys
                .entry(request.key.key.clone())
                .or_default()
                .push(record.clone());
            Ok(record)
        })
        .await
    }

    async fn change_artifact_key(
        &self,
        key: &KeyRef,
        request: &ChangeArtifactKeyRequest,
    ) -> Answer<ArtifactKey> {
        let at = format!("{} {}", key.key, key.version);
        self.once(&at, &request.request_id, request, |stored, _| {
            let newest = stored
                .keys
                .get(&key.key)
                .and_then(|versions| versions.last())
                .cloned()
                .ok_or(KeyServiceProblem::NotFound)?;
            if newest.owner != self.account {
                return Err(if reads(&newest, &self.account) {
                    KeyServiceProblem::Forbidden
                } else {
                    KeyServiceProblem::NotFound
                });
            }
            if newest.key.version != key.version || newest.revision != request.revision {
                return Err(KeyServiceProblem::Changed {
                    current: newest.revision,
                });
            }
            if servers_in(&newest.holders) && !servers_in(&request.holders) {
                return Err(KeyServiceProblem::Refused);
            }
            check_holders(
                stored,
                &self.account,
                key,
                newest.r#use,
                newest.revision + 1,
                &request.holders,
                &request.signature,
            )?;
            let record = ArtifactKey {
                revision: newest.revision + 1,
                holders: request.holders.clone(),
                signature: request.signature.clone(),
                ..newest
            };
            if let Some(last) = stored
                .keys
                .get_mut(&key.key)
                .and_then(|versions| versions.last_mut())
            {
                *last = record.clone();
            }
            Ok(record)
        })
        .await
    }

    async fn remove_artifact_key(
        &self,
        key: &KeyRef,
        request: &RemoveArtifactKeyRequest,
    ) -> Answer<()> {
        let at = format!("{} {} remove", key.key, key.version);
        self.once(&at, &request.request_id, request, |stored, _| {
            let in_use = stored.in_use.contains(key);
            let versions = stored
                .keys
                .get_mut(&key.key)
                .filter(|versions| versions.iter().any(|one| one.owner == self.account))
                .ok_or(KeyServiceProblem::NotFound)?;
            let at = versions
                .iter()
                .position(|one| one.key.version == key.version)
                .ok_or(KeyServiceProblem::NotFound)?;
            if versions[at].revision != request.revision {
                return Err(KeyServiceProblem::Changed {
                    current: versions[at].revision,
                });
            }
            if in_use || (at + 1 == versions.len() && versions.len() > 1) {
                return Err(KeyServiceProblem::KeyInUse);
            }
            versions.remove(at);
            Ok(())
        })
        .await
    }

    async fn lock_for_servers(&self, request: &LockForServersRequest) -> Answer<ServerLock> {
        self.server_locks.fetch_add(1, Ordering::SeqCst);
        let secret = from_text_32(&request.secret).map_err(refused)?;
        let signing = from_text_32(&request.signing).map_err(refused)?;
        let locked = to_text(&[secret, signing].concat());
        self.answers(|stored, _| {
            let newest = stored
                .accounts
                .get(&self.account)
                .and_then(|history| history.last())
                .ok_or(KeyServiceProblem::NotFound)?;
            if newest.public_key.signing != request.signing {
                return Err(KeyServiceProblem::AccountKeyReplaced {
                    newest: newest.public_key.version,
                });
            }
            Ok(ServerLock {
                master_key: "stand-in".to_owned(),
                locked,
            })
        })
        .await
    }
}
