use std::sync::Arc;

use nessa_account_key_core::{read_record, Offered, Reading, Seen};
use nessa_cloud_contract::{AccountKey, AccountKeyHolder, AccountPublicKey, ServerAccess};
use nessa_cloud_sealing::{
    from_text_32, open_account_secret, public_half, AccountKeys as KeyPairs, AccountSecret,
    AccountSecretFor, AccountSecretLock, Entropy, Halves,
};
use tokio::sync::{watch, Mutex};

use super::{
    AccountKeyAudit, Action, AuditRecord, Caller, Clock, Initiator, JoiningView, KeptStore,
    KeyDirectory, KeyReaders, KeyServices, LockedCopies, Outcome, PeopleStore, RecoveryCodes,
    Session, Sessions, StoreProblem,
};
use crate::domain::{
    devices_of, first_record, follows, halves_of, new_id, next_version, own_secret, same_key,
    with_device, Accepted, AccountKeyProblem, Draft, Held, Kept, KeyServiceProblem, Settled,
    LONGEST_CHAIN_MS, MOST_VERSIONS_BEHIND,
};

const MOST_TRIES: usize = 4;

pub struct World {
    pub sessions: Arc<dyn Sessions>,
    pub kept: Arc<dyn KeptStore>,
    pub people: Arc<dyn PeopleStore>,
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

pub struct AccountKeys {
    pub(super) world: World,
    pub(super) turn: Mutex<()>,
    pub(super) last_failed: std::sync::Mutex<Option<String>>,
    ready: watch::Sender<Option<u32>>,
    replaced: watch::Sender<u64>,
}

pub(super) fn hold<Value>(held: &std::sync::Mutex<Value>) -> std::sync::MutexGuard<'_, Value> {
    held.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) struct Open {
    pub(super) session: Session,
    pub(super) generation: u64,
    pub(super) directory: Arc<dyn KeyDirectory>,
    pub(super) kept: Kept,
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
    pub(super) session: Session,
    pub(super) generation: u64,
    pub(super) directory: Arc<dyn KeyDirectory>,
    pub(super) now: In,
    pub(super) oldest_that_counts: u32,
    doubts: u64,
}

pub(super) struct Trusted {
    pub(super) version: u32,
    pub(super) halves: Halves,
    pub(super) accepted: Option<Accepted>,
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
            last_failed: std::sync::Mutex::default(),
            ready: watch::Sender::new(None),
            replaced: watch::Sender::new(0),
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

    pub(super) fn tells_replaced(&self) {
        self.replaced.send_modify(|times| *times += 1);
    }

    pub(super) fn tells(&self, version: Option<u32>) {
        self.ready.send_if_modified(|told| {
            let changed = *told != version;
            *told = version;
            changed
        });
    }

    pub(super) async fn open(&self) -> Result<Open, AccountKeyProblem> {
        let opened = self.open_now().await;
        if opened.is_err() {
            self.tells(None);
        }
        opened
    }

    async fn open_now(&self) -> Result<Open, AccountKeyProblem> {
        let generation = self
            .world
            .kept
            .generation()
            .ok_or(AccountKeyProblem::VaultLocked)?;
        let session = self
            .world
            .sessions
            .current()
            .ok_or(AccountKeyProblem::NotConnected)?;
        let kept = match self.world.kept.load(generation, &session.account).await? {
            Some(kept) => kept,
            None => {
                let kept = Kept::new(&*self.world.entropy)?;
                self.world
                    .kept
                    .save(generation, &session.account, &kept)
                    .await?;
                kept
            }
        };
        Ok(Open {
            directory: self.world.services.of(&session),
            session,
            generation,
            kept,
        })
    }

    pub(super) fn still(
        &self,
        session: &Session,
        generation: u64,
    ) -> Result<(), AccountKeyProblem> {
        let problem = if self.world.kept.generation() != Some(generation) {
            AccountKeyProblem::VaultLocked
        } else if self.world.sessions.current().as_ref() != Some(session) {
            AccountKeyProblem::NotConnected
        } else {
            return Ok(());
        };
        self.tells(None);
        Err(problem)
    }

