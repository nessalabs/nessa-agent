use crate::nessa_cloud::domain::CloudFailure;
use url::Url;
use zeroize::Zeroizing;

/// Where the phone keeps its one Nessa Cloud item: the account key's seed
/// and the signed-in account together, as opaque bytes.
pub trait CloudKeychain: Send + Sync {
    /// The bytes last saved, or none.
    ///
    /// # Errors
    /// [`CloudFailure::Store`] when the keychain cannot be read.
    fn load(&self) -> Result<Option<Zeroizing<Vec<u8>>>, CloudFailure>;
    /// Replace the bytes.
    ///
    /// # Errors
    /// [`CloudFailure::Store`] when the keychain cannot be written.
    fn save(&self, bytes: &[u8]) -> Result<(), CloudFailure>;
    /// Remove the item; an absent item is already removed.
    ///
    /// # Errors
    /// [`CloudFailure::Store`] when the keychain cannot be written.
    fn remove(&self) -> Result<(), CloudFailure>;
}

/// The directory methods the phone sends.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectoryMethod {
    /// List records.
    Get,
    /// Register or update the phone's own record.
    Put,
    /// Remove the phone's own record.
    Delete,
}

impl DirectoryMethod {
    /// The HTTP method name, as the request signature covers it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Put => "PUT",
            Self::Delete => "DELETE",
        }
    }
}

/// One signed request to the device directory. It carries the phone token,
/// so it is never printed.
pub struct DirectoryRequest {
    /// The method.
    pub method: DirectoryMethod,
    /// The full address, path and query exactly as signed.
    pub url: Url,
    /// Header names and values, the signature among them.
    pub headers: Vec<(&'static str, String)>,
    /// The body exactly as signed; empty for GET and DELETE.
    pub body: Vec<u8>,
}

/// What the directory answered: its status and body bytes.
pub struct DirectoryAnswer {
    /// HTTP status.
    pub status: u16,
    /// The body, bounded by the transport.
    pub body: Vec<u8>,
}

/// HTTP to the device directory. Redirects are not followed.
pub trait DirectoryHttp: Send + Sync {
    /// Send `request` and return what came back, whatever its status.
    ///
    /// # Errors
    /// [`CloudFailure::Unreachable`] when nothing came back.
    fn send(&self, request: &DirectoryRequest) -> Result<DirectoryAnswer, CloudFailure>;
}

/// The system's web sign-in sheet, which returns to the app on its own
/// redirect address.
pub trait CloudBrowser {
    /// The address nessa-cloud sends the sheet back to.
    fn redirect_uri(&self) -> String;
    /// Show `url` and block until the sheet comes back; the address it came
    /// back to, or none when the person closed it.
    fn authenticate(&self, url: &str) -> Option<String>;
}

/// Random bytes for keys, sign-in states and request nonces.
pub trait CloudEntropy: Send + Sync {
    /// Fill `bytes`.
    ///
    /// # Errors
    /// [`CloudFailure::Unavailable`] when no randomness is available.
    fn fill(&self, bytes: &mut [u8]) -> Result<(), CloudFailure>;
}
