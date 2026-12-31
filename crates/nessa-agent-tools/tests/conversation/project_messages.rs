use super::project_view::{by_report, error, Project};
use super::*;
use nessa_agent_domain::agent_execution::{
    executions::{AgentSource, ExecutionId, Initiation, Initiator},
    prompts::MessageSender,
};
use nessa_conversation::application::{
    project_notice_delivery_id_for_test as delivery_id, TestWriter as Writer,
    MOST_TURNS_WITHOUT_PERSON,
};
use serde_json::{json, Value};

impl Project {
    async fn woken(&mut self, id: &ConversationId, turn: &str, by: Writer) {
        drop(self.finish.take());
        self.works_as(id, turn, by).await;
    }

    async fn sends(&self, from: &ConversationId, to: &ConversationId, more: Value) -> Value {
        let mut asked = json!({"threadId": to.to_string(), "message": "the API changed"});
        for (key, value) in more.as_object().unwrap() {
            asked[key] = value.clone();
        }
        self.call(from, "send_message", asked).await
    }

    async fn received(&self, chat: &ConversationId) -> Vec<(String, Initiator, MessageSender)> {
        let agent = self
            .fixture
            .service
            .test_resolve_agent(chat, &caller("person", "look"))
            .await
            .unwrap();
        let snapshot = agent.session().snapshot().await.unwrap();
        snapshot
            .invocations
            .iter()
            .map(|record| {
                (
                    record.request.user_message.text_str().to_owned(),
                    record.initiation.initiator().clone(),
                    record.request.user_message.sender().clone(),
                )
            })
            .collect()
    }
}

#[tokio::test]
async fn spec_steer_001_a_lead_a_report_woke_messages_its_projects_other_chats_as_itself() {
    let mut project = Project::at_work().await;
    let api = project.chat(Some(&project.channel), "build the API").await;
    let page = project.chat(Some(&project.channel), "build the page").await;
    let lead = project.lead.clone();
    project
        .woken(&lead, "the API is done", by_report(&api))
        .await;

    let sent = project.sends(&lead, &page, json!({})).await;
    assert_eq!(sent["error"], Value::Null, "{sent}");
    assert_eq!(sent["reportsBack"], true, "{sent}");
    assert_eq!(
        project.last_audited(),
        (
            true,
            vec![
                "owner.read_turns".to_owned(),
                "owner.message_project".to_owned()
            ],
            None
        )
    );
    let received = project.received(&page).await;
    let (text, initiator, sender) = received.last().unwrap();
    assert_eq!(text, "the API changed");
    assert!(matches!(initiator, Initiator::Agent(from) if from.conversation() == lead.to_string()));
    assert!(
        matches!(sender, MessageSender::Agent(from) if from.conversation() == lead.to_string())
    );

    let noted = project
        .sends(&lead, &page, json!({"mode": "passive"}))
        .await;
    assert_eq!(noted["error"], Value::Null, "{noted}");
    assert_eq!(project.received(&page).await.len(), received.len());
}

#[tokio::test]
async fn spec_steer_002_only_the_lead_and_only_to_other_chats_of_its_project() {
    let mut project = Project::at_work().await;
    let api = project.chat(Some(&project.channel), "build the API").await;
    let page = project.chat(Some(&project.channel), "build the page").await;
    let other = project.fixture.channel("website", None).await;
    let elsewhere = project.chat(Some(&other), "another project").await;
    let loose = project.chat(None, "in no project").await;
    let lead = project.lead.clone();
    project
        .woken(&lead, "the API is done", by_report(&api))
        .await;

    for target in [&elsewhere, &loose, &lead] {
        let before = project.received(target).await.len();
        let refused = project.sends(&lead, target, json!({})).await;
        assert_eq!(error(&refused), "session_not_found", "{refused}");
        assert_eq!(project.received(target).await.len(), before);
    }
    let words = json!({"attach": ["how do things stand"]});
    for target in [&elsewhere, &new_id()] {
        let refused = project.sends(&lead, target, words.clone()).await;
        assert_eq!(error(&refused), "session_not_found", "{refused}");
    }
    for (tool, arguments, code) in [
        (
            "create_thread",
            json!({"message": "more work"}),
            "session_not_found",
        ),
        (
            "subscribe",
            json!({"threadId": page.to_string()}),
            "session_not_found",
        ),
        (
            "stop_thread",
            json!({"threadId": page.to_string()}),
            "session_not_found",
        ),
        (
            "close_thread",
            json!({"threadId": page.to_string()}),
            "not_your_thread",
        ),
    ] {
        let refused = project.call(&lead, tool, arguments).await;
        assert_eq!(error(&refused), code, "{tool} {refused}");
    }

    project.woken(&api, "carry on", by_report(&lead)).await;
    let before = project.received(&page).await.len();
    let refused = project.sends(&api, &page, json!({})).await;
    assert_eq!(error(&refused), "session_not_found", "{refused}");
    assert_eq!(project.received(&page).await.len(), before);
}

