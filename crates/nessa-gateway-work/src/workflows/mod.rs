mod agents;
mod form;
mod told;
mod tools;

use std::{collections::BTreeMap, sync::Arc, time::UNIX_EPOCH};

use async_trait::async_trait;
use nessa_contract_work::methods::{
    WorkflowRunsAnswer, WorkflowRunsAnswerError, WorkflowRunsGet, WorkflowRunsGetError,
    WorkflowRunsGetStep, WorkflowRunsGetStepError, WorkflowRunsList, WorkflowRunsListError,
    WorkflowRunsRetry, WorkflowRunsRetryError, WorkflowRunsStart, WorkflowRunsStartError,
    WorkflowRunsStop, WorkflowRunsStopError, WorkflowsDelete, WorkflowsDeleteError, WorkflowsGet,
    WorkflowsGetError, WorkflowsList, WorkflowsListError, WorkflowsRunScript,
    WorkflowsRunScriptError, WorkflowsSave, WorkflowsSaveError,
};
use nessa_contract_work::shapes::{
    WorkflowRun, WorkflowRunChangeParams, WorkflowRunParams, WorkflowRunSummary,
    WorkflowRunsAnswerParams, WorkflowRunsGetStepParams, WorkflowRunsGetStepResult,
    WorkflowRunsListParams, WorkflowRunsListResult, WorkflowRunsStartParams, WorkflowsDeleteParams,
    WorkflowsGetParams, WorkflowsGetResult, WorkflowsListResult, WorkflowsRunScriptParams,
    WorkflowsRunScriptResult, WorkflowsSaveParams, WorkflowsSaveResult,
};
use nessa_gateway_frame::{AdmittedAs, Caller, Handle, Refused, Routes};
use nessa_product_values::shapes::EmptyResult;
use nessa_product_values::{NoParams, SharedRefusal};
use nessa_timer::clock;
use nessa_workflows::{
    application::{
        AnswerProblem, Asker, ChangeProblem, Given, NewRun, RunLook, RunProblem, ScriptWork,
        StepStanding, Workflows,
    },
    domain::{gaps::gaps, workflow::StepId, By, Owner, RunId, WorkflowId},
};
use serde_json::Value;

pub use agents::ServiceAgents;
pub use tools::WorkflowTools;

pub struct WorkflowsArea {
    pub workflows: Option<Arc<Workflows>>,
}

impl WorkflowsArea {
    pub fn routes(self) -> Routes {
        let area = Arc::new(self);
        Routes::new()
            .on::<WorkflowsList, _>(&area)
            .on::<WorkflowsGet, _>(&area)
            .on::<WorkflowsSave, _>(&area)
            .on::<WorkflowsDelete, _>(&area)
            .on::<WorkflowsRunScript, _>(&area)
            .on::<WorkflowRunsList, _>(&area)
            .on::<WorkflowRunsGet, _>(&area)
            .on::<WorkflowRunsGetStep, _>(&area)
            .on::<WorkflowRunsStart, _>(&area)
            .on::<WorkflowRunsAnswer, _>(&area)
            .on::<WorkflowRunsStop, _>(&area)
            .on::<WorkflowRunsRetry, _>(&area)
    }

    fn open(&self, caller: &Caller) -> Result<(&Arc<Workflows>, Owner), SharedRefusal> {
        let person = match caller.admitted_as() {
            AdmittedAs::Owner => caller.principal(),
            AdmittedAs::App { person, .. } => person,
            AdmittedAs::Grant { .. } | AdmittedAs::Share { .. } | AdmittedAs::Visitor { .. } => {
                return Err(SharedRefusal::NotAllowed)
            }
        };
        let owner = Owner {
            organization: caller.organization().as_str().into(),
            person: person.as_str().into(),
        };
        let workflows = self.workflows.as_ref().ok_or(SharedRefusal::NotSupported)?;
        Ok((workflows, owner))
    }

