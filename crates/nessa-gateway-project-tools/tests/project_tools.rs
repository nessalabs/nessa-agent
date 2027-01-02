use std::sync::Arc;

use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_contract_sessions::methods::{
    ProjectToolsAnswerSuggestion, ProjectToolsAnswerSuggestionError, ProjectToolsGet,
    ProjectToolsGetError, ProjectToolsSet, ProjectToolsSetError, ProjectToolsSetSuggestions,
    ProjectToolsSetSuggestionsError,
};
use nessa_contract_sessions::shapes;
use nessa_contract_sessions::shapes::{
    ProjectTools, ProjectToolsAnswerSuggestionParams, ProjectToolsGetParams, ProjectToolsSetParams,
    ProjectToolsSetSuggestionsParams, ToolWaySelection,
};
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::{ChannelId, ProjectTool, SuggestionStands, ToolSuggestion};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::{Caller, Handle, Refused};
use nessa_gateway_project_tools::stand_ins::{KeptTools, ToolFault};
use nessa_gateway_project_tools::{ProjectToolsArea, ServiceToolChoices};
use nessa_product_values::SharedRefusal;
use serde_json::{json, Value};

const PROJECT: &str = "ch_bbbbbbbbbb";
fn view() -> ViewId {
    ViewId::from_bytes([7; 16])
}

type Answer<E> = Result<ProjectTools, Refused<E>>;

struct Setup {
    area: ProjectToolsArea,
    kept: Arc<KeptTools>,
}

fn caller() -> Caller {
    owner(person("person", "org"))
}

fn setup() -> Setup {
    let kept = Arc::new(KeptTools::default());
    let by = ConversationCaller {
        organization_id: caller().organization().clone(),
        principal_id: caller().principal().clone(),
        surface_id: "panel".to_owned(),
        action_id: "create".to_owned(),
        person: None,
    };
    let project = ChannelId::new(PROJECT).unwrap();
    kept.put_channel(&by, &project);
    let asked = ToolSuggestion {
        view: view(),
        tools: vec![ProjectTool::Services, ProjectTool::Keys],
        stands: SuggestionStands::Showing,
    };
    kept.ask(&by, &project, asked);
    Setup {
        area: ProjectToolsArea {
            tools: kept.clone(),
        },
        kept,
    }
}

async fn read(area: &ProjectToolsArea, project: Option<&str>) -> Answer<ProjectToolsGetError> {
    let params = ProjectToolsGetParams {
        project_id: project.map(str::to_owned),
    };
    Handle::<ProjectToolsGet>::handle(area, &caller(), params).await
}

async fn set(
    area: &ProjectToolsArea,
    project: Option<&str>,
    tool: shapes::ProjectTool,
    way: ToolWaySelection,
) -> Answer<ProjectToolsSetError> {
    let params = ProjectToolsSetParams {
        request_id: "set".to_owned(),
        project_id: project.map(str::to_owned),
        tool,
        way,
    };
    Handle::<ProjectToolsSet>::handle(area, &caller(), params).await
}

async fn let_suggest(area: &ProjectToolsArea) -> Answer<ProjectToolsSetSuggestionsError> {
    let params = ProjectToolsSetSuggestionsParams {
        request_id: "let".to_owned(),
        on: false,
    };
    Handle::<ProjectToolsSetSuggestions>::handle(area, &caller(), params).await
}

async fn settle(
    area: &ProjectToolsArea,
    project: &str,
    view: &str,
    tools: &[shapes::ProjectTool],
) -> Answer<ProjectToolsAnswerSuggestionError> {
    let params = ProjectToolsAnswerSuggestionParams {
        request_id: "answer".to_owned(),
        project_id: project.to_owned(),
        view_id: view.to_owned(),
        tools: tools.to_vec(),
    };
    Handle::<ProjectToolsAnswerSuggestion>::handle(area, &caller(), params).await
}

