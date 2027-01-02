//! The phone's sign-in to a hosted organization gateway: the same sign-in
//! the CLI runs (`nessa_sync_client::hosted`), with the Keychain as its
//! token store and the system's web sign-in sheet as its way back.
//!
//! ```text
//! Swift ──sign_in──▶ NativeHostedGateway ──▶ hosted::sign_in ──▶ gateway + provider (HTTP)
//!                                         ◀── NativeHostedBrowser: the sheet's answer
//!                                         ──▶ NativeHostedKeychain (tokens by origin)
//! Swift ──open_product──▶ current token ──▶ ProductSession over the gateway's WebSocket
//! Swift ──session_refresh_params──▶ current token ──▶ Swift sends connection.refresh on that session
//! ```
//!
//! Arrows are calls. Tokens go only to the origin they were kept under.
use crate::infrastructure::Monotonic;
use crate::native_product::NativeProductSession;
use crate::session::SessionProduct;
use nessa_auth_pairing::adapters::pairing::{OsEntropy, RngCore};
use nessa_product_values::shapes::ConnectionRefreshParams;
use nessa_sync_client::hosted::http::ReqwestHttp;
use nessa_sync_client::hosted::kept::{process_turn, SlotTokenStore, TokenSlots, Turn};
use nessa_sync_client::hosted::{
    current_token, gateway_origin, sign_in, sign_out, HostedError, ReturnAddress, TokenStore,
};
use nessa_sync_client::local_product::HostedAddress;
use nessa_sync_client::product::{
    LocalProductConnector, ProductLimits, ProductSession, ThreadProductWake,
};
use std::cell::RefCell;
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FormatResult};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use zeroize::{Zeroize, Zeroizing};

/// Why a hosted sign-in, connection or refresh did not happen. Holds no
/// token and no provider text.
#[derive(Clone, Copy, Debug, Eq, PartialEq, uniffi::Error)]
pub enum NativeHostedError {
    /// The address is not an https origin (or http on this machine).
    InvalidAddress,
    /// The gateway does not sign people in with an organization.
    NotHosted,
    /// The gateway or its identity provider did not answer.
    Unreachable,
    /// The gateway or its identity provider described itself wrongly.
    Mismatch,
    /// The identity provider does not accept this app's return address.
    RedirectRefused,
    /// The answer came back for another sign-in.
    StateMismatch,
    /// The identity provider refused the sign-in or its renewal.
    Refused,
    /// No sign-in is kept for this gateway, or the provider ended it.
    SignedOut,
    /// The Keychain could not keep or read the sign-in.
    Store,
    /// The person closed the sign-in sheet without finishing.
    NotFinished,
    /// A sign-out or a newer sign-in replaced this one while it waited.
    Superseded,
    /// The product session could not be opened, or its refresh not written.
    Session,
}
impl From<HostedError> for NativeHostedError {
    fn from(value: HostedError) -> Self {
        match value {
            HostedError::InvalidAddress => Self::InvalidAddress,
            HostedError::NotHosted => Self::NotHosted,
            HostedError::Unreachable => Self::Unreachable,
            HostedError::Mismatch => Self::Mismatch,
            HostedError::RedirectRefused => Self::RedirectRefused,
            HostedError::Refused => Self::Refused,
            HostedError::StateMismatch => Self::StateMismatch,
            HostedError::SignedOut => Self::SignedOut,
            HostedError::Store => Self::Store,
            HostedError::TimedOut => Self::NotFinished,
            HostedError::Superseded => Self::Superseded,
        }
    }
}
impl From<uniffi::UnexpectedUniFFICallbackError> for NativeHostedError {
    fn from(_: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Store
    }
}
impl Display for NativeHostedError {
    fn fmt(&self, output: &mut Formatter<'_>) -> FormatResult {
        write!(output, "{self:?}")
    }
}
impl Error for NativeHostedError {}

/// Where the phone keeps each organization's sign-in: the Keychain, one
/// item per gateway origin, readable only on this device while unlocked.
#[uniffi::export(with_foreign)]
pub trait NativeHostedKeychain: Send + Sync {
    /// The bytes last saved for `origin`, or none.
    ///
    /// # Errors
    /// The Keychain could not be read.
    fn load(&self, origin: String) -> Result<Option<Vec<u8>>, NativeHostedError>;
    /// Replace `origin`'s bytes.
    ///
    /// # Errors
    /// The Keychain could not be written.
    fn save(&self, origin: String, bytes: Vec<u8>) -> Result<(), NativeHostedError>;
}

