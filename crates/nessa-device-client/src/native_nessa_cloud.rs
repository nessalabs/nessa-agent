//! The phone's Nessa Cloud account (`nessa_client_core::nessa_cloud`) for
//! Swift: sign-in through the system's web sheet, the account key and
//! account in one Keychain item, and the account's gateways, each verified
//! before Swift sees it. An introduction to one of them runs on the device
//! session (`NativeDeviceSession::introduce`).
//!
//! ```text
//! Swift ──sign_in──▶ NativeNessaCloud ──▶ NessaCloud ──▶ nessa-cloud phone page (sheet)
//!                                                     ──▶ devices Worker (signed HTTP)
//!                                     ◀── NativeHostedBrowser: the sheet's answer
//!                                     ──▶ NativeCloudKeychain (one item)
//! Swift ──gateways──▶ verified NativeCloudGateway list
//! ```
//!
//! Arrows are calls. Nothing is sent while signed out.
use crate::infrastructure::Wall;
use crate::native_hosted::NativeHostedBrowser;
use nessa_client_core::hosted::http::ReqwestHttp;
use nessa_client_core::nessa_cloud::{
    CloudAccount, CloudBrowser, CloudFailure, CloudGateway, CloudKeychain, NessaCloud,
    OsCloudEntropy,
};
use nessa_client_core::pairing::PhoneIntroduction;
use nessa_protocol::nessa_cloud::defaults::NessaCloudDefaults;
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FormatResult};
use std::sync::Arc;
use zeroize::Zeroizing;

/// The address nessa-cloud's phone page sends the sheet back to.
pub const CLOUD_CALLBACK: &str = "nessa://cloud/callback";

/// Why a Nessa Cloud call did not happen. Holds no token and no key.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Error)]
pub enum NativeCloudError {
    /// The sheet's answer, a token or a directory answer did not hold together.
    InvalidAnswer,
    /// The person declined, or the directory refused this phone.
    Refused,
    /// No account is kept, or the directory no longer takes its token.
    SignedOut,
    /// The kept account's token has expired; sign in again.
    Expired,
    /// The directory did not answer.
    Unreachable,
    /// The directory asked this phone to slow down.
    RateLimited,
    /// The Keychain could not keep or read the account.
    Store,
    /// The person closed the sign-in sheet without finishing.
    NotFinished,
    /// A sign-out replaced this sign-in while it waited.
    Superseded,
    /// The directory cannot answer now.
    Unavailable,
}
impl From<CloudFailure> for NativeCloudError {
    fn from(value: CloudFailure) -> Self {
        match value {
            CloudFailure::InvalidAnswer => Self::InvalidAnswer,
            CloudFailure::Refused => Self::Refused,
            CloudFailure::SignedOut => Self::SignedOut,
            CloudFailure::Expired => Self::Expired,
            CloudFailure::Unreachable => Self::Unreachable,
            CloudFailure::RateLimited => Self::RateLimited,
            CloudFailure::Store => Self::Store,
            CloudFailure::NotFinished => Self::NotFinished,
            CloudFailure::Superseded => Self::Superseded,
            CloudFailure::Unavailable => Self::Unavailable,
        }
    }
}
impl From<uniffi::UnexpectedUniFFICallbackError> for NativeCloudError {
    fn from(_: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Store
    }
}
impl Display for NativeCloudError {
    fn fmt(&self, output: &mut Formatter<'_>) -> FormatResult {
        write!(output, "{self:?}")
    }
}
impl Error for NativeCloudError {}

/// Where the phone keeps its Nessa Cloud account: one Keychain item,
/// readable only on this device while unlocked.
#[uniffi::export(with_foreign)]
pub trait NativeCloudKeychain: Send + Sync {
    /// The item's bytes, or none.
    ///
    /// # Errors
    /// The Keychain could not be read.
    fn load(&self) -> Result<Option<Vec<u8>>, NativeCloudError>;
    /// Replace the item's bytes.
    ///
    /// # Errors
    /// The Keychain could not be written.
    fn save(&self, bytes: Vec<u8>) -> Result<(), NativeCloudError>;
    /// Remove the item; removing an absent item succeeds.
    ///
    /// # Errors
    /// The Keychain could not be written.
    fn remove(&self) -> Result<(), NativeCloudError>;
}

struct Keychain(Arc<dyn NativeCloudKeychain>);
impl CloudKeychain for Keychain {
    fn load(&self) -> Result<Option<Zeroizing<Vec<u8>>>, CloudFailure> {
        self.0
            .load()
            .map(|bytes| bytes.map(Zeroizing::new))
            .map_err(|_| CloudFailure::Store)
    }
    fn save(&self, bytes: &[u8]) -> Result<(), CloudFailure> {
        self.0.save(bytes.to_vec()).map_err(|_| CloudFailure::Store)
    }
    fn remove(&self) -> Result<(), CloudFailure> {
        self.0.remove().map_err(|_| CloudFailure::Store)
    }
}

struct Sheet(Arc<dyn NativeHostedBrowser>);
impl CloudBrowser for Sheet {
    fn redirect_uri(&self) -> String {
        CLOUD_CALLBACK.to_owned()
    }
    fn authenticate(&self, url: &str) -> Option<String> {
        self.0.authenticate(url.to_owned())
    }
}

