use std::sync::Arc;

use nessa_account_key_core::{read_record, Offered, Reading, Seen};
use nessa_cloud_contract::{AccountKey, AccountKeyHolder, AccountPublicKey, ServerAccess};
use nessa_cloud_sealing::{
    from_text_32, open_account_secret, public_half, AccountKeys as KeyPairs, AccountSecret,
    AccountSecretFor, AccountSecretLock, Entropy, Halves,
};
use tokio::sync::{watch, Mutex};

use super::line::{By, Line, Pauses, Progress, Reached, Ready, Recorded};
use super::{
    AccountKeyAudit, Action, AuditRecord, Clock, Initiator, JoiningView, KeptStore, KeyReaders,
    KeyServices, KeysSeen, LockedCopies, Outcome, PeopleStore, RecoveryCodes, Session, Sessions,
    StoreProblem,
};
use crate::domain::{
    devices_of, first_record, follows, halves_of, names_each_device_once, new_id, next_version,
    own_secret, same_key, with_device, Accepted, AccountKeyProblem, Draft, Held, Kept,
    KeyServiceProblem, Settled, LONGEST_CHAIN_MS, MOST_VERSIONS_BEHIND,
};

pub(super) const MOST_TRIES: usize = 4;

pub struct World {
    pub sessions: Arc<dyn Sessions>,
    pub kept: Arc<dyn KeptStore>,
    pub people: Arc<dyn PeopleStore>,
    pub keys_seen: Arc<dyn KeysSeen>,
    pub codes: Arc<dyn RecoveryCodes>,
    pub services: Arc<dyn KeyServices>,
    pub copies: Arc<dyn LockedCopies>,
    pub readers: Arc<dyn KeyReaders>,
    pub audit: Arc<dyn AccountKeyAudit>,
    pub clock: Arc<dyn Clock>,
    pub entropy: Arc<dyn Entropy>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    NoneYet,
    Missing,
    Waiting,
    Ready,
    Changing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusView {
    pub status: Status,
    pub server_access: Option<bool>,
    pub joining: Option<JoiningView>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceView {
    pub device: String,
    pub this: bool,
}

#[derive(Clone, Debug)]
pub struct Order {
    initiator: Initiator,
    generation: u64,
    session: Session,
    reached: Reached,
}

impl Order {
    pub(super) fn initiator(&self) -> &Initiator {
        &self.initiator
    }

    #[must_use]
    pub fn session(&self) -> &Session {
        &self.session
    }

    #[must_use]
    pub fn progress(&self) -> Progress {
        self.reached.now()
    }

    fn by(&self) -> By {
        By {
            initiator: self.initiator.clone(),
            reached: self.reached.clone(),
        }
    }
}

pub struct AccountKeys {
    pub(super) world: World,
    pub(super) turn: Mutex<()>,
    pub(super) lists: Mutex<()>,
    pub(super) last_failed: std::sync::Mutex<Option<String>>,
    ready: Arc<Ready>,
    pauses: Arc<Pauses>,
    replaced: watch::Sender<u64>,
    unwritten: Mutex<Vec<AuditRecord>>,
}

pub(super) fn hold<Value>(held: &std::sync::Mutex<Value>) -> std::sync::MutexGuard<'_, Value> {
    held.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) struct Open {
    pub(super) line: Line,
    pub(super) kept: Kept,
}

enum Sent {
    Stored(Box<In>),
    StoredWithoutUs,
    Changed,
}

pub(super) struct In {
    pub(super) record: AccountKey,
    pub(super) secret: AccountSecret,
}

impl In {
    pub(super) fn version(&self) -> u32 {
        self.record.public_key.version
    }

    pub(super) fn has_servers(&self) -> bool {
        self.record.server_access == ServerAccess::On
    }

    fn accepted(&self) -> Accepted {
        accepted(&self.record)
    }

