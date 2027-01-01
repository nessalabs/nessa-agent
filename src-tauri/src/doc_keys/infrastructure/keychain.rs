use crate::doc_keys::application::{DocKeyFailure, DocKeyStore};
use nessa_agent_credentials::CredentialNamespace;
use nessa_keychain::quiet::{self, Refusal};
use zeroize::Zeroizing;

const SERVICE: &str = "so.nessa.live-docs";

pub struct KeychainDocKeys {
    namespace: CredentialNamespace,
}

impl KeychainDocKeys {
    pub fn new(namespace: CredentialNamespace) -> Self {
        Self { namespace }
    }
    fn account(&self, item: &str) -> Result<String, DocKeyFailure> {
        self.namespace
            .account(item)
            .map_err(|_| DocKeyFailure::Invalid)
    }
}

fn unavailable(refusal: Refusal) -> DocKeyFailure {
    tracing::warn!(?refusal, "the keychain refused a live document key");
    DocKeyFailure::Unavailable
}

impl DocKeyStore for KeychainDocKeys {
    fn read(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, DocKeyFailure> {
        quiet::read(SERVICE, &self.account(item)?).map_err(unavailable)
    }
    fn keep(&self, item: &str, key: &[u8]) -> Result<bool, DocKeyFailure> {
        quiet::keep(SERVICE, &self.account(item)?, key).map_err(unavailable)?;
        Ok(true)
    }
    fn forget(&self, item: &str) -> Result<(), DocKeyFailure> {
        quiet::forget(SERVICE, &self.account(item)?).map_err(unavailable)
    }
}
