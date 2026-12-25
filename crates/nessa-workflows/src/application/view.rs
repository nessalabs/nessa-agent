use serde_json::Value;

use crate::domain::{life::End, route::Way, workflow::StepId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepProblem {
    ScriptThrew(String),
    ScriptTooSlow,
    ScriptTooBig,
    NotJson,
    NotYesOrNo,
    GaveTooMuch,
    ScriptsUnavailable,
    AgentUnavailable(String),
    AgentFailed(String),
    Broken(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum StepStanding {
    Next,
    Now,
    Asking,
    Ran { way: Way, gave: Value, tries: u32 },
    PassedBy,
    Failed(StepProblem),
    CutOff,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineView {
    pub end: Option<End>,
    pub tries: u32,
    pub steps: Vec<(StepId, StepStanding)>,
}

impl EngineView {
    pub fn step(&self, id: &StepId) -> Option<&StepStanding> {
        let found = self.steps.iter().find(|(step, _)| step == id);
        found.map(|(_, standing)| standing)
    }
}
