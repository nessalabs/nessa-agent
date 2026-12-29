use std::sync::Arc;

use nessa_account_key_core::{is_skipped, read_record, Following, Offered, Reading, Seen};
use nessa_cloud_contract::{
    AccountKey, AccountKeyHolder, DeviceIntroduction, KeyUse, ServerAccess,
};
use nessa_cloud_sealing::{
    open_account_secret, random_id, AccountKeys as KeyPairs, AccountSecret, AccountSecretFor,
    AccountSecretLock, Entropy, SealingProblem,
};
use tokio::sync::{watch, Mutex};

use super::following::Trusted;
use super::line::{By, Line, Pauses, Progress, Reached, Ready, Recorded};
use super::nessa_help::Offer;
use super::upkeep::code_waits;
use super::{
    AccountKeyAudit, Action, AuditRecord, Clock, Holding, Initiator, JoiningView, KeptStore,
    KeyReaders, KeyServices, KeysSeen, LockedCopies, LockedThings, Outcome, Over, Pass,
    PeopleStore, RecoveryCodes, Session, SignedIn, StoreProblem, TypedCode, VaultCode,
};
use crate::domain::{
    code_of, devices_of, earlier_secret, first_record, is_for_a_link, is_nessas,
    names_each_device_once, nessa_half, next_version, own_secret, same_key, staying,
    still_approved, with_device, Accepted, AccountKeyProblem, Behind, CodeHalves, DeviceCard,
    Draft, Held, Kept, KeyServiceProblem, KnownKey, OwnKey, Replacing, Settled,
};

pub(super) const MOST_TRIES: usize = 4;
pub(super) const MOST_LOCKS: usize = 100;

pub struct World {
    pub signed_in: Arc<SignedIn>,
    pub kept: Arc<dyn KeptStore>,
    pub people: Arc<dyn PeopleStore>,
    pub keys_seen: Arc<dyn KeysSeen>,
    pub codes: Arc<dyn RecoveryCodes>,
    pub services: Arc<dyn KeyServices>,
    pub copies: Arc<dyn LockedCopies>,
    pub things: Arc<dyn LockedThings>,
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
    Replaced { version: u32 },
}