    fn change(
        &self,
        caller: &Caller,
        request: String,
    ) -> Result<(&Arc<Workflows>, Asker), SharedRefusal> {
        let (workflows, owner) = self.open(caller)?;
        let who = caller.principal().as_str().into();
        let by = By { who, request };
        Ok((workflows, Asker { owner, by }))
    }
}

fn tried_on(code: String, start: Value, steps: BTreeMap<String, Value>) -> ScriptWork {
    let now = clock::wall_now().duration_since(UNIX_EPOCH);
    let now = now.unwrap_or_default().as_millis();
    let now = u64::try_from(now).unwrap_or(u64::MAX);
    let given = Given { start, steps, now };
    ScriptWork { code, given }
}

fn malformed<E>() -> Refused<E> {
    Refused::Shared(SharedRefusal::InvalidRequest)
}

fn moved<E>(revision: Option<u64>) -> Refused<E> {
    let revision = Some(revision.unwrap_or(0));
    Refused::Shared(SharedRefusal::RevisionMoved { revision })
}

fn unavailable<E>(problem: &impl std::fmt::Debug) -> Refused<E> {
    tracing::warn!(?problem, "a workflow call was not answered");
    Refused::Shared(SharedRefusal::Unavailable)
}

fn workflow_id<E>(id: String) -> Result<WorkflowId, Refused<E>> {
    WorkflowId::new(id).ok_or_else(malformed)
}

fn run_id<E>(id: String) -> Result<RunId, Refused<E>> {
    RunId::new(id).ok_or_else(malformed)
}

#[async_trait]
impl Handle<WorkflowsList> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<WorkflowsListResult, Refused<WorkflowsListError>> {
        let (workflows, owner) = self.open(caller).map_err(Refused::Shared)?;
        let kept = workflows.list(&owner).await;
        let kept = kept.map_err(|problem| unavailable(&problem))?;
        let (items, complete) = told::fitting(kept.into_iter().map(told::summary));
        Ok(WorkflowsListResult { items, complete })
    }
}

#[async_trait]
impl Handle<WorkflowsGet> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkflowsGetParams,
    ) -> Result<WorkflowsGetResult, Refused<WorkflowsGetError>> {
        let (workflows, owner) = self.open(caller).map_err(Refused::Shared)?;
        let id = workflow_id(params.workflow_id)?;
        let (revision, workflow) = match params.run_id {
            None => {
                let kept = workflows.workflow(&owner, &id).await;
                let kept = kept.map_err(|problem| match problem {
                    ChangeProblem::NotFound => {
                        Refused::Because(WorkflowsGetError::WorkflowNotFound)
                    }
                    other => unavailable(&other),
                })?;
                (kept.revision, kept.workflow)
            }
            Some(run) => {
                let missing = || Refused::Because(WorkflowsGetError::WorkflowRunNotFound);
                let kept = workflows.look(&owner, &run_id(run)?).await;
                let RunLook { run, .. } = kept.map_err(|problem| match problem {
                    RunProblem::NotFound => missing(),
                    other => unavailable(&other),
                })?;
                if run.of != id {
                    return Err(missing());
                }
                (run.revision, run.workflow)
            }
        };
        Ok(WorkflowsGetResult {
            workflow_id: id.as_str().into(),
            revision,
            gaps: told::gaps(&gaps(&workflow)),
            form: form::shown(&workflow),
        })
    }
}

#[async_trait]
impl Handle<WorkflowsSave> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkflowsSaveParams,
    ) -> Result<WorkflowsSaveResult, Refused<WorkflowsSaveError>> {
        let asked = self.change(caller, params.request_id);
        let (workflows, asker) = asked.map_err(Refused::Shared)?;
        let id = workflow_id(params.workflow_id)?;
        let workflow = form::read(params.form)
            .map_err(|why| Refused::Because(WorkflowsSaveError::WorkflowInvalid(why)))?;
        let over = (params.if_revision != 0).then_some(params.if_revision);
        let saved = workflows.save(&asker, &id, &workflow, over).await;
        let revision = saved.map_err(|problem| match problem {
            ChangeProblem::RevisionMoved { now } => moved(now),
            ChangeProblem::TooManyWorkflows => {
                Refused::Because(WorkflowsSaveError::WorkflowLimitReached)
            }
            other => unavailable(&other),
        })?;
        Ok(WorkflowsSaveResult {
            revision,
            gaps: told::gaps(&gaps(&workflow)),
        })
    }
}

