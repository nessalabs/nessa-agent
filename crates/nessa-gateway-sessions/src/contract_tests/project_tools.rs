use async_trait::async_trait;
use nessa_agent_domain::agent_execution::prompts::ViewId;
use nessa_conversation::application::ConversationCaller;
use nessa_conversation::domain::{ChannelId, ProjectTool, SuggestionStands, ToolWay};

use crate::project_tools::{ToolChoices, ToolsFailed};

#[async_trait]
pub trait ProjectToolsHarness: Sync {
    fn person(&self, principal: &str, action_id: &str) -> ConversationCaller;

    fn tools(&self) -> &dyn ToolChoices;

    async fn channel(&self, owner: &ConversationCaller) -> ChannelId;

    async fn ask(
        &self,
        owner: &ConversationCaller,
        channel: &ChannelId,
        tools: &[ProjectTool],
    ) -> ViewId;

    fn changed_by(&self) -> Vec<ConversationCaller>;
}

pub async fn project_tools_contract(harness: &dyn ProjectToolsHarness) {
    nothing_chosen_shows_when_it_helps(harness).await;
    a_project_follows_the_usual_until_it_chooses(harness).await;
    a_choice_is_kept_once_under_who_made_it(harness).await;
    adding_settles_the_suggestion_and_shows_its_tools(harness).await;
    not_now_settles_the_suggestion_and_changes_no_tool(harness).await;
    a_project_that_is_not_theirs_is_not_found(harness).await;
}

async fn nothing_chosen_shows_when_it_helps(harness: &dyn ProjectToolsHarness) {
    let newcomer = harness.person("newcomer", "read");
    let settings = harness.tools().read(newcomer, None).await.expect("reads");
    assert_eq!(settings.scope.channel(), None);
    assert!(settings.stored.suggests);
    assert_eq!(settings.stored.suggestion, None);
    for tool in ProjectTool::ALL {
        assert_eq!(settings.stored.usual.get(tool), None);
        assert_eq!(settings.stored.way(tool), ToolWay::Helps);
    }
}

async fn a_project_follows_the_usual_until_it_chooses(harness: &dyn ProjectToolsHarness) {
    let owner = harness.person("person", "follow");
    let channel = harness.channel(&owner).await;
    let tool = ProjectTool::Database;
    let choose = |at: Option<&ChannelId>, way| {
        harness
            .tools()
            .choose(owner.clone(), at.cloned(), tool, way)
    };

    let usual = choose(None, Some(ToolWay::Off)).await.expect("keeps");
    assert_eq!(usual.stored.usual.get(tool), Some(ToolWay::Off));
    let read = harness
        .tools()
        .read(owner.clone(), Some(channel.clone()))
        .await
        .expect("reads");
    assert_eq!(read.scope.channel(), Some(&channel));
    assert_eq!(read.stored.channel.get(tool), None);
    assert_eq!(read.stored.way(tool), ToolWay::Off);
    assert_eq!(read.stored.way(ProjectTool::Services), ToolWay::Helps);

    let own = choose(Some(&channel), Some(ToolWay::Always)).await;
    assert_eq!(own.expect("keeps").stored.way(tool), ToolWay::Always);
    let back = choose(Some(&channel), None).await.expect("keeps");
    assert_eq!(back.stored.way(tool), ToolWay::Off);
    let usual = choose(None, None).await.expect("keeps");
    assert_eq!(usual.stored.way(tool), ToolWay::Helps);
}

async fn a_choice_is_kept_once_under_who_made_it(harness: &dyn ProjectToolsHarness) {
    let first = harness.person("chooser", "first");
    let again = harness.person("chooser", "again");
    let other = harness.person("neighbour", "read");
    let tools = harness.tools();
    let before = harness.changed_by().len();
    for by in [&first, &again] {
        let way = Some(ToolWay::Off);
        let kept = tools.choose(by.clone(), None, ProjectTool::Keys, way).await;
        let kept = kept.expect("keeps").stored;
        assert_eq!(kept.way(ProjectTool::Keys), ToolWay::Off);
        let quiet = tools.let_suggest(by.clone(), false).await.expect("keeps");
        assert!(!quiet.stored.suggests);
    }
    assert_eq!(harness.changed_by()[before..], [first.clone(), first]);
    let theirs = tools.read(other, None).await.expect("reads").stored;
    assert_eq!(theirs.way(ProjectTool::Keys), ToolWay::Helps);
    assert!(theirs.suggests);
}

