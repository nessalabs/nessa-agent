use super::{
    book::{Book, Working},
    ports::{CloudBrowser, CloudKeychain},
};
use crate::nessa_cloud::domain::{
    listed, page_answer, phone_name, CloudAccount, CloudDevice, CloudFailure, CloudPerson,
};
use crate::pairing::{IntroducingKey, PhoneIntroduction};
use nessa_auth::application::ports::Clock as WallClock;
use nessa_cloud_client::{
    contract::{Account, Refusal},
    CallError, CallProblem, CloudClient, SeedKey, Target,
};
use nessa_cloud_sealing::{sign_as_device, Entropy, SigningSecret};
use std::sync::Arc;
use tokio::sync::Mutex as AsyncMutex;
use url::Url;

/// What [`NessaCloud`] is made of.
pub struct CloudSetup {
    /// The one client for Nessa Cloud.
    pub cloud: CloudClient,
    /// The website's page where a person signs a device in
    /// ([`crate::nessa_cloud::sign_in_page`]).
    pub sign_in_page: Url,
    /// Where the phone keeps its id, its keys and its sign-in.
    pub keychain: Arc<dyn CloudKeychain>,
    /// Randomness for the phone's id and keys.
    pub entropy: Arc<dyn Entropy>,
    /// The time an introduction is signed at.
    pub wall: Arc<dyn WallClock>,
}

/// The phone's Nessa Cloud account
/// (`design/features/gateway/phone-cloud-account.md`): one sign-in, the
/// account's devices, and introductions to its computers. Its calls need a
/// tokio runtime with timers.
pub struct NessaCloud {
    cloud: CloudClient,
    sign_in_page: Url,
    wall: Arc<dyn WallClock>,
    book: Arc<Book>,
    ending: AsyncMutex<()>,
}

impl NessaCloud {
    /// The account kept in `setup.keychain`. Nothing is read or sent yet.
    pub fn new(setup: CloudSetup) -> Self {
        Self {
            book: Book::new(setup.keychain, setup.entropy, setup.cloud.clone()),
            cloud: setup.cloud,
            sign_in_page: setup.sign_in_page,
            wall: setup.wall,
            ending: AsyncMutex::default(),
        }
    }

    /// Who this phone is signed in as. Reads only the keychain.
    ///
    /// # Errors
    /// [`CloudFailure::Store`] when the keychain cannot be read now.
    pub fn account(&self) -> Result<CloudAccount, CloudFailure> {
        self.book.account()
    }

    /// Sign in through `browser` as [`phone_name`]`(device_name)`. Blocks
    /// the calling thread while the page is open. What was signed in before
    /// stays until the new sign-in is kept.
    ///
    /// # Errors
    /// [`CloudFailure::NotFinished`] when the page was closed,
    /// [`CloudFailure::Refused`] when the person said no,
    /// [`CloudFailure::Superseded`] when a sign-out or a later sign-in began
    /// meanwhile, [`CloudFailure::Store`] when the keychain fails, or why
    /// Nessa Cloud did not finish it.
    pub async fn sign_in(
        &self,
        browser: &dyn CloudBrowser,
        device_name: &str,
    ) -> Result<CloudAccount, CloudFailure> {
        let attempt = self.book.begins();
        let identity = self.book.identity()?;
        let card = identity
            .card(phone_name(device_name))
            .map_err(|_| CloudFailure::Unavailable)?;
        let pending = self.cloud.begin_sign_in(card)?;
        let return_to = browser.return_to();
        let came_back_to = browser
            .open(&pending.page(&self.sign_in_page, Some(&return_to)))
            .ok_or(CloudFailure::NotFinished)?;
        let said = page_answer(&came_back_to, &return_to, pending.state())?;
        let code = pending.open(&said.state, &said.answer)?;
        let finishing = self.book.may_finish(attempt).await?;
        let key = SeedKey::new(identity.signing);
        let new = self.cloud.finish_sign_in(&pending, &code, &key).await?;
        finishing.keep(new.token)
    }

    /// Sign out on this phone, and forget that it was signed out from
    /// elsewhere. A sign-in that still waits ends
    /// [`CloudFailure::Superseded`]. [`Self::finish_signing_out`] then ends
    /// it at the service.
    ///
    /// # Errors
    /// [`CloudFailure::Store`] when the keychain cannot keep that; the phone
    /// is then still signed in.
    pub fn sign_out(&self) -> Result<(), CloudFailure> {
        self.book.sign_out()
    }