#[async_trait]
impl Handle<WorkflowsDelete> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkflowsDeleteParams,
    ) -> Result<EmptyResult, Refused<WorkflowsDeleteError>> {
        let asked = self.change(caller, params.request_id);
        let (workflows, asker) = asked.map_err(Refused::Shared)?;
        let id = workflow_id(params.workflow_id)?;
        let deleted = workflows.delete(&asker, &id).await;
        deleted.map_err(|problem| match problem {
            ChangeProblem::NotFound => Refused::Because(WorkflowsDeleteError::WorkflowNotFound),
            ChangeProblem::RunsGoing => Refused::Because(WorkflowsDeleteError::WorkflowRunning),
            other => unavailable(&other),
        })?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<WorkflowsRunScript> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkflowsRunScriptParams,
    ) -> Result<WorkflowsRunScriptResult, Refused<WorkflowsRunScriptError>> {
        let (workflows, _) = self.open(caller).map_err(Refused::Shared)?;
        let start = params.start_json.as_deref().map(serde_json::from_str);
        let start = start.transpose().map_err(|_| malformed())?;
        let steps = params.steps_json.as_deref().map(serde_json::from_str);
        let steps = steps.transpose().map_err(|_| malformed())?;
        let work = tried_on(
            params.code,
            start.unwrap_or_default(),
            steps.unwrap_or_default(),
        );
        let decides = params.decides.unwrap_or_default();
        Ok(told::script(workflows.run_script(work, decides).await))
    }
}

#[async_trait]
impl Handle<WorkflowRunsList> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkflowRunsListParams,
    ) -> Result<WorkflowRunsListResult, Refused<WorkflowRunsListError>> {
        let (workflows, owner) = self.open(caller).map_err(Refused::Shared)?;
        let of = workflow_id(params.workflow_id)?;
        let runs = workflows.runs(&owner, &of).await;
        let runs = runs.map_err(|problem| match problem {
            RunProblem::NotFound => Refused::Because(WorkflowRunsListError::WorkflowNotFound),
            other => unavailable(&other),
        })?;
        Ok(WorkflowRunsListResult {
            items: runs.newest.into_iter().map(told::run_summary).collect(),
            complete: runs.complete,
        })
    }
}

#[async_trait]
impl Handle<WorkflowRunsGet> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkflowRunParams,
    ) -> Result<WorkflowRun, Refused<WorkflowRunsGetError>> {
        let (workflows, owner) = self.open(caller).map_err(Refused::Shared)?;
        let look = workflows.look(&owner, &run_id(params.run_id)?).await;
        look.map(told::run).map_err(|problem| match problem {
            RunProblem::NotFound => Refused::Because(WorkflowRunsGetError::WorkflowRunNotFound),
            other => unavailable(&other),
        })
    }
}

#[async_trait]
impl Handle<WorkflowRunsGetStep> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkflowRunsGetStepParams,
    ) -> Result<WorkflowRunsGetStepResult, Refused<WorkflowRunsGetStepError>> {
        let (workflows, owner) = self.open(caller).map_err(Refused::Shared)?;
        let look = workflows.look(&owner, &run_id(params.run_id)?).await;
        let look = look.map_err(|problem| match problem {
            RunProblem::NotFound => Refused::Because(WorkflowRunsGetStepError::WorkflowRunNotFound),
            other => unavailable(&other),
        })?;
        let step = StepId::new(params.step_id).ok_or_else(malformed)?;
        let found = look.steps.into_iter().find(|look| look.step == step);
        let json = match found.ok_or_else(malformed)?.standing {
            StepStanding::Ran { gave, .. } => Some(gave.to_string()),
            _ => None,
        };
        Ok(WorkflowRunsGetStepResult { json })
    }
}

