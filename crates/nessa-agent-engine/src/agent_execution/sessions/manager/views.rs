use super::SessionManager;
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId,
    sessions::{next_view, ViewIntent, ViewRecord, ViewStep},
};
use nessa_agent_ports::agent_execution::sessions::SessionChange;

impl SessionManager {
    /// Carry out what `turn`'s agent asked of a view: show one, change it or
    /// end it, under the lock every other fact of the conversation is
    /// recorded under. The host decides what a valid body is and passes only
    /// bodies it accepted. Answers the view as it now is; the same intent
    /// asked again answers what it left.
    ///
    /// A retained view is written at once, and a write that fails leaves it
    /// retained for the next save: [`ViewRecordError::Storage`](super::super::ViewRecordError::Storage).
    ///
    /// # Errors
    /// Any [`ViewRecordError`](super::super::ViewRecordError).
    pub async fn record_view(
        &self,
        turn: ExecutionId,
        intent: ViewIntent,
    ) -> Result<ViewRecord, super::super::ViewRecordError> {
        let mut evidence = self.evidence.lock().await;
        let snapshot = evidence
            .observed()
            .ok_or(super::super::ViewRecordError::NotLoaded)?;
        let step = next_view(
            &snapshot.views,
            |turn| evidence.invocation(turn).is_some(),
            turn,
            intent,
        )
        .map_err(super::super::ViewRecordError::Refused)?;
        let record = match step {
            ViewStep::New(record) => {
                evidence
                    .record(vec![SessionChange::View(record.clone())])
                    .map_err(super::super::ViewRecordError::Storage)?;
                record
            }
            ViewStep::Already(record) => record,
        };
        self.save_observed(&mut evidence)
            .await
            .map_err(super::super::ViewRecordError::Storage)?;
        Ok(record)
    }
}