/// The system's web sign-in sheet, ephemeral, which returns to the app on
/// its own redirect address.
#[uniffi::export(with_foreign)]
pub trait NativeHostedBrowser: Send + Sync {
    /// The address the provider sends the sheet back to.
    ///
    /// # Errors
    /// The sheet could not provide its return address.
    fn redirect_uri(&self) -> Result<String, NativeHostedError>;
    /// Show `url` and block until the provider sends the sheet back; the
    /// address it was sent to, or none when the person closed the sheet.
    ///
    /// # Errors
    /// The sheet could not be opened or failed unexpectedly.
    fn authenticate(&self, url: String) -> Result<Option<String>, NativeHostedError>;
}

/// The Keychain as token slots. The app is one process, so the process's
/// turn for the origin gives each holder its turn, across every gateway
/// built over the same Keychain.
struct KeychainSlots {
    keychain: Arc<dyn NativeHostedKeychain>,
}
impl TokenSlots for KeychainSlots {
    fn turn<'a>(&'a self, origin: &str) -> Result<Box<dyn Turn + 'a>, HostedError> {
        process_turn(origin)
    }
    fn read(&self, origin: &str) -> Result<Option<Zeroizing<Vec<u8>>>, HostedError> {
        self.keychain
            .load(origin.to_owned())
            .map(|bytes| bytes.map(Zeroizing::new))
            .map_err(|_| HostedError::Store)
    }
    fn write(&self, origin: &str, bytes: &[u8]) -> Result<(), HostedError> {
        self.keychain
            .save(origin.to_owned(), bytes.to_vec())
            .map_err(|_| HostedError::Store)
    }
}

/// The sheet as the sign-in's way back. The sign-in shows the provider's
/// address and then waits; the sheet does both at once, so the shown
/// address is opened when the wait begins.
struct Sheet<'a> {
    browser: &'a dyn NativeHostedBrowser,
    redirect_uri: String,
    shown: &'a RefCell<Option<String>>,
    error: &'a RefCell<Option<NativeHostedError>>,
}
impl ReturnAddress for Sheet<'_> {
    fn redirect_uri(&self) -> String {
        self.redirect_uri.clone()
    }
    fn wait(&mut self, _expected_state: &str) -> Result<String, HostedError> {
        let url = self.shown.take().ok_or(HostedError::Mismatch)?;
        match self.browser.authenticate(url) {
            Ok(Some(callback)) => Ok(callback),
            Ok(None) => Err(HostedError::TimedOut),
            Err(error) => {
                self.error.replace(Some(error));
                Err(HostedError::TimedOut)
            }
        }
    }
}