    /// End at the service each sign-in this phone no longer uses. Sends
    /// nothing when there is none.
    ///
    /// # Errors
    /// Why the first one could not be ended; it is kept for the next call.
    /// The rest wait too when the service cannot be reached.
    pub async fn finish_signing_out(&self) -> Result<(), CloudFailure> {
        let _turn = self.ending.lock().await;
        let leaving = self.book.leaving()?;
        if leaving.is_empty() {
            return Ok(());
        }
        let key = SeedKey::new(self.book.identity()?.signing);
        let mut first = Ok(());
        for token in leaving {
            let ended = match self.cloud.sign_out(&token, &key).await {
                Ok(()) => self.book.left(token.sign_in()),
                Err(error) => Err(error.into()),
            };
            first = first.and(ended);
            if first == Err(CloudFailure::Unreachable) {
                break;
            }
        }
        first
    }

    /// The devices the person is signed in on, this phone among them.
    ///
    /// # Errors
    /// [`CloudFailure::SignedOut`] or [`CloudFailure::EndedElsewhere`] when
    /// nobody is signed in here, or why Nessa Cloud did not answer.
    pub async fn devices(&self) -> Result<Vec<CloudDevice>, CloudFailure> {
        let Working { client, token, .. } = self.book.working()?;
        let list = client
            .devices()
            .await
            .map_err(|error| self.failure(error))?;
        if list.account != token.account() {
            return Err(CloudFailure::InvalidAnswer);
        }
        self.book
            .look(token.sign_in(), |seen| listed(&list, token.sign_in(), seen))
    }

    /// Whose account the phone is signed in to, as Nessa Cloud knows it now.
    ///
    /// # Errors
    /// As [`Self::devices`].
    pub async fn person(&self) -> Result<CloudPerson, CloudFailure> {
        let Working { client, token, .. } = self.book.working()?;
        let target = Target::of(&["accounts", "me"]).map_err(|_| CloudFailure::InvalidAnswer)?;
        let account: Account = client
            .read(target)
            .await
            .map_err(|error| self.failure(error))?;
        if account.account != token.account() {
            return Err(CloudFailure::InvalidAnswer);
        }
        Ok(CloudPerson {
            name: account.name,
            email: account.email,
        })
    }

    /// Remove the device with this `sign_in` from the account. Removing this
    /// phone is [`Self::sign_out`].
    ///
    /// # Errors
    /// As [`Self::devices`].
    pub async fn remove_device(&self, sign_in: &str) -> Result<(), CloudFailure> {
        let Working { client, token, .. } = self.book.working()?;
        if sign_in == token.sign_in() {
            return self.sign_out();
        }
        match client.end_sign_in(sign_in, true).await {
            Ok(ended) if ended.sign_in == sign_in => Ok(()),
            Ok(_) => Err(CloudFailure::InvalidAnswer),
            Err(error) if matches!(error.refusal(), Some(Refusal::NotFound { .. })) => Ok(()),
            Err(error) => Err(self.failure(error)),
        }
    }

    /// What this phone tells a computer on the list to be paired with it as
    /// [`phone_name`]`(device_name)`, at this moment.
    ///
    /// # Errors
    /// [`CloudFailure::SignedOut`] or [`CloudFailure::EndedElsewhere`] when
    /// nobody is signed in here.
    pub fn introduction(&self, device_name: &str) -> Result<PhoneIntroduction, CloudFailure> {
        let Working { token, signing, .. } = self.book.working()?;
        Ok(PhoneIntroduction {
            account: token.account().to_owned(),
            device: token.device().to_owned(),
            sign_in: token.sign_in().to_owned(),
            device_name: phone_name(device_name),
            issued_at_ms: self.wall.unix_milliseconds(),
            key: Box::new(PhoneKey(signing)),
        })
    }

    fn failure(&self, error: CallError) -> CloudFailure {
        match error.problem() {
            CallProblem::SignInRequired | CallProblem::SignInEnded => self
                .book
                .account()
                .map_or_else(|failure| failure, CloudFailure::from),
            _ => error.into(),
        }
    }
}

struct PhoneKey(SigningSecret);

impl IntroducingKey for PhoneKey {
    fn sign(&self, message: &[u8]) -> [u8; 64] {
        sign_as_device(&self.0, message)
    }
}
