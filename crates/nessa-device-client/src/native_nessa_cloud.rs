//! The phone's Nessa Cloud account (`nessa_client_core::nessa_cloud`) for
//! Swift: signing in through the system's web sheet, the phone's one Keychain
//! item, and the account's devices. An introduction to one of its computers
//! runs on the device session (`NativeDeviceSession::introduce`).
//!
//! ```text
//! Swift ──sign_in──▶ NativeNessaCloud ──▶ NessaCloud ──▶ the website's device page (sheet)
//!                                                     ──▶ Nessa Cloud (signed HTTP)
//!                                     ◀── NativeHostedBrowser: the sheet's answer
//!                                     ──▶ NativeCloudKeychain (one item)
//! Swift ──devices──▶ NativeCloudDevice list, each computer with where it is reached
//! ```
//!
//! Arrows are calls. This type owns the runtime the calls run on. It also ends
//! each sign-in the phone no longer uses, so Swift never has to ask for that.
use crate::native_hosted::NativeHostedBrowser;
use nessa_client_core::nessa_cloud::{
    sign_in_page, CloudAccount, CloudBrowser, CloudDevice, CloudFailure, CloudKeychain,
    CloudPerson, CloudSetup, DeviceKind, NessaCloud, ReachableComputer,
};
use nessa_client_core::pairing::PhoneIntroduction;
use nessa_cloud_client::{CloudClient, HttpTransport, ServiceAddress, SystemEntropy};
use nessa_protocol::nessa_cloud::defaults::NessaCloudDefaults;
use nessa_protocol::relay::RelayAddress;
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FormatResult};
use std::sync::Arc;
use tokio::runtime::{Builder, Runtime};
use url::Url;
use zeroize::Zeroizing;

/// The address the website sends the sheet back to.
pub const CLOUD_CALLBACK: &str = "nessa://cloud/callback";

