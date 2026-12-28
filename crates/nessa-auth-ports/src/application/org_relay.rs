use tokio::sync::watch;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrgRelayServe {
    pub relay: String,
    pub registration: String,
}

pub trait OrgRelayCredential: Send + Sync {
    fn watch(&self) -> watch::Receiver<Option<OrgRelayServe>>;
}
