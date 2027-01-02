use std::{path::PathBuf, sync::Arc};

use async_trait::async_trait;
use nessa_auth_ports::application::ports::Clock;
use nessa_local_storage::PrivateAuditDir;
use nessa_publish::{
    application::{AuditRecord, AuditUnavailable, PagesAudit},
    infrastructure::{audit_fact, build_audit_entry},
};
use nessa_telemetry::Run;

#[derive(Clone)]
pub struct DurablePagesAudit {
    audit: PrivateAuditDir,
    clock: Arc<dyn Clock>,
}

impl DurablePagesAudit {
    pub fn new(directory: PathBuf, clock: Arc<dyn Clock>) -> Self {
        Self {
            audit: PrivateAuditDir::new(directory),
            clock,
        }
    }

    fn write(&self, record: &AuditRecord) -> std::io::Result<()> {
        let (id, body) = build_audit_entry(record, self.clock.unix_milliseconds());
        self.audit.publish_json(&id, &body)?;
        Ok(())
    }
}

#[async_trait]
impl PagesAudit for DurablePagesAudit {
    async fn record(&self, record: &AuditRecord) -> Result<(), AuditUnavailable> {
        let (audit, written) = (self.clone(), record.clone());
        nessa_telemetry::blocking(move || audit.write(&written))
            .await
            .map_err(|_| AuditUnavailable)?
            .map_err(|error| {
                tracing::error!(%error, "a record of a page change could not be written");
                AuditUnavailable
            })?;
        Run::here().raise(audit_fact(record));
        Ok(())
    }
}