/// One hosted organization gateway the phone signs in to.
#[derive(uniffi::Object)]
pub struct NativeHostedGateway {
    origin: String,
    address: HostedAddress,
    http: ReqwestHttp,
    store: SlotTokenStore,
}
#[uniffi::export]
impl NativeHostedGateway {
    /// The gateway at `typed` (an https origin, a bare host name taken as
    /// https, or a wss address), keeping its sign-in in `keychain`.
    ///
    /// # Errors
    /// The address is not a hosted gateway's, or HTTP could not start.
    #[uniffi::constructor]
    pub fn new(
        typed: String,
        keychain: Arc<dyn NativeHostedKeychain>,
    ) -> Result<Arc<Self>, NativeHostedError> {
        let origin = gateway_origin(&typed)?;
        let address = HostedAddress::parse(&origin).ok_or(NativeHostedError::InvalidAddress)?;
        Ok(Arc::new(Self {
            origin,
            address,
            http: ReqwestHttp::new()?,
            store: SlotTokenStore::new(Arc::new(KeychainSlots { keychain })),
        }))
    }
    /// The origin the sign-in is kept under, `scheme://host[:port]`.
    pub fn origin(&self) -> String {
        self.origin.clone()
    }
    /// Whether a sign-in is kept for this gateway. It may still have ended
    /// at the provider; the next connection finds out.
    ///
    /// # Errors
    /// The Keychain could not be read.
    pub fn signed_in(&self) -> Result<bool, NativeHostedError> {
        Ok(self.store.hold(&self.origin)?.tokens().is_some())
    }
    /// Sign in through `browser`: discover the gateway's provider, show its
    /// address (PKCE S256), exchange the code that comes back, and keep the
    /// tokens. Blocks; call it off the main thread.
    ///
    /// # Errors
    /// Any step refused, or the person closed the sheet.
    pub fn sign_in(&self, browser: Arc<dyn NativeHostedBrowser>) -> Result<(), NativeHostedError> {
        let redirect_uri = browser.redirect_uri()?;
        let mut entropy = [0u8; 72];
        OsEntropy.fill_bytes(&mut entropy);
        let shown = RefCell::new(None);
        let browser_error = RefCell::new(None);
        let mut sheet = Sheet {
            browser: browser.as_ref(),
            redirect_uri,
            shown: &shown,
            error: &browser_error,
        };
        let result = sign_in(
            &self.http,
            &self.store,
            &mut sheet,
            &self.origin,
            &entropy,
            &mut |url| {
                shown.replace(Some(url.to_owned()));
            },
        );
        entropy.zeroize();
        if let Some(error) = browser_error.into_inner() {
            return Err(error);
        }
        result.map(|_| ()).map_err(Into::into)
    }
    /// Forget this gateway's sign-in.
    ///
    /// # Errors
    /// The Keychain could not be written.
    pub fn sign_out(&self) -> Result<(), NativeHostedError> {
        sign_out(&self.store, &self.origin).map_err(Into::into)
    }
    /// Open a product session to this gateway with a current token,
    /// renewed first when it is near its end. Blocks for the renewal only;
    /// the session opens on its own worker.
    ///
    /// # Errors
    /// No sign-in is kept, the provider ended it, or the worker did not start.
    pub fn open_product(
        &self,
        instance: String,
    ) -> Result<Arc<NativeProductSession>, NativeHostedError> {
        let token = Zeroizing::new(self.token()?);
        let session = ProductSession::prepare_hosted(
            self.address.clone(),
            token.as_str().to_owned(),
            instance,
            Arc::new(LocalProductConnector::default()),
            Arc::new(Monotonic::new()),
            Arc::new(ThreadProductWake::default()),
            ProductLimits::default(),
        );
        session.start().map_err(|_| NativeHostedError::Session)?;
        Ok(Arc::new(NativeProductSession {
            value: SessionProduct { value: session },
        }))
    }
    /// How long until the kept sign-in is due a refresh, in milliseconds:
    /// zero once it is due. The app waits this long, then sends
    /// [`Self::session_refresh_params`] on its session.
    ///
    /// # Errors
    /// No sign-in is kept, or the Keychain could not be read.
    pub fn refresh_due_in_ms(&self) -> Result<u64, NativeHostedError> {
        let held = self.store.hold(&self.origin)?;
        let tokens = held.tokens().ok_or(NativeHostedError::SignedOut)?;
        Ok(tokens
            .refresh_due()
            .saturating_sub(now_seconds())
            .saturating_mul(1_000))
    }
    /// The parameters of a `connection.refresh` that moves a session's end to
    /// a current token's, renewed first when it is near its end. The app
    /// sends them on its own product session, so every request still goes
    /// through that session's one submission path. Blocks for the renewal.
    ///
    /// # Errors
    /// No sign-in is kept, or the provider ended it.
    pub fn session_refresh_params(&self) -> Result<String, NativeHostedError> {
        serde_json::to_string(&ConnectionRefreshParams {
            identity_token: self.token()?,
        })
        .map_err(|_| NativeHostedError::Session)
    }
}
impl NativeHostedGateway {
    fn token(&self) -> Result<String, NativeHostedError> {
        current_token(&self.http, &self.store, &self.origin, now_seconds()).map_err(Into::into)
    }
}

fn now_seconds() -> u64 {
    nessa_timer::clock::wall_now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

#[cfg(test)]
#[path = "../tests/hosted/turns.rs"]
mod turns;
