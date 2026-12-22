use std::sync::Arc;

use nessa_account_key_core::{read_record, Offered, Reading, Seen};
use nessa_cloud_contract::{AccountKey, AccountKeyHolder, ServerAccess};
use nessa_cloud_sealing::{
    from_text_32, open_account_secret, public_half, AccountKeys as KeyPairs, AccountSecret,
    AccountSecretFor, AccountSecretLock, Entropy, Halves,
};
use tokio::sync::{watch, Mutex};

use super::{
    AccountKeyAudit, Action, AuditRecord, Caller, Clock, Initiator, JoiningView, KeptStore,
    KeyDirectory, KeyReaders, LockedCopies, Outcome, PeopleStore, RecoveryCodes, Session, Sessions,
    StoreProblem,
};
use crate::domain::{
    devices_of, first_record, follows, halves_of, new_id, next_version, own_secret, same_key,
    with_device, with_server_access, AccountKeyProblem, Draft, Held, Kept, KeyServiceProblem,
    NextSecret,
};

const MOST_TRIES: usize = 4;
const MOST_VERSIONS_BEHIND: u32 = 256;

pub struct World {
    pub sessions: Arc<dyn Sessions>,
    pub kept: Arc<dyn KeptStore>,
    pub people: Arc<dyn PeopleStore>,
    pub codes: Arc<dyn RecoveryCodes>,
    pub directory: Arc<dyn KeyDirectory>,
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
    ready: watch::Sender<Option<u32>>,
}

pub(super) struct Open {
    pub(super) session: Session,
    pub(super) generation: u64,
    pub(super) kept: Kept,
}

