#![allow(dead_code)]

pub mod meddler;
pub mod served;

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeyAudit, AccountKeys, AuditRecord, AuditUnavailable, Caller, Clock, Holding, Initiator,
    KeptStore, KeyDirectory, KeyReaders, KeySecret, KeySeen, KeysSeen, KnownPerson, LockedCopies,
    LockedThing, LockedThings, Order, Outcome, PeopleStore, RecoveryCodes, SeenKey, Session,
    SignIn, SignIns, SignedIn, StillReads, StoreProblem, Trust, TypedCode, Uploaded, VaultCode,
    World,
};
use nessa_account_key::domain::{
    next_version, staying, AccountKeyProblem, CodeHalves, DeviceCard, Draft, Kept,
    KeyServiceProblem, OwnKey, Replacing,
};
use nessa_account_key::infrastructure::stand_in::{
    sign_in_of, AlwaysTo, Pause, StandInDirectory, StandInKeyService, StandInSignIns,
};
use nessa_account_key_core::{CopyLock, Seen};
use nessa_cloud_client::DeviceToken;
use nessa_cloud_contract::{AccountKey, DeviceIntroduction, KeyUse, SaveAccountKeyRequest};
use nessa_cloud_sealing::{
    public_half, sign_as_device, signing_half, AccountSecret, Entropy, SealingProblem,
    SealingSecret, SigningSecret,
};
use tokio::sync::Notify;
use zeroize::Zeroizing;

pub const START_MS: u64 = 1_790_000_000_000;

pub fn account(number: u8) -> String {
    format!("user_{number}")
}

pub fn device(number: u8) -> String {
    format!("device_{number:032x}")
}

pub fn caller() -> Caller {
    Caller {
        organization_id: "org".to_owned(),
        principal_id: "saurav".to_owned(),
        credential_id: "desktop".to_owned(),
        agent: None,
    }
}

pub fn by_person() -> Initiator {
    Initiator::Person(caller())
}

pub fn order(keys: &AccountKeys) -> Order {
    order_by(keys, by_person())
}

pub fn order_by(keys: &AccountKeys, initiator: Initiator) -> Order {
    at_once(keys.admits(initiator)).unwrap()
}

pub fn at_once<Value>(work: impl Future<Output = Value>) -> Value {
    let mut context = Context::from_waker(Waker::noop());
    match pin!(tokio::task::unconstrained(work)).poll(&mut context) {
        Poll::Ready(value) => value,
        Poll::Pending => panic!("a sign-in at hand was waited for"),
    }
}

pub struct OsEntropy;

impl Entropy for OsEntropy {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), SealingProblem> {
        getrandom::fill(bytes).map_err(|_| SealingProblem::NoRandomness)
    }
}

pub struct TestClock(AtomicU64);

impl TestClock {
    pub fn new() -> Arc<Self> {
        Arc::new(Self(AtomicU64::new(START_MS)))
    }