    pub(super) fn wants_the_same(&self, other: &Self) -> bool {
        self.version() == other.version() && self.has_servers() == other.has_servers()
    }
}

pub(super) struct Here {
    pub(super) line: Line,
    pub(super) now: In,
    pub(super) oldest_that_counts: u32,
    doubts: u64,
}

pub(super) struct Trusted {
    pub(super) version: u32,
    pub(super) halves: Halves,
}

fn accepted(record: &AccountKey) -> Accepted {
    Accepted {
        seen: Seen {
            version: record.public_key.version,
            revision: record.revision,
        },
        signature: record.signature.clone(),
    }
}

impl From<StoreProblem> for AccountKeyProblem {
    fn from(problem: StoreProblem) -> Self {
        match problem {
            StoreProblem::Locked => Self::VaultLocked,
            StoreProblem::Unavailable => Self::StorageUnavailable,
        }
    }
}

impl AccountKeys {
    #[must_use]
    pub fn new(world: World) -> Self {
        Self {
            world,
            turn: Mutex::new(()),
            lists: Mutex::new(()),
            last_failed: std::sync::Mutex::default(),
            ready: Arc::new(Ready::new()),
            pauses: Arc::new(Pauses::new()),
            replaced: watch::Sender::new(0),
            unwritten: Mutex::default(),
        }
    }

    #[must_use]
    pub fn ready(&self) -> watch::Receiver<Option<u32>> {
        self.ready.subscribe()
    }

    #[must_use]
    pub fn keys_replaced(&self) -> watch::Receiver<u64> {
        self.replaced.subscribe()
    }

    pub(super) fn may_go_on_by_itself(&self, account: &str) -> Result<(), AccountKeyProblem> {
        let left_ms = self.pause_left_ms(account);
        if left_ms == 0 {
            return Ok(());
        }
        let seconds = u32::try_from(left_ms.div_ceil(1_000)).unwrap_or(u32::MAX);
        Err(KeyServiceProblem::SlowDown { seconds }.into())
    }

    pub(super) fn pause_left_ms(&self, account: &str) -> u64 {
        self.pauses.left_ms(account)
    }

    pub(super) fn tells_replaced(&self) {
        self.replaced.send_modify(|times| *times += 1);
    }

    pub(super) fn nobody_is_ready(&self) {
        self.ready.tells_nobody();
    }

    pub(super) async fn open(&self) -> Result<Open, AccountKeyProblem> {
        let opened = self.open_now().await;
        if opened.is_err() {
            self.nobody_is_ready();
        }
        opened
    }

    pub fn admits(&self, initiator: Initiator) -> Result<Order, AccountKeyProblem> {
        let (generation, session) = self.present()?;
        Ok(Order {
            initiator,
            generation,
            session,
            reached: Reached::default(),
        })
    }

    pub fn still(&self, order: &Order) -> Result<(), AccountKeyProblem> {
        let (generation, session) = self.present()?;
        if generation != order.generation {
            Err(AccountKeyProblem::VaultLocked)
        } else if session != order.session {
            Err(AccountKeyProblem::NotConnected)
        } else {
            Ok(())
        }
    }

    fn present(&self) -> Result<(u64, Session), AccountKeyProblem> {
        let generation = self.world.kept.generation();
        let session = self.world.sessions.current();
        Ok((
            generation.ok_or(AccountKeyProblem::VaultLocked)?,
            session.ok_or(AccountKeyProblem::NotConnected)?,
        ))
    }

    pub(super) async fn open_for(&self, order: &Order) -> Result<(Open, By), AccountKeyProblem> {
        self.still(order)?;
        let open = self.open().await?;
        self.still(order)?;
        Ok((open, order.by()))
    }

    pub(super) async fn here_for(&self, order: &Order) -> Result<(Here, By), AccountKeyProblem> {
        self.still(order)?;
        let here = self.here().await?;
        self.still(order)?;
        Ok((here, order.by()))
    }