/// Why a Nessa Cloud call did not happen. Holds no token and no key.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Error)]
pub enum NativeCloudError {
    /// An answer did not hold together, or was for another sign-in.
    InvalidAnswer,
    /// The person said no, or Nessa Cloud refused the request.
    Refused,
    /// Nobody is signed in on this phone, or its sign-in no longer counts
    /// because a newer one of the same person took its place.
    SignedOut,
    /// This phone was removed from another device, or not used for 90 days.
    EndedElsewhere,
    /// The sign-in page's answer came too late; sign in again.
    TooLate,
    /// Nessa Cloud could not be reached.
    Unreachable,
    /// Nessa Cloud asked this phone to slow down.
    RateLimited,
    /// This phone's clock is wrong.
    ClockOff,
    /// The Keychain could not keep or read the account.
    Store,
    /// The person closed the sign-in sheet without finishing.
    NotFinished,
    /// A sign-out or a later sign-in took over meanwhile.
    Superseded,
    /// Nessa Cloud cannot answer now.
    Unavailable,
}
impl From<CloudFailure> for NativeCloudError {
    fn from(value: CloudFailure) -> Self {
        match value {
            CloudFailure::InvalidAnswer => Self::InvalidAnswer,
            CloudFailure::Refused => Self::Refused,
            CloudFailure::SignedOut => Self::SignedOut,
            CloudFailure::EndedElsewhere => Self::EndedElsewhere,
            CloudFailure::TooLate => Self::TooLate,
            CloudFailure::Unreachable => Self::Unreachable,
            CloudFailure::RateLimited => Self::RateLimited,
            CloudFailure::ClockOff => Self::ClockOff,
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

/// Where the phone keeps its Nessa Cloud id, keys and sign-in: one Keychain
/// item, readable only on this device while unlocked.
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
}

struct Sheet {
    browser: Arc<dyn NativeHostedBrowser>,
    return_to: Url,
}
impl CloudBrowser for Sheet {
    fn return_to(&self) -> Url {
        self.return_to.clone()
    }
    fn open(&self, page: &Url) -> Option<Zeroizing<String>> {
        self.browser
            .authenticate(page.to_string())
            .ok()
            .flatten()
            .map(Zeroizing::new)
    }
}

/// Who the phone is signed in as.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum NativeCloudAccount {
    /// Nobody.
    SignedOut,
    /// The account with this id.
    SignedIn {
        /// The account's id.
        account: String,
    },
    /// Nobody any more: this phone was signed out from elsewhere, and the
    /// person has not read that yet. Signing out or in clears it.
    EndedElsewhere {
        /// The id of the account it was for.
        account: String,
    },
}
impl From<CloudAccount> for NativeCloudAccount {
    fn from(value: CloudAccount) -> Self {
        match value {
            CloudAccount::SignedOut => Self::SignedOut,
            CloudAccount::SignedIn { account } => Self::SignedIn { account },
            CloudAccount::EndedElsewhere { account } => Self::EndedElsewhere { account },
        }
    }
}

/// Whose account the phone is signed in to, to show on screen.
#[derive(Clone, Debug, Eq, PartialEq, uniffi::Record)]
pub struct NativeCloudPerson {
    /// The name they gave, if any.
    pub name: Option<String>,
    /// An address they proved is theirs, if any.
    pub email: Option<String>,
}
impl From<CloudPerson> for NativeCloudPerson {
    fn from(value: CloudPerson) -> Self {
        Self {
            name: value.name,
            email: value.email,
        }
    }
}

/// What a device is.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Enum)]
pub enum NativeCloudDeviceKind {
    /// A computer, also a server of the person's own.
    Computer,
    /// A phone.
    Phone,
    /// A browser.
    Browser,
}
impl From<DeviceKind> for NativeCloudDeviceKind {
    fn from(value: DeviceKind) -> Self {
        match value {
            DeviceKind::Computer => Self::Computer,
            DeviceKind::Phone => Self::Phone,
            DeviceKind::Browser => Self::Browser,
        }
    }
}

/// One device the person is signed in on.
#[derive(Clone, Debug, uniffi::Record)]
pub struct NativeCloudDevice {
    /// The device's own id.
    pub device: String,
    /// Its sign-in, which removing it names.
    pub sign_in: String,
    /// What it is.
    pub kind: NativeCloudDeviceKind,
    /// The name it shows for itself.
    pub name: String,
    /// Whether it is this phone.
    pub is_this_phone: bool,
    /// When it signed in, in Unix milliseconds.
    pub signed_in_at_ms: u64,
    /// When it last asked Nessa Cloud for something, in Unix milliseconds.
    pub seen_at_ms: u64,
    /// Where it is reached, for a computer that signed that.
    pub computer: Option<Arc<NativeCloudComputer>>,
}
impl From<CloudDevice> for NativeCloudDevice {
    fn from(value: CloudDevice) -> Self {
        Self {
            device: value.device,
            sign_in: value.sign_in,
            kind: value.kind.into(),
            name: value.name,
            is_this_phone: value.is_this_phone,
            signed_in_at_ms: value.signed_in_at_ms,
            seen_at_ms: value.seen_at_ms,
            computer: value
                .computer
                .map(|value| Arc::new(NativeCloudComputer { value })),
        }
    }
}

/// Where a computer of the account is reached, checked with its signature.
#[derive(Debug, uniffi::Object)]
pub struct NativeCloudComputer {
    value: ReachableComputer,
}
#[uniffi::export]
impl NativeCloudComputer {
    /// The computer's native key, 32 bytes: the key its TLS is pinned to.
    pub fn native_key(&self) -> Vec<u8> {
        self.value.native_key.to_vec()
    }
    /// The relay it is reached through, `host:port`.
    pub fn relay(&self) -> String {
        self.value.relay.as_str().to_owned()
    }
}
impl NativeCloudComputer {
    pub(crate) fn pinned(&self) -> [u8; 32] {
        self.value.native_key
    }
    pub(crate) fn relayed(&self) -> RelayAddress {
        self.value.relay.clone()
    }
}

fn service_address(defaults: &NessaCloudDefaults) -> Result<ServiceAddress, NativeCloudError> {
    ServiceAddress::read(defaults.service_url.as_str()).map_err(|_| NativeCloudError::InvalidAnswer)
}

/// The phone's Nessa Cloud account.
#[derive(uniffi::Object)]
pub struct NativeNessaCloud {
    value: Arc<NessaCloud>,
    return_to: Url,
    runtime: Runtime,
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
        let invalid = NativeCloudError::InvalidAnswer;
        let defaults = match config_json {
            Some(json) => NessaCloudDefaults::parse(json.as_bytes()).map_err(|_| invalid)?,
            None => NessaCloudDefaults::released(),
        };
        let address = service_address(&defaults)?;
        let transport = HttpTransport::new("Nessa").map_err(|_| NativeCloudError::Unavailable)?;
        let cloud = CloudClient::builder(address, transport)
            .build()
            .map_err(|_| NativeCloudError::Unavailable)?;
        Self::over(cloud, sign_in_page(&defaults.web_url)?, keychain)
    }
    /// Who the phone is signed in as. Reads only the Keychain.
    ///
    /// # Errors
    /// The Keychain could not be read.
    pub fn account(&self) -> Result<NativeCloudAccount, NativeCloudError> {
        Ok(self.value.account()?.into())
    }
    /// Sign in through `browser` as `device_name` (`iPhone` when it shows
    /// nothing). Blocks; call it off the main thread.
    ///
    /// # Errors
    /// The person closed the sheet or said no, Nessa Cloud did not finish
    /// it, or the Keychain could not keep it.
    pub fn sign_in(
        &self,
        browser: Arc<dyn NativeHostedBrowser>,
        device_name: String,
    ) -> Result<NativeCloudAccount, NativeCloudError> {
        let sheet = Sheet {
            browser,
            return_to: self.return_to.clone(),
        };
        let signed_in = self
            .runtime
            .block_on(self.value.sign_in(&sheet, &device_name));
        self.finish_signing_out();
        Ok(signed_in?.into())
    }
    /// Sign out on this phone at once. Nessa Cloud hears it in the
    /// background, and again later when it could not be reached.
    ///
    /// # Errors
    /// The Keychain could not keep that; the phone is still signed in.
    pub fn sign_out(&self) -> Result<(), NativeCloudError> {
        self.value.sign_out()?;
        self.finish_signing_out();
        Ok(())
    }
    /// The devices the person is signed in on, this phone among them. Blocks.
    ///
    /// # Errors
    /// Nobody is signed in here, or Nessa Cloud did not answer.
    pub fn devices(&self) -> Result<Vec<NativeCloudDevice>, NativeCloudError> {
        let devices = self.runtime.block_on(self.value.devices());
        self.finish_signing_out();
        Ok(devices?.into_iter().map(Into::into).collect())
    }
    /// Whose account the phone is signed in to. Blocks.
    ///
    /// # Errors
    /// As [`Self::devices`].
    pub fn person(&self) -> Result<NativeCloudPerson, NativeCloudError> {
        Ok(self.runtime.block_on(self.value.person())?.into())
    }
    /// Remove the device with this sign-in from the account. Removing this
    /// phone signs it out. Blocks.
    ///
    /// # Errors
    /// As [`Self::devices`].
    pub fn remove_device(&self, sign_in: String) -> Result<(), NativeCloudError> {
        let removed = self.runtime.block_on(self.value.remove_device(&sign_in));
        self.finish_signing_out();
        removed.map_err(Into::into)
    }
}
impl NativeNessaCloud {
    fn over(
        cloud: CloudClient,
        sign_in_page: Url,
        keychain: Arc<dyn NativeCloudKeychain>,
    ) -> Result<Arc<Self>, NativeCloudError> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .map_err(|_| NativeCloudError::Unavailable)?;
        let made = Arc::new(Self {
            value: Arc::new(NessaCloud::new(CloudSetup {
                cloud,
                sign_in_page,
                keychain: Arc::new(Keychain(keychain)),
                entropy: Arc::new(SystemEntropy),
            })),
            return_to: Url::parse(CLOUD_CALLBACK).map_err(|_| NativeCloudError::InvalidAnswer)?,
            runtime,
        });
        made.finish_signing_out();
        Ok(made)
    }

    pub(crate) fn introduction(
        &self,
        device_name: &str,
    ) -> Result<PhoneIntroduction, NativeCloudError> {
        self.value.introduction(device_name).map_err(Into::into)
    }

    fn finish_signing_out(&self) {
        let value = self.value.clone();
        self.runtime.spawn(async move {
            let _ = value.finish_signing_out().await;
        });
    }
}

#[cfg(test)]
#[path = "../tests/cloud/account.rs"]
mod tests;