    pub fn pass_ms(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for TestClock {
    fn now_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

pub struct Dice(Mutex<u64>);

impl Dice {
    pub fn new(seed: u64) -> Arc<Self> {
        Arc::new(Self(Mutex::new(
            seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
        )))
    }

    pub fn below(&self, most: usize) -> usize {
        let mut held = self.0.lock().unwrap();
        *held ^= *held << 13;
        *held ^= *held >> 7;
        *held ^= *held << 17;
        usize::try_from((*held >> 11) % most as u64).unwrap()
    }

    pub fn one_in(&self, many: usize) -> bool {
        self.below(many) == 0
    }
}

pub fn seeds(usual: u64) -> std::ops::Range<u64> {
    let read = |name: &str, or: u64| {
        let said = std::env::var(name).ok();
        said.and_then(|text| text.parse().ok()).unwrap_or(or)
    };
    let from = read("NESSA_RUN_FROM", 1);
    from..from + read("NESSA_RUNS", usual)
}

pub fn sign_in(session: Session) -> SignIn {
    sign_in_of(&session.account, &session.device)
}

struct VaultSignIn {
    vault: Arc<Vault>,
    session: Mutex<Option<Session>>,
}

#[async_trait]
impl SignIns for VaultSignIn {
    fn generation(&self) -> Option<u64> {
        self.vault.generation()
    }

    async fn read(&self) -> Result<Option<(u64, SignIn)>, StoreProblem> {
        let generation = self.generation().ok_or(StoreProblem::Locked)?;
        let session = self.session.lock().unwrap().clone();
        Ok(session.map(|session| (generation, sign_in(session))))
    }

    async fn keeps(&self, _: u64, _: &DeviceToken) -> Result<(), StoreProblem> {
        Ok(())
    }

    fn refused(&self, _: u64, _: &DeviceToken) {}
}

struct Seat {
    kept: Arc<VaultSignIn>,
    signed_in: Arc<SignedIn>,
}

impl Seat {
    fn of(vault: Arc<Vault>, session: Session) -> Arc<Self> {
        let kept = Arc::new(VaultSignIn {
            vault,
            session: Mutex::new(Some(session)),
        });
        Arc::new(Self {
            signed_in: Arc::new(SignedIn::new(kept.clone())),
            kept,
        })
    }

    fn now(&self) -> Option<Session> {
        self.kept.session.lock().unwrap().clone()
    }

    fn becomes(&self, session: Option<Session>) {
        *self.kept.session.lock().unwrap() = session;
        self.signed_in.changes();
    }
}

pub fn holding(sign_in: SignIn) -> Arc<Holding> {
    let sign_ins = StandInSignIns::of(Some(sign_in));
    let signed_in = SignedIn::new(Arc::new(sign_ins));
    let pass = at_once(signed_in.pass()).unwrap().unwrap();
    pass.holds().unwrap()
}

pub fn code(number: u8) -> SealingSecret {
    SealingSecret::from_bytes(Zeroizing::new([number; 32]))
}

pub fn half(number: u8) -> [u8; 32] {
    public_half(&code(number)).unwrap()
}

pub fn halves(number: u8) -> CodeHalves {
    Typed::new(number).halves()
}

pub struct Typed {
    sealing: SealingSecret,
    signing: SigningSecret,
}

impl Typed {
    pub fn new(number: u8) -> Self {
        Self {
            sealing: code(number),
            signing: SigningSecret::from_bytes(Zeroizing::new([number.wrapping_add(100); 32])),
        }
    }
}

impl TypedCode for Typed {
    fn halves(&self) -> CodeHalves {
        CodeHalves {
            sealing: public_half(&self.sealing).unwrap(),
            approver: signing_half(&self.signing),
        }
    }

    fn sealing(&self) -> &SealingSecret {
        &self.sealing
    }

    fn approve(&self, statement: &[u8]) -> Option<[u8; 64]> {
        Some(sign_as_device(&self.signing, statement))
    }
}

#[derive(Default)]
pub struct Vault {
    locked: AtomicBool,
    times_locked: AtomicU64,
    writes_left: Mutex<Option<u32>>,
    kept: Mutex<BTreeMap<String, Kept>>,
    people: Mutex<BTreeMap<(String, String), KnownPerson>>,
    keys_seen: Mutex<BTreeMap<[String; 3], KeySeen>>,
    code: Mutex<Option<VaultCode>>,
    may_take: AtomicBool,
    pub pause_seen: Mutex<Option<Arc<Pause>>>,
    pub full_of_people: AtomicBool,
}

impl Vault {
    fn with_code(number: Option<u8>) -> Arc<Self> {
        let vault = Self::default();
        vault.may_take.store(true, Ordering::SeqCst);
        *vault.code.lock().unwrap() = number.map(|number| VaultCode {
            halves: halves(number),
            needs_locking: true,
        });
        Arc::new(vault)
    }

    pub fn lock(&self, locked: bool) {
        self.locked.store(locked, Ordering::SeqCst);
        self.times_locked
            .fetch_add(u64::from(locked), Ordering::SeqCst);
    }

    pub fn fail_after(&self, writes: Option<u32>) {
        *self.writes_left.lock().unwrap() = writes;
    }

    pub fn has_seen_no_lists(&self) {
        self.keys_seen.lock().unwrap().clear();
    }

    pub fn may_take(&self, may: bool) {
        self.may_take.store(may, Ordering::SeqCst);
    }

    pub fn new_code(&self, number: u8) {
        *self.code.lock().unwrap() = Some(VaultCode {
            halves: halves(number),
            needs_locking: true,
        });
    }

    pub fn knows(&self, account: &str, person: &str) -> bool {
        let key = (account.to_owned(), person.to_owned());
        self.people.lock().unwrap().contains_key(&key)
    }

    pub fn code(&self) -> Option<VaultCode> {
        *self.code.lock().unwrap()
    }

    pub fn keeps_for(&self, account: &str) -> bool {
        self.kept.lock().unwrap().contains_key(account)
    }

    pub fn kept(&self, account: &str) -> Kept {
        self.kept.lock().unwrap()[account].clone()
    }

    pub fn put_back(&self, account: &str, kept: Kept) {
        self.kept.lock().unwrap().insert(account.to_owned(), kept);
    }

    fn opened(&self, generation: u64) -> Result<(), StoreProblem> {
        if self.generation() == Some(generation) {
            Ok(())
        } else {
            Err(StoreProblem::Locked)
        }
    }

    fn writes(&self, generation: u64) -> Result<(), StoreProblem> {
        self.opened(generation)?;
        match &mut *self.writes_left.lock().unwrap() {
            Some(0) => Err(StoreProblem::Unavailable),
            Some(left) => {
                *left -= 1;
                Ok(())
            }
            None => Ok(()),
        }
    }
}

#[async_trait]
impl KeptStore for Vault {
    fn generation(&self) -> Option<u64> {
        let times = self.times_locked.load(Ordering::SeqCst);
        (!self.locked.load(Ordering::SeqCst)).then_some(times + 1)
    }

    async fn load(&self, generation: u64, account: &str) -> Result<Option<Kept>, StoreProblem> {
        self.opened(generation)?;
        Ok(self.kept.lock().unwrap().get(account).cloned())
    }

    async fn save(&self, generation: u64, account: &str, kept: &Kept) -> Result<(), StoreProblem> {
        self.writes(generation)?;
        self.put_back(account, kept.clone());
        Ok(())
    }
}

#[async_trait]
impl PeopleStore for Vault {
    async fn person(
        &self,
        generation: u64,
        account: &str,
        person: &str,
    ) -> Result<Option<KnownPerson>, StoreProblem> {
        self.opened(generation)?;
        let key = (account.to_owned(), person.to_owned());
        Ok(self.people.lock().unwrap().get(&key).cloned())
    }

    async fn trust(
        &self,
        generation: u64,
        account: &str,
        person: &str,
        had: Option<&KnownPerson>,
        now: &KnownPerson,
    ) -> Result<Trust, StoreProblem> {
        self.writes(generation)?;
        if self.full_of_people.load(Ordering::SeqCst) {
            return Ok(Trust::Full);
        }
        let name = (account.to_owned(), person.to_owned());
        let mut people = self.people.lock().unwrap();
        if people.get(&name) != had {
            return Ok(Trust::Changed);
        }
        people.insert(name, now.clone());
        Ok(Trust::Kept)
    }
}

fn seen_name(key: SeenKey<'_>) -> [String; 3] {
    [key.account, key.owner, key.key].map(str::to_owned)
}

#[async_trait]
impl KeysSeen for Vault {
    async fn newest(
        &self,
        generation: u64,
        key: SeenKey<'_>,
    ) -> Result<Option<KeySeen>, StoreProblem> {
        self.opened(generation)?;
        Ok(self.keys_seen.lock().unwrap().get(&seen_name(key)).cloned())
    }

    async fn keep_the_newer(
        &self,
        generation: u64,
        key: SeenKey<'_>,
        seen: KeySeen,
    ) -> Result<KeySeen, StoreProblem> {
        let pause = self.pause_seen.lock().unwrap().take();
        if let Some(pause) = pause {
            pause.reached.notify_one();
            pause.go_on.notified().await;
        }
        self.opened(generation)?;
        let mut all = self.keys_seen.lock().unwrap();
        let kept = all.entry(seen_name(key)).or_insert_with(|| seen.clone());
        if seen.may_be_after(kept) {
            *kept = seen;
        }
        Ok(kept.clone())
    }
}

#[async_trait]
impl RecoveryCodes for Vault {
    async fn current(&self, generation: u64) -> Result<Option<VaultCode>, StoreProblem> {
        self.opened(generation)?;
        Ok(self.code())
    }

    async fn locked(&self, generation: u64, halves: &CodeHalves) -> Result<bool, StoreProblem> {
        self.writes(generation)?;
        let mut code = self.code.lock().unwrap();
        let Some(code) = code.as_mut().filter(|code| code.halves == *halves) else {
            return Ok(false);
        };
        code.needs_locking = false;
        Ok(true)
    }

    async fn take(&self, generation: u64, halves: &CodeHalves) -> Result<bool, StoreProblem> {
        self.writes(generation)?;
        if !self.may_take.load(Ordering::SeqCst) {
            return Ok(false);
        }
        *self.code.lock().unwrap() = Some(VaultCode {
            halves: *halves,
            needs_locking: false,
        });
        Ok(true)
    }

    fn read(&self, typed: &str) -> Option<Box<dyn TypedCode>> {
        let number = typed.strip_prefix("code ")?.parse().ok()?;
        Some(Box::new(Typed::new(number)))
    }
}

#[derive(Default)]
pub struct Copies {
    pub stored: Mutex<BTreeMap<String, (String, CopyLock<String>)>>,
    pub fail: AtomicBool,
    pub bad: Mutex<Vec<String>>,
    pub pause: Mutex<Option<(Arc<Notify>, Arc<Notify>)>>,
}

impl Copies {
    pub fn put(&self, artifact: &str, key: &KeySecret, account_key_version: u32) {
        let lock = CopyLock {
            artifact: artifact.to_owned(),
            key_version: key.key.version,
            account_key_version,
        };
        self.stored
            .lock()
            .unwrap()
            .insert(artifact.to_owned(), (key.key.key.clone(), lock));
    }
}

pub struct CopiesOf {
    copies: Arc<Copies>,
    service: Arc<StandInKeyService>,
    account: String,
    pub keeps: Mutex<Vec<String>>,
}

impl CopiesOf {
    fn newest(&self) -> u32 {
        self.service
            .history(&self.account)
            .last()
            .map_or(0, |record| record.public_key.version)
    }
}

#[async_trait]
impl LockedCopies for CopiesOf {
    async fn of_key(&self, key: &str) -> Result<Vec<CopyLock<String>>, KeyServiceProblem> {
        Ok(self
            .copies
            .stored
            .lock()
            .unwrap()
            .values()
            .filter(|(held, _)| held == key)
            .map(|(_, lock)| lock.clone())
            .collect())
    }

    async fn seal_again(
        &self,
        artifact: &str,
        from: &KeySecret,
        to: &KeySecret,
    ) -> Result<(), KeyServiceProblem> {
        let bad = self
            .copies
            .bad
            .lock()
            .unwrap()
            .iter()
            .any(|one| one == artifact);
        if bad || self.copies.fail.load(Ordering::SeqCst) {
            return Err(KeyServiceProblem::Unavailable);
        }
        let pause = self.copies.pause.lock().unwrap().take();
        if let Some((reached, go_on)) = pause {
            reached.notify_one();
            go_on.notified().await;
        }
        assert_ne!(from.secret.expose(), to.secret.expose());
        let before = self.copies.stored.lock().unwrap()[artifact].1.clone();
        assert_eq!(before.key_version, from.key.version);
        self.copies.put(artifact, to, self.newest());
        Ok(())
    }

    async fn sign_again(&self, artifact: &str, key: &KeySecret) -> Result<(), KeyServiceProblem> {
        self.copies.put(artifact, key, self.newest());
        Ok(())
    }

    async fn upload_again(
        &self,
        artifact: &str,
        key: &KeySecret,
    ) -> Result<Uploaded, KeyServiceProblem> {
        if !self.keeps.lock().unwrap().iter().any(|one| one == artifact) {
            return Ok(Uploaded::NotKeptHere);
        }
        self.copies.put(artifact, key, self.newest());
        Ok(Uploaded::Yes)
    }
}

#[async_trait]
impl LockedThings for CopiesOf {
    async fn left(&self, _: &Arc<Holding>) -> Result<Vec<LockedThing>, KeyServiceProblem> {
        let stored = self.copies.stored.lock().unwrap();
        let page = |page: &String| LockedThing::Page {
            page: page.clone(),
            revision: 1,
        };
        Ok(stored.keys().map(page).collect())
    }

    async fn remove(
        &self,
        _: &Arc<Holding>,
        _: &Initiator,
        thing: &LockedThing,
    ) -> Result<(), KeyServiceProblem> {
        let pause = self.copies.pause.lock().unwrap().take();
        if let Some((reached, go_on)) = pause {
            reached.notify_one();
            go_on.notified().await;
        }
        if self.copies.fail.load(Ordering::SeqCst) {
            return Err(KeyServiceProblem::Unavailable);
        }
        let LockedThing::Page { page, .. } = thing else {
            return Err(KeyServiceProblem::Malformed);
        };
        let mut stored = self.copies.stored.lock().unwrap();
        stored.remove(page);
        if stored.is_empty() {
            self.service.nothing_is_in_use();
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Readers {
    pub gone: Mutex<Vec<String>>,
    pub not_known: AtomicBool,
}

#[async_trait]
impl KeyReaders for Readers {
    async fn still_reads(&self, _key: &str, person: &str) -> Result<StillReads, KeyServiceProblem> {
        if self.not_known.load(Ordering::SeqCst) {
            return Ok(StillReads::NotKnownHere);
        }
        if self.gone.lock().unwrap().iter().any(|gone| gone == person) {
            return Ok(StillReads::No);
        }
        Ok(StillReads::Yes)
    }
}

#[derive(Default)]
pub struct Audit {
    pub records: Mutex<Vec<AuditRecord>>,
    pub full: AtomicBool,
    pub loses_next_end: AtomicBool,
    pub at_next: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    pub at_end: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

#[async_trait]
impl AccountKeyAudit for Audit {
    async fn can_record(&self) -> Result<(), AuditUnavailable> {
        if self.full.load(Ordering::SeqCst) {
            return Err(AuditUnavailable);
        }
        Ok(())
    }

    async fn record(&self, record: &AuditRecord) -> Result<(), AuditUnavailable> {
        if self.full.load(Ordering::SeqCst) {
            return Err(AuditUnavailable);
        }
        if let Some(at_next) = self.at_next.lock().unwrap().take() {
            at_next();
        }
        if record.outcome != Outcome::Requested {
            if self.loses_next_end.swap(false, Ordering::SeqCst) {
                return Err(AuditUnavailable);
            }
            if let Some(at_end) = self.at_end.lock().unwrap().take() {
                at_end();
            }
        }
        self.records.lock().unwrap().push(record.clone());
        Ok(())
    }
}

impl Audit {
    pub fn outcomes(&self) -> Vec<Outcome> {
        let records = self.records.lock().unwrap();
        records.iter().map(|one| one.outcome).collect()
    }
}

pub struct Cloud {
    pub service: Arc<StandInKeyService>,
    pub clock: Arc<TestClock>,
    pub copies: Arc<Copies>,
    pub readers: Arc<Readers>,
}

impl Cloud {
    pub fn new() -> Self {
        let clock = TestClock::new();
        Self {
            service: StandInKeyService::new(clock.clone(), Arc::new(OsEntropy)),
            clock,
            copies: Arc::default(),
            readers: Arc::default(),
        }
    }

    pub fn device(&self, person: u8, number: u8, code: Option<u8>) -> Device {
        let session = Session {
            account: account(person),
            device: device(number),
        };
        let vault = Vault::with_code(code);
        let mut device = Device {
            keys: None,
            seat: Seat::of(vault.clone(), session.clone()),
            name: session.device,
            account: session.account.clone(),
            directory: self.service.directory(&session.account),
            vault,
            audit: Arc::default(),
            clock: self.clock.clone(),
            copies: Arc::new(CopiesOf {
                copies: self.copies.clone(),
                service: self.service.clone(),
                account: session.account,
                keeps: Mutex::default(),
            }),
            readers: self.readers.clone(),
        };
        device.directory.asks_as(&device.name);
        device.restart();
        device
    }

    pub async fn first_device(&self, person: u8, number: u8, code: u8) -> Device {
        let device = self.device(person, number, Some(code));
        device
            .keys()
            .create(order(device.keys()), false)
            .await
            .unwrap();
        device.keys().keep_up().await.unwrap();
        device
    }

    pub async fn next_device(&self, on: &Device, number: u8) -> Device {
        let person = on.account.trim_start_matches("user_").parse().unwrap();
        let new = self.device(person, number, None);
        lets_in(on, &new).await;
        new
    }
}

pub struct Device {
    keys: Option<AccountKeys>,
    seat: Arc<Seat>,
    pub name: String,
    pub account: String,
    pub directory: Arc<StandInDirectory>,
    pub vault: Arc<Vault>,
    pub audit: Arc<Audit>,
    clock: Arc<TestClock>,
    pub copies: Arc<CopiesOf>,
    pub readers: Arc<Readers>,
}

impl Device {
    pub fn keys(&self) -> &AccountKeys {
        self.keys.as_ref().unwrap()
    }

    pub fn restart(&mut self) {
        self.keys = Some(self.keys_over(self.directory.clone()));
    }

    pub fn keys_over(&self, directory: Arc<dyn KeyDirectory>) -> AccountKeys {
        AccountKeys::new(self.world(directory))
    }

    pub fn world(&self, directory: Arc<dyn KeyDirectory>) -> World {
        World {
            signed_in: self.seat.signed_in.clone(),
            kept: self.vault.clone(),
            people: self.vault.clone(),
            keys_seen: self.vault.clone(),
            codes: self.vault.clone(),
            services: Arc::new(AlwaysTo(directory)),
            copies: self.copies.clone(),
            things: self.copies.clone(),
            readers: self.readers.clone(),
            audit: self.audit.clone(),
            clock: self.clock.clone(),
            entropy: Arc::new(OsEntropy),
        }
    }

    pub async fn key(&self, id: &str) -> Result<KeySecret, AccountKeyProblem> {
        self.keys()
            .artifact_key_for(order_by(self.keys(), Initiator::Upkeep), id, KeyUse::Copy)
            .await
    }

    pub async fn new_key(&self) -> KeySecret {
        self.key(&key_id()).await.unwrap()
    }

    pub fn sign_in(&self) {
        self.seat.becomes(Some(Session {
            account: self.account.clone(),
            device: self.name.clone(),
        }));
    }

    pub fn becomes_at_next_read(&self, other: &Self) {
        let next = other.seat.now();
        let seat = self.seat.clone();
        self.directory.at_next_read(move || seat.becomes(next));
    }

    pub fn signs_out(&self) -> impl FnOnce() + Send + 'static {
        let seat = self.seat.clone();
        move || seat.becomes(None)
    }

    pub fn sign_out_at_next_read(&self) {
        self.directory.at_next_read(self.signs_out());
    }

    pub fn sign_out(&self) {
        self.seat.becomes(None);
    }

    pub async fn leaves_to(&self, next: &Self) {
        self.seat.signed_in.ends().await;
        self.seat.becomes(next.seat.now());
    }

    pub fn secret(&self) -> Option<[u8; 32]> {
        self.vault
            .kept(&self.account)
            .held
            .map(|held| *held.key.secret.expose())
    }
}

pub async fn numbers(on: &Device, new: &Device) -> (String, String, String) {
    let asked = new
        .keys()
        .ask_to_be_let_in(order(new.keys()))
        .await
        .unwrap();
    assert_eq!(asked.number, None);
    let listed = on.keys().approvals(&order(on.keys())).await.unwrap();
    let mine = listed
        .iter()
        .find(|one| one.approval == asked.approval)
        .unwrap();
    assert_eq!(
        (mine.device.as_str(), &mine.number),
        (new.name.as_str(), &None)
    );
    let shown = new.keys().status().await.unwrap().joining.unwrap();
    let listed = on.keys().approvals(&order(on.keys())).await.unwrap();
    let there = listed
        .into_iter()
        .find(|one| one.approval == asked.approval)
        .and_then(|one| one.number)
        .unwrap();
    (asked.approval, shown.number.unwrap(), there)
}

pub async fn lets_in(on: &Device, new: &Device) {
    let (approval, here, there) = numbers(on, new).await;
    assert_eq!(here, there);
    new.keys()
        .confirm_number(order(new.keys()), &approval, &there)
        .await
        .unwrap();
    on.keys()
        .let_in(order(on.keys()), &approval, &here)
        .await
        .unwrap();
    new.keys().status().await.unwrap();
}

pub fn stores_unchecked(cloud: &Cloud, account: &str, request: SaveAccountKeyRequest) {
    let mut history = cloud.service.history(account);
    history.push(AccountKey {
        public_key: request.public_key,
        revision: history.last().unwrap().revision + 1,
        server_access: request.server_access,
        earlier: request.earlier,
        locks: request.locks,
        signature: request.signature,
    });
    cloud.service.replace_account(account, history);
}

pub fn key_id() -> String {
    nessa_cloud_sealing::random_id(&OsEntropy, "key_").unwrap()
}

fn staying_in(record: &AccountKey) -> Vec<(DeviceCard, Vec<DeviceIntroduction>)> {
    let nobody = DeviceCard {
        device: "nobody".to_owned(),
        sealing: [0; 32],
        signing: [0; 32],
    };
    staying(record, &["nobody".to_owned()], &nobody).unwrap()
}

pub fn next_draft(
    follows: &AccountKey,
    secret: &AccountSecret,
    newest: &AccountKey,
    next: &AccountSecret,
    (new_code, approver): (u8, Option<u8>),
) -> Draft {
    let approve = |statement: &[u8]| {
        Ok(approver.map(|number| Typed::new(number).approve(statement).unwrap()))
    };
    next_version(
        &OsEntropy,
        &Replacing {
            account: &follows.public_key.account,
            follows: &OwnKey::opened(follows, secret.clone(), &[]).unwrap(),
            newest: Seen {
                version: newest.public_key.version,
                revision: newest.revision,
            },
            server_access: follows.server_access,
            nessa: None,
            next,
            code: halves(new_code),
            devices: &staying_in(follows),
            approve: &approve,
        },
    )
    .unwrap()
}
