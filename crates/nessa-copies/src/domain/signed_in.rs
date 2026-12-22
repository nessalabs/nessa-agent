use std::fmt;
use url::Url;
use zeroize::Zeroizing;

#[derive(Clone)]
pub struct SignedIn {
    pub account: String,
    pub gateway: String,
    pub base: Url,
    pub token: Zeroizing<String>,
}

impl fmt::Debug for SignedIn {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("SignedIn")
            .field("account", &self.account)
            .field("gateway", &self.gateway)
            .finish_non_exhaustive()
    }
}