    pub(super) async fn here(&self) -> Result<Here, AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let mut open = self.open().await?;
        let now = self.is_in(&mut open).await?;
        Ok(Here {
            oldest_that_counts: open.kept.oldest_version_that_counts(now.version()),
            doubts: open.kept.doubts,
            session: open.session,
            generation: open.generation,
            directory: open.directory,
            now,
        })
    }

    async fn notes(
        &self,
        here: &Here,
        change: impl FnOnce(&mut Kept),
    ) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        self.still(&here.session, here.generation)?;
        let mut open = self.open().await?;
        if open.kept.held.is_none() {
            return Ok(());
        }
        change(&mut open.kept);
        self.save(&open).await
    }

    pub(super) async fn finished(&self, here: &Here) -> Result<(), AccountKeyProblem> {
        let done = Settled {
            version: here.now.version(),
            server_access: here.now.has_servers(),
            doubts: here.doubts,
        };
        self.notes(here, |kept| kept.settled = Some(done)).await
    }

    pub(super) async fn doubts(&self, here: &Here) -> Result<(), AccountKeyProblem> {
        self.notes(here, |kept| kept.doubts += 1).await
    }

    pub(super) async fn still_wanted(&self, here: &Here) -> Result<(), AccountKeyProblem> {
        self.still(&here.session, here.generation)?;
        let now = self.here().await?;
        if now.session != here.session {
            return Err(AccountKeyProblem::NotConnected);
        }
        if now.now.wants_the_same(&here.now) {
            Ok(())
        } else {
            Err(AccountKeyProblem::KeyChanging)
        }
    }

    pub(super) async fn save(&self, open: &Open) -> Result<(), AccountKeyProblem> {
        self.still(&open.session, open.generation)?;
        Ok(self
            .world
            .kept
            .save(open.generation, &open.session.account, &open.kept)
            .await?)
    }

    pub(super) async fn audited<Value>(
        &self,
        session: &Session,
        initiator: Initiator,
        action: Action,
        work: impl std::future::Future<Output = Result<Value, AccountKeyProblem>> + Send,
    ) -> Result<Value, AccountKeyProblem> {
        let mut record = AuditRecord {
            operation_id: new_id(&*self.world.entropy, "operation_")?,
            account: session.account.clone(),
            device: session.device.clone(),
            initiator,
            action,
            outcome: Outcome::Requested,
        };
        self.world
            .audit
            .record(&record)
            .await
            .map_err(|_| AccountKeyProblem::AuditUnavailable)?;
        let result = work.await;
        record.outcome = match &result {
            Ok(_) => Outcome::Done,
            Err(problem) => Outcome::Failed {
                cause: problem.cause(),
            },
        };
        match (self.world.audit.record(&record).await, &result) {
            (Err(_), Ok(_)) => Err(AccountKeyProblem::AuditUnavailable),
            _ => result,
        }
    }

    pub(super) async fn leads_to(
        &self,
        directory: &dyn KeyDirectory,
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
                directory
                    .account_public_key(&to.account, Some(version))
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
        if record.public_key.account != open.session.account {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let now = accepted(&record);
        if !open.kept.takes(&now) {
            return Err(KeyServiceProblem::Unavailable.into());
        }
        let offered = halves_of(&record.public_key)?;
        let seen = Seen {
            version: trusted.version,
            revision: trusted.accepted.as_ref().map_or(0, |one| one.seen.revision),
        };
        let reading = read_record(
            seen,
            Offered {
                version: now.seen.version,
                revision: now.seen.revision,
                same_public_key: offered == trusted.halves,
                same_record: trusted.accepted.as_ref() == Some(&now),
            },
        );
        match reading {
            Reading::Older => return Err(KeyServiceProblem::Unavailable.into()),
            Reading::Refused => return Err(AccountKeyProblem::NotTrusted),
            Reading::Same | Reading::Newer => {}
            Reading::FollowTheChain => {
                let from = (trusted.version, trusted.halves);
                if !self
                    .leads_to(&*open.directory, from, &record.public_key)
                    .await?
                {
                    return Err(AccountKeyProblem::NotTrusted);
                }
            }
        }
        if !same_key(&record, &offered)? {
            return Err(AccountKeyProblem::NotTrusted);
        }
        Ok(
            match own_secret(&record, &open.session.device, &open.kept.sealing)? {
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
                self.tells(None);
                let session = open.session.clone();
                let audited = self
                    .audited(&session, Initiator::Upkeep, Action::DropAccountKey, async {
                        self.drops(open, accepted.clone()).await
                    })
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
        self.still(&open.session, open.generation)?;
        let now = found.accepted();
        if open.kept.held.as_ref().map(|held| &held.accepted) != Some(&now) {
            open.kept.holds(Held {
                secret: found.secret.clone(),
                accepted: now,
                server_access: found.has_servers(),
            });
            self.save(open).await?;
        }
        self.tells(Some(found.version()));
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
            open.directory
                .account_public_key(&open.session.account, Some(1))
                .await?
                .ok_or(KeyServiceProblem::Malformed)?
        };
        if halves_of(&stored)? == mine {
            return Ok(Some(Trusted {
                version: 1,
                halves: mine,
                accepted: None,
            }));
        }
        open.kept.first = None;
        self.save(open).await?;
        Ok(None)
    }

    pub(super) async fn refresh(&self, open: &mut Open) -> Result<Option<In>, AccountKeyProblem> {
        let record = open.directory.account_key().await?;
        let trusted = match &open.kept.held {
            Some(held) => Some(Trusted {
                version: held.accepted.seen.version,
                halves: KeyPairs::of(&held.secret)?.halves(),
                accepted: Some(held.accepted.clone()),
            }),
            None => match &record {
                Some(record) => self.finds_own_first_key(open, record).await?,
                None => None,
            },
        };
        match (record, trusted) {
            (Some(record), Some(trusted)) => self.accept(open, trusted, record).await,
            (None, Some(_)) => Err(KeyServiceProblem::Unavailable.into()),
            (_, None) => {
                self.still(&open.session, open.generation)?;
                Ok(None)
            }
        }
    }

    pub(super) async fn is_in(&self, open: &mut Open) -> Result<In, AccountKeyProblem> {
        self.refresh(open).await?.ok_or(AccountKeyProblem::Missing)
    }

    async fn send(
        &self,
        open: &mut Open,
        draft: Draft,
        secret: &AccountSecret,
    ) -> Result<Option<In>, AccountKeyProblem> {
        let keys = KeyPairs::of(secret)?;
        let revision = draft.revision();
        let request = draft.sign(new_id(&*self.world.entropy, "request_")?, &keys)?;
        if request.revision.is_some() && open.kept.sent_after != request.revision {
            open.kept.sent_after = request.revision;
            self.save(open).await?;
        }
        self.still(&open.session, open.generation)?;
        let mut answer = open.directory.save_account_key(&request).await;
        if answer == Err(KeyServiceProblem::Unavailable) {
            answer = open.directory.save_account_key(&request).await;
        }
        match answer {
            Ok(record) => {
                if record.revision != revision || record.signature != request.signature {
                    return Err(KeyServiceProblem::Malformed.into());
                }
                let trusted = Trusted {
                    version: request.public_key.version,
                    halves: keys.halves(),
                    accepted: None,
                };
                self.accept(open, trusted, record).await
            }
            Err(KeyServiceProblem::Changed { .. }) => Ok(None),
            Err(problem) => Err(problem.into()),
        }
    }

    pub(super) async fn change(
        &self,
        open: &mut Open,
        mut decide: impl FnMut(&In) -> Result<Option<Draft>, AccountKeyProblem> + Send,
    ) -> Result<In, AccountKeyProblem> {
        for _ in 0..MOST_TRIES {
            let now = self.is_in(open).await?;
            let draft = match decide(&now)? {
                Some(draft) => draft,
                None if open.kept.sent_after == Some(now.record.revision) => Draft::of(&now.record),
                None => return Ok(now),
            };
            if let Some(stored) = self.send(open, draft, &now.secret).await? {
                return Ok(stored);
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    pub(super) async fn replace(
        &self,
        open: &mut Open,
        mut decide: impl FnMut(&Kept, &In) -> Result<Option<(Option<String>, ServerAccess)>, AccountKeyProblem>
            + Send,
    ) -> Result<(), AccountKeyProblem> {
        for _ in 0..MOST_TRIES {
            let now = self.is_in(open).await?;
            let Some((without, server_access)) = decide(&open.kept, &now)? else {
                return Ok(());
            };
            let next = AccountSecret::random(&*self.world.entropy)?;
            let draft = next_version(
                &*self.world.entropy,
                &now.record,
                &now.secret,
                &next,
                without.as_deref(),
                server_access,
            )?;
            let sent = self.send(open, draft, &next).await?;
            if sent.is_some() || open.kept.held.is_none() {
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

    pub async fn create(&self, caller: Caller) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let mut open = self.open().await?;
        let session = open.session.clone();
        self.audited(
            &session,
            Initiator::Person(caller),
            Action::MakeAccountKey,
            async {
                if self.refresh(&mut open).await?.is_some() {
                    return Err(AccountKeyProblem::AlreadyExists);
                }
                if open.directory.account_key().await?.is_some() {
                    return Err(AccountKeyProblem::AlreadyExists);
                }
                let code = self
                    .world
                    .codes
                    .current(open.generation)
                    .await?
                    .ok_or(AccountKeyProblem::RecoveryCodeMissing)?;
                let secret = self.first_secret(&mut open).await?;
                let mine = public_half(&open.kept.sealing)?;
                let draft = first_record(
                    &*self.world.entropy,
                    &session.account,
                    &secret,
                    (&session.device, &mine),
                    &code.half,
                )?;
                match self.send(&mut open, draft, &secret).await? {
                    Some(made) => {
                        open.kept.settled = Some(Settled {
                            version: made.version(),
                            server_access: made.has_servers(),
                            doubts: open.kept.doubts,
                        });
                        self.save(&open).await
                    }
                    None => match self.refresh(&mut open).await? {
                        Some(_) => Ok(()),
                        None => Err(AccountKeyProblem::AlreadyExists),
                    },
                }
            },
        )
        .await
    }

    pub async fn recover(&self, caller: Caller, typed: &str) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let mut open = self.open().await?;
        let session = open.session.clone();
        self.audited(
            &session,
            Initiator::Person(caller),
            Action::Recover,
            async {
                let code = self
                    .world
                    .codes
                    .read(typed)
                    .ok_or(AccountKeyProblem::RecoveryCodeWrong)?;
                if self.refresh(&mut open).await?.is_some() {
                    return Err(AccountKeyProblem::AlreadyExists);
                }
                let mine = public_half(&open.kept.sealing)?;
                for _ in 0..MOST_TRIES {
                    let record = open
                        .directory
                        .account_key()
                        .await?
                        .ok_or(AccountKeyProblem::Missing)?;
                    if !open.kept.takes(&accepted(&record)) {
                        return Err(KeyServiceProblem::Unavailable.into());
                    }
                    let secret = opened_with_code(&record, &session.account, &code)?;
                    let draft = with_device(
                        &*self.world.entropy,
                        &record,
                        &secret,
                        &session.device,
                        &mine,
                    )?;
                    if self.send(&mut open, draft, &secret).await?.is_some() {
                        return Ok(());
                    }
                }
                Err(KeyServiceProblem::Unavailable.into())
            },
        )
        .await
    }

    pub async fn devices(&self) -> Result<Vec<DeviceView>, AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let mut open = self.open().await?;
        let now = self.is_in(&mut open).await?;
        Ok(devices_of(&now.record)
            .map(|device| DeviceView {
                device: device.to_owned(),
                this: device == open.session.device,
            })
            .collect())
    }

    pub async fn remove_device(
        &self,
        caller: Caller,
        device: &str,
    ) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let mut open = self.open().await?;
        let session = open.session.clone();
        self.audited(
            &session,
            Initiator::Person(caller),
            Action::RemoveDevice {
                device: device.to_owned(),
            },
            async {
                let mut tried = false;
                self.replace(&mut open, |kept, now| {
                    let named = devices_of(&now.record).any(|one| one == device);
                    let was_sent = kept
                        .letting_in
                        .iter()
                        .any(|one| one.sent && !one.over && one.device == device);
                    if !named && !(was_sent && !tried) {
                        return if tried {
                            Ok(None)
                        } else {
                            Err(AccountKeyProblem::DeviceNotFound)
                        };
                    }
                    if named && devices_of(&now.record).count() == 1 {
                        return Err(AccountKeyProblem::LastDevice);
                    }
                    tried = true;
                    Ok(Some((Some(device.to_owned()), now.record.server_access)))
                })
                .await
            },
        )
        .await
    }

    pub async fn set_server_access(
        &self,
        caller: Caller,
        on: bool,
    ) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let mut open = self.open().await?;
        let session = open.session.clone();
        self.audited(
            &session,
            Initiator::Person(caller),
            Action::SetServerAccess { on },
            async {
                if on {
                    return self
                        .change(&mut open, |now| {
                            Ok((!now.has_servers()).then(|| Draft {
                                server_access: ServerAccess::On,
                                ..Draft::of(&now.record)
                            }))
                        })
                        .await
                        .map(|_| ());
                }
                self.replace(&mut open, |kept, now| {
                    let may_come = kept.sent_after == Some(now.record.revision);
                    Ok((now.has_servers() || may_come).then_some((None, ServerAccess::Off)))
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
