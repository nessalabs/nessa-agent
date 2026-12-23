use crate::nessa_cloud::domain::CloudFailure;
use url::Url;
use zeroize::Zeroizing;

/// Where the phone keeps its one Nessa Cloud item: its id, its keys and its
/// sign-in together, as opaque bytes.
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
}

/// The system's web sign-in sheet, which returns to the app on its own
/// address.
pub trait CloudBrowser: Send + Sync {
    /// The address the website sends the sheet back to.
    fn return_to(&self) -> Url;
    /// Show `page` and block until the sheet comes back; the address it came
    /// back to, or none when the person closed it.
    fn open(&self, page: &Url) -> Option<Zeroizing<String>>;
}
