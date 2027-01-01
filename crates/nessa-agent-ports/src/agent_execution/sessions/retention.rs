//! Minimum retention compatible with observations, without inventing answers.
//! The disposable controller owns sparse tools, seen IDs and admission budgets.
//! Request-point intervals derive the retrospective cost proved by cancellations.
mod intervals;
use crate::agent_execution::{
    agents::AgentError,
    executions::{
        ExecutionController, ExecutionEvent, ExecutionUpdate, HistoricalReviewCost,
        RetentionControllerUndo,
    },
};
use intervals::{IntervalUndo, Intervals};
use nessa_agent_domain::agent_execution::{
    executions::ExecutionId, permissions::PermissionId, sessions::ExecutionSessionId,
};
use std::{collections::HashMap, mem::size_of};

#[derive(Clone, Copy)]
struct RequestPoint {
    index: usize,
    cost: HistoricalReviewCost,
}
pub(super) struct Witness {
    controller: ExecutionController,
    intervals: Intervals,
    requests: HashMap<PermissionId, RequestPoint>,
    identity_bytes: usize,
}
pub(super) struct WitnessUndo {
    controller: Option<RetentionControllerUndo>,
    interval: Option<IntervalUndo>,
    inserted: Option<PermissionId>,
}
impl Witness {
    pub(super) fn new(
        context: ExecutionSessionId,
        execution: ExecutionId,
    ) -> Result<Self, AgentError> {
        let mut controller = ExecutionController::new(context);
        controller.begin_execution(execution)?;
        Ok(Self {
            controller,
            intervals: Intervals::default(),
            requests: HashMap::new(),
            identity_bytes: 0,
        })
    }
    pub(super) fn observe(&mut self, event: &ExecutionEvent) -> Result<WitnessUndo, AgentError> {
        let mut undo = WitnessUndo {
            controller: None,
            interval: None,
            inserted: None,
        };
        match event.update() {
            ExecutionUpdate::Tool(update) => {
                self.controller
                    .validate_tool_retention(event.execution_id(), update)?;
                undo.controller = Some(
                    self.controller
                        .retain_historical_tool(event.execution_id(), update.clone())?,
                );
            }
            ExecutionUpdate::SubagentTool { parent_id, update } => {
                undo.controller = Some(self.controller.retain_historical_subagent_tool(
                    event.execution_id(),
                    parent_id,
                    update.clone(),
                )?);
            }
            ExecutionUpdate::PermissionRequested {
                id,
                tool_id,
                observation,
                input,
                options,
                deadline: _,
            } => {
                ExecutionController::validate_tool_payload(observation.payload_bytes())?;
                let update = observation.as_update(tool_id.clone());
                let (cost, controller) = self.controller.retain_historical_review(
                    event.execution_id(),
                    id.clone(),
                    update,
                    input,
                    options,
                )?;
                let (index, interval) = match self.intervals.append(cost.bytes()) {
                    Ok(value) => value,
                    Err(error) => {
                        self.controller.restore_historical_retention(controller);
                        return Err(error);
                    }
                };
                self.identity_bytes = self.identity_bytes.saturating_add(id.as_str().len());
                self.requests
                    .insert(id.clone(), RequestPoint { index, cost });
                undo.controller = Some(controller);
                undo.interval = Some(interval);
                undo.inserted = Some(id.clone());
            }
            ExecutionUpdate::PermissionAnswered { id, .. } => {
                if let Some(point) = self.requests.get(id) {
                    undo.interval = Some(
                        self.intervals
                            .retain_until_now(point.index, point.cost.bytes())?,
                    );
                }
            }
            ExecutionUpdate::PermissionCancelled(record) => {
                if let Some(point) = self.requests.get(record.request().id()) {
                    undo.interval = Some(
                        self.intervals
                            .retain_until_now(point.index, point.cost.bytes())?,
                    );
                }
            }
            _ => {}
        }
        Ok(undo)
    }
    pub(super) fn restore(&mut self, undo: WitnessUndo) {
        if let Some(id) = undo.inserted {
            self.requests.remove(&id);
            self.identity_bytes -= id.as_str().len();
        }
        if let Some(interval) = undo.interval {
            self.intervals.restore(interval);
        }
        if let Some(controller) = undo.controller {
            self.controller.restore_historical_retention(controller);
        }
    }
    pub(super) fn retained_bytes(&self) -> usize {
        self.intervals
            .retained_bytes()
            .saturating_add(
                self.requests
                    .capacity()
                    .saturating_mul(size_of::<(PermissionId, RequestPoint)>() + size_of::<usize>()),
            )
            .saturating_add(self.identity_bytes)
            .saturating_add(self.controller.historical_retained_bytes())
    }
}

#[cfg(test)]
#[path = "../../../tests/application/agent_execution/sessions/retention.rs"]
mod tests;
