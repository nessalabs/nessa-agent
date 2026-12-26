use std::sync::Arc;

use nessa_contract_sessions::methods::{
    StepAgentsGet, StepAgentsGetError, StepAgentsSet, StepAgentsSetError,
};
use nessa_contract_sessions::shapes::{
    StepAgents, StepAgentsGetParams, StepAgentsSetParams, StepPick, WorkStep,
};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::ChannelId;
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_gateway_sessions::stand_ins::{KeptStepAgents, StepFault};
use nessa_gateway_sessions::{NoConversations, StepAgentArea};
use nessa_product_values::SharedRefusal;
use serde::Serialize;
use serde_json::{json, Value};

mod offered_agents;
use offered_agents::{offered, project};

const CHANNEL: &str = "ch_bbbbbbbbbb";
const EVERY_STEP: [WorkStep; 5] = [
    WorkStep::Planning,
    WorkStep::PlanReview,
    WorkStep::Work,
    WorkStep::WorkReview,
    WorkStep::Docs,
];

type Answer<E> = Result<StepAgents, Refused<E>>;

struct Setup {
    area: StepAgentArea,
    kept: Arc<KeptStepAgents>,
}

fn setup() -> Setup {
    let kept = Arc::new(KeptStepAgents::new(project(), offered()));
    let by = ConversationCaller {
        organization_id: caller().organization().clone(),
        principal_id: caller().principal().clone(),
        surface_id: "panel".to_owned(),
        action_id: "create".to_owned(),
        person: None,
    };
    kept.put_channel(&by, &ChannelId::new(CHANNEL).unwrap());
    Setup {
        area: StepAgentArea {
            steps: kept.clone(),
        },
        kept,
    }
}

fn caller() -> Caller {
    owner(person("person", "org"))
}

async fn read(area: &StepAgentArea, channel: &str) -> Answer<StepAgentsGetError> {
    let params = StepAgentsGetParams {
        project_id: channel.to_owned(),
    };
    Handle::<StepAgentsGet>::handle(area, &caller(), params).await
}

async fn set(
    area: &StepAgentArea,
    channel: &str,
    steps: &[WorkStep],
    pick: Option<StepPick>,
) -> Answer<StepAgentsSetError> {
    let params = StepAgentsSetParams {
        request_id: "choose".to_owned(),
        project_id: channel.to_owned(),
        steps: steps.to_vec(),
        pick,
    };
    Handle::<StepAgentsSet>::handle(area, &caller(), params).await
}

fn asked(agent: &str, model: &str, effort: Option<&str>) -> StepPick {
    StepPick {
        agent: agent.to_owned(),
        model: model.to_owned(),
        effort: effort.map(str::to_owned),
    }
}

fn sol(effort: Option<&str>) -> StepPick {
    asked("codex", "gpt-6.1-sol", effort)
}

fn shown(value: impl Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

fn refused<E>(answer: Answer<E>) -> Refused<E> {
    answer.err().expect("it is refused")
}

#[tokio::test]
async fn spec_whodoes_009_each_step_is_answered_as_it_is_kept() {
    let setup = setup();
    let fresh = read(&setup.area, CHANNEL).await.ok().unwrap();
    assert_eq!(fresh.project_id, CHANNEL);
    let steps: Vec<_> = fresh.steps.iter().map(|step| step.step).collect();
    assert_eq!(steps, EVERY_STEP);
    assert!(fresh
        .steps
        .iter()
        .all(|step| step.picked.is_none() && shown(&step.used) == shown(&step.suggested)));

    for (index, step) in EVERY_STEP.into_iter().enumerate() {
        for effort in [Some("high"), None] {
            let kept = set(
                &setup.area,
                CHANNEL,
                std::slice::from_ref(&step),
                Some(sol(effort)),
            )
            .await
            .ok()
            .unwrap();
            assert_eq!(shown(&kept.steps[index].picked), shown(sol(effort)));
            assert_eq!(shown(&kept.steps[index].used), shown(sol(effort)));
        }
    }
    let back = set(&setup.area, CHANNEL, &EVERY_STEP, None)
        .await
        .ok()
        .unwrap();
    assert_eq!(shown(back), shown(fresh));
}

#[tokio::test]
async fn spec_whodoes_003_refused_picks() {
    let setup = setup();
    for (steps, pick) in [
        (&EVERY_STEP[..], asked("nobody", "gpt-6.1-sol", None)),
        (&EVERY_STEP[..], asked("Not a name", "gpt-6.1-sol", None)),
        (&EVERY_STEP[..], asked("codex", "", None)),
        (&EVERY_STEP[..], asked("codex", "claude-opus-5-5", None)),
        (&EVERY_STEP[..], sol(Some("most"))),
        (&EVERY_STEP[..], sol(Some("Not A Level"))),
        (&[], sol(None)),
    ] {
        assert_eq!(
            refused(set(&setup.area, CHANNEL, steps, Some(pick)).await),
            Refused::Shared(SharedRefusal::InvalidRequest)
        );
    }
    assert_eq!(
        refused(read(&setup.area, "not-an-id").await),
        Refused::Shared(SharedRefusal::InvalidRequest)
    );
    assert!(setup.kept.changed_by().is_empty());
}

#[tokio::test]
async fn spec_whodoes_004_not_theirs() {
    let setup = setup();
    for channel in ["ch_cccccccccc", ChannelId::DEFAULT] {
        assert_eq!(
            refused(read(&setup.area, channel).await),
            Refused::Because(StepAgentsGetError::ProjectNotFound)
        );
        assert_eq!(
            refused(set(&setup.area, channel, &EVERY_STEP, None).await),
            Refused::Because(StepAgentsSetError::ProjectNotFound)
        );
    }
}

#[tokio::test]
async fn spec_whodoes_009_lost_answer() {
    for (fault, happened) in [
        (StepFault::Breaks, false),
        (StepFault::LosesTheAnswer, true),
    ] {
        let setup = setup();
        setup.kept.next(fault);
        assert_eq!(
            refused(set(&setup.area, CHANNEL, &EVERY_STEP, Some(sol(None))).await),
            Refused::UnknownShared(SharedRefusal::Unavailable)
        );
        assert_eq!(!setup.kept.changed_by().is_empty(), happened);
        setup.kept.next(fault);
        assert_eq!(
            refused(read(&setup.area, CHANNEL).await),
            Refused::Shared(SharedRefusal::Unavailable)
        );
    }
}

#[test]
fn the_area_answers_its_two_methods() {
    let routes = setup().area.routes();
    assert!(routes.answers("stepAgents.get"));
    assert!(routes.answers("stepAgents.set"));
}

#[test]
fn spec_whodoes_009_null_is_refused() {
    let set = |params| serde_json::from_value::<StepAgentsSetParams>(params);
    let params = json!({ "requestId": "choose", "projectId": CHANNEL, "steps": ["work"] });
    assert!(set(params.clone()).is_ok());
    let mut params = params;
    params["pick"] = json!(null);
    assert!(set(params).is_err());
}

#[tokio::test]
async fn spec_sessarea_012_no_step_agents() {
    let area = StepAgentArea {
        steps: Arc::new(NoConversations),
    };
    assert_eq!(
        refused(read(&area, CHANNEL).await),
        Refused::Shared(SharedRefusal::Unavailable)
    );
    assert_eq!(
        refused(set(&area, CHANNEL, &EVERY_STEP, None).await),
        Refused::Shared(SharedRefusal::Unavailable)
    );
}
