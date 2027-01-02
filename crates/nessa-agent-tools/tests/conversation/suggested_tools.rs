use super::project_view::{by_report, error, Project};
use super::*;
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_auth_ports::domain::{GroupId, Owner, OwnerRef};
use nessa_conversation::application::{
    ConversationError, ConversationRepository, OwnerTransfer, SettingsChange, SettingsOutcome,
};
use nessa_conversation::domain::{
    ProjectTool, StoredTools, SuggestionStands, ToolSuggestion, ToolWay, TwinOf,
};
use serde_json::{json, Value};

fn both() -> Value {
    json!({"tools": ["services", "database"], "why": "It has a web server and a database."})
}

struct Desk {
    project: Project,
    lead: ConversationId,
}

impl Desk {
    async fn at_work() -> Self {
        let project = Project::at_work().await;
        let lead = project.lead.clone();
        Self { project, lead }
    }

    async fn suggests(&self, chat: &ConversationId, asked: Value) -> Value {
        self.project.call(chat, "suggest_tools", asked).await
    }

    async fn is_refused(&self, chat: &ConversationId, asked: Value, code: &str) {
        assert_eq!(error(&self.suggests(chat, asked).await), code);
    }

    async fn kept(&self) -> StoredTools {
        let channel = self.project.channel.id().clone();
        let service = &self.project.fixture.service;
        let by = caller("person", "look");
        service.tools(&by, Some(channel)).await.unwrap().stored
    }

    async fn answers(
        &self,
        view: ViewId,
        added: &[ProjectTool],
    ) -> Result<StoredTools, ConversationError> {
        let channel = self.project.channel.id().clone();
        let service = &self.project.fixture.service;
        let by = caller("person", "answer");
        service
            .answer_tool_suggestion(&by, channel, view, added.to_vec())
            .await
            .map(|settings| settings.stored)
    }

    async fn cards(&self, chat: &ConversationId) -> Vec<(String, Value)> {
        let service = &self.project.fixture.service;
        let view = service.read(chat.clone(), caller("person", "read")).await;
        let messages = view.unwrap().messages;
        let views = messages.iter().flat_map(|message| &message.views);
        views
            .map(|view| {
                let content = serde_json::to_value(view).unwrap();
                (view.view_id.clone(), content["tools"].clone())
            })
            .collect()
    }

    async fn may_suggest(&self, chat: &ConversationId) -> Vec<Value> {
        let offered = self.project.offered(chat).await;
        let tool = offered.iter().find(|tool| tool["name"] == "suggest_tools");
        tool.map_or_else(Vec::new, |tool| {
            let names = &tool["inputSchema"]["properties"]["tools"]["items"]["enum"];
            names.as_array().unwrap().clone()
        })
    }