pub(super) struct In {
    pub(super) record: AccountKey,
    pub(super) secret: AccountSecret,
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
            ready: watch::Sender::new(None),
        }
    }

    #[must_use]
    pub fn ready(&self) -> watch::Receiver<Option<u32>> {
        self.ready.subscribe()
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
            session,
            generation,
            kept,
        })
    }

    pub(super) async fn save(&self, open: &Open) -> Result<(), AccountKeyProblem> {
        if self.world.sessions.current().as_ref() != Some(&open.session) {
            return Err(AccountKeyProblem::NotConnected);
        }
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

    async fn chain(
        &self,
        account: &str,
        from: (u32, Halves),
        record: &AccountKey,
    ) -> Result<bool, AccountKeyProblem> {
        let (mut version, mut halves) = from;
        let newest = record.public_key.version;
        if newest - version > MOST_VERSIONS_BEHIND {
            return Ok(false);
        }
        while version < newest {
            let next = if version + 1 == newest {
                record.public_key.clone()
            } else {
                self.world
                    .directory
                    .account_public_key(account, Some(version + 1))
                    .await?
                    .ok_or(KeyServiceProblem::Malformed)?
            };
            if next.version != version + 1 || next.account != account || !follows(&halves, &next)? {
                return Ok(false);
            }
            halves = halves_of(&next)?;
            version += 1;
        }
        Ok(true)
    }

    pub(super) async fn accept(
        &self,
        open: &mut Open,
        trusted: (Seen, Halves),
        record: AccountKey,
    ) -> Result<Option<In>, AccountKeyProblem> {
        let account = open.session.account.clone();
        if record.public_key.account != account {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let (seen, halves) = trusted;
        let offered = halves_of(&record.public_key)?;
        let reading = read_record(
            seen,
            Offered {
                version: record.public_key.version,
                revision: record.revision,
                same_public_key: offered == halves,
            },
        );
        match reading {
            Reading::Older => return Err(KeyServiceProblem::Unavailable.into()),
            Reading::Refused => return Err(AccountKeyProblem::NotTrusted),
            Reading::Same | Reading::Newer => {}
            Reading::FollowTheChain => {
                if !self
                    .chain(&account, (seen.version, halves), &record)
                    .await?
                {
                    return Err(AccountKeyProblem::NotTrusted);
                }
            }
        }
        if !same_key(&record, &offered)? {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let Some(secret) = own_secret(&record, &open.session.device, &open.kept.sealing)? else {
            self.tells(None);
            open.kept.shut_out();
            self.save(open).await?;
            return Ok(None);
        };
        let now = Seen {
            version: record.public_key.version,
            revision: record.revision,
        };
        if open.kept.held.as_ref().map(|held| held.seen) != Some(now) {
            open.kept.holds(Held {
                secret: secret.clone(),
                seen: now,
            });
            self.save(open).await?;
        }
        self.tells(Some(now.version));
        Ok(Some(In { record, secret }))
    }

    async fn finds_own_new_key(
        &self,
        open: &mut Open,
        record: &AccountKey,
    ) -> Result<Option<(Seen, Halves)>, AccountKeyProblem> {
        let Some(next) = open.kept.next.clone() else {
            return Ok(None);
        };
        if open.kept.held.is_some() || record.public_key.version < next.version {
            return Ok(None);
        }
        let mine = KeyPairs::of(&next.secret)?.halves();
        let stored = if record.public_key.version == next.version {
            Some(record.public_key.clone())
        } else {
            self.world
                .directory
                .account_public_key(&open.session.account, Some(next.version))
                .await?
        };
        let stored = stored.ok_or(KeyServiceProblem::Malformed)?;
        if halves_of(&stored)? == mine {
            return Ok(Some((
                Seen {
                    version: next.version,
                    revision: 0,
                },
                mine,
            )));
        }
        open.kept.next = None;
        self.save(open).await?;
        Ok(None)
    }

    pub(super) async fn refresh(&self, open: &mut Open) -> Result<Option<In>, AccountKeyProblem> {
        let record = self.world.directory.account_key().await?;
        let trusted = match &open.kept.held {
            Some(held) => Some((held.seen, KeyPairs::of(&held.secret)?.halves())),
            None => match &record {
                Some(record) => self.finds_own_new_key(open, record).await?,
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
        open: &mut Open,
        draft: Draft,
        secret: &AccountSecret,
    ) -> Result<Option<In>, AccountKeyProblem> {
        let keys = KeyPairs::of(secret)?;
        let trusted = Seen {
            version: draft.public_key.version,
            revision: draft.revision(),
        };
        let request = draft.sign(new_id(&*self.world.entropy, "request_")?, &keys)?;
        let mut answer = self.world.directory.save_account_key(&request).await;
        if answer == Err(KeyServiceProblem::Unavailable) {
            answer = self.world.directory.save_account_key(&request).await;
        }
        match answer {
            Ok(record) => {
                if record.revision != trusted.revision
                    || record.public_key != request.public_key
                    || record.locks != request.locks
                {
                    return Err(KeyServiceProblem::Malformed.into());
                }
                self.accept(open, (trusted, keys.halves()), record).await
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
            let Some(draft) = decide(&now)? else {
                return Ok(now);
            };
            if let Some(stored) = self.send(open, draft, &now.secret).await? {
                return Ok(stored);
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    async fn next_secret(
        &self,
        open: &mut Open,
        version: u32,
    ) -> Result<AccountSecret, AccountKeyProblem> {
        if let Some(next) = &open.kept.next {
            if next.version == version {
                return Ok(next.secret.clone());
            }
        }
        let secret = AccountSecret::random(&*self.world.entropy)?;
        open.kept.next = Some(NextSecret {
            version,
            secret: secret.clone(),
        });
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
                if self.world.directory.account_key().await?.is_some() {
                    return Err(AccountKeyProblem::AlreadyExists);
                }
                let code = self
                    .world
                    .codes
                    .current(open.generation)
                    .await?
                    .ok_or(AccountKeyProblem::RecoveryCodeMissing)?;
                let secret = self.next_secret(&mut open, 1).await?;
                let mine = public_half(&open.kept.sealing)?;
                let draft = first_record(
                    &*self.world.entropy,
                    &session.account,
                    &secret,
                    (&session.device, &mine),
                    &code.half,
                )?;
                match self.send(&mut open, draft, &secret).await? {
                    Some(_) => Ok(()),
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
                    let record = self
                        .world
                        .directory
                        .account_key()
                        .await?
                        .ok_or(AccountKeyProblem::Missing)?;
                    let secret = opened_with_code(&record, &session.account, &code)?;
                    if open.kept.next.is_some() {
                        open.kept.next = None;
                        self.save(&open).await?;
                    }
                    let draft = with_device(
                        &*self.world.entropy,
                        &record,
                        &secret,
                        &session.device,
                        &mine,
                    )?;
                    if self.send(&mut open, draft, &secret).await?.is_some() {
                        open.kept.joining = None;
                        return self.save(&open).await;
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
                for attempt in 0..MOST_TRIES {
                    let now = self.is_in(&mut open).await?;
                    if !devices_of(&now.record).any(|one| one == device) {
                        return if attempt == 0 {
                            Err(AccountKeyProblem::DeviceNotFound)
                        } else {
                            Ok(())
                        };
                    }
                    if devices_of(&now.record).count() == 1 {
                        return Err(AccountKeyProblem::LastDevice);
                    }
                    let next = self
                        .next_secret(&mut open, now.record.public_key.version + 1)
                        .await?;
                    let draft = next_version(
                        &*self.world.entropy,
                        &now.record,
                        &now.secret,
                        &next,
                        device,
                    )?;
                    let sent = self.send(&mut open, draft, &next).await?;
                    if sent.is_some() || open.kept.held.is_none() {
                        return Ok(());
                    }
                }
                Err(KeyServiceProblem::Unavailable.into())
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
        let wanted = if on {
            ServerAccess::On
        } else {
            ServerAccess::Off
        };
        self.audited(
            &session,
            Initiator::Person(caller),
            Action::SetServerAccess { on },
            async {
                self.is_in(&mut open).await?;
                open.kept.keys_left = true;
                self.save(&open).await?;
                self.change(&mut open, |now| {
                    Ok((now.record.server_access != wanted)
                        .then(|| with_server_access(&now.record, wanted)))
                })
                .await
                .map(|_| ())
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