impl Status {
    #[must_use]
    pub fn is_in(self) -> bool {
        match self {
            Self::Ready | Self::Changing => true,
            Self::NoneYet | Self::Missing | Self::Waiting | Self::Replaced { .. } => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusView {
    pub status: Status,
    pub server_access: Option<bool>,
    pub new_code_waits: bool,
    pub joining: Option<JoiningView>,
    pub closed_version: Option<u32>,
    pub nessa_helps: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceView {
    pub let_in_by_nessa_ms: Option<u64>,
    pub device: String,
    pub this: bool,
}

#[derive(Clone, Debug)]
pub struct Order {
    initiator: Initiator,
    pub(super) holding: Arc<Holding>,
    reached: Reached,
}

impl Order {
    pub(super) fn new(initiator: Initiator, holding: Arc<Holding>) -> Self {
        Self {
            initiator,
            holding,
            reached: Reached::default(),
        }
    }

    #[must_use]
    pub fn lets_go(self) -> Pass {
        self.holding.pass().clone()
    }

    pub(super) fn initiator(&self) -> &Initiator {
        &self.initiator
    }

    #[must_use]
    pub fn holding(&self) -> &Arc<Holding> {
        &self.holding
    }

    #[must_use]
    pub fn session(&self) -> &Session {
        self.holding.pass().session()
    }

    pub(super) fn pass(&self) -> u64 {
        self.holding.pass().number()
    }

    #[must_use]
    pub fn progress(&self) -> Progress {
        self.reached.now()
    }

    pub(super) fn by(&self) -> By {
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
    out_of_reach: std::sync::Mutex<Option<Accepted>>,
    unwritten: Mutex<Vec<AuditRecord>>,
    pub(super) nessa_offers: Mutex<Option<Offer>>,
}

pub(super) fn hold<Value>(held: &std::sync::Mutex<Value>) -> std::sync::MutexGuard<'_, Value> {
    held.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) struct Open {
    pub(super) line: Line,
    pub(super) kept: Kept,
}

pub(super) enum Sent {
    Stored(Box<In>),
    StoredWithoutUs,
    Changed,
}

#[derive(Clone, Copy)]
pub(super) enum Said {
    Nothing,
    Yes,
    Ours,
}

pub(super) enum Checked {
    In(In),
    LeftOut(Accepted),
    Replaced { by: Accepted, found: Option<In> },
    OutOfReach(Accepted),
    TooFar(Accepted),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    SameVersion,
    Approved,
    NotApproved,
}

pub(super) struct In {
    pub(super) record: AccountKey,
    pub(super) own: OwnKey,
    reach: Reach,
}

struct Replacement<'a> {
    follows: &'a OwnKey,
    newest: Seen,
    server_access: ServerAccess,
    nessa: Option<[u8; 32]>,
    devices: Vec<(DeviceCard, Vec<DeviceIntroduction>)>,
    code: CodeHalves,
    typed: Option<&'a dyn TypedCode>,
}

impl In {
    pub(super) fn version(&self) -> u32 {
        self.record.public_key.version
    }

    pub(super) fn wants_servers_on(&self, key: &str, made_for: KeyUse) -> bool {
        self.has_servers() && !is_for_a_link(key, made_for)
    }

    pub(super) fn has_servers(&self) -> bool {
        self.record.server_access == ServerAccess::On
    }

    fn accepted(&self) -> Accepted {
        accepted(&self.record)
    }

    pub(super) fn keys_of(&self, version: u32) -> Result<KeyPairs, AccountKeyProblem> {
        let secret = self.own.secret_of(version);
        Ok(KeyPairs::of(secret.ok_or(AccountKeyProblem::NotTrusted)?)?)
    }

    pub(super) fn code(&self) -> CodeHalves {
        self.own.code
    }

    pub(super) fn earlier(&self) -> Vec<u32> {
        let versions = self.own.earlier.iter().map(|one| one.version);
        versions.filter(|one| !self.own.has_lost(*one)).collect()
    }

    pub(super) fn skips(&self, version: u32) -> bool {
        is_skipped(version, self.version(), &self.earlier())
    }

    pub(super) fn may_be_changed_with(
        &self,
        code: &dyn TypedCode,
    ) -> Result<(), AccountKeyProblem> {
        if code.halves() == self.code() {
            Ok(())
        } else {
            Err(AccountKeyProblem::RecoveryCodeWrong)
        }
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

pub(super) fn accepted(record: &AccountKey) -> Accepted {
    Accepted {
        seen: Seen {
            version: record.public_key.version,
            revision: record.revision,
        },
        signature: record.signature.clone(),
    }
}

impl From<Over> for AccountKeyProblem {
    fn from(over: Over) -> Self {
        match over {
            Over::VaultLocked => Self::VaultLocked,
            Over::SignedOut => Self::NotConnected,
        }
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
            out_of_reach: std::sync::Mutex::default(),
            unwritten: Mutex::default(),
            nessa_offers: Mutex::default(),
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

    pub(super) async fn open(&self, holding: &Arc<Holding>) -> Result<Open, AccountKeyProblem> {
        let opened = self.open_now(holding).await;
        if opened.is_err() {
            self.ready.tells(holding.pass().number(), None);
        }
        opened
    }

    pub async fn admits(&self, initiator: Initiator) -> Result<Order, AccountKeyProblem> {
        let holding = self.holds().await?;
        Ok(Order::new(initiator, holding))
    }

    pub(super) async fn holds(&self) -> Result<Arc<Holding>, AccountKeyProblem> {
        let held = match self.world.signed_in.pass().await {
            Ok(Some(pass)) => pass.holds().map_err(AccountKeyProblem::from),
            Ok(None) => Err(AccountKeyProblem::NotConnected),
            Err(problem) => Err(problem.into()),
        };
        if held.is_err() {
            self.nobody_is_ready();
        }
        held
    }

    pub(super) async fn open_for(
        &self,
        order: &Order,
        action: &Action,
    ) -> Result<(Open, By), AccountKeyProblem> {
        match self.open(&order.holding).await {
            Ok(open) => Ok((open, order.by())),
            Err(problem) => self.not_begun(order, action, problem).await,
        }
    }

    pub(super) async fn here_for(
        &self,
        order: &Order,
        action: &Action,
    ) -> Result<(Here, By), AccountKeyProblem> {
        match self.here(&order.holding).await {
            Ok(here) => Ok((here, order.by())),
            Err(problem) => self.not_begun(order, action, problem).await,
        }
    }

    async fn not_begun<Never>(
        &self,
        order: &Order,
        action: &Action,
        problem: AccountKeyProblem,
    ) -> Result<Never, AccountKeyProblem> {
        if matches!(order.initiator, Initiator::Person(_)) {
            let (session, by) = (order.session().clone(), order.initiator.clone());
            self.records_refusal(session, by, action.clone(), problem.cause())
                .await?;
        }
        Err(problem)
    }

    async fn open_now(&self, holding: &Arc<Holding>) -> Result<Open, AccountKeyProblem> {
        holding.still()?;
        let line = Line {
            directory: self.world.services.of(holding),
            holding: holding.clone(),
            kept: self.world.kept.clone(),
            ready: self.ready.clone(),
            pauses: self.pauses.clone(),
        };
        let (generation, account) = (line.generation(), &line.session().account);
        let kept = match line.store(line.kept.load(generation, account)).await? {
            Some(kept) => kept,
            None => {
                let kept = Kept::default();
                line.store(line.kept.save(generation, account, &kept))
                    .await?;
                kept
            }
        };
        Ok(Open { line, kept })
    }

    pub(super) async fn here(&self, holding: &Arc<Holding>) -> Result<Here, AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let mut open = self.open(holding).await?;
        let now = self.is_in(&mut open).await?;
        Ok(Here {
            oldest_that_counts: open
                .kept
                .oldest_version_that_counts(now.version(), &now.earlier()),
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
        let mut open = self.open(&here.line.holding).await?;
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
            if kept.doubts == done.doubts && kept.wants(done.version, done.server_access) {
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
        let now = self.here(&here.line.holding).await?;
        here.line.still()?;
        if now.now.wants_the_same(&here.now) {
            Ok(())
        } else {
            Err(AccountKeyProblem::KeyChanging)
        }
    }

    pub(super) async fn save(&self, open: &Open) -> Result<(), AccountKeyProblem> {
        let line = &open.line;
        let account = &line.session().account;
        line.store(line.kept.save(line.generation(), account, &open.kept))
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

    pub(super) async fn can_record(&self) -> Result<(), AccountKeyProblem> {
        self.writes_every_end().await?;
        self.world
            .audit
            .can_record()
            .await
            .map_err(|_| AccountKeyProblem::AuditUnavailable)
    }

    pub(super) async fn records_refusal(
        &self,
        session: Session,
        initiator: Initiator,
        action: Action,
        cause: &'static str,
    ) -> Result<(), AccountKeyProblem> {
        let record = AuditRecord {
            operation_id: random_id(&*self.world.entropy, "operation_")?,
            account: session.account,
            device: session.device,
            initiator,
            action,
            outcome: Outcome::Failed { cause },
        };
        let recorded = self.world.audit.record(&record).await;
        recorded.map_err(|_| AccountKeyProblem::AuditUnavailable)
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
            operation_id: random_id(&*self.world.entropy, "operation_")?,
            account: line.session().account.clone(),
            device: line.session().device.clone(),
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

    pub(super) async fn check(
        &self,
        open: &Open,
        trusted: &Trusted,
        record: AccountKey,
    ) -> Result<Checked, AccountKeyProblem> {
        if record.public_key.account != open.line.session().account {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let now = accepted(&record);
        if !open.kept.takes(&now) {
            return Err(KeyServiceProblem::Unavailable.into());
        }
        if hold(&self.out_of_reach).as_ref() == Some(&now) {
            return Ok(Checked::OutOfReach(now));
        }
        let is_next = now.seen.version > trusted.newest.key.version;
        match self.reads(open, trusted, record).await {
            Err(AccountKeyProblem::NotTrusted) if is_next => Ok(Checked::OutOfReach(now)),
            checked => checked,
        }
    }

    async fn reads(
        &self,
        open: &Open,
        trusted: &Trusted,
        record: AccountKey,
    ) -> Result<Checked, AccountKeyProblem> {
        let now = accepted(&record);
        let offered = KnownKey::read(&record.public_key)?;
        let behind = Behind::read(&record)?;
        let seen = Seen {
            version: trusted.newest.key.version,
            revision: 0,
        };
        let reading = read_record(
            seen,
            Offered {
                version: now.seen.version,
                revision: now.seen.revision,
                same_public_key: offered == trusted.newest.key,
                same_record: true,
            },
        );
        let mut needs_a_yes = false;
        let reach = match reading {
            Reading::Older => return Err(KeyServiceProblem::Unavailable.into()),
            Reading::Refused => return Err(AccountKeyProblem::NotTrusted),
            Reading::Same | Reading::Newer => {
                let known = trusted.newest.own.as_ref();
                if known.is_some_and(|known| known.behind() != behind) {
                    return Err(AccountKeyProblem::NotTrusted);
                }
                Reach::SameVersion
            }
            Reading::FollowTheChain => {
                let (newest, approved) = (&trusted.newest.key, &trusted.approved.key);
                let to = &record.public_key;
                let walk = self.walks(&open.line, newest, approved, to).await?;
                let earlier = trusted.earlier_after(&walk.passed);
                if earlier.is_some_and(|earlier| earlier != behind.earlier) {
                    return Err(AccountKeyProblem::NotTrusted);
                }
                if walk.ran_out {
                    return Ok(Checked::TooFar(now));
                }
                needs_a_yes = walk.following == Following::AfterAYes;
                match walk.following {
                    Following::ByItself { is_approved: true } => Reach::Approved,
                    Following::ByItself { is_approved: false } | Following::AfterAYes => {
                        Reach::NotApproved
                    }
                    Following::Never => return Err(AccountKeyProblem::NotTrusted),
                }
            }
        };
        if !same_key(&record, &offered.halves)? || !names_each_device_once(&record) {
            return Err(AccountKeyProblem::NotTrusted);
        }
        let device = &open.line.session().device;
        let held = trusted.newest.own.as_ref();
        let held = held.filter(|_| reach == Reach::SameVersion);
        let secret = match held {
            Some(held) => Some(held.secret.clone()),
            None => match own_secret(&record, device, &open.line.keys().sealing) {
                Err(SealingProblem::CannotOpen) => None,
                secret => secret?,
            },
        };
        let is_named = devices_of(&record).any(|one| one == device);
        needs_a_yes |= secret.is_none() && is_named;
        let known = [&trusted.newest, &trusted.approved];
        let known: Vec<_> = known.iter().filter_map(|one| one.own.as_ref()).collect();
        let before = open.kept.held.as_ref();
        let own = match (secret, before) {
            (Some(_), Some(before)) if before.accepted == now => Some(before.key.clone()),
            (Some(secret), _) => Some(self.opens(open, &record, secret, &known).await?),
            (None, _) => None,
        };
        let found = own.map(|own| In { record, own, reach });
        Ok(match (found, needs_a_yes) {
            (found, true) => Checked::Replaced { by: now, found },
            (Some(found), false) => Checked::In(found),
            (None, false) => Checked::LeftOut(now),
        })
    }

    pub(super) async fn opens(
        &self,
        open: &Open,
        record: &AccountKey,
        secret: AccountSecret,
        known: &[&OwnKey],
    ) -> Result<OwnKey, AccountKeyProblem> {
        let account = &record.public_key.account;
        let made = open.kept.making.iter();
        let made = made.filter(|one| one.is_the_key_with(record.public_key.version, &secret));
        let known: Vec<_> = made.chain(known.iter().copied()).collect();
        let mut own = OwnKey::opened(record, secret, &known)?;
        let unread: Vec<_> = own.unread().collect();
        for version in unread {
            if earlier_secret(record, &own.secret, version).is_err() {
                continue;
            }
            let key = open.line.account_public_key(account, Some(version));
            let key = key.await?;
            let key = key.filter(|key| key.account == *account && key.version == version);
            if let Some(key) = key {
                let _ = own.reads(record, &key);
            }
        }
        Ok(own)
    }

    pub(super) async fn accept(
        &self,
        open: &mut Open,
        trusted: &Trusted,
        record: AccountKey,
        said: Said,
    ) -> Result<Option<In>, AccountKeyProblem> {
        let says_yes = !matches!(said, Said::Nothing);
        match self.check(open, trusted, record).await? {
            Checked::In(found) => self.goes_on_with(open, found).await.map(Some),
            Checked::Replaced {
                found: Some(found), ..
            } if says_yes => self.goes_on_with(open, found).await.map(Some),
            Checked::Replaced { by, .. } if !says_yes => {
                self.notices_replaced(open, by).await.map(|()| None)
            }
            Checked::OutOfReach(_) | Checked::TooFar(_) if matches!(said, Said::Ours) => {
                Err(KeyServiceProblem::Malformed.into())
            }
            Checked::OutOfReach(by) if !says_yes => self.notices_out_of_reach(open, by).await,
            Checked::TooFar(by) if !says_yes => {
                open.line.tells(None);
                let version = by.seen.version;
                Err(AccountKeyProblem::Replaced { version })
            }
            checked => {
                if let Checked::LeftOut(by) | Checked::Replaced { by, .. } = checked {
                    open.kept.newest = Some(by);
                }
                open.line.tells(None);
                let line = open.line.clone();
                let audited = self
                    .audited(
                        &line,
                        Initiator::Upkeep,
                        Action::DropAccountKey,
                        async |_| self.drops(open).await,
                    )
                    .await;
                if open.kept.held.is_some() {
                    self.drops(open).await?;
                }
                audited.map(|()| None)
            }
        }
    }

    async fn notices_replaced(
        &self,
        open: &mut Open,
        by: Accepted,
    ) -> Result<(), AccountKeyProblem> {
        open.line.tells(None);
        let version = by.seen.version;
        if open.kept.newest.as_ref() != Some(&by) {
            let line = open.line.clone();
            let action = Action::NoticeReplaced { version };
            self.audited(&line, Initiator::Upkeep, action, async |_| {
                open.kept.newest = Some(by);
                self.save(open).await
            })
            .await?;
        }
        Err(AccountKeyProblem::Replaced { version })
    }

    async fn notices_out_of_reach(
        &self,
        open: &mut Open,
        by: Accepted,
    ) -> Result<Option<In>, AccountKeyProblem> {
        open.line.tells(None);
        let version = by.seen.version;
        if hold(&self.out_of_reach).as_ref() != Some(&by) {
            let line = open.line.clone();
            let action = Action::NoticeReplaced { version };
            self.audited(&line, Initiator::Upkeep, action, async |_| Ok(()))
                .await?;
            *hold(&self.out_of_reach) = Some(by);
        }
        Err(AccountKeyProblem::Replaced { version })
    }

    async fn drops(&self, open: &mut Open) -> Result<(), AccountKeyProblem> {
        open.kept.lets_go();
        *hold(&self.out_of_reach) = None;
        self.save(open).await
    }

    pub(super) async fn goes_on_with(
        &self,
        open: &mut Open,
        found: In,
    ) -> Result<In, AccountKeyProblem> {
        open.line.still()?;
        let now = found.accepted();
        let before = open.kept.held.as_ref();
        if before.map(|held| &held.accepted) != Some(&now) {
            let approved = match found.reach {
                Reach::SameVersion => before.and_then(|held| held.approved.clone()),
                Reach::Approved | Reach::NotApproved => before.and_then(|held| {
                    still_approved(held.last_approved(), found.reach == Reach::Approved)
                }),
            };
            *hold(&self.out_of_reach) = None;
            open.kept.holds(Held {
                key: found.own.clone(),
                approved,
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
        if open.kept.firsts.is_empty() {
            return Ok(None);
        }
        let newest = record.public_key.version;
        let mut stored = vec![KnownKey::read(&record.public_key)?];
        for first in &open.kept.firsts {
            if first.version > newest {
                continue;
            }
            if !stored.iter().any(|one| one.version == first.version) {
                let account = &open.line.session().account;
                let key = open.line.account_public_key(account, Some(first.version));
                let key = KnownKey::read(&key.await?.ok_or(KeyServiceProblem::Malformed)?)?;
                if key.version != first.version {
                    return Err(KeyServiceProblem::Malformed.into());
                }
                stored.push(key);
            }
            if stored.contains(&first.known()?) {
                return Trusted::alone(first).map(Some);
            }
        }
        let before = open.kept.firsts.len();
        open.kept.firsts.retain(|first| first.version > newest);
        if open.kept.firsts.len() < before {
            self.save(open).await?;
        }
        Ok(None)
    }

    pub(super) async fn refresh(&self, open: &mut Open) -> Result<Option<In>, AccountKeyProblem> {
        let record = open.line.account_key().await?;
        let trusted = match &open.kept.held {
            Some(held) => Some(Trusted::held(held)?),
            None => match &record {
                Some(record) => self.finds_own_first_key(open, record).await?,
                None => None,
            },
        };
        match (record, trusted) {
            (Some(record), Some(trusted)) => {
                self.accept(open, &trusted, record, Said::Nothing).await
            }
            (None, Some(_)) => Err(KeyServiceProblem::Unavailable.into()),
            (_, None) => Ok(None),
        }
    }

    pub(super) async fn is_in(&self, open: &mut Open) -> Result<In, AccountKeyProblem> {
        self.refresh(open).await?.ok_or(AccountKeyProblem::Missing)
    }

    pub(super) async fn send(
        &self,
        on: &Recorded,
        open: &mut Open,
        mut draft: Draft,
        own: &OwnKey,
    ) -> Result<Sent, AccountKeyProblem> {
        open.line
            .introducer(&open.kept)
            .introduces_all(&mut draft.locks)?;
        let keys = KeyPairs::of(&own.secret)?;
        let revision = draft.revision();
        let request = draft.sign(random_id(&*self.world.entropy, "request_")?, &keys)?;
        match open.line.save_account_key(on, &request).await {
            Ok(record) => {
                if record.revision != revision || record.signature != request.signature {
                    return Err(KeyServiceProblem::Malformed.into());
                }
                let trusted = match &open.kept.held {
                    Some(held) => Trusted::held(held)?,
                    None => Trusted::alone(own)?,
                };
                let found = self.accept(open, &trusted, record, Said::Ours).await?;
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
            let Some(mut draft) = decide(&now)? else {
                return Ok(now);
            };
            let mine = open.line.card()?;
            draft.goes_by(&*self.world.entropy, &now.own, &mine)?;
            match self.send(on, open, draft, &now.own).await? {
                Sent::Stored(stored) => return Ok(*stored),
                Sent::StoredWithoutUs => return Err(AccountKeyProblem::Missing),
                Sent::Changed => {}
            }
        }
        Err(KeyServiceProblem::Unavailable.into())
    }

    async fn replaces(
        &self,
        on: &Recorded,
        open: &mut Open,
        initiator: &Initiator,
        named: &[String],
        replacing: Replacement<'_>,
    ) -> Result<Sent, AccountKeyProblem> {
        let Replacement {
            follows,
            newest,
            server_access,
            nessa,
            devices,
            code,
            typed,
        } = replacing;
        let alone = follows.alone();
        let follows = if devices.len() == 1 { &alone } else { follows };
        let next = AccountSecret::random(&*self.world.entropy)?;
        let approve = |statement: &[u8]| {
            typed
                .map(|typed| typed.approve(statement).ok_or(SealingProblem::Malformed))
                .transpose()
        };
        let draft = next_version(
            &*self.world.entropy,
            &Replacing {
                account: &open.line.session().account,
                follows,
                newest,
                server_access,
                nessa,
                next: &next,
                code,
                devices: &devices,
                approve: &approve,
            },
        )?;
        let next = follows.goes_on_to(next, newest.version + 1, code);
        open.kept.makes(next.clone());
        self.save(open).await?;
        if named.is_empty() {
            return self.send(on, open, draft, &next).await;
        }
        let line = open.line.clone();
        let action = Action::LeaveOutDevices {
            devices: named.to_vec(),
        };
        let sent = self
            .audited(&line, initiator.clone(), action, async |_| {
                match self.send(on, open, draft, &next).await? {
                    Sent::Changed => Err(AccountKeyProblem::KeyChanging),
                    stored => Ok(stored),
                }
            })
            .await;
        match sent {
            Err(AccountKeyProblem::KeyChanging) => Ok(Sent::Changed),
            sent => sent,
        }
    }

    async fn first_key(
        &self,
        open: &mut Open,
        version: u32,
        code: CodeHalves,
    ) -> Result<OwnKey, AccountKeyProblem> {
        if let Some(first) = open.kept.first_with(version, &code) {
            return Ok(first.clone());
        }
        let secret = match open.kept.firsts.iter().rfind(|one| one.version == version) {
            Some(before) => before.secret.clone(),
            None => AccountSecret::random(&*self.world.entropy)?,
        };
        let first = OwnKey {
            version,
            secret,
            code,
            earlier: Vec::new(),
        };
        open.kept.starts_with(first.clone());
        self.save(open).await?;
        Ok(first)
    }

    pub(super) async fn vault_code(
        &self,
        line: &Line,
    ) -> Result<Option<VaultCode>, AccountKeyProblem> {
        line.store(self.world.codes.current(line.generation()))
            .await
    }

    fn typed(&self, code: &str) -> Result<Box<dyn TypedCode>, AccountKeyProblem> {
        let typed = self.world.codes.read(code);
        typed.ok_or(AccountKeyProblem::RecoveryCodeWrong)
    }

    pub async fn create(&self, order: Order, nessa_helps: bool) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::MakeAccountKey { nessa_helps };
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        self.audited(&line, by, action, async |on| {
            if self.refresh(&mut open).await?.is_some() {
                return Err(AccountKeyProblem::AlreadyExists);
            }
            if open.line.account_key().await?.is_some() {
                return Err(AccountKeyProblem::AlreadyExists);
            }
            let recovery = self
                .vault_code(&line)
                .await?
                .ok_or(AccountKeyProblem::RecoveryCodeMissing)?;
            let nessa = if nessa_helps {
                Some(self.nessas_half(&line).await?)
            } else {
                None
            };
            let begun = self.begins(&on, &mut open, None, recovery.halves, nessa);
            match begun.await? {
                Sent::Stored(_) => Ok(()),
                _ => match self.refresh(&mut open).await? {
                    Some(found) if nessa_half(&found.record)?.is_some() == nessa_helps => Ok(()),
                    _ => Err(AccountKeyProblem::AlreadyExists),
                },
            }
        })
        .await
    }

    async fn begins(
        &self,
        on: &Recorded,
        open: &mut Open,
        before: Option<Seen>,
        code: CodeHalves,
        nessa: Option<[u8; 32]>,
    ) -> Result<Sent, AccountKeyProblem> {
        let version = before.map_or(1, |before| before.version + 1);
        let first = self.first_key(open, version, code).await?;
        let mine = open.line.card()?;
        let account = &open.line.session().account;
        let entropy = &*self.world.entropy;
        let draft = first_record(entropy, account, &first, before, &mine, nessa.as_ref())?;
        let sent = self.send(on, open, draft, &first).await?;
        if let Sent::Stored(made) = &sent {
            open.kept.settled = Some(Settled {
                version: made.version(),
                server_access: made.has_servers(),
                doubts: open.kept.doubts,
            });
            self.save(open).await?;
        }
        Ok(sent)
    }

    pub async fn start_over(&self, order: Order, lost: u32) -> Result<(), AccountKeyProblem> {
        let action = Action::StartOver { version: lost };
        let turn = self.turn.lock().await;
        let (open, by) = self.open_for(&order, &action).await?;
        drop(turn);
        let line = open.line;
        self.audited(&line, by, action, async |on| {
            {
                let _turn = self.turn.lock().await;
                if self.may_start_over(&line).await?.1.version != lost {
                    return Err(AccountKeyProblem::AlreadyExists);
                }
            }
            on.sends();
            self.remove_everything(&line, order.initiator(), lost)
                .await?;
            let _turn = self.turn.lock().await;
            for _ in 0..MOST_TRIES {
                let (mut open, before, code) = self.may_start_over(&line).await?;
                if before.version != lost {
                    return Err(AccountKeyProblem::AlreadyExists);
                }
                let sent = self
                    .begins(&on, &mut open, Some(before), code, None)
                    .await?;
                if matches!(sent, Sent::Stored(_)) {
                    return Ok(());
                }
            }
            Err(KeyServiceProblem::Unavailable.into())
        })
        .await
    }

    async fn may_start_over(
        &self,
        line: &Line,
    ) -> Result<(Open, Seen, CodeHalves), AccountKeyProblem> {
        let mut open = self.open(&line.holding).await?;
        if self.refresh(&mut open).await?.is_some() {
            return Err(AccountKeyProblem::AlreadyExists);
        }
        let newest = line
            .account_key()
            .await?
            .ok_or(AccountKeyProblem::Missing)?;
        let newest = accepted(&newest);
        if !open.kept.takes(&newest) {
            return Err(KeyServiceProblem::Unavailable.into());
        }
        let code = self
            .vault_code(line)
            .await?
            .ok_or(AccountKeyProblem::RecoveryCodeMissing)?;
        Ok((open, newest.seen, code.halves))
    }

    pub async fn recover(&self, order: Order, code: &str) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::Recover;
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        self.audited(&line, by, action, async |on| {
            let typed = self.typed(code)?;
            let is_replaced = self.is_replaced(&mut open, typed.halves()).await?;
            for _ in 0..MOST_TRIES {
                let newest = line
                    .account_key()
                    .await?
                    .ok_or(AccountKeyProblem::Missing)?;
                if !open.kept.takes(&accepted(&newest)) {
                    return Err(KeyServiceProblem::Unavailable.into());
                }
                let approved = line
                    .approved_account_key()
                    .await?
                    .ok_or(AccountKeyProblem::Missing)?;
                let is_behind = approved.public_key.version < newest.public_key.version;
                let is_named = devices_of(&newest).any(|one| one == line.session().device);
                let is_full = !is_named && newest.locks.len() >= MOST_LOCKS;
                let opened = if is_replaced || is_behind || is_full {
                    self.goes_on_from(&open, &approved, &*typed).await
                } else {
                    Err(AccountKeyProblem::RecoveryCodeWrong)
                };
                let opened = match opened {
                    Err(AccountKeyProblem::RecoveryCodeWrong) if !is_replaced && is_full => {
                        self.goes_on_from(&open, &newest, &*typed).await
                    }
                    opened => opened,
                };
                let sent = match opened {
                    Ok(follows) => {
                        let mine = line.card()?;
                        let others = |record: &AccountKey| {
                            let named = devices_of(record).filter(|one| *one != mine.device);
                            named.map(str::to_owned).collect::<Vec<_>>()
                        };
                        let held = open.kept.held.as_ref();
                        let all_on = [&approved, &newest]
                            .iter()
                            .all(|one| one.server_access == ServerAccess::On)
                            && held.is_none_or(|held| held.server_access);
                        let mut named = others(&approved);
                        named.extend(others(&newest));
                        named.sort_unstable();
                        named.dedup();
                        let replacing = Replacement {
                            follows: &follows,
                            newest: accepted(&newest).seen,
                            server_access: if all_on {
                                ServerAccess::On
                            } else {
                                ServerAccess::Off
                            },
                            nessa: None,
                            devices: vec![(mine, Vec::new())],
                            code: typed.halves(),
                            typed: Some(&*typed),
                        };
                        self.replaces(&on, &mut open, order.initiator(), &named, replacing)
                            .await?
                    }
                    Err(AccountKeyProblem::RecoveryCodeWrong) if !is_replaced && !is_full => {
                        let secret = opened_with_code(&newest, &line.session().account, &*typed)?;
                        let mine = line.card()?;
                        let draft =
                            with_device(&*self.world.entropy, &newest, &secret, &mine, Vec::new())?;
                        let own = self.opens(&open, &newest, secret, &[]).await?;
                        self.send(&on, &mut open, draft, &own).await?
                    }
                    Err(problem) => return Err(problem),
                };
                if matches!(sent, Sent::Stored(_)) {
                    return Ok(());
                }
            }
            Err(KeyServiceProblem::Unavailable.into())
        })
        .await
    }

    async fn is_replaced(
        &self,
        open: &mut Open,
        typed: CodeHalves,
    ) -> Result<bool, AccountKeyProblem> {
        match self.refresh(open).await {
            Ok(None) => Ok(false),
            Err(AccountKeyProblem::Replaced { .. } | AccountKeyProblem::NotTrusted) => Ok(true),
            Err(problem) => Err(problem),
            Ok(Some(now)) => {
                let held = open.kept.held.as_ref();
                let approved = held.and_then(|held| held.approved.as_ref());
                match approved {
                    Some(approved) if approved.code == typed => Ok(true),
                    Some(_) if now.code() != typed => Err(AccountKeyProblem::RecoveryCodeWrong),
                    _ => Err(AccountKeyProblem::AlreadyExists),
                }
            }
        }
    }

    async fn goes_on_from(
        &self,
        open: &Open,
        approved: &AccountKey,
        typed: &dyn TypedCode,
    ) -> Result<OwnKey, AccountKeyProblem> {
        let account = &open.line.session().account;
        let Some(held) = &open.kept.held else {
            let secret = opened_with_code(approved, account, typed)?;
            return self.opens(open, approved, secret, &[]).await;
        };
        let mine = held.last_approved();
        let known = mine.known()?;
        if approved.public_key.account == *account && KnownKey::read(&approved.public_key)? == known
        {
            return if typed.halves() == mine.code {
                Ok(mine.clone())
            } else {
                Err(AccountKeyProblem::RecoveryCodeWrong)
            };
        }
        let secret = opened_with_code(approved, account, typed)?;
        let walk = self
            .walks(&open.line, &known, &known, &approved.public_key)
            .await?;
        let follows = self.opens(open, approved, secret, &[mine]).await?;
        let earlier = Trusted::alone(mine)?.earlier_after(&walk.passed);
        let is_ours = walk.following == (Following::ByItself { is_approved: true });
        if is_ours && earlier == Some(follows.behind().earlier) {
            Ok(follows)
        } else {
            Err(AccountKeyProblem::NotTrusted)
        }
    }

    pub async fn accept_replaced(
        &self,
        order: Order,
        version: u32,
    ) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::AcceptReplaced { version };
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        self.audited(&line, by, action, async |_| {
            match self.refresh(&mut open).await {
                Ok(Some(now)) if now.version() == version => return Ok(()),
                Err(AccountKeyProblem::Replaced { version: one }) if one == version => {}
                Ok(None) => return Err(AccountKeyProblem::Missing),
                Ok(Some(_)) | Err(AccountKeyProblem::Replaced { .. }) => {
                    return Err(AccountKeyProblem::KeyChanging)
                }
                Err(problem) => return Err(problem),
            }
            let held = open.kept.held.as_ref().ok_or(AccountKeyProblem::Missing)?;
            let trusted = Trusted::held(held)?;
            let record = line
                .account_key()
                .await?
                .ok_or(KeyServiceProblem::Unavailable)?;
            if record.public_key.version != version {
                return Err(AccountKeyProblem::KeyChanging);
            }
            self.accept(&mut open, &trusted, record, Said::Yes)
                .await
                .map(|_| ())
        })
        .await
    }

    pub async fn replace_code(
        &self,
        order: Order,
        code: Option<&str>,
    ) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::ReplaceRecoveryCode {
            approved: code.is_some(),
        };
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        self.audited(&line, by, action, async |on| {
            let typed = code.map(|code| self.typed(code)).transpose()?;
            for _ in 0..MOST_TRIES {
                let now = self.is_in(&mut open).await?;
                let new = self
                    .vault_code(&line)
                    .await?
                    .ok_or(AccountKeyProblem::RecoveryCodeMissing)?;
                if new.halves == now.code() {
                    return Ok(());
                }
                if !code_waits(Some(new), now.code()) {
                    return Err(AccountKeyProblem::RecoveryCodeMissing);
                }
                if let Some(typed) = &typed {
                    now.may_be_changed_with(&**typed)?;
                }
                let replacing = Replacement {
                    follows: &now.own,
                    newest: now.accepted().seen,
                    server_access: now.record.server_access,
                    nessa: self.nessas_half_if_chosen(&line, &now.record).await?,
                    devices: staying(&now.record, &[], &line.card()?)?,
                    code: new.halves,
                    typed: typed.as_deref(),
                };
                let sent = self
                    .replaces(&on, &mut open, order.initiator(), &[], replacing)
                    .await?;
                if !matches!(sent, Sent::Changed) {
                    return Ok(());
                }
            }
            Err(KeyServiceProblem::Unavailable.into())
        })
        .await
    }

    pub async fn devices(&self, order: &Order) -> Result<Vec<DeviceView>, AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let mut open = self.open(&order.holding).await?;
        let now = self.is_in(&mut open).await?;
        let mut may_have_it: Vec<String> = match &open.kept.held {
            Some(held) => held.devices.clone(),
            None => devices_of(&now.record).map(str::to_owned).collect(),
        };
        for coming in &open.kept.sent_yes {
            if !may_have_it.contains(&coming.device) {
                may_have_it.push(coming.device.clone());
            }
        }
        let let_in = self.let_in_by_nessa(&open.line, &now.record).await?;
        for device in let_in.keys() {
            if !may_have_it.contains(device) {
                may_have_it.push(device.clone());
            }
        }
        Ok(may_have_it
            .into_iter()
            .map(|device| DeviceView {
                let_in_by_nessa_ms: let_in.get(&device).copied(),
                this: device == open.line.session().device,
                device,
            })
            .collect())
    }

    pub async fn remove_device(
        &self,
        order: Order,
        device: &str,
        code: Option<&str>,
    ) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::RemoveDevice {
            device: device.to_owned(),
        };
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        self.audited(&line, by, action, async |on| {
            self.is_in(&mut open).await?;
            let mut may_come = open.kept.sent_yes.iter().any(|one| one.device == device);
            for _ in 0..MOST_TRIES {
                let now = self.is_in(&mut open).await?;
                let held = open.kept.held.as_ref();
                let seen = held.map_or_else(Vec::new, |held| held.devices.clone());
                may_come |= seen.iter().any(|one| one == device);
                may_come |= self
                    .let_in_by_nessa(&line, &now.record)
                    .await?
                    .contains_key(device);
                if !may_come {
                    return Err(AccountKeyProblem::DeviceNotFound);
                }
                let introducer = line.introducer(&open.kept);
                let mut strangers = introducer.strangers(&now.record.locks, device)?;
                let gone = |one: &&String| {
                    *one != device && devices_of(&now.record).all(|named| named != *one)
                };
                strangers.extend(seen.iter().filter(gone).cloned());
                let mut left_out = strangers.clone();
                left_out.push(device.to_owned());
                let devices = staying(&now.record, &left_out, &line.card()?)?;
                if devices.is_empty() {
                    return Err(AccountKeyProblem::LastDevice);
                }
                let typed = self.typed(code.ok_or(AccountKeyProblem::RecoveryCodeNeeded)?)?;
                now.may_be_changed_with(&*typed)?;
                let replacing = Replacement {
                    follows: &now.own,
                    newest: now.accepted().seen,
                    server_access: now.record.server_access,
                    nessa: None,
                    devices,
                    code: now.code(),
                    typed: Some(&*typed),
                };
                let sent = self
                    .replaces(&on, &mut open, order.initiator(), &strangers, replacing)
                    .await?;
                if !matches!(sent, Sent::Changed) {
                    return Ok(());
                }
            }
            Err(KeyServiceProblem::Unavailable.into())
        })
        .await
    }

    pub async fn set_server_access(&self, order: Order, on: bool) -> Result<(), AccountKeyProblem> {
        let _turn = self.turn.lock().await;
        let action = Action::SetServerAccess { on };
        let (mut open, by) = self.open_for(&order, &action).await?;
        let line = open.line.clone();
        let server_access = if on {
            ServerAccess::On
        } else {
            ServerAccess::Off
        };
        self.audited(&line, by, action, async |recorded| {
            self.change(&recorded, &mut open, |now| {
                let mut draft = Draft::of(&now.record);
                draft.server_access = server_access;
                if !on {
                    draft.locks.retain(|lock| !is_nessas(lock));
                }
                Ok(Some(draft))
            })
            .await
            .map(|_| ())
        })
        .await
    }
}

fn opened_with_code(
    record: &AccountKey,
    account: &str,
    code: &dyn TypedCode,
) -> Result<AccountSecret, AccountKeyProblem> {
    if code_of(record)? != Some(code.halves()) {
        return Err(AccountKeyProblem::RecoveryCodeWrong);
    }
    let lock = record
        .locks
        .iter()
        .find(|lock| matches!(lock.holder, AccountKeyHolder::Recovery { .. }))
        .ok_or(AccountKeyProblem::RecoveryCodeWrong)?;
    let secret = open_account_secret(
        code.sealing(),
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
