use crate::doc_keys::application::{DocKeyFailure, DocKeyStore};
use nessa_agent_credentials::CredentialNamespace;
use security_framework::{
    base::Error,
    passwords::{delete_generic_password, get_generic_password, set_generic_password},
};
use zeroize::Zeroizing;

const SERVICE: &str = "so.nessa.live-docs";
const ITEM_NOT_FOUND: i32 = -25300;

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

fn unavailable(error: Error) -> DocKeyFailure {
    tracing::warn!(
        code = error.code(),
        "the keychain refused a live document key"
    );
    DocKeyFailure::Unavailable
}

impl DocKeyStore for KeychainDocKeys {
    fn read(&self, item: &str) -> Result<Option<Zeroizing<Vec<u8>>>, DocKeyFailure> {
        match get_generic_password(SERVICE, &self.account(item)?) {
            Ok(key) => Ok(Some(Zeroizing::new(key))),
            Err(error) if error.code() == ITEM_NOT_FOUND => Ok(None),
            Err(error) => Err(unavailable(error)),
        }
    }
    fn keep(&self, item: &str, key: &[u8]) -> Result<bool, DocKeyFailure> {
        set_generic_password(SERVICE, &self.account(item)?, key).map_err(unavailable)?;
        Ok(true)
    }
    fn forget(&self, item: &str) -> Result<(), DocKeyFailure> {
        match delete_generic_password(SERVICE, &self.account(item)?) {
            Ok(()) => Ok(()),
            Err(error) if error.code() == ITEM_NOT_FOUND => Ok(()),
            Err(error) => Err(unavailable(error)),
        }
    }
}
