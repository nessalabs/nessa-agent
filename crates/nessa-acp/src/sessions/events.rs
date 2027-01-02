use super::binding::{Completion, FailureDelivery, GenerationObservations};
use crate::executions::event_queue::EventReceiver;
use nessa_agent_ports::agent_execution::{
    agents::AgentError,
    executions::ExecutionEvent,
    providers::{
        ExecutionEventStream, ObservationFailure, ObservationFailureCause,
        ProviderObservationFuture,
    },
};
use std::sync::{Arc, Mutex as ControlMutex};
use tokio::sync::{mpsc, watch};

pub(super) struct EventStream {
    pub(super) receiver: EventReceiver,
    pub(super) completion: watch::Receiver<Option<Completion>>,
    pub(super) exhausted: bool,
    pub(super) observations: Arc<ControlMutex<GenerationObservations>>,
}
impl EventStream {
    async fn next(&mut self) -> Result<Option<ExecutionEvent>, ObservationFailure> {
        if self.exhausted {
            return Ok(None);
        }
        if let Some(event) = self.receiver.recv().await {
            return Ok(Some(event));
        }
        self.exhausted = true;
        match self.completion.borrow().as_ref() {
            Some(Completion {
                failure: Some(error),
                failure_cause,
                ..
            }) => {
                let mut observations = self
                    .observations
                    .lock()
                    .expect("generation observation lock");
                if observations.delivery == FailureDelivery::Retired {
                    Ok(None)
                } else {
                    observations.delivery = FailureDelivery::Reported;
                    Err(ObservationFailure::new(error.clone(), *failure_cause))
                }
            }
            Some(_) => Ok(None),
            None => Err(ObservationFailure::new(
                AgentError::CleanupUncertain,
                ObservationFailureCause::ExecutionFailed,
            )),
        }
    }
}
/// One public reader drains each process generation in order. A previously
/// exhausted reader becomes usable again after execute restores the session.
pub(super) struct Events {
    pub(super) current: Option<EventStream>,
    pub(super) queued: mpsc::Receiver<EventStream>,
}
impl ExecutionEventStream for Events {
    fn next(&mut self) -> ProviderObservationFuture<'_> {
        Box::pin(async move {
            loop {
                if let Some(current) = &mut self.current {
                    if let Some(event) = current.next().await? {
                        return Ok(Some(event));
                    }
                }
                match self.queued.try_recv() {
                    Ok(next) => self.current = Some(next),
                    Err(_) => return Ok(None),
                }
            }
        })
    }
}