fn sent<E>(answer: Answer<E>) -> Value {
    serde_json::to_value(answer.ok().expect("it is answered")).unwrap()
}

fn refused<E>(answer: Answer<E>) -> Refused<E> {
    answer.err().expect("it is refused")
}

#[tokio::test]
async fn spec_projtools_001_every_tool_and_way_is_answered_as_it_is_kept() {
    use shapes::ProjectTool::{Api, Database, Keys, Services};
    for (tool, name) in [
        (Services, "services"),
        (Keys, "keys"),
        (Database, "database"),
        (Api, "api"),
    ] {
        for (way, kept) in [
            (ToolWaySelection::Helps, Some("helps")),
            (ToolWaySelection::Always, Some("always")),
            (ToolWaySelection::Off, Some("off")),
            (ToolWaySelection::Default, None),
        ] {
            let setup = setup();
            let mut in_use = json!({
                "services": "helps", "keys": "helps", "database": "helps", "api": "helps",
            });
            in_use[name] = json!(kept.unwrap_or("helps"));
            let mut chosen = json!({});
            if let Some(kept) = kept {
                chosen[name] = json!(kept);
            }
            assert_eq!(
                sent(set(&setup.area, None, tool, way).await),
                json!({ "usual": chosen, "effective": in_use, "suggestions": true })
            );
        }
    }
}

#[tokio::test]
async fn spec_projtools_001_a_project_shows_both_levels_and_its_suggestion() {
    let setup = setup();
    let keys = shapes::ProjectTool::Keys;
    sent(set(&setup.area, None, keys, ToolWaySelection::Off).await);
    sent(set(&setup.area, Some(PROJECT), keys, ToolWaySelection::Always).await);
    assert_eq!(
        sent(let_suggest(&setup.area).await)["suggestions"],
        json!(false)
    );
    assert_eq!(
        sent(read(&setup.area, Some(PROJECT)).await),
        json!({
            "projectId": PROJECT,
            "usual": { "keys": "off" },
            "project": { "keys": "always" },
            "effective": {
                "services": "helps", "keys": "always", "database": "helps", "api": "helps",
            },
            "suggestions": false,
            "suggestion": {
                "viewId": view().to_string(),
                "state": "open",
                "tools": ["services", "keys"],
            },
        })
    );
}

#[tokio::test]
async fn spec_projtools_006_a_card_is_answered_once() {
    for (tools, state, left) in [
        (vec![shapes::ProjectTool::Keys], "added", json!(["keys"])),
        (vec![], "not_now", json!(["services", "keys"])),
    ] {
        let setup = setup();
        let shown = view().to_string();
        let answer = sent(settle(&setup.area, PROJECT, &shown, &tools).await);
        assert_eq!(
            answer["suggestion"],
            json!({ "viewId": shown, "state": state, "tools": left })
        );
        assert_eq!(
            refused(settle(&setup.area, PROJECT, &shown, &tools).await),
            Refused::Because(ProjectToolsAnswerSuggestionError::ViewChanged)
        );
    }
}

#[tokio::test]
async fn spec_projtools_002_a_change_names_the_person_and_the_request() {
    let setup = setup();
    let keys = shapes::ProjectTool::Keys;
    sent(set(&setup.area, None, keys, ToolWaySelection::Off).await);
    sent(let_suggest(&setup.area).await);
    sent(settle(&setup.area, PROJECT, &view().to_string(), &[keys]).await);
    let caller = caller();
    let changed = setup.kept.changed_by();
    assert_eq!(changed.len(), 3);
    for (by, request) in changed.into_iter().zip(["set", "let", "answer"]) {
        assert_eq!(&by.principal_id, caller.principal());
        assert_eq!(&by.organization_id, caller.organization());
        assert_eq!(by.surface_id, caller.credential().as_str());
        assert_eq!(by.action_id, request);
    }
}