    async fn sets(&self, tool: ProjectTool, way: ToolWay) {
        let service = &self.project.fixture.service;
        let by = caller("person", "set");
        service
            .set_tool_way(&by, None, tool, Some(way))
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn spec_projtools_005_an_agent_shows_one_card_for_a_project() {
    let mut desk = Desk::at_work().await;
    let all = json!(["services", "keys", "database", "api"]);
    assert_eq!(json!(desk.may_suggest(&desk.lead).await), all);

    let shown = desk.suggests(&desk.lead, both()).await;
    assert_eq!(shown, json!({"state": "shown"}));
    assert!(desk.project.last_audited().0);
    let asked = desk.kept().await.suggestion.unwrap();
    assert_eq!(asked.stands, SuggestionStands::Open);
    assert_eq!(asked.tools, [ProjectTool::Services, ProjectTool::Database]);
    let why = "It has a web server and a database.";
    assert_eq!(
        desk.cards(&desk.lead).await,
        [(
            asked.view.to_string(),
            json!({"names": ["services", "database"], "why": why})
        )]
    );

    assert!(desk.may_suggest(&desk.lead).await.is_empty());
    desk.is_refused(&desk.lead, both(), "asked_already").await;
    let _still_works = desk.project.finish.take();
    let channel = desk.project.channel.clone();
    let other = desk.project.chat(Some(&channel), "tidy up").await;
    desk.project.works(&other, "look around").await;
    desk.is_refused(&other, both(), "asked_already").await;
    assert_eq!(desk.cards(&other).await, []);
}

#[tokio::test]
async fn spec_projtools_005_two_chats_at_once_show_one_card() {
    let mut desk = Desk::at_work().await;
    let _still_works = desk.project.finish.take();
    let channel = desk.project.channel.clone();
    let other = desk.project.chat(Some(&channel), "tidy up").await;
    desk.project.works(&other, "look around").await;
    let (one, two) = tokio::join!(
        desk.suggests(&desk.lead, both()),
        desk.suggests(&other, both()),
    );
    let (shown, refused) = match one["state"] == "shown" {
        true => (one, two),
        false => (two, one),
    };
    assert_eq!(shown, json!({"state": "shown"}));
    assert_eq!(error(&refused), "asked_already");
    let cards = [desk.cards(&desk.lead).await, desk.cards(&other).await];
    assert_eq!(cards.concat().len(), 1);
}

#[tokio::test]
async fn spec_projtools_005_an_agent_suggests_only_what_the_person_left_open() {
    let desk = Desk::at_work().await;
    desk.sets(ProjectTool::Database, ToolWay::Off).await;
    desk.sets(ProjectTool::Keys, ToolWay::Always).await;
    let left = json!(["services", "api"]);
    assert_eq!(json!(desk.may_suggest(&desk.lead).await), left);
    desk.is_refused(&desk.lead, both(), "not_needed").await;
    for wrong in [
        json!({"tools": [], "why": "It has a web server."}),
        json!({"tools": ["services", "services"], "why": "It has a web server."}),
        json!({"tools": ["terminal"], "why": "It has a web server."}),
        json!({"tools": ["services"], "why": " "}),
        json!({"tools": ["services"], "why": "a".repeat(121)}),
        json!({"tools": ["services"]}),
    ] {
        desk.is_refused(&desk.lead, wrong, "invalid_request").await;
    }

    desk.sets(ProjectTool::Services, ToolWay::Off).await;
    desk.sets(ProjectTool::Api, ToolWay::Off).await;
    assert!(desk.may_suggest(&desk.lead).await.is_empty());
    desk.is_refused(&desk.lead, both(), "not_needed").await;
    assert_eq!(desk.kept().await.suggestion, None);
    assert_eq!(desk.cards(&desk.lead).await, []);
}

#[tokio::test]
async fn spec_projtools_005_an_agent_does_not_suggest_when_that_is_off() {
    let desk = Desk::at_work().await;
    let service = &desk.project.fixture.service;
    let by = caller("person", "quiet");
    service.set_tool_suggestions(&by, false).await.unwrap();
    assert!(desk.may_suggest(&desk.lead).await.is_empty());
    desk.is_refused(&desk.lead, both(), "turned_off").await;
    service.set_tool_suggestions(&by, true).await.unwrap();
    assert_eq!(desk.may_suggest(&desk.lead).await.len(), 4);
}

#[tokio::test]
async fn spec_projtools_005_only_in_a_project_of_the_person_and_in_their_turn() {
    let mut desk = Desk::at_work().await;
    let _still_works = desk.project.finish.take();
    let alone = desk.project.chat(None, "what is new").await;
    desk.project.works(&alone, "look around").await;
    assert!(desk.may_suggest(&alone).await.is_empty());
    desk.is_refused(&alone, both(), "not_here").await;

    let _still_works = desk.project.finish.take();
    let channel = desk.project.channel.clone();
    let woken = desk.project.chat(Some(&channel), "tidy up").await;
    let report = by_report(&desk.lead);
    desk.project.works_as(&woken, "a report", report).await;
    desk.is_refused(&woken, both(), "not_the_person").await;
    assert_eq!(desk.kept().await.suggestion, None);
}

#[tokio::test]
async fn spec_projtools_005_only_where_the_project_was_made() {
    let desk = Desk::at_work().await;
    let twin = TwinOf::new("laptop", desk.project.channel.id().clone()).unwrap();
    let asked = ChannelRequest {
        twin_of: Some(twin),
        ..request(None)
    };
    let (by, owner) = (caller("person", "twin"), caller("person", "twin").owner());
    let service = &desk.project.fixture.service;
    let made = service.create_channel(by, owner, "twin".into(), asked);
    let made = made.await.unwrap();
    let chat = made.coordinator_id();
    desk.project.opened(&chat, Some(&made)).await;
    assert!(desk.may_suggest(&chat).await.is_empty());
    assert_eq!(desk.may_suggest(&desk.lead).await.len(), 4);
}

#[tokio::test]
async fn spec_projtools_005_a_team_is_not_asked() {
    let desk = Desk::at_work().await;
    desk.sets(ProjectTool::Services, ToolWay::Off).await;
    let fixture = &desk.project.fixture;
    let moving = fixture.service.test_owner_moves_moving().await;
    let organization = OrganizationId::new("org").unwrap();
    let person = PrincipalId::new("person").unwrap();
    let transfer = OwnerTransfer {
        from: Owner::person(organization.clone(), person.clone()),
        to: Owner::new(organization, OwnerRef::Group(GroupId::new("team").unwrap())),
        initiator: person,
        surface: "panel".into(),
        action: "transfer".into(),
        at_ms: 1,
    };
    let moved = fixture.metadata.transfer(&desk.lead, &transfer, &moving);
    assert!(moved.await.unwrap());
    drop(moving);
    let told = fixture.service.tools_told(&desk.lead).await.unwrap();
    assert!(told.off.is_empty() && told.to_suggest.is_empty());
}

#[tokio::test]
async fn spec_projtools_006_the_person_adds_what_they_want_once() {
    let desk = Desk::at_work().await;
    desk.suggests(&desk.lead, both()).await;
    let view = desk.kept().await.suggestion.unwrap().view;
    let executions = &desk.project.fixture.source.factory.executions;
    let turns = executions.lock().unwrap().len();

    let unnamed = desk.answers(view, &[ProjectTool::Api]).await;
    assert!(matches!(unnamed, Err(ConversationError::InvalidInput)));
    let another = ViewId::from_bytes([9; 16]);
    let old = desk.answers(another, &[ProjectTool::Services]).await;
    assert!(matches!(old, Err(ConversationError::ViewChanged)));
    assert_eq!(desk.kept().await.way(ProjectTool::Services), ToolWay::Helps);

    let added = desk.answers(view, &[ProjectTool::Database]).await.unwrap();
    assert_eq!(added.way(ProjectTool::Database), ToolWay::Always);
    assert_eq!(added.way(ProjectTool::Services), ToolWay::Helps);
    assert_eq!(added.usual.get(ProjectTool::Database), None);
    let again = desk.answers(view, &[ProjectTool::Services]).await;
    assert!(matches!(again, Err(ConversationError::ViewChanged)));
    assert_eq!(executions.lock().unwrap().len(), turns);

    let records = desk.project.fixture.settings.records.lock().unwrap();
    let answers: Vec<_> = records
        .iter()
        .filter(|record| matches!(record.change, SettingsChange::ToolSuggestionAnswer { .. }))
        .map(|record| (&record.outcome, record.caller.action_id.as_str()))
        .collect();
    assert!(
        matches!(
            answers[..],
            [
                (SettingsOutcome::Requested, "answer"),
                (SettingsOutcome::Applied { .. }, "answer")
            ]
        ),
        "{answers:?}"
    );
}

#[tokio::test]
async fn spec_projtools_006_not_now_is_for_good() {
    let desk = Desk::at_work().await;
    desk.suggests(&desk.lead, both()).await;
    let view = desk.kept().await.suggestion.unwrap().view;
    let answered = desk.answers(view, &[]).await.unwrap();
    assert_eq!(answered.way(ProjectTool::Services), ToolWay::Helps);
    assert!(desk.may_suggest(&desk.lead).await.is_empty());
    desk.is_refused(&desk.lead, both(), "asked_already").await;
}

#[tokio::test]
async fn spec_projtools_006_only_the_person_settles_the_card() {
    let desk = Desk::at_work().await;
    desk.suggests(&desk.lead, both()).await;
    let view = desk.kept().await.suggestion.unwrap().view.to_string();
    let end = json!({"viewId": view, "ifRevision": 1, "end": true});
    let change = json!({
        "viewId": view, "ifRevision": 1,
        "kind": "message", "message": {"to": "Mia", "text": "Hi"}, "fallback": "Hi",
    });
    for write in [end, change] {
        let answer = desk.project.call(&desk.lead, "show_view", write).await;
        assert_eq!(error(&answer), "view_tools_stay");
    }
}

#[tokio::test]
async fn spec_projtools_007_a_card_that_could_not_be_shown_leaves_the_project_open() {
    let desk = Desk::at_work().await;
    for number in 0..4 {
        let figure = json!({"value": number.to_string(), "label": "Tests"});
        desk.project.call(&desk.lead, "show_number", figure).await;
    }
    desk.is_refused(&desk.lead, both(), "view_limit_reached")
        .await;
    assert_eq!(desk.kept().await.suggestion, None);
    assert_eq!(desk.may_suggest(&desk.lead).await.len(), 4);
}

#[tokio::test]
async fn spec_projtools_007_a_card_a_stopped_gateway_was_showing_can_be_answered_or_replaced() {
    for is_answered in [true, false] {
        let desk = Desk::at_work().await;
        let left = ToolSuggestion {
            view: ViewId::from_bytes([3; 16]),
            tools: vec![ProjectTool::Keys],
            stands: SuggestionStands::Showing,
        };
        let organization = OrganizationId::new("org").unwrap();
        let person = PrincipalId::new("person").unwrap();
        let channel = desk.project.channel.id().clone();
        let store = desk.project.fixture.tools();
        store
            .set_suggestion(&organization, &person, &channel, Some(left.clone()))
            .await
            .unwrap();
        if is_answered {
            let answered = desk.answers(left.view, &left.tools).await.unwrap();
            assert_eq!(answered.way(ProjectTool::Keys), ToolWay::Always);
            desk.is_refused(&desk.lead, both(), "asked_already").await;
        } else {
            let shown = desk.suggests(&desk.lead, both()).await;
            assert_eq!(shown, json!({"state": "shown"}));
            let old = desk.answers(left.view, &left.tools).await;
            assert!(matches!(old, Err(ConversationError::ViewChanged)));
        }
    }
}

#[tokio::test]
async fn spec_projtools_007_a_card_that_is_shown_and_not_saved_can_be_answered() {
    let desk = Desk::at_work().await;
    let records = desk.project.fixture.kept_in("records");
    let aside = desk.project.fixture.kept_in("aside");
    std::fs::rename(&records, &aside).unwrap();
    std::fs::write(&records, "not a folder").unwrap();
    desk.is_refused(&desk.lead, both(), "view_not_saved").await;
    std::fs::remove_file(&records).unwrap();
    std::fs::rename(&aside, &records).unwrap();

    let asked = desk.kept().await.suggestion.unwrap();
    assert_eq!(asked.stands, SuggestionStands::Showing);
    let next = json!({"value": "1", "label": "Tests"});
    desk.project.call(&desk.lead, "show_number", next).await;
    let shown = desk.cards(&desk.lead).await;
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[0].0, asked.view.to_string());
    assert_eq!(desk.may_suggest(&desk.lead).await.len(), 4);
    let answered = desk.answers(asked.view, &[ProjectTool::Services]).await;
    assert_eq!(
        answered.unwrap().way(ProjectTool::Services),
        ToolWay::Always
    );
    desk.is_refused(&desk.lead, both(), "asked_already").await;
}
