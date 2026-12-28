use super::{
    kept::{decode, encode},
    ports::CloudKeychain,
};
use crate::nessa_cloud::domain::{
    CloudAccount, CloudFailure, Doubt, PhoneIdentity, PhoneRecord, SeenComputer,
};
use async_trait::async_trait;
use nessa_cloud_client::{
    Applied, CallMemory, CloudClient, DeviceKey, DeviceToken, NotKept, SeedKey, SignIn,
    SignedInClient,
};
use nessa_cloud_sealing::{Entropy, SigningSecret};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use tokio::sync::{watch, Mutex as AsyncMutex, MutexGuard as AsyncMutexGuard};

struct Current {
    counts: watch::Sender<bool>,
    client: SignedInClient,
    sign_in: String,
}

struct Open {
    record: PhoneRecord,
    current: Option<Current>,
}

#[derive(Default)]
struct Page {
    open: Option<Open>,
    began: u64,
    signed_out: u64,
}

pub(super) struct Book {
    keychain: Arc<dyn CloudKeychain>,
    entropy: Arc<dyn Entropy>,
    cloud: CloudClient,
    page: Mutex<Page>,
    finishing: AsyncMutex<()>,
}

#[derive(Clone, Copy)]
pub(super) struct Attempt {
    began: u64,
    signed_out: u64,
}

pub(super) struct Working {
    pub(super) client: SignedInClient,
    pub(super) token: DeviceToken,
    pub(super) signing: SigningSecret,
}

impl Book {
    pub(super) fn new(
        keychain: Arc<dyn CloudKeychain>,
        entropy: Arc<dyn Entropy>,
        cloud: CloudClient,
    ) -> Arc<Self> {
        Arc::new(Self {
            keychain,
            entropy,
            cloud,
            page: Mutex::default(),
            finishing: AsyncMutex::default(),
        })
    }

    pub(super) fn account(self: &Arc<Self>) -> Result<CloudAccount, CloudFailure> {
        self.read(|open| open.record.account())
    }

    pub(super) fn identity(self: &Arc<Self>) -> Result<PhoneIdentity, CloudFailure> {
        self.read(|open| open.record.identity.clone())
    }

    pub(super) fn leaving(self: &Arc<Self>) -> Result<Vec<DeviceToken>, CloudFailure> {
        self.read(|open| open.record.leaving.clone())
    }

    pub(super) fn working(self: &Arc<Self>) -> Result<Working, CloudFailure> {
        self.read(|open| match (&open.current, open.record.token()) {
            (Some(current), Some(token)) => Ok(Working {
                client: current.client.clone(),
                token: token.clone(),
                signing: open.record.identity.signing.clone(),
            }),
            _ => Err(open.record.account().into()),
        })?
    }

    pub(super) fn begins(&self) -> Attempt {
        let mut page = self.page();
        page.began += 1;
        Attempt {
            began: page.began,
            signed_out: page.signed_out,
        }
    }

