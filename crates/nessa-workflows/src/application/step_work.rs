use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

use async_trait::async_trait;
use serde::Serialize;
use serde_json::Value;

use super::store::{KeptRun, StoreProblem, WorkflowStore};
use super::view::{EngineView, StepProblem, StepStanding};
use crate::domain::{
    route::Way,
    workflow::{Does, StepId, Workflow},
    Owner, RunId, WorkName, WorkflowId,
};

pub const MAX_GAVE_BYTES: usize = 16 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Given {
    pub start: Value,
    pub steps: BTreeMap<String, Value>,
    pub now: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScriptWork {
    pub code: String,
    pub given: Given,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentPlace {
    pub owner: Owner,
    pub workflow: WorkflowId,
    pub name: WorkName,
    pub session: Option<String>,
    pub begun_by: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentWork {
    pub place: AgentPlace,
    pub called: String,
    pub asked: String,
    pub given: Given,
}

#[async_trait]
pub trait Scripts: Send + Sync {
    async fn run(&self, work: ScriptWork) -> Result<Value, StepProblem>;
}

#[async_trait]
pub trait Agents: Send + Sync {
    async fn work(&self, work: AgentWork) -> Result<String, StepProblem>;
    async fn stop(&self, place: &AgentPlace) -> Result<(), StepProblem>;
    fn session(&self, name: &WorkName) -> String;
}

pub struct StepWork {
    pub store: Arc<dyn WorkflowStore>,
    pub scripts: Arc<dyn Scripts>,
    pub agents: Arc<dyn Agents>,
}

impl StepWork {
    pub async fn order(&self, run: &RunId) -> Result<KeptRun, StoreProblem> {
        self.store.run(run).await?.ok_or(StoreProblem::NotFound)
    }

    pub async fn gives(
        &self,
        kept: &KeptRun,
        step: &StepId,
        view: &EngineView,
    ) -> Result<(Way, Value), StepProblem> {
        let found = kept.workflow.step(step);
        let does = &found.ok_or_else(|| broken("no such step"))?.does;
        let given = || given(kept, step, view);
        let (way, gave) = match does {
            Does::Start => (Way::Next, kept.input.clone()),
            Does::Stop => (Way::Next, Value::Null),
            Does::Ask { .. } => return Err(broken("a question gives nothing by itself")),
            Does::Script { code } => {
                let (code, given) = (code.clone(), given());
                let gave = self.scripts.run(ScriptWork { code, given }).await?;
                (Way::Next, gave)
            }
            Does::If { code, .. } => {
                let (code, given) = (code.clone(), given());
                decided(self.scripts.run(ScriptWork { code, given }).await?)?
            }
            Does::Agent { asked, session } => {
                let work = AgentWork {
                    place: AgentPlace {
                        owner: kept.owner.clone(),
                        workflow: kept.of.clone(),
                        name: WorkName {
                            run: kept.id.clone(),
                            step: step.clone(),
                            tries: kept.life.tries(),
                        },
                        session: session.clone(),
                        begun_by: kept.begun_by.clone(),
                    },
                    called: kept.workflow.name().to_owned(),
                    asked: asked.clone(),
                    given: given(),
                };
                (Way::Next, Value::String(self.agents.work(work).await?))
            }
        };
        if gave.to_string().len() > MAX_GAVE_BYTES {
            return Err(StepProblem::GaveTooMuch);
        }
        Ok((way, gave))
    }
}

pub(super) fn decided(gave: Value) -> Result<(Way, Value), StepProblem> {
    match gave {
        Value::Bool(true) => Ok((Way::Yes, gave)),
        Value::Bool(false) => Ok((Way::No, gave)),
        _ => Err(StepProblem::NotYesOrNo),
    }
}

fn broken(why: &str) -> StepProblem {
    StepProblem::Broken(why.into())
}

fn given(kept: &KeptRun, step: &StepId, view: &EngineView) -> Given {
    let before = before(&kept.workflow, step);
    let ran = view.steps.iter().filter_map(|(id, standing)| {
        let is_start = kept.workflow.step(id)?.does == Does::Start;
        match standing {
            StepStanding::Ran { gave, .. } if before.contains(id) && !is_start => {
                Some((id.as_str().to_owned(), gave.clone()))
            }
            _ => None,
        }
    });
    Given {
        start: kept.input.clone(),
        steps: ran.collect(),
        now: kept.begun_at_ms,
    }
}

fn before<'a>(workflow: &'a Workflow, step: &'a StepId) -> HashSet<&'a StepId> {
    let mut before = HashSet::new();
    let mut open = vec![step];
    while let Some(id) = open.pop() {
        for link in workflow.links_to(id) {
            if before.insert(&link.from) {
                open.push(&link.from);
            }
        }
    }
    before
}