    async fn open_now(&self) -> Result<Open, AccountKeyProblem> {
        let (generation, session) = self.present()?;
        let line = Line {
            directory: self.world.services.of(&session),
            session,
            generation,
            sessions: self.world.sessions.clone(),
            kept: self.world.kept.clone(),
            ready: self.ready.clone(),
            pauses: self.pauses.clone(),
        };
        let account = &line.session.account;
        let kept = match line.store(line.kept.load(generation, account)).await? {
            Some(kept) => kept,
            None => {
                let kept = Kept::new(&*self.world.entropy)?;
                line.store(line.kept.save(generation, account, &kept))
                    .await?;
                kept
            }
        };
        Ok(Open { line, kept })
    }

    pub(super) async fn here(&self) -> Result<Here, AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let mut open = self.open().await?;
        let now = self.is_in(&mut open).await?;
        Ok(Here {
            oldest_that_counts: open.kept.oldest_version_that_counts(now.version()),
            doubts: open.kept.doubts,
            line: open.line,
            now,
        })
    }

    async fn notes(
        &self,
        here: &Here,
        change: impl FnOnce(&mut Kept),
    ) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        here.line.still()?;
        let mut open = self.open().await?;
        change(&mut open.kept);
        self.save(&open).await
    }

    pub(super) async fn finished(&self, here: &Here) -> Result<(), AccountKeyProblem> {
        let done = Settled {
            version: here.now.version(),
            server_access: here.now.has_servers(),
            doubts: here.doubts,
        };
        self.notes(here, |kept| {
            if kept.wants(done.version, done.server_access) {
                kept.settled = Some(done);
            }
        })
        .await
    }

    pub(super) async fn doubts(&self, here: &Here) -> Result<(), AccountKeyProblem> {
        self.notes(here, |kept| kept.doubts += 1).await
    }

    pub(super) async fn still_wanted(&self, here: &Here) -> Result<(), AccountKeyProblem> {
        here.line.still()?;
        let now = self.here().await?;
        here.line.still()?;
        if now.now.wants_the_same(&here.now) {
            Ok(())
        } else {
            Err(AccountKeyProblem::KeyChanging)
        }
    }

    pub(super) async fn save(&self, open: &Open) -> Result<(), AccountKeyProblem> {
        let line = &open.line;
        let account = &line.session.account;
        line.store(line.kept.save(line.generation, account, &open.kept))
            .await
    }

    pub(super) async fn writes_every_end(&self) -> Result<(), AccountKeyProblem> {
        let mut unwritten = self.unwritten.lock().await;
        while let Some(record) = unwritten.first() {
            self.world
                .audit
                .record(record)
                .await
                .map_err(|_| AccountKeyProblem::AuditUnavailable)?;
            unwritten.remove(0);
        }
        Ok(())
    }

    pub(super) async fn audited<Value>(
        &self,
        line: &Line,
        by: impl Into<By>,
        action: Action,
        work: impl AsyncFnOnce(Recorded) -> Result<Value, AccountKeyProblem>,
    ) -> Result<Value, AccountKeyProblem> {
        let By { initiator, reached } = by.into();
        self.writes_every_end().await?;
        let mut record = AuditRecord {
            operation_id: new_id(&*self.world.entropy, "operation_")?,
            account: line.session.account.clone(),
            device: line.session.device.clone(),
            initiator,
            action,
            outcome: Outcome::Requested,
        };
        self.world
            .audit
            .record(&record)
            .await
            .map_err(|_| AccountKeyProblem::AuditUnavailable)?;
        let result = work(Recorded::after_the_audit(reached.clone())).await;
        if result.is_ok() {
            reached.reaches(Progress::Done);
        }
        record.outcome = match &result {
            Ok(_) => Outcome::Done,
            Err(problem) => Outcome::Failed {
                cause: problem.cause(),
            },
        };
        self.unwritten.lock().await.push(record);
        let recorded = self.writes_every_end().await;
        line.still()?;
        let done = result?;
        recorded.map(|()| done)
    }

    pub(super) async fn leads_to(
        &self,
        line: &Line,
        (from, mut halves): (u32, Halves),
        to: &AccountPublicKey,
    ) -> Result<bool, AccountKeyProblem> {
        if to.version - from > MOST_VERSIONS_BEHIND {
            return Ok(false);
        }
        let started = self.world.clock.now_ms();
        for version in from + 1..=to.version {
            if self.world.clock.now_ms().saturating_sub(started) > LONGEST_CHAIN_MS {
                return Err(KeyServiceProblem::Unavailable.into());
            }
            let next = if version == to.version {
                to.clone()
            } else {
                line.account_public_key(&to.account, Some(version))
                    .await?
                    .ok_or(KeyServiceProblem::Malformed)?
            };
            if next.version != version || next.account != to.account {
                return Err(KeyServiceProblem::Malformed.into());
            }
            if !follows(&halves, &next)? {
                return Ok(false);
            }
            halves = halves_of(&next)?;
        }
        Ok(true)
    }

    pub(super) async fn check(
        &self,
        open: &Open,
        trusted: Trusted,
        record: AccountKey,
    ) -> Result<Result<In, Accepted>, AccountKeyProblem> {
        if record.public_key.account != open.line.session.account {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let now = accepted(&record);
        if !open.kept.takes(&now) {
            return Err(KeyServiceProblem::Unavailable.into());
        }
        let offered = halves_of(&record.public_key)?;
        let seen = Seen {
            version: trusted.version,
            revision: 0,
        };
        let reading = read_record(
            seen,
            Offered {
                version: now.seen.version,
                revision: now.seen.revision,
                same_public_key: offered == trusted.halves,
                same_record: true,
            },
        );
        match reading {
            Reading::Older => return Err(KeyServiceProblem::Unavailable.into()),
            Reading::Refused => return Err(AccountKeyProblem::NotTrusted),
            Reading::Same | Reading::Newer => {}
            Reading::FollowTheChain => {
                let from = (trusted.version, trusted.halves);
                if !self.leads_to(&open.line, from, &record.public_key).await? {
                    return Err(AccountKeyProblem::NotTrusted);
                }
            }
        }
        if !same_key(&record, &offered)? || !names_each_device_once(&record) {
            return Err(AccountKeyProblem::NotTrusted);
        }
        Ok(
            match own_secret(&record, &open.line.session.device, &open.kept.sealing)? {
                Some(secret) => Ok(In { record, secret }),
                None => Err(now),
            },
        )
    }

    pub(super) async fn accept(
        &self,
        open: &mut Open,
        trusted: Trusted,
        record: AccountKey,
    ) -> Result<Option<In>, AccountKeyProblem> {
        match self.check(open, trusted, record).await? {
            Ok(found) => self.goes_on_with(open, found).await.map(Some),
            Err(accepted) => {
                open.line.tells(None);
                let line = open.line.clone();
                let audited = self
                    .audited(
                        &line,
                        Initiator::Upkeep,
                        Action::DropAccountKey,
                        async |_| self.drops(open, accepted.clone()).await,
                    )
                    .await;
                if open.kept.held.is_some() {
                    self.drops(open, accepted).await?;
                }
                audited.map(|()| None)
            }
        }
    }

    async fn drops(&self, open: &mut Open, accepted: Accepted) -> Result<(), AccountKeyProblem> {
        open.kept.shut_out(accepted);
        self.save(open).await
    }

    pub(super) async fn goes_on_with(
        &self,
        open: &mut Open,
        found: In,
    ) -> Result<In, AccountKeyProblem> {
        open.line.still()?;
        let now = found.accepted();
        if open.kept.held.as_ref().map(|held| &held.accepted) != Some(&now) {
            open.kept.holds(Held {
                secret: found.secret.clone(),
                accepted: now,
                server_access: found.has_servers(),
                devices: devices_of(&found.record).map(str::to_owned).collect(),
            });
            self.save(open).await?;
        }
        open.line.tells(Some(found.version()));
        Ok(found)
    }

    async fn finds_own_first_key(
        &self,
        open: &mut Open,
        record: &AccountKey,
    ) -> Result<Option<Trusted>, AccountKeyProblem> {
        let Some(first) = open.kept.first.clone() else {
            return Ok(None);
        };
        let mine = KeyPairs::of(&first)?.halves();
        let stored = if record.public_key.version == 1 {
            record.public_key.clone()
        } else {
            open.line
                .account_public_key(&open.line.session.account, Some(1))
                .await?
                .ok_or(KeyServiceProblem::Malformed)?
        };
        if halves_of(&stored)? == mine {
            return Ok(Some(Trusted {
                version: 1,
                halves: mine,
            }));
        }
        open.kept.first = None;
        self.save(open).await?;
        Ok(None)
    }

    pub(super) async fn refresh(&self, open: &mut Open) -> Result<Option<In>, AccountKeyProblem> {
        let record = open.line.account_key().await?;
        let trusted = match &open.kept.held {
            Some(held) => Some(Trusted {
                version: held.accepted.seen.version,
                halves: KeyPairs::of(&held.secret)?.halves(),
            }),
            None => match &record {
                Some(record) => self.finds_own_first_key(open, record).await?,
                None => None,
            },
        };
        match (record, trusted) {
            (Some(record), Some(trusted)) => self.accept(open, trusted, record).await,
            (None, Some(_)) => Err(KeyServiceProblem::Unavailable.into()),
            (_, None) => Ok(None),
        }
    }

    pub(super) async fn is_in(&self, open: &mut Open) -> Result<In, AccountKeyProblem> {
        self.refresh(open).await?.ok_or(AccountKeyProblem::Missing)
    }

    async fn send(
        &self,
        on: &Recorded,
        open: &mut Open,
        mut draft: Draft,
        secret: &AccountSecret,
    ) -> Result<Sent, AccountKeyProblem> {
        let session = &open.line.session;
        open.kept
            .introducer(&session.account, &session.device)
            .introduces_all(&mut draft.locks)?;
        let keys = KeyPairs::of(secret)?;
        let revision = draft.revision();
        let request = draft.sign(new_id(&*self.world.entropy, "request_")?, &keys)?;
        match open.line.save_account_key(on, &request).await {
            Ok(record) => {
                if record.revision != revision || record.signature != request.signature {
                    return Err(KeyServiceProblem::Malformed.into());
                }
                let trusted = Trusted {
                    version: request.public_key.version,
                    halves: keys.halves(),
                };
                let found = self.accept(open, trusted, record).await?;
                Ok(found.map_or(Sent::StoredWithoutUs, |found| Sent::Stored(Box::new(found))))
            }
            Err(AccountKeyProblem::Service(KeyServiceProblem::Changed { .. })) => Ok(Sent::Changed),
            Err(problem) => Err(problem),
        }
    }

    pub(super) async fn change(
        &self,
        on: &Recorded,
        open: &mut Open,
        decide: impl Fn(&In) -> Result<Option<Draft>, AccountKeyProblem> + Send,
    ) -> Result<In, AccountKeyProblem> {
        for _ in 0..MOST_TRIES {
            let now = self.is_in(open).await?;
            let Some(draft) = decide(&now)? else {
                return Ok(now);
            };
            match self.send(on, open, draft, &now.secret).await? {
                Sent::Stored(stored) => return Ok(*stored),
                Sent::StoredWithoutUs => return Err(AccountKeyProblem::Missing),
                Sent::Changed => {}
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    pub(super) async fn replace(
        &self,
        on: &Recorded,
        open: &mut Open,
        initiator: &Initiator,
        mut decide: impl FnMut(&In, &[String]) -> Result<(Option<String>, ServerAccess), AccountKeyProblem>
            + Send,
    ) -> Result<(), AccountKeyProblem> {
        for _ in 0..MOST_TRIES {
            let now = self.is_in(open).await?;
            let held = open.kept.held.as_ref();
            let seen = held.map_or_else(Vec::new, |held| held.devices.clone());
            let (without, server_access) = decide(&now, &seen)?;
            let strangers = match &without {
                Some(device) => {
                    let session = &open.line.session;
                    let introducer = open.kept.introducer(&session.account, &session.device);
                    let mut strangers = introducer.strangers(&now.record.locks, device)?;
                    let gone = |one: &&String| {
                        *one != device && devices_of(&now.record).all(|named| named != *one)
                    };
                    strangers.extend(seen.iter().filter(gone).cloned());
                    strangers
                }
                None => Vec::new(),
            };
            let left_out: Vec<_> = without.into_iter().chain(strangers.clone()).collect();
            if devices_of(&now.record).all(|one| left_out.iter().any(|gone| gone == one)) {
                return Err(AccountKeyProblem::LastDevice);
            }
            let next = AccountSecret::random(&*self.world.entropy)?;
            let draft = next_version(
                &*self.world.entropy,
                &now.record,
                &now.secret,
                &next,
                &left_out,
                server_access,
            )?;
            let sent = if strangers.is_empty() {
                self.send(on, open, draft, &next).await?
            } else {
                let line = open.line.clone();
                let action = Action::LeaveOutDevices { devices: strangers };
                let sent = self
                    .audited(&line, initiator.clone(), action, async |_| {
                        match self.send(on, open, draft, &next).await? {
                            Sent::Changed => Err(AccountKeyProblem::KeyChanging),
                            stored => Ok(stored),
                        }
                    })
                    .await;
                match sent {
                    Err(AccountKeyProblem::KeyChanging) => Sent::Changed,
                    sent => sent?,
                }
            };
            if !matches!(sent, Sent::Changed) {
                return Ok(());
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    async fn first_secret(&self, open: &mut Open) -> Result<AccountSecret, AccountKeyProblem> {
        if let Some(first) = &open.kept.first {
            return Ok(first.clone());
        }
        let secret = AccountSecret::random(&*self.world.entropy)?;
        open.kept.first = Some(secret.clone());
        self.save(open).await?;
        Ok(secret)
    }

    pub async fn create(&self, order: Order) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let (mut open, by) = self.open_for(&order).await?;
        let line = open.line.clone();
        self.audited(&line, by, Action::MakeAccountKey, async |on| {
            if self.refresh(&mut open).await?.is_some() {
                return Err(AccountKeyProblem::AlreadyExists);
            }
            if open.line.account_key().await?.is_some() {
                return Err(AccountKeyProblem::AlreadyExists);
            }
            let code = self.world.codes.current(open.line.generation);
            let code = open
                .line
                .store(code)
                .await?
                .ok_or(AccountKeyProblem::RecoveryCodeMissing)?;
            let secret = self.first_secret(&mut open).await?;
            let mine = open.kept.card(&line.session.device)?;
            let draft = first_record(
                &*self.world.entropy,
                &line.session.account,
                &secret,
                &mine,
                &code.half,
            )?;
            match self.send(&on, &mut open, draft, &secret).await? {
                Sent::Stored(made) => {
                    open.kept.settled = Some(Settled {
                        version: made.version(),
                        server_access: made.has_servers(),
                        doubts: open.kept.doubts,
                    });
                    self.save(&open).await
                }
                _ => match self.refresh(&mut open).await? {
                    Some(_) => Ok(()),
                    None => Err(AccountKeyProblem::AlreadyExists),
                },
            }
        })
        .await
    }

    pub async fn recover(&self, order: Order, typed: &str) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let (mut open, by) = self.open_for(&order).await?;
        let line = open.line.clone();
        self.audited(&line, by, Action::Recover, async |on| {
            let code = self
                .world
                .codes
                .read(typed)
                .ok_or(AccountKeyProblem::RecoveryCodeWrong)?;
            if self.refresh(&mut open).await?.is_some() {
                return Err(AccountKeyProblem::AlreadyExists);
            }
            let mine = open.kept.card(&line.session.device)?;
            for _ in 0..MOST_TRIES {
                let record = open
                    .line
                    .account_key()
                    .await?
                    .ok_or(AccountKeyProblem::Missing)?;
                if !open.kept.takes(&accepted(&record)) {
                    return Err(KeyServiceProblem::Unavailable.into());
                }
                let secret = opened_with_code(&record, &line.session.account, &code)?;
                let draft = with_device(&*self.world.entropy, &record, &secret, &mine, Vec::new())?;
                let sent = self.send(&on, &mut open, draft, &secret).await?;
                if matches!(sent, Sent::Stored(_)) {
                    return Ok(());
                }
            }
            Err(KeyServiceProblem::Unavailable.into())
        })
        .await
    }

    pub async fn devices(&self, order: &Order) -> Result<Vec<DeviceView>, AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let (mut open, _) = self.open_for(order).await?;
        let now = self.is_in(&mut open).await?;
        let gone_or_named = match &open.kept.held {
            Some(held) => held.devices.clone(),
            None => devices_of(&now.record).map(str::to_owned).collect(),
        };
        Ok(gone_or_named
            .into_iter()
            .map(|device| DeviceView {
                this: device == open.line.session.device,
                device,
            })
            .collect())
    }

    pub async fn remove_device(&self, order: Order, device: &str) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let (mut open, by) = self.open_for(&order).await?;
        let line = open.line.clone();
        self.audited(
            &line,
            by,
            Action::RemoveDevice {
                device: device.to_owned(),
            },
            async |on| {
                self.is_in(&mut open).await?;
                let mut may_come = open.kept.sent_yes.iter().any(|one| one.device == device);
                self.replace(&on, &mut open, order.initiator(), |now, seen| {
                    let named = devices_of(&now.record).any(|one| one == device);
                    if named && devices_of(&now.record).count() == 1 {
                        return Err(AccountKeyProblem::LastDevice);
                    }
                    may_come |= seen.iter().any(|one| one == device);
                    if !may_come {
                        return Err(AccountKeyProblem::DeviceNotFound);
                    }
                    Ok((Some(device.to_owned()), now.record.server_access))
                })
                .await
            },
        )
        .await
    }

    pub async fn set_server_access(&self, order: Order, on: bool) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let (mut open, by) = self.open_for(&order).await?;
        let line = open.line.clone();
        self.audited(
            &line,
            by,
            Action::SetServerAccess { on },
            async |recorded| {
                if on {
                    return self
                        .change(&recorded, &mut open, |now| {
                            Ok(Some(Draft {
                                server_access: ServerAccess::On,
                                ..Draft::of(&now.record)
                            }))
                        })
                        .await
                        .map(|_| ());
                }
                self.replace(&recorded, &mut open, order.initiator(), |_, _| {
                    Ok((None, ServerAccess::Off))
                })
                .await
            },
        )
        .await
    }
}

fn opened_with_code(
    record: &AccountKey,
    account: &str,
    code: &nessa_cloud_sealing::SealingSecret,
) -> Result<AccountSecret, AccountKeyProblem> {
    let half = public_half(code)?;
    let lock = record
        .locks
        .iter()
        .find(|lock| match &lock.holder {
            AccountKeyHolder::Recovery { sealing } => from_text_32(sealing) == Ok(half),
            _ => false,
        })
        .ok_or(AccountKeyProblem::RecoveryCodeWrong)?;
    let secret = open_account_secret(
        code,
        AccountSecretLock {
            account,
            version: record.public_key.version,
            holder: AccountSecretFor::Recovery,
        },
        &lock.locked,
    )?;
    let halves = KeyPairs::of(&secret)?.halves();
    if record.public_key.account != account || !same_key(record, &halves)? {
        return Err(AccountKeyProblem::NotTrusted);
    }
    Ok(secret)
}
