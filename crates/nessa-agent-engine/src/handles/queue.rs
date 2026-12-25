//! The messages that wait for their turn.

use super::{
    errors::{self, QueueError},
    Agent,
};
use crate::agent_execution::agents::{QueueRemoval, QueueReorder};
use nessa_agent_domain::agent_execution::executions::ExecutionId;

/// The messages that wait, in the order they will run. From
/// [`Agent::queue`](super::Agent::queue).
///
/// A turn that runs is not in it. A change goes on when its caller stops waiting.
#[derive(Clone, Debug)]
pub struct Queue {
    handle: Agent,
}

impl Queue {
    pub(super) fn new(handle: Agent) -> Self {
        Self { handle }
    }

    /// The ids of the turns that wait, the next one first. Any of them can start
    /// right after.
    pub async fn list(&self) -> Vec<String> {
        let waiting = self.handle.engine().queued_messages().await;
        let messages = waiting.iter().map(|(message, _)| message.as_str());
        messages.map(str::to_owned).collect()
    }

    /// Put the turns that wait in this order. `order` names each of them once. `false`
    /// when they were in it already.
    ///
    /// # Errors
    /// [`QueueError::Changed`] when a turn started, came or went since
    /// [`Queue::list`]: list them again.
    pub async fn reorder<I>(&self, order: I) -> Result<bool, QueueError>
    where
        I: IntoIterator,
        I::Item: Into<String>,
    {
        let order = order.into_iter().map(|id| turn_id(id.into()));
        let order = order.collect::<Result<Vec<_>, _>>()?;
        let engine = self.handle.engine();
        let waiting = engine.queued_messages().await;
        let order = order.into_iter().map(|id| run(&waiting, id)).collect();
        match engine.reorder_queued(order, self.handle.acts()).await {
            Ok(QueueReorder::Applied) => Ok(true),
            Ok(QueueReorder::Unchanged) => Ok(false),
            Ok(QueueReorder::QueueChanged) => Err(QueueError::Changed),
            Ok(QueueReorder::PriorityConflict) => Err(QueueError::SteeredFirst),
            Err(error) => Err(errors::queue_failure(&error)),
        }
    }

    /// Take a turn out before it runs. It ends as cancelled, and the agent never
    /// gets it. [`Turn::stop`](super::Turn::stop) also stops one that runs.
    ///
    /// # Errors
    /// [`QueueError::NotWaiting`] when it runs or has ended.
    pub async fn remove(&self, turn: &str) -> Result<(), QueueError> {
        let id = turn_id(turn.to_owned())?;
        let engine = self.handle.engine();
        let id = run(&engine.queued_messages().await, id);
        match engine.remove_queued(id, self.handle.acts()).await {
            Ok(QueueRemoval::Removed) => Ok(()),
            Ok(QueueRemoval::NotPending) => Err(QueueError::NotWaiting),
            Err(error) => Err(errors::queue_failure(&error)),
        }
    }
}

/// The run that waits for the message `id`, or `id`, which then names nothing that waits.
fn run(waiting: &[(ExecutionId, ExecutionId)], id: ExecutionId) -> ExecutionId {
    let found = waiting.iter().find(|(message, _)| *message == id);
    found.map_or(id, |(_, run)| run.clone())
}

fn turn_id(id: String) -> Result<ExecutionId, QueueError> {
    ExecutionId::new(id).map_err(|error| QueueError::Invalid(error.to_string()))
}
