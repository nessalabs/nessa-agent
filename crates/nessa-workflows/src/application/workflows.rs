use std::{
    collections::HashMap,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
};

use serde_json::Value;
use tokio::sync::{watch, Notify};

use super::view::{EngineView, StepProblem, StepStanding};
use super::{
    engine::{EngineProblem, WorkflowEngine},
    step_work::{decided, Agents, ScriptWork, Scripts, MAX_GAVE_BYTES},
    store::{
        Answered, KeptRun, KeptWorkflow, NewRun, RunHead, StoreProblem, WorkflowHead, WorkflowStore,
    },
};
use crate::domain::{
    gaps::{gaps, Gap},
    life::LifeRefusal,
    route::Way,
    workflow::{Does, StepId, Workflow},
    By, Owner, RunId, WorkName, WorkflowId,
};

const MOST_LISTED_RUNS: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeProblem {
    NotFound,
    RevisionMoved { now: Option<u64> },
    RunsGoing,
    TooManyWorkflows,
    Unavailable(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunProblem {
    NotFound,
    RevisionMoved { now: Option<u64> },
    Gaps(Vec<Gap>),
    InputTooLarge,
    TooManyRuns,
    RunIdTaken,
    Life(LifeRefusal),
    Unavailable(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnswerProblem {
    NotFound,
    NotAsked,
    AnsweredAlready,
    Unavailable(String),
}

impl From<StoreProblem> for ChangeProblem {
    fn from(problem: StoreProblem) -> Self {
        match problem {
            StoreProblem::NotFound => Self::NotFound,
            StoreProblem::RevisionMoved { now } => Self::RevisionMoved { now },
            StoreProblem::RunsGoing => Self::RunsGoing,
            StoreProblem::TooManyWorkflows => Self::TooManyWorkflows,
            other => Self::Unavailable(format!("{other:?}")),
        }
    }
}

impl From<StoreProblem> for RunProblem {
    fn from(problem: StoreProblem) -> Self {
        match problem {
            StoreProblem::NotFound => Self::NotFound,
            StoreProblem::RevisionMoved { now } => Self::RevisionMoved { now },
            StoreProblem::TooManyRuns => Self::TooManyRuns,
            StoreProblem::RunIdTaken => Self::RunIdTaken,
            StoreProblem::Life(refusal) => Self::Life(refusal),
            other => Self::Unavailable(format!("{other:?}")),
        }
    }
}

impl From<EngineProblem> for RunProblem {
    fn from(problem: EngineProblem) -> Self {
        Self::Unavailable(format!("{problem:?}"))
    }
}

impl From<StoreProblem> for AnswerProblem {
    fn from(problem: StoreProblem) -> Self {
        match problem {
            StoreProblem::NotFound => Self::NotFound,
            StoreProblem::AnsweredAlready => Self::AnsweredAlready,
            StoreProblem::Life(_) => Self::NotAsked,
            other => Self::Unavailable(format!("{other:?}")),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asker {
    pub owner: Owner,
    pub by: By,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StepLook {
    pub step: StepId,
    pub standing: StepStanding,
    pub session: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunLook {
    pub run: KeptRun,
    pub steps: Vec<StepLook>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunsLook {
    pub newest: Vec<RunHead>,
    pub complete: bool,
}

pub type InBackground = fn(Pin<Box<dyn Future<Output = ()> + Send>>);

pub struct WorkflowParts {
    pub store: Arc<dyn WorkflowStore>,
    pub engine: Arc<dyn WorkflowEngine>,
    pub agents: Arc<dyn Agents>,
    pub scripts: Arc<dyn Scripts>,
    pub in_background: InBackground,
}

pub struct Workflows {
    pub(super) store: Arc<dyn WorkflowStore>,
    pub(super) engine: Arc<dyn WorkflowEngine>,
    pub(super) agents: Arc<dyn Agents>,
    scripts: Arc<dyn Scripts>,
    pub(super) in_background: InBackground,
    pub(super) tended: Mutex<HashMap<RunId, Arc<Notify>>>,
}

impl Workflows {
    pub fn new(parts: WorkflowParts) -> Arc<Self> {
        Arc::new(Self {
            store: parts.store,
            engine: parts.engine,
            agents: parts.agents,
            scripts: parts.scripts,
            in_background: parts.in_background,
            tended: Mutex::default(),
        })
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.store.changes()
    }

    pub async fn go_on_with_all(self: &Arc<Self>) -> Result<usize, RunProblem> {
        let runs = self.store.looked_after().await?;
        let count = runs.len();
        for run in runs {
            self.tend(run);
        }
        Ok(count)
    }

    pub async fn save(
        &self,
        asker: &Asker,
        id: &WorkflowId,
        workflow: &Workflow,
        over: Option<u64>,
    ) -> Result<u64, ChangeProblem> {
        let saved = self.store.save(&asker.owner, id, workflow, over, &asker.by);
        Ok(saved.await?)
    }

    pub async fn workflow(
        &self,
        owner: &Owner,
        id: &WorkflowId,
    ) -> Result<KeptWorkflow, ChangeProblem> {
        let found = self.store.workflow(owner, id).await?;
        found.ok_or(ChangeProblem::NotFound)
    }

    pub async fn run_script(&self, work: ScriptWork, decides: bool) -> Result<Value, StepProblem> {
        let gave = self.scripts.run(work).await?;
        if decides {
            return decided(gave).map(|(_, gave)| gave);
        }
        Ok(gave)
    }

    pub async fn list(&self, owner: &Owner) -> Result<Vec<WorkflowHead>, ChangeProblem> {
        Ok(self.store.workflows(owner).await?)
    }

    pub async fn delete(&self, asker: &Asker, id: &WorkflowId) -> Result<(), ChangeProblem> {
        Ok(self.store.delete(&asker.owner, id, &asker.by).await?)
    }

    pub async fn start(self: &Arc<Self>, new: NewRun) -> Result<KeptRun, RunProblem> {
        if new.input.to_string().len() > MAX_GAVE_BYTES {
            return Err(RunProblem::InputTooLarge);
        }
        let kept = self.store.workflow(&new.owner, &new.workflow).await?;
        let kept = kept.ok_or(RunProblem::NotFound)?;
        if kept.revision == new.revision {
            let missing = gaps(&kept.workflow);
            if !missing.is_empty() {
                return Err(RunProblem::Gaps(missing));
            }
        }
        let run = self.store.begin(new).await?;
        if run.life.is_looked_after() {
            self.tend(run.id.clone());
        }
        Ok(run)
    }

    pub async fn runs(&self, owner: &Owner, of: &WorkflowId) -> Result<RunsLook, RunProblem> {
        let mut newest = self.store.runs(owner, of, MOST_LISTED_RUNS + 1).await?;
        let complete = newest.len() <= MOST_LISTED_RUNS;
        newest.truncate(MOST_LISTED_RUNS);
        Ok(RunsLook { newest, complete })
    }

    async fn own(&self, owner: &Owner, run: &RunId) -> Result<KeptRun, StoreProblem> {
        let kept = self.store.run(run).await?;
        let own = kept.filter(|kept| kept.owner == *owner);
        own.ok_or(StoreProblem::NotFound)
    }

    pub async fn look(&self, owner: &Owner, id: &RunId) -> Result<RunLook, RunProblem> {
        let run = self.own(owner, id).await?;
        let seen = self.engine.look(id).await?;
        let taken_up = seen.as_ref().map_or(run.life.tries(), |view| view.tries);
        let steps = run.workflow.steps().iter().map(|step| {
            let seen = seen.as_ref().and_then(|view| view.step(&step.id));
            let standing = seen.cloned().unwrap_or(StepStanding::Next);
            let is_agent = matches!(step.does, Does::Agent { .. });
            let tries = is_agent.then(|| worked_in(&standing, taken_up));
            let session = tries.flatten().map(|tries| {
                let (run, step) = (run.id.clone(), step.id.clone());
                self.agents.session(&WorkName { run, step, tries })
            });
            StepLook {
                step: step.id.clone(),
                standing,
                session,
            }
        });
        let steps = steps.collect();
        Ok(RunLook { run, steps })
    }

    pub async fn answer(
        self: &Arc<Self>,
        asker: &Asker,
        run: &RunId,
        step: &StepId,
        yes: bool,
    ) -> Result<(), AnswerProblem> {
        let kept = self.own(&asker.owner, run).await?;
        kept.workflow.step(step).ok_or(AnswerProblem::NotFound)?;
        let seen = self.engine.look(run).await;
        let seen = seen.map_err(|problem| AnswerProblem::Unavailable(format!("{problem:?}")))?;
        let given = Answered {
            step: step.clone(),
            yes,
        };
        let answered = self.store.answers(run).await?;
        if let Some(before) = answered.iter().find(|before| before.step == *step) {
            let same = *before == given;
            return same.then_some(()).ok_or(AnswerProblem::AnsweredAlready);
        }
        if !is_asking(seen.as_ref(), step) || !kept.life.is_looked_after() {
            return Err(AnswerProblem::NotAsked);
        }
        self.store.answer(run, &given, &asker.by).await?;
        self.tend(run.clone());
        Ok(())
    }

    pub async fn stop(self: &Arc<Self>, asker: &Asker, run: &RunId) -> Result<(), RunProblem> {
        self.own(&asker.owner, run).await?;
        self.store.ask_stop(run, &asker.by).await?;
        self.tend(run.clone());
        Ok(())
    }

    pub async fn try_again(self: &Arc<Self>, asker: &Asker, run: &RunId) -> Result<(), RunProblem> {
        self.own(&asker.owner, run).await?;
        self.store.try_again(run, &asker.by).await?;
        self.tend(run.clone());
        Ok(())
    }

    pub(super) fn wakes(&self) -> std::sync::MutexGuard<'_, HashMap<RunId, Arc<Notify>>> {
        self.tended.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn worked_in(standing: &StepStanding, tries: u32) -> Option<u32> {
    match standing {
        StepStanding::Next | StepStanding::Asking | StepStanding::PassedBy => None,
        StepStanding::Ran { tries, .. } => Some(*tries),
        StepStanding::Now | StepStanding::Failed(_) | StepStanding::CutOff => Some(tries),
    }
}

fn is_asking(seen: Option<&EngineView>, step: &StepId) -> bool {
    seen.and_then(|view| view.step(step)) == Some(&StepStanding::Asking)
}

pub fn answered_way(yes: bool) -> (Way, Value) {
    let way = if yes { Way::Yes } else { Way::No };
    (way, Value::Bool(yes))
}
