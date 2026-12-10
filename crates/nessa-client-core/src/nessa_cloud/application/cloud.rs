use super::directory::{PutOutcome, SignedDirectory};
use super::kept::Kept;
use super::ports::{CloudBrowser, CloudEntropy, CloudKeychain, DirectoryHttp};
use crate::nessa_cloud::domain::{
    accepted_gateways, admit, callback_bundle, enroll_address, phone_name, CloudAccount,
    CloudFailure, CloudGateway, PhoneKey, SeenRecords,
};
use crate::pairing::{IntroducingAccount, PhoneIntroduction};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use nessa_auth::application::ports::Clock as WallClock;
use nessa_protocol::nessa_cloud::{
    defaults::NessaCloudDefaults,
    devices::{DeviceKind, DeviceRecord, DeviceRecordBody, PHONE_PLATFORM},
};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use zeroize::Zeroizing;

const SEED_BYTES: usize = 32;
const STATE_BYTES: usize = 24;

/// The phone's Nessa Cloud account (spec section 5.7): signing in through
/// the browser, the account key and account in one keychain item, the
/// phone's own directory record, and the gateways the directory lists for
/// the account, each verified here before it is shown. Signed out, it sends
/// nothing: every request needs the kept account first.
pub struct NessaCloud {
    defaults: NessaCloudDefaults,
    keychain: Arc<dyn CloudKeychain>,
    http: Arc<dyn DirectoryHttp>,
    entropy: Arc<dyn CloudEntropy>,
    wall: Arc<dyn WallClock>,
    generation: Mutex<u64>,
    seen: Mutex<SeenRecords>,
}

impl NessaCloud {
    /// The account kept in `keychain`, for the services `defaults` names.
    pub fn new(
        defaults: NessaCloudDefaults,
        keychain: Arc<dyn CloudKeychain>,
        http: Arc<dyn DirectoryHttp>,
        entropy: Arc<dyn CloudEntropy>,
        wall: Arc<dyn WallClock>,
    ) -> Self {
        Self {
            defaults,
            keychain,
            http,
            entropy,
            wall,
            generation: Mutex::new(0),
            seen: Mutex::new(SeenRecords::default()),
        }
    }

    /// The kept account, or none. Reads only the keychain.
    ///
    /// # Errors
    /// [`CloudFailure::Store`] when the keychain cannot be read or holds an
    /// item this build cannot read.
    pub fn account(&self) -> Result<Option<CloudAccount>, CloudFailure> {
        Ok(self.kept()?.map(|kept| kept.account))
    }

    /// Whether the kept account's token has expired now.
    pub fn expired(&self, account: &CloudAccount) -> bool {
        account.expired(self.wall.unix_seconds())
    }

    /// Sign in through `browser`: open nessa-cloud's phone page for this
    /// phone's account key, check the answer's state and phone token, keep
    /// the key and account in one keychain item, then list the phone's own
    /// record. A kept key is reused; otherwise a new one is made. The record
    /// is listed on a best-effort basis: the account is kept and returned
    /// whatever the directory answers.
    ///
    /// # Errors
    /// [`CloudFailure::NotFinished`] when the sheet was closed,
    /// [`CloudFailure::Refused`] when the person declined,
    /// [`CloudFailure::InvalidAnswer`] or [`CloudFailure::Expired`] for an
    /// answer that is not admitted, [`CloudFailure::Superseded`] when a
    /// sign-out or a newer sign-in began meanwhile, [`CloudFailure::Store`]
    /// when the keychain fails.
    pub fn sign_in(
        &self,
        browser: &dyn CloudBrowser,
        device_name: &str,
        provider: Option<&str>,
    ) -> Result<CloudAccount, CloudFailure> {
        let began = self.advance();
        let earlier = self.kept()?;
        let (key, seq) = match earlier {
            Some(kept) => (kept.key, kept.seq),
            None => (self.new_key()?, 0),
        };
        let state = self.state()?;
        let address = enroll_address(
            &self.defaults.web_url,
            &key.public_hex(),
            &state,
            &browser.redirect_uri(),
            provider,
        )?;
        let redirected = browser
            .authenticate(address.as_str())
            .ok_or(CloudFailure::NotFinished)?;
        let bundle = callback_bundle(&redirected, &state)?;
        let account = admit(
            bundle,
            &key.public_key(),
            &self.defaults.issuer_public_key,
            self.wall.unix_seconds(),
        )?;
        let kept = Kept {
            key,
            account: account.clone(),
            seq,
        };
        {
            let generation = self.generation();
            if *generation != began {
                return Err(CloudFailure::Superseded);
            }
            self.keychain.save(&kept.encode()?)?;
        }
        if let Err(failure) = self.list_phone(kept, device_name) {
            tracing::warn!(%failure, "the phone's directory record was not listed");
        }
        Ok(account)
    }

    /// List the phone's own record under the kept account, named
    /// [`phone_name`]`(device_name)`. The sequence number is the later of
    /// now and one past the last one listed; a stale refusal is answered
    /// once with one past the directory's current number.
    ///
    /// # Errors
    /// [`CloudFailure::SignedOut`] with no kept account,
    /// [`CloudFailure::Expired`] when its token has expired, or the
    /// directory's refusal.
    pub fn list_phone_record(&self, device_name: &str) -> Result<u64, CloudFailure> {
        let kept = self.current()?;
        self.list_phone(kept, device_name)
    }

