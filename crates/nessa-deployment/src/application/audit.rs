use async_trait::async_trait;
use std::io;

pub const DEPLOYMENT_RECREATED: &str = "deployment.recreated";
pub const DEPLOYMENT_RESTORED: &str = "deployment.restored";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuditEvent {
    pub kind: &'static str,
    pub fields: Vec<(&'static str, String)>,
}

impl AuditEvent {
    pub fn new(kind: &'static str) -> Self {
        Self {
            kind,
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
