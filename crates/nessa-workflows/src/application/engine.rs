use async_trait::async_trait;

use super::{store::StoreProblem, view::EngineView};
use crate::domain::{life::End, workflow::StepId, RunId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineProblem {
    NotReady,
    Unavailable(String),
}

impl From<StoreProblem> for EngineProblem {
    fn from(problem: StoreProblem) -> Self {
        Self::Unavailable(format!("{problem:?}"))
    }
}

#[async_trait]
pub trait WorkflowEngine: Send + Sync {
    async fn go_on(&self, run: &RunId, tries: u32) -> Result<End, EngineProblem>;
    async fn look(&self, run: &RunId) -> Result<Option<EngineView>, EngineProblem>;
    async fn answer(&self, run: &RunId, step: &StepId, yes: bool) -> Result<(), EngineProblem>;
    async fn stop(&self, run: &RunId) -> Result<(), EngineProblem>;
}
