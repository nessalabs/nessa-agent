//! Who does each step of a project's work: what a person picked, what is
//! suggested for the rest, and how the project's main agent is told.
//!
//! ```text
//! picks + agents that can start + the project's defaults ──of()──▶ StepAgents ──told()──▶ text
//! ```

use super::ChannelDefaults;
use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_conversation_core::step_agents::{suggest, Candidate, Step};
use nessa_session_view::domain::{ConversationApprovalMode, ConversationModelId};
use nessa_types::agents::{vendors, AgentId, UsualModel};
use std::fmt::Write as _;

/// An agent, one of its models, and the thinking level it works at; `None`
/// leaves the agent's own level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepPick {
    pub agent: AgentId,
    pub model: ConversationModelId,
    pub effort: Option<EffortLevel>,
}

/// What a person picked for a project's steps. A step left out is suggested.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepPicks([Option<StepPick>; Step::ALL.len()]);

fn place(step: Step) -> usize {
    match step {
        Step::Planning => 0,
        Step::PlanReview => 1,
        Step::Work => 2,
        Step::WorkReview => 3,
        Step::Docs => 4,
    }
}

impl StepPicks {
    /// The pick for `step`.
    pub fn get(&self, step: Step) -> Option<&StepPick> {
        self.0[place(step)].as_ref()
    }

    /// These picks with `pick` for each of `steps`; `None` takes theirs back.
    pub fn with(&self, steps: &[Step], pick: Option<&StepPick>) -> Self {
        let mut picks = self.0.clone();
        for step in steps {
            picks[place(*step)] = pick.cloned();
        }
        Self(picks)
    }
}

/// A model an agent can start a conversation on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartableModel {
    pub model: ConversationModelId,
    pub name: String,
    pub modes: Vec<ConversationApprovalMode>,
    pub efforts: Vec<EffortLevel>,
}

/// An agent that is installed and signed in, and what it can start on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartableAgent {
    pub agent: AgentId,
    /// The model it starts on when nothing names one.
    pub default_model: ConversationModelId,
    pub models: Vec<StartableModel>,
}

impl StartableAgent {
    fn model(&self, id: &str) -> Option<&StartableModel> {
        self.models.iter().find(|model| model.model.as_str() == id)
    }

    fn usual(&self) -> Option<UsualModel> {
        vendors::compiled(self.agent)?.usual_model
    }

    fn composer_default(&self) -> Option<&'static str> {
        vendors::compiled(self.agent)?.composer_default_model
    }

    /// Whether `model` is only what the agent starts on when nobody chose.
    fn is_standard(&self, model: &str) -> bool {
        self.composer_default() == Some(model) || self.default_model.as_str() == model
    }

    /// The model it is suggested with in a project: the project's own when it
    /// runs on this agent with a model somebody chose, else the usual one,
    /// else any that can start at the project's access level.
    fn suggested_model(&self, project: &ChannelDefaults) -> Option<&StartableModel> {
        let starts = |model: &&StartableModel| model.modes.contains(&project.mode);
        let own = project.model.as_str();
        let chosen = (project.agent == self.agent
            && (self.usual().is_none() || !self.is_standard(own)))
        .then_some(own);
        [
            chosen,
            self.usual().map(|usual| usual.model),
            self.composer_default(),
            Some(self.default_model.as_str()),
        ]
        .into_iter()
        .flatten()
        .find_map(|id| self.model(id).filter(starts))
        .or_else(|| self.models.iter().find(starts))
    }
}

/// The step, what is suggested for it and what was picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepAgent {
    pub step: Step,
    /// `None` when no agent can start.
    pub suggested: Option<StepPick>,
    pub picked: Option<StepPick>,
    /// Who does it: the pick while its agent can start on it, else the
    /// suggestion.
    pub used: Option<StepPick>,
}

/// Who does each step of one project's work, in the order the work goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepAgents(Vec<StepAgent>);

const WORKING_LEVEL: &str = "medium";
const PLANNING_LEVEL: &str = "high";

/// Whether `pick` names something in `agents` that can start.
pub fn startable<'a>(pick: &StepPick, agents: &'a [StartableAgent]) -> Option<&'a StartableModel> {
    let agent = agents.iter().find(|agent| agent.agent == pick.agent)?;
    let model = agent.model(pick.model.as_str())?;
    pick.effort
        .as_ref()
        .is_none_or(|level| model.efforts.contains(level))
        .then_some(model)
}

