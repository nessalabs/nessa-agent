use nessa_sandbox::{
    application::{
        EgressConnectionEvent, EgressDecisionEvent, SandboxAudit, SandboxAuditError,
        SandboxAuditEvent, UploadEndedEvent,
    },
    infrastructure::MemorySandboxAudit,
};

#[derive(Clone)]
pub(super) struct LocalSandboxAudit(MemorySandboxAudit);

impl LocalSandboxAudit {
    pub(super) fn new() -> Self {
        Self(MemorySandboxAudit::new())
    }
}

impl SandboxAudit for LocalSandboxAudit {
    fn record(&self, event: SandboxAuditEvent) -> Result<(), SandboxAuditError> {
        self.0.record(event)
    }

    fn egress(&self, event: EgressDecisionEvent) -> Result<(), SandboxAuditError> {
        self.0.egress(event)
    }

    fn upload_ended(&self, event: UploadEndedEvent) -> Result<(), SandboxAuditError> {
        self.0.upload_ended(event)
    }

    fn connection(&self, event: EgressConnectionEvent) -> Result<(), SandboxAuditError> {
        let report = event.report.clone();
        let conversation = event.conversation.clone();
        self.0.connection(event)?;
        tracing::info!(
            %conversation,
            run = %report.run,
            host = %report.host,
            port = report.port,
            allowed = report.allowed,
            bytes_up = report.bytes_up,
            bytes_down = report.bytes_down,
            "sandbox egress connection"
        );
        Ok(())
    }
}