/// The kept Nessa Cloud account, as Swift shows it.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct NativeCloudAccount {
    /// The account's user id.
    pub user_id: String,
    /// The account's email, when it has one.
    pub email: Option<String>,
    /// The account's username, when it has one.
    pub username: Option<String>,
    /// When the phone token expires, in Unix seconds.
    pub expires_at_s: u64,
    /// Whether it has expired now.
    pub expired: bool,
}
impl NativeCloudAccount {
    fn of(account: &CloudAccount, expired: bool) -> Self {
        Self {
            user_id: account.user_id().to_owned(),
            email: account.email().map(str::to_owned),
            username: account.username().map(str::to_owned),
            expires_at_s: account.expires_at_s(),
            expired,
        }
    }
}

/// One gateway the directory lists for the account, verified: its
/// attestation, account, keys and both signatures hold together.
#[derive(uniffi::Object)]
pub struct NativeCloudGateway {
    pub(crate) value: CloudGateway,
}
#[uniffi::export]
impl NativeCloudGateway {
    /// The gateway's account key, 32 bytes.
    pub fn account_key(&self) -> Vec<u8> {
        self.value.account_key().to_vec()
    }
    /// The gateway's native key, 32 bytes: the key its TLS is pinned to.
    pub fn native_key(&self) -> Vec<u8> {
        self.value.native_key().to_vec()
    }
    /// The name the gateway shows for itself.
    pub fn name(&self) -> String {
        self.value.name().to_owned()
    }
    /// The gateway's platform.
    pub fn platform(&self) -> String {
        self.value.platform().to_owned()
    }
    /// The relay the gateway is reachable through, `host:port`.
    pub fn relay(&self) -> Option<String> {
        self.value.relay().map(str::to_owned)
    }
    /// When the directory last stored the record, in Unix seconds.
    pub fn updated_at_s(&self) -> u64 {
        self.value.updated_at_s()
    }
}

/// The phone's Nessa Cloud account.
#[derive(uniffi::Object)]
pub struct NativeNessaCloud {
    value: NessaCloud,
}
#[uniffi::export]
impl NativeNessaCloud {
    /// The account kept in `keychain`, for the services `config_json`
    /// names (the shape of `nessa-cloud.json`), or the released ones.
    ///
    /// # Errors
    /// `config_json` does not name the services, or HTTP could not start.
    #[uniffi::constructor]
    pub fn new(
        keychain: Arc<dyn NativeCloudKeychain>,
        config_json: Option<String>,
    ) -> Result<Arc<Self>, NativeCloudError> {
        let defaults = match config_json {
            Some(json) => NessaCloudDefaults::parse(json.as_bytes())
                .map_err(|_| NativeCloudError::InvalidAnswer)?,
            None => NessaCloudDefaults::released(),
        };
        let http = ReqwestHttp::new().map_err(|_| NativeCloudError::Unavailable)?;
        Ok(Arc::new(Self {
            value: NessaCloud::new(
                defaults,
                Arc::new(Keychain(keychain)),
                Arc::new(http),
                Arc::new(OsCloudEntropy),
                Arc::new(Wall),
            ),
        }))
    }
    /// The kept account, or none. Reads only the Keychain.
    ///
    /// # Errors
    /// The Keychain could not be read, or holds an item this build cannot read.
    pub fn account(&self) -> Result<Option<NativeCloudAccount>, NativeCloudError> {
        Ok(self
            .value
            .account()?
            .map(|account| NativeCloudAccount::of(&account, self.value.expired(&account))))
    }
    /// Sign in through `browser`, then list this phone as `device_name`
    /// (`iPhone` when empty or not a valid name). Blocks; call it off the
    /// main thread.
    ///
    /// # Errors
    /// The person closed or declined the sheet, the answer did not hold
    /// together, or the Keychain could not keep the account.
    pub fn sign_in(
        &self,
        browser: Arc<dyn NativeHostedBrowser>,
        device_name: String,
        provider: Option<String>,
    ) -> Result<NativeCloudAccount, NativeCloudError> {
        let account = self
            .value
            .sign_in(&Sheet(browser), &device_name, provider.as_deref())?;
        Ok(NativeCloudAccount::of(
            &account,
            self.value.expired(&account),
        ))
    }
    /// Remove this phone's record from the directory, as far as it answers,
    /// then forget the account.
    ///
    /// # Errors
    /// The Keychain could not remove the item.
    pub fn sign_out(&self) -> Result<(), NativeCloudError> {
        self.value.sign_out().map_err(Into::into)
    }
    /// The account's gateways the directory lists, each verified; a record
    /// that does not hold together is left out. Blocks.
    ///
    /// # Errors
    /// Signed out or expired (nothing is sent), or the directory refused.
    pub fn gateways(&self) -> Result<Vec<Arc<NativeCloudGateway>>, NativeCloudError> {
        Ok(self
            .value
            .gateways()?
            .into_iter()
            .map(|value| Arc::new(NativeCloudGateway { value }))
            .collect())
    }
}
impl NativeNessaCloud {
    pub(crate) fn introduction(
        &self,
        device_name: &str,
    ) -> Result<PhoneIntroduction, NativeCloudError> {
        self.value.introduction(device_name).map_err(Into::into)
    }
}
