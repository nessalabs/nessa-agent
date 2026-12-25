use std::sync::Arc;

use nessa_contract_work::{
    methods::{WorkflowRunsGetError, WorkflowRunsListError, WorkflowsListError},
    shapes::{WorkflowRun, WorkflowRunsListResult, WorkflowsListResult},
};
use nessa_gateway_frame::Refused;
use nessa_product_values::ErrorCode;
use nessa_workflows::{
    application::{RunProblem, Workflows},
    domain::Owner,
};
use serde::Serialize;
use serde_json::Value;
use tokio::sync::watch;

use super::{run_id, told, unavailable, workflow_id};

pub(super) async fn list(
    workflows: &Workflows,
    owner: &Owner,
) -> Result<WorkflowsListResult, Refused<WorkflowsListError>> {
    let kept = workflows.list(owner).await;
    let kept = kept.map_err(|problem| unavailable(&problem))?;
    let (items, complete) = told::fitting(kept.into_iter().map(told::summary));
    Ok(WorkflowsListResult { items, complete })
}

pub(super) async fn runs(
    workflows: &Workflows,
    owner: &Owner,
    of: String,
) -> Result<WorkflowRunsListResult, Refused<WorkflowRunsListError>> {
    let runs = workflows.runs(owner, &workflow_id(of)?).await;
    let runs = runs.map_err(|problem| match problem {
        RunProblem::NotFound => Refused::Because(WorkflowRunsListError::WorkflowNotFound),
        other => unavailable(&other),
    })?;
    Ok(WorkflowRunsListResult {
        items: runs.newest.into_iter().map(told::run_summary).collect(),
        complete: runs.complete,
    })
}

pub(super) async fn run(
    workflows: &Workflows,
    owner: &Owner,
    id: String,
) -> Result<WorkflowRun, Refused<WorkflowRunsGetError>> {
    let look = workflows.look(owner, &run_id(id)?).await;
    look.map(told::run).map_err(|problem| match problem {
        RunProblem::NotFound => Refused::Because(WorkflowRunsGetError::WorkflowRunNotFound),
        other => unavailable(&other),
    })
}

pub struct ShownWorkflows(pub Arc<Workflows>);

impl ShownWorkflows {
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.0.changes()
    }

    pub async fn list(&self, owner: &Owner) -> Result<Value, &'static str> {
        answer(list(&self.0, owner).await)
    }

    pub async fn runs(&self, owner: &Owner, of: &str) -> Result<Value, &'static str> {
        answer(runs(&self.0, owner, of.to_owned()).await)
    }

    pub async fn run(&self, owner: &Owner, id: &str) -> Result<Value, &'static str> {
        answer(run(&self.0, owner, id.to_owned()).await)
    }
}

fn answer<T: Serialize, E: ErrorCode>(read: Result<T, Refused<E>>) -> Result<Value, &'static str> {
    match read {
        Ok(told) => Ok(serde_json::to_value(told).expect("a generated shape serializes")),
        Err(Refused::Because(why) | Refused::Unknown(why)) => Err(why.code()),
        Err(Refused::Shared(why) | Refused::UnknownShared(why)) => Err(why.code()),
    }
}