#[async_trait]
impl Handle<WorkflowRunsStart> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkflowRunsStartParams,
    ) -> Result<WorkflowRunSummary, Refused<WorkflowRunsStartError>> {
        let asked = self.change(caller, params.request_id);
        let (workflows, asker) = asked.map_err(Refused::Shared)?;
        let input = params.input_json.map(|sent| serde_json::from_str(&sent));
        let new = NewRun {
            id: run_id(params.run_id)?,
            owner: asker.owner,
            workflow: workflow_id(params.workflow_id)?,
            revision: params.if_revision,
            input: input
                .transpose()
                .map_err(|_| malformed())?
                .unwrap_or_default(),
            by: asker.by,
        };
        let begun = workflows.start(new).await;
        let begun = begun.map_err(|problem| match problem {
            RunProblem::NotFound => Refused::Because(WorkflowRunsStartError::WorkflowNotFound),
            RunProblem::RevisionMoved { now } => moved(now),
            RunProblem::Gaps(_) => Refused::Because(WorkflowRunsStartError::WorkflowUnfinished),
            RunProblem::InputTooLarge => malformed(),
            RunProblem::TooManyRuns => {
                Refused::Because(WorkflowRunsStartError::WorkflowRunLimitReached)
            }
            RunProblem::RunIdTaken => Refused::Shared(SharedRefusal::RequestReused),
            other => unavailable(&other),
        })?;
        Ok(told::begun(&begun))
    }
}

#[async_trait]
impl Handle<WorkflowRunsAnswer> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkflowRunsAnswerParams,
    ) -> Result<EmptyResult, Refused<WorkflowRunsAnswerError>> {
        let asked = self.change(caller, params.request_id);
        let (workflows, asker) = asked.map_err(Refused::Shared)?;
        let run = run_id(params.run_id)?;
        let step = StepId::new(params.step_id).ok_or_else(malformed)?;
        let answered = workflows.answer(&asker, &run, &step, params.yes).await;
        answered.map_err(|problem| match problem {
            AnswerProblem::NotFound => {
                Refused::Because(WorkflowRunsAnswerError::WorkflowRunNotFound)
            }
            AnswerProblem::NotAsked => Refused::Because(WorkflowRunsAnswerError::WorkflowNotAsked),
            AnswerProblem::AnsweredAlready => {
                Refused::Because(WorkflowRunsAnswerError::WorkflowAnswered)
            }
            other @ AnswerProblem::Unavailable(_) => unavailable(&other),
        })?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<WorkflowRunsStop> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkflowRunChangeParams,
    ) -> Result<EmptyResult, Refused<WorkflowRunsStopError>> {
        let asked = self.change(caller, params.request_id);
        let (workflows, asker) = asked.map_err(Refused::Shared)?;
        let stopped = workflows.stop(&asker, &run_id(params.run_id)?).await;
        stopped.map_err(|problem| match problem {
            RunProblem::NotFound => Refused::Because(WorkflowRunsStopError::WorkflowRunNotFound),
            RunProblem::Life(_) => Refused::Because(WorkflowRunsStopError::WorkflowRunEnded),
            other => unavailable(&other),
        })?;
        Ok(EmptyResult {})
    }
}

#[async_trait]
impl Handle<WorkflowRunsRetry> for WorkflowsArea {
    async fn handle(
        &self,
        caller: &Caller,
        params: WorkflowRunChangeParams,
    ) -> Result<EmptyResult, Refused<WorkflowRunsRetryError>> {
        let asked = self.change(caller, params.request_id);
        let (workflows, asker) = asked.map_err(Refused::Shared)?;
        let tried = workflows.try_again(&asker, &run_id(params.run_id)?).await;
        tried.map_err(|problem| match problem {
            RunProblem::NotFound => Refused::Because(WorkflowRunsRetryError::WorkflowRunNotFound),
            RunProblem::Life(_) => Refused::Because(WorkflowRunsRetryError::WorkflowRunNotFailed),
            other => unavailable(&other),
        })?;
        Ok(EmptyResult {})
    }
}