#[tokio::test]
async fn spec_steer_002_a_project_whose_lead_is_off_has_no_lead_to_message_it() {
    let mut project = Project::at_work().await;
    let page = project.chat(Some(&project.channel), "build the page").await;
    let lead = project.lead.clone();
    project.woken(&lead, "a report", by_report(&page)).await;
    project
        .fixture
        .service
        .set_channel_switch(
            &caller("person", "switch"),
            project.channel.id(),
            nessa_conversation::domain::ChannelSwitch::Coordinator,
            false,
        )
        .await
        .unwrap();
    let refused = project.sends(&lead, &page, json!({})).await;
    assert_eq!(error(&refused), "session_not_found", "{refused}");
}

#[tokio::test]
async fn spec_steer_002_a_lead_switched_off_during_its_call_sends_nothing() {
    let mut project = Project::at_work().await;
    let page = project.chat(Some(&project.channel), "build the page").await;
    let lead = project.lead.clone();
    project.woken(&lead, "a report", by_report(&page)).await;
    let service = &project.fixture.service;
    let (_stop, stopped) = tokio::sync::watch::channel(false);
    let source = service
        .admit_agent_message(
            lead.clone(),
            "held".into(),
            page.clone(),
            nessa_conversation::application::AgentToolRequest {
                logical: "held".into(),
                command: "held".into(),
            },
            false,
            stopped,
        )
        .await
        .unwrap();
    service
        .test_check_project_message(&source, &page)
        .await
        .unwrap();
    service
        .set_channel_switch(
            &caller("person", "switch"),
            project.channel.id(),
            nessa_conversation::domain::ChannelSwitch::Coordinator,
            false,
        )
        .await
        .unwrap();
    let before = project.received(&page).await.len();
    let noted = service
        .leave_agent_note(&source, page.clone(), "too late".into())
        .await;
    assert!(matches!(noted, Err(ConversationError::NotFound)));
    let sent = service
        .submit_agent_command(
            service.commands().unwrap(),
            page.clone(),
            source,
            "held-turn".into(),
            nessa_conversation::application::SubmittedMessage {
                text: "too late".into(),
                ..Default::default()
            },
            nessa_conversation::application::SubmissionMode::Queue,
        )
        .await;
    assert!(sent.is_err());
    assert_eq!(project.received(&page).await.len(), before);
}

#[tokio::test]
async fn spec_steer_003_it_passes_on_no_words_of_the_persons() {
    let mut project = Project::at_work().await;
    let page = project.chat(Some(&project.channel), "build the page").await;
    let lead = project.lead.clone();
    project.woken(&lead, "a report", by_report(&page)).await;
    let before = project.received(&page).await.len();
    let words = json!({"attach": ["how do things stand"]});
    let refused = project.sends(&lead, &page, words).await;
    assert_eq!(error(&refused), "own_words_only", "{refused}");
    assert_eq!(project.received(&page).await.len(), before);
    assert_eq!(
        project.last_audited(),
        (
            false,
            vec!["agent.message_project_own_words".to_owned()],
            Some("own_words_only".to_owned())
        )
    );
}

#[tokio::test]
async fn spec_steer_004_after_ten_turns_without_the_person_it_waits_for_them() {
    let mut project = Project::at_work().await;
    let page = project.chat(Some(&project.channel), "build the page").await;
    let lead = project.lead.clone();
    for turn in 1..=MOST_TURNS_WITHOUT_PERSON {
        project
            .woken(&lead, &format!("report {turn}"), by_report(&page))
            .await;
    }
    for behind in 1..=3 {
        project
            .says_as(&lead, &format!("behind {behind}"), by_report(&page))
            .await;
    }
    let sent = project.sends(&lead, &page, json!({})).await;
    assert_eq!(sent["error"], Value::Null, "{sent}");

    project
        .woken(&lead, "one report more", by_report(&page))
        .await;
    let before = project.received(&page).await.len();
    let refused = project.sends(&lead, &page, json!({})).await;
    assert_eq!(error(&refused), "waits_for_person", "{refused}");
    assert_eq!(project.received(&page).await.len(), before);
    let (allowed, _, reason) = project.last_audited();
    assert_eq!(
        (allowed, reason.as_deref()),
        (false, Some("waits_for_person"))
    );

    let person = Writer::Person(Initiation::owner(), true);
    project.woken(&lead, "carry on", person).await;
    project
        .woken(&lead, "a report after it", by_report(&page))
        .await;
    let sent = project.sends(&lead, &page, json!({})).await;
    assert_eq!(sent["error"], Value::Null, "{sent}");
}

#[tokio::test]
async fn spec_steer_004_a_notice_of_what_the_person_wrote_elsewhere_counts_as_the_person() {
    let mut project = Project::at_work().await;
    let page = project.chat(Some(&project.channel), "build the page").await;
    let lead = project.lead.clone();
    for turn in 1..=MOST_TURNS_WITHOUT_PERSON {
        project
            .woken(&lead, &format!("report {turn}"), by_report(&page))
            .await;
    }
    let from = page.to_string();
    let wrote = Writer::Agent(
        AgentSource::new(from.clone(), ExecutionId::new("build the page").unwrap()).unwrap(),
    );
    let notice = delivery_id(&lead, &from, "build the page");
    project.woken(&lead, &notice, wrote).await;
    let sent = project.sends(&lead, &page, json!({})).await;
    assert_eq!(sent["error"], Value::Null, "{sent}");
}