    pub(super) async fn may_finish(
        self: &Arc<Self>,
        attempt: Attempt,
    ) -> Result<Finishing<'_>, CloudFailure> {
        let turn = self.finishing.lock().await;
        let mut page = self.page();
        if page.began != attempt.began || page.signed_out != attempt.signed_out {
            return Err(CloudFailure::Superseded);
        }
        let open = self.opened(&mut page)?;
        let now_ms = self.cloud.wall_ms();
        let earlier = open.record.doubt(now_ms);
        let next = open.record.clone().finishes(now_ms);
        self.save(open, next)?;
        Ok(Finishing {
            book: self,
            attempt,
            earlier,
            _turn: turn,
        })
    }

    pub(super) fn sign_out(self: &Arc<Self>) -> Result<(), CloudFailure> {
        let mut page = self.page();
        let open = self.opened(&mut page)?;
        if open.record.account() != CloudAccount::SignedOut {
            let next = open.record.clone().signed_out();
            self.save(open, next)?;
        }
        page.signed_out += 1;
        Ok(())
    }

    pub(super) fn left(self: &Arc<Self>, sign_in: &str) -> Result<(), CloudFailure> {
        let mut page = self.page();
        let open = self.opened(&mut page)?;
        let next = open.record.clone().left(sign_in);
        self.save(open, next)
    }

    pub(super) fn look<Seen>(
        self: &Arc<Self>,
        sign_in: &str,
        look: impl FnOnce(&[SeenComputer]) -> (Seen, Vec<SeenComputer>),
    ) -> Result<Seen, CloudFailure> {
        let mut page = self.page();
        let open = self.opened(&mut page)?;
        if open.record.token().map(DeviceToken::sign_in) != Some(sign_in) {
            return Err(open.record.account().into());
        }
        let (found, seen) = look(&open.record.seen);
        if seen != open.record.seen {
            let next = open.record.clone().has_seen(seen);
            self.save_or_remember(open, next);
        }
        Ok(found)
    }

    fn refused(self: &Arc<Self>, sign_in: &str) {
        let mut page = self.page();
        if let Ok(open) = self.opened(&mut page) {
            let next = open.record.clone().refused(sign_in);
            if next.standing != open.record.standing {
                self.save_or_remember(open, next);
            }
        }
    }

    fn renewed(self: &Arc<Self>, token: &DeviceToken) -> Result<(), NotKept> {
        let mut page = self.page();
        let open = self.opened(&mut page).map_err(|_| NotKept)?;
        let next = open.record.clone().renewed(token.clone()).ok_or(NotKept)?;
        self.save(open, next).map_err(|_| NotKept)
    }

    fn token_of(&self, sign_in: &str) -> Option<DeviceToken> {
        let page = self.page();
        let token = page.open.as_ref()?.record.token()?;
        (token.sign_in() == sign_in).then(|| token.clone())
    }

    fn read<Found>(
        self: &Arc<Self>,
        read: impl FnOnce(&Open) -> Found,
    ) -> Result<Found, CloudFailure> {
        self.opened(&mut self.page()).map(|open| read(open))
    }

    fn page(&self) -> MutexGuard<'_, Page> {
        self.page.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn opened<'page>(
        self: &Arc<Self>,
        page: &'page mut Page,
    ) -> Result<&'page mut Open, CloudFailure> {
        if page.open.is_none() {
            let kept = self.keychain.load()?.and_then(|bytes| decode(&bytes));
            let record = match kept {
                Some(record) => record,
                None => PhoneRecord::new(
                    PhoneIdentity::new(self.entropy.as_ref())
                        .map_err(|_| CloudFailure::Unavailable)?,
                ),
            };
            let mut open = Open {
                record,
                current: None,
            };
            self.follow(&mut open);
            page.open = Some(open);
        }
        page.open.as_mut().ok_or(CloudFailure::Store)
    }

    fn save(self: &Arc<Self>, open: &mut Open, next: PhoneRecord) -> Result<(), CloudFailure> {
        self.keychain.save(&encode(&next)?)?;
        open.record = next;
        self.follow(open);
        Ok(())
    }

    fn save_or_remember(self: &Arc<Self>, open: &mut Open, next: PhoneRecord) {
        if let Err(failure) = self.save(open, next.clone()) {
            tracing::warn!(%failure, "a step of the phone's Nessa Cloud account is only remembered");
            open.record = next;
            self.follow(open);
        }
    }

    fn follow(self: &Arc<Self>, open: &mut Open) {
        let now = open.record.token();
        let works_with = open
            .current
            .as_ref()
            .map(|current| current.sign_in.as_str());
        if works_with == now.map(DeviceToken::sign_in) {
            return;
        }
        if let Some(earlier) = open.current.take() {
            earlier.counts.send_replace(false);
        }
        open.current = now.map(|token| {
            let counts = watch::Sender::new(true);
            let sign_in = PhoneSignIn {
                book: Arc::downgrade(self),
                last: Mutex::new(token.clone()),
                key: SeedKey::new(open.record.identity.signing.clone()),
                counts: counts.subscribe(),
                memory: CallMemory::default(),
            };
            Current {
                counts,
                client: self.cloud.signed_in(sign_in),
                sign_in: token.sign_in().to_owned(),
            }
        });
    }
}

impl From<CloudAccount> for CloudFailure {
    fn from(account: CloudAccount) -> Self {
        match account {
            CloudAccount::SignedOut => Self::SignedOut,
            CloudAccount::SignedIn { .. } => Self::Superseded,
            CloudAccount::EndedElsewhere { .. } => Self::EndedElsewhere,
        }
    }
}

pub(super) struct Finishing<'a> {
    book: &'a Arc<Book>,
    attempt: Attempt,
    earlier: Doubt,
    _turn: AsyncMutexGuard<'a, ()>,
}

impl Finishing<'_> {
    pub(super) fn came_to_nothing(&self, applied: Applied) {
        if applied == Applied::Unknown {
            return;
        }
        let mut page = self.book.page();
        if let Ok(open) = self.book.opened(&mut page) {
            let next = open.record.clone().heard(self.earlier);
            self.book.save_or_remember(open, next);
        }
    }

    pub(super) fn keep(&self, token: DeviceToken) -> Result<CloudAccount, CloudFailure> {
        let mut page = self.book.page();
        let was_signed_out = page.signed_out != self.attempt.signed_out;
        let open = self.book.opened(&mut page)?;
        let kept = if was_signed_out {
            Err(CloudFailure::Superseded)
        } else {
            let next = open
                .record
                .clone()
                .heard(self.earlier)
                .signed_in(token.clone());
            self.book.save(open, next)
        };
        kept.map(|()| open.record.account()).inspect_err(|_| {
            let next = open.record.clone().heard(self.earlier).given_up(token);
            self.book.save_or_remember(open, next);
        })
    }
}

struct PhoneSignIn {
    book: Weak<Book>,
    last: Mutex<DeviceToken>,
    key: SeedKey,
    counts: watch::Receiver<bool>,
    memory: CallMemory,
}

#[async_trait]
impl SignIn for PhoneSignIn {
    fn token(&self) -> DeviceToken {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let now = self
            .book
            .upgrade()
            .and_then(|book| book.token_of(last.sign_in()));
        if let Some(now) = now {
            *last = now;
        }
        last.clone()
    }

    fn key(&self) -> &dyn DeviceKey {
        &self.key
    }

    fn memory(&self) -> &CallMemory {
        &self.memory
    }

    fn still_counts(&self) -> bool {
        *self.counts.borrow()
    }

    async fn ended(&self) {
        let _ = self.counts.clone().wait_for(|counts| !counts).await;
    }

    fn refused(&self) {
        if let Some(book) = self.book.upgrade() {
            book.refused(self.token().sign_in());
        }
    }

    async fn keep(&self, renewed: &DeviceToken) -> Result<(), NotKept> {
        self.book
            .upgrade()
            .ok_or(NotKept)
            .and_then(|book| book.renewed(renewed))
    }
}
