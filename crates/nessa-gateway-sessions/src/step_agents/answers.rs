use nessa_agent_domain::model_metadata::value_objects::EffortLevel;
use nessa_contract_sessions::shapes;
use nessa_conversation::domain::{ChannelId, StepAgents, StepPick};
use nessa_conversation_core::step_agents::Step;
use nessa_session_view::domain::ConversationModelId;
use nessa_types::agents::AgentId;

pub(super) fn step(step: &shapes::WorkStep) -> Step {
    match step {
        shapes::WorkStep::Planning => Step::Planning,
        shapes::WorkStep::PlanReview => Step::PlanReview,
        shapes::WorkStep::Work => Step::Work,
        shapes::WorkStep::WorkReview => Step::WorkReview,
        shapes::WorkStep::Docs => Step::Docs,
    }
}

fn named(step: Step) -> shapes::WorkStep {
    match step {
        Step::Planning => shapes::WorkStep::Planning,
        Step::PlanReview => shapes::WorkStep::PlanReview,
        Step::Work => shapes::WorkStep::Work,
        Step::WorkReview => shapes::WorkStep::WorkReview,
        Step::Docs => shapes::WorkStep::Docs,
    }
}

pub(super) fn pick(asked: shapes::StepPick) -> Option<StepPick> {
    Some(StepPick {
        agent: AgentId::parse(&asked.agent)?,
        model: ConversationModelId::new(&asked.model).ok()?,
        effort: asked.effort.map(EffortLevel::new).transpose().ok()?,
    })
}

fn shown(pick: &StepPick) -> shapes::StepPick {
    shapes::StepPick {
        agent: pick.agent.name().to_owned(),
        model: pick.model.as_str().to_owned(),
        effort: pick.effort.as_ref().map(|level| level.as_str().to_owned()),
    }
}

pub(super) fn answer(channel: &ChannelId, steps: &StepAgents) -> shapes::StepAgents {
    shapes::StepAgents {
        project_id: channel.as_str().to_owned(),
        steps: steps
            .steps()
            .iter()
            .map(|step| shapes::StepAgent {
                step: named(step.step),
                suggested: step.suggested.as_ref().map(shown),
                picked: step.picked.as_ref().map(shown),
                used: step.used.as_ref().map(shown),
            })
            .collect(),
    }
}