#[tokio::test]
async fn spec_projtools_006_a_request_that_makes_no_sense_changes_nothing() {
    let setup = setup();
    let (area, view) = (&setup.area, view().to_string());
    let (api, off) = (shapes::ProjectTool::Api, ToolWaySelection::Off);
    let wrong = || SharedRefusal::InvalidRequest;
    let bad = Some("not-an-id");
    assert_eq!(refused(read(area, bad).await), Refused::Shared(wrong()));
    assert_eq!(
        refused(set(area, bad, api, off).await),
        Refused::Shared(wrong())
    );
    for (project, view, tools) in [
        ("not-an-id", view.as_str(), vec![]),
        (PROJECT, "not-a-view", vec![]),
        (PROJECT, view.as_str(), vec![api]),
    ] {
        assert_eq!(
            refused(settle(area, project, view, &tools).await),
            Refused::Shared(wrong())
        );
    }
    assert!(setup.kept.changed_by().is_empty());
}

#[tokio::test]
async fn spec_projtools_001_a_project_not_found() {
    let setup = setup();
    let other = "ch_cccccccccc";
    let (api, off) = (shapes::ProjectTool::Api, ToolWaySelection::Off);
    assert_eq!(
        refused(read(&setup.area, Some(other)).await),
        Refused::Because(ProjectToolsGetError::ProjectNotFound)
    );
    assert_eq!(
        refused(set(&setup.area, Some(other), api, off).await),
        Refused::Because(ProjectToolsSetError::ProjectNotFound)
    );
    assert_eq!(
        refused(settle(&setup.area, other, &view().to_string(), &[]).await),
        Refused::Because(ProjectToolsAnswerSuggestionError::ProjectNotFound)
    );
}

#[tokio::test]
async fn spec_projtools_002_a_lost_answer_says_it_may_have_happened() {
    let unavailable = || SharedRefusal::Unavailable;
    for (fault, happened) in [
        (ToolFault::Breaks, false),
        (ToolFault::LosesTheAnswer, true),
    ] {
        let setup = setup();
        let (area, view) = (&setup.area, view().to_string());
        let (api, off) = (shapes::ProjectTool::Api, ToolWaySelection::Off);
        for _ in 0..4 {
            setup.kept.next(fault);
        }
        assert_eq!(
            refused(set(area, None, api, off).await),
            Refused::UnknownShared(unavailable())
        );
        assert_eq!(
            refused(let_suggest(area).await),
            Refused::UnknownShared(unavailable())
        );
        assert_eq!(
            refused(settle(area, PROJECT, &view, &[]).await),
            Refused::UnknownShared(unavailable())
        );
        assert_eq!(
            refused(read(area, None).await),
            Refused::Shared(unavailable())
        );
        assert_eq!(!setup.kept.changed_by().is_empty(), happened);
    }
}

#[tokio::test]
async fn spec_projtools_001_a_gateway_without_chats_has_no_tools() {
    let area = ProjectToolsArea {
        tools: Arc::new(ServiceToolChoices(None)),
    };
    let unavailable = || SharedRefusal::Unavailable;
    let (api, off) = (shapes::ProjectTool::Api, ToolWaySelection::Off);
    assert_eq!(
        refused(read(&area, None).await),
        Refused::Shared(unavailable())
    );
    assert_eq!(
        refused(set(&area, None, api, off).await),
        Refused::Shared(unavailable())
    );
    assert_eq!(
        refused(let_suggest(&area).await),
        Refused::Shared(unavailable())
    );
    assert_eq!(
        refused(settle(&area, PROJECT, &view().to_string(), &[]).await),
        Refused::Shared(unavailable())
    );
}

#[test]
fn the_area_answers_its_four_methods() {
    let routes = setup().area.routes();
    for method in ["get", "set", "setSuggestions", "answerSuggestion"] {
        assert!(routes.answers(&format!("projectTools.{method}")));
    }
}
