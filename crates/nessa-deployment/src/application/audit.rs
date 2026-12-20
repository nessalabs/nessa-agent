use async_trait::async_trait;
pub use nessa_deployment_core::Initiator;
use std::io;

pub const DEPLOYMENT_RECREATED: &str = "deployment.recreated";
pub const DEPLOYMENT_RESTORED: &str = "deployment.restored";
pub const DEPLOYMENT_SANDBOXES_DESTROYED: &str = "deployment.sandboxes_destroyed";
pub const DEPLOYMENT_SANDBOX_CA_IMPORTED: &str = "deployment.sandbox_ca_imported";
pub const DEPLOYMENT_BOAT_KEY_SET: &str = "deployment.boat_key_set";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuditEvent {
    pub kind: &'static str,
    pub initiator: Initiator,
    pub fields: Vec<(&'static str, String)>,
}

impl AuditEvent {
    pub fn new(kind: &'static str, initiator: Initiator) -> Self {
        Self {
            kind,
            initiator,
            fields: Vec::new(),
        }
    }

    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.fields.push((name, value.into()));
        self
    }
}

#[async_trait]
pub trait AuditSink: Send + Sync {
    async fn record(&self, event: &AuditEvent) -> io::Result<()>;
}
