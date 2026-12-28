use super::*;
use nessa_agent_domain::agent_execution::subagents::OwnershipEvidence;
use nessa_agent_engine::agent_execution::subagents::{OwnershipAudit, PortFailure};

pub struct AcceptingAudit;

impl ExecutionAudit for AcceptingAudit {
    fn record(&self, _record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
}

pub struct AcceptingOwnershipAudit;

#[async_trait::async_trait]
impl OwnershipAudit for AcceptingOwnershipAudit {
    async fn record(&self, _: &OwnershipEvidence) -> Result<(), PortFailure> {
        Ok(())
    }
}

type AuditPredicate = Arc<dyn Fn(&ExecutionAuditRecord) -> bool + Send + Sync>;
type AuditObserver = Arc<dyn Fn(&ExecutionAuditRecord) + Send + Sync>;

#[derive(Default)]
pub struct RecordingAudit {
    records: Mutex<Vec<ExecutionAuditRecord>>,
    fail_on: Option<AuditPredicate>,
    on_record: Option<AuditObserver>,
}

impl RecordingAudit {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_fail_on(
        mut self,
        predicate: impl Fn(&ExecutionAuditRecord) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.fail_on = Some(Arc::new(predicate));
        self
    }

    pub fn with_on_record(
        mut self,
        observer: impl Fn(&ExecutionAuditRecord) + Send + Sync + 'static,
    ) -> Self {
        self.on_record = Some(Arc::new(observer));
        self
    }

    pub fn effort_changes(&self) -> Vec<EffortLevelChangeRecord> {
        self.records
            .lock()
            .unwrap()
            .iter()
            .filter_map(|record| match record {
                ExecutionAuditRecord::EffortLevelChanged(change) => Some(change.clone()),
                _ => None,
            })
            .collect()
    }
}

impl ExecutionAudit for RecordingAudit {
    fn record(&self, record: ExecutionAuditRecord) -> AgentFuture<'_, ()> {
        if let Some(observer) = &self.on_record {
            observer(&record);
        }
        let fail = self
            .fail_on
            .as_ref()
            .is_some_and(|predicate| predicate(&record));
        self.records.lock().unwrap().push(record);
        Box::pin(async move {
            if fail {
                Err(AgentError::AuditFailure)
            } else {
                Ok(())
            }
        })
    }
}