    /// Sign out: ask the directory to remove the phone's record, then
    /// remove the keychain item whatever the directory answered, even an item
    /// this build cannot read. Any sign-in still waiting in the browser ends
    /// `Superseded`.
    ///
    /// # Errors
    /// [`CloudFailure::Store`] when the keychain item cannot be removed.
    pub fn sign_out(&self) -> Result<(), CloudFailure> {
        self.advance();
        let removed = match self.kept() {
            Ok(Some(kept)) => self
                .directory()
                .delete_self(&kept, self.wall.unix_seconds()),
            Ok(None) => Ok(()),
            Err(failure) => Err(failure),
        };
        if let Err(failure) = removed {
            tracing::warn!(%failure, "the phone's directory record was not removed");
        }
        let _generation = self.generation();
        self.keychain.remove()
    }

    /// The gateways the directory lists for the kept account that pass every
    /// check in [`accepted_gateways`].
    ///
    /// # Errors
    /// [`CloudFailure::SignedOut`] with no kept account and
    /// [`CloudFailure::Expired`] when its token has expired, both before any
    /// request; otherwise the directory's refusal.
    pub fn gateways(&self) -> Result<Vec<CloudGateway>, CloudFailure> {
        let kept = self.current()?;
        let now_s = self.wall.unix_seconds();
        let listed = self.directory().list_gateways(&kept, now_s)?;
        let mut seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(accepted_gateways(
            &listed.devices,
            kept.account.user_id(),
            &self.defaults.issuer_public_key,
            now_s,
            &mut seen,
        ))
    }

    /// What this phone presents to introduce itself to a gateway as
    /// [`phone_name`]`(device_name)`, signed now by the kept account key.
    ///
    /// # Errors
    /// [`CloudFailure::SignedOut`] with no kept account,
    /// [`CloudFailure::Expired`] when its token has expired.
    pub fn introduction(&self, device_name: &str) -> Result<PhoneIntroduction, CloudFailure> {
        let kept = self.current()?;
        Ok(PhoneIntroduction {
            device_name: phone_name(device_name),
            issued_at_ms: self.wall.unix_milliseconds(),
            account: Box::new(SignedInPhone {
                token: kept.account.phone_token().to_owned(),
                key: kept.key,
            }),
        })
    }

    fn list_phone(&self, kept: Kept, device_name: &str) -> Result<u64, CloudFailure> {
        let now_ms = self.wall.unix_milliseconds();
        let first = now_ms.max(kept.seq.saturating_add(1));
        let seq = match self.put_record(&kept, device_name, first, now_ms)? {
            PutOutcome::Stored => first,
            PutOutcome::Stale(current) => {
                let next = current.saturating_add(1);
                match self.put_record(&kept, device_name, next, now_ms)? {
                    PutOutcome::Stored => next,
                    PutOutcome::Stale(_) => return Err(CloudFailure::InvalidAnswer),
                }
            }
        };
        let _generation = self.generation();
        let still_kept = self
            .kept()?
            .is_some_and(|now| now.key.public_key() == kept.key.public_key());
        if still_kept {
            self.keychain.save(&Kept { seq, ..kept }.encode()?)?;
        }
        Ok(seq)
    }

    fn put_record(
        &self,
        kept: &Kept,
        device_name: &str,
        seq: u64,
        now_ms: u64,
    ) -> Result<PutOutcome, CloudFailure> {
        let record = DeviceRecord {
            kind: DeviceKind::Phone,
            user_id: kept.account.user_id().to_owned(),
            account_key: kept.key.public_key(),
            native_key: None,
            seq,
            issued_at_ms: now_ms,
            name: phone_name(device_name),
            platform: PHONE_PLATFORM.to_owned(),
            relay: None,
        };
        record.validate().map_err(|_| CloudFailure::InvalidAnswer)?;
        let message = record.message().map_err(|_| CloudFailure::InvalidAnswer)?;
        let body = serde_json::to_vec(&DeviceRecordBody::from_signed(
            &record,
            &kept.key.sign(&message),
            None,
        ))
        .map_err(|_| CloudFailure::InvalidAnswer)?;
        self.directory()
            .put_self(kept, body, self.wall.unix_seconds())
    }

    fn directory(&self) -> SignedDirectory<'_> {
        SignedDirectory {
            http: self.http.as_ref(),
            entropy: self.entropy.as_ref(),
            base: &self.defaults.devices_url,
        }
    }

    fn kept(&self) -> Result<Option<Kept>, CloudFailure> {
        match self.keychain.load()? {
            Some(bytes) => Kept::decode(&bytes).map(Some),
            None => Ok(None),
        }
    }

    fn current(&self) -> Result<Kept, CloudFailure> {
        let kept = self.kept()?.ok_or(CloudFailure::SignedOut)?;
        if kept.account.expired(self.wall.unix_seconds()) {
            return Err(CloudFailure::Expired);
        }
        Ok(kept)
    }

    fn new_key(&self) -> Result<PhoneKey, CloudFailure> {
        let mut seed = Zeroizing::new([0; SEED_BYTES]);
        self.entropy.fill(seed.as_mut())?;
        PhoneKey::from_seed(seed)
    }

    fn state(&self) -> Result<String, CloudFailure> {
        let mut bytes = [0; STATE_BYTES];
        self.entropy.fill(&mut bytes)?;
        Ok(URL_SAFE_NO_PAD.encode(bytes))
    }

    fn generation(&self) -> MutexGuard<'_, u64> {
        self.generation
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn advance(&self) -> u64 {
        let mut generation = self.generation();
        *generation = generation.wrapping_add(1);
        *generation
    }
}

struct SignedInPhone {
    token: String,
    key: PhoneKey,
}

impl IntroducingAccount for SignedInPhone {
    fn phone_token(&self) -> &str {
        &self.token
    }
    fn phone_key(&self) -> [u8; 32] {
        self.key.public_key()
    }
    fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.key.sign(message)
    }
}