impl StepAgents {
    /// Who does what, from what was picked and the agents that can start.
    /// O(steps × agents).
    pub fn of(project: &ChannelDefaults, picks: &StepPicks, agents: &[StartableAgent]) -> Self {
        let mut offered: Vec<(&StartableAgent, &StartableModel)> = agents
            .iter()
            .filter(|agent| agent.agent == project.agent || agent.usual().is_some())
            .filter_map(|agent| Some((agent, agent.suggested_model(project)?)))
            .collect();
        let rank = |agent: AgentId| vendors::ids().position(|known| known == agent);
        offered.sort_by_key(|(agent, _)| {
            (
                agent.agent != project.agent,
                rank(agent.agent).unwrap_or(usize::MAX),
            )
        });
        let candidates: Vec<Candidate<AgentId>> = offered
            .iter()
            .map(|(agent, _)| Candidate {
                id: agent.agent,
                plans: agent.usual().is_some_and(|usual| usual.plans),
            })
            .collect();
        let decide = |step, checked, worker| {
            let id = suggest(step, &candidates, checked, worker);
            let suggested = id.and_then(|id| {
                let (agent, model) = offered.iter().find(|(agent, _)| agent.agent == id)?;
                let plans =
                    step == Step::Planning && agent.usual().is_some_and(|usual| usual.plans);
                let level = if plans { PLANNING_LEVEL } else { WORKING_LEVEL };
                Some(StepPick {
                    agent: id,
                    model: model.model.clone(),
                    effort: model
                        .efforts
                        .iter()
                        .find(|listed| listed.as_str() == level)
                        .cloned(),
                })
            });
            let picked = picks.get(step).cloned();
            let used = picked
                .clone()
                .filter(|pick| startable(pick, agents).is_some())
                .or_else(|| suggested.clone());
            StepAgent {
                step,
                suggested,
                picked,
                used,
            }
        };
        let agent = |step: &StepAgent| step.used.as_ref().map(|used| used.agent);
        let planning = decide(Step::Planning, None, None);
        let work = decide(Step::Work, None, None);
        let plan_review = decide(Step::PlanReview, agent(&planning), agent(&work));
        let work_review = decide(Step::WorkReview, agent(&work), agent(&work));
        let docs = decide(Step::Docs, None, None);
        Self(vec![planning, plan_review, work, work_review, docs])
    }

    /// Each step, in the order the work goes.
    pub fn steps(&self) -> &[StepAgent] {
        &self.0
    }

    /// What the project's main agent is told, first and after a change alike;
    /// `None` when no agent can start.
    pub fn told(&self, project: &ChannelDefaults, agents: &[StartableAgent]) -> Option<String> {
        let mut lines = String::new();
        for step in &self.0 {
            let Some(used) = &step.used else { continue };
            let Some(model) = startable(used, agents) else {
                continue;
            };
            let _ = write!(
                lines,
                "\n- {}: {}, agent \"{}\", model \"{}\"",
                named(step.step),
                model.name,
                used.agent.name(),
                used.model.as_str()
            );
            if let Some(level) = &used.effort {
                let _ = write!(lines, ", effort \"{}\"", level.as_str());
            }
            if !model.modes.contains(&project.mode) {
                lines.push_str(", access \"ask\"");
            }
        }
        (!lines.is_empty()).then(|| format!("{BEFORE}{lines}\n{AFTER}"))
    }
}

const BEFORE: &str = "Who does what in this project, for any kind of task. When you hand a step to a thread, pass create_thread exactly the agent, model and effort on its line, and access where the line names one:";
const AFTER: &str = "Leave out a step the task doesn't need, and do small things yourself. When the person names another agent or model, use theirs. Use this from now on: it replaces any list you were given before.";

fn named(step: Step) -> &'static str {
    match step {
        Step::Planning => "Planning (works out the steps first)",
        Step::PlanReview => "Plan review (looks for gaps in the plan)",
        Step::Work => "Work (does the task)",
        Step::WorkReview => "Work review (checks the result before it's done)",
        Step::Docs => "Docs (writes down what was done)",
    }
}

#[cfg(test)]
#[path = "../../../tests/conversation/step_agents.rs"]
mod tests;
