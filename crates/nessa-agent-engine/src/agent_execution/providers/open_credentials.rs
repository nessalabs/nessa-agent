//! Credentials a host can change while a provider is configured, read once at
//! each provider open.
#![deny(missing_docs)]

use std::{collections::BTreeMap, ffi::OsString, sync::Arc};

/// Where an ACP binding reads credentials that can change while it is
/// configured: a host's current ones, read once at each provider open and
/// added to that open's [`AcpConfig::credential_environment`].
pub trait OpenCredentialSource: Send + Sync {
    /// The variables a provider open is given now. Called on the open's task,
    /// so it must not block; it may be called from several opens at once.
    fn variables(&self) -> BTreeMap<OsString, OsString>;
}

/// The credentials an [`AcpConfig`] reads at each provider open: none, or a
/// host's [`OpenCredentialSource`]. An open keeps what it read for its
/// provider session's life, through every restart of its process, so a
/// harness already running keeps the credentials it was given while a later
/// open is given the source's then.
#[derive(Clone, Default)]
pub struct OpenCredentials {
    source: Option<Arc<dyn OpenCredentialSource>>,
}
impl OpenCredentials {
    /// Nothing beyond [`AcpConfig::credential_environment`].
    pub fn none() -> Self {
        Self::default()
    }
    /// What `source` says at each open.
    pub fn read_from(source: Arc<dyn OpenCredentialSource>) -> Self {
        Self {
            source: Some(source),
        }
    }
    /// The variables as they are now; empty without a source.
    #[doc(hidden)]
    pub fn current(&self) -> BTreeMap<OsString, OsString> {
        self.source
            .as_ref()
            .map(|source| source.variables())
            .unwrap_or_default()
    }
}
impl std::fmt::Debug for OpenCredentials {
    /// Names whether there is a source, never a value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenCredentials")
            .field("source", &self.source.is_some())
            .finish()
    }
}
