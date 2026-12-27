use crate::application::{DroppedContexts, McpAppAudit, McpAppAuditRecord};
use std::sync::Arc;
use tokio::sync::{
    mpsc::{UnboundedReceiver, UnboundedSender},
    oneshot,
};

pub struct ContextDropReports(pub UnboundedSender<McpAppAuditRecord>);

impl DroppedContexts for ContextDropReports {
    fn context_dropped(&self, record: McpAppAuditRecord) {
        if let Err(lost) = self.0.send(record) {
            tracing::error!(
                conversation_id = %lost.0.conversation_id,
                call_id = %lost.0.call_id,
                phase = ?lost.0.phase,
                "an MCP App context's drop could not be audited: nothing receives it"
            );
        }
    }
}

pub async fn audit_context_drops(
    drops: UnboundedReceiver<McpAppAuditRecord>,
    audit: Arc<dyn McpAppAudit>,
    stop: oneshot::Receiver<()>,
) {
    crate::application::audit_records(drops, stop, move |record| {
        let audit = Arc::clone(&audit);
        async move {
            record_drop(audit.as_ref(), record).await;
        }
    })
    .await;
}

async fn record_drop(audit: &dyn McpAppAudit, record: McpAppAuditRecord) {
    let (conversation_id, call_id, phase) = (
        record.conversation_id.clone(),
        record.call_id.clone(),
        record.phase.clone(),
    );
    if let Err(error) = audit.record(record).await {
        tracing::error!(
            %conversation_id,
            %call_id,
            ?phase,
            ?error,
            "an MCP App context's drop could not be audited; it is dropped all the same"
        );
    }
}

#[cfg(feature = "own-tests")]
#[cfg(test)]
#[path = "../../tests/conversation/context_drops.rs"]
mod tests;