async fn adding_settles_the_suggestion_and_shows_its_tools(harness: &dyn ProjectToolsHarness) {
    let owner = harness.person("person", "add");
    let channel = harness.channel(&owner).await;
    let asked = [ProjectTool::Services, ProjectTool::Keys];
    let view = harness.ask(&owner, &channel, &asked).await;
    let tools = harness.tools();
    let add = |view, added: &[ProjectTool]| {
        tools.answer(owner.clone(), channel.clone(), view, added.to_vec())
    };
    let before = harness.changed_by().len();

    let unnamed = add(view, &[ProjectTool::Api]).await;
    assert_eq!(unnamed, Err(ToolsFailed::NotNamed));
    let another = add(ViewId::from_bytes([9; 16]), &asked).await;
    assert_eq!(another, Err(ToolsFailed::NotAsked));
    assert_eq!(harness.changed_by().len(), before);

    let added = add(view, &[ProjectTool::Keys]).await.expect("adds").stored;
    assert_eq!(added.way(ProjectTool::Keys), ToolWay::Always);
    assert_eq!(added.way(ProjectTool::Services), ToolWay::Helps);
    let settled = added.suggestion.expect("it stays on record");
    assert_eq!(settled.stands, SuggestionStands::Added);
    assert_eq!(settled.tools, [ProjectTool::Keys]);

    assert_eq!(add(view, &[]).await, Err(ToolsFailed::NotAsked));
    assert_eq!(harness.changed_by()[before..], [owner.clone()]);
}

async fn not_now_settles_the_suggestion_and_changes_no_tool(harness: &dyn ProjectToolsHarness) {
    let owner = harness.person("person", "not-now");
    let channel = harness.channel(&owner).await;
    let asked = [ProjectTool::Services, ProjectTool::Api];
    let view = harness.ask(&owner, &channel, &asked).await;
    let answered = harness
        .tools()
        .answer(owner.clone(), channel.clone(), view, Vec::new())
        .await
        .expect("answers")
        .stored;
    let settled = answered.suggestion.clone().expect("it stays on record");
    assert_eq!(settled.stands, SuggestionStands::NotNow);
    assert_eq!(settled.tools, asked);
    for tool in asked {
        assert_eq!(answered.way(tool), ToolWay::Helps);
    }
    assert!(answered.to_suggest().is_empty());
}

async fn a_project_that_is_not_theirs_is_not_found(harness: &dyn ProjectToolsHarness) {
    let owner = harness.person("person", "own");
    let other = harness.person("other", "take");
    let channel = harness.channel(&owner).await;
    let view = harness.ask(&owner, &channel, &[ProjectTool::Api]).await;
    let nowhere = ChannelId::new("ch_aaaaaaaaaa").expect("an id");
    let default = ChannelId::new(ChannelId::DEFAULT).expect("an id");
    let tools = harness.tools();
    let before = harness.changed_by().len();
    let not_found = Err(ToolsFailed::ChannelNotFound);
    for (by, channel) in [(&other, &channel), (&owner, &nowhere), (&owner, &default)] {
        let at = || Some(channel.clone());
        assert_eq!(tools.read(by.clone(), at()).await, not_found);
        let way = Some(ToolWay::Off);
        let chose = tools.choose(by.clone(), at(), ProjectTool::Api, way).await;
        assert_eq!(chose, not_found);
        let added = vec![ProjectTool::Api];
        let answered = tools.answer(by.clone(), channel.clone(), view, added).await;
        assert_eq!(answered, not_found);
    }
    assert_eq!(harness.changed_by().len(), before);
}
