//! The organization relay a linked gateway serves through.
use tokio::sync::watch;

/// Where this gateway serves through its organization's relay, and the
/// registration it shows there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgRelayServe {
    /// The organization relay's `host:port`.
    pub relay: String,
    /// The sealed gateway registration the organization signed.
    pub registration: String,
}

/// The organization link's relay and registration, as the link store holds
/// them now; `None` while unlinked.
pub trait OrgRelayCredential: Send + Sync {
    /// A receiver that always holds the current value.
    fn watch(&self) -> watch::Receiver<Option<OrgRelayServe>>;
}
