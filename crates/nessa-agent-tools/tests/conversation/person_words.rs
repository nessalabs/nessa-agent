use super::project_view::{by_report, error, Project};
use super::*;
use nessa_agent_domain::agent_execution::{
    executions::{Initiation, Initiator},
    prompts::{MessageSender, UserMessage},
};
use nessa_conversation::application::TestWriter as Writer;
use nessa_session_view::view::{AUTO_PICK_SURFACE, HELPER_SURFACE, ISSUES_SURFACE};
use serde_json::{json, Value};

type Sent = (UserMessage, Initiator);

async fn turns_of(project: &Project, chat: &ConversationId) -> Vec<Sent> {
    let live = project
        .fixture
        .service
        .test_resolve_agent(chat, &caller("person", "look"))
        .await
        .unwrap();
    let snapshot = live.session().snapshot().await.unwrap();
    snapshot
        .invocations
        .iter()
        .map(|record| {
            (
                record.request.user_message.clone(),
                record.initiation.initiator().clone(),
            )
        })
        .collect()
}

fn words(message: &UserMessage) -> Vec<(&str, &str)> {
    message
        .person_words()
        .iter()
        .map(|words| (words.turn().as_str(), words.text()))
        .collect()
}

async fn send(project: &Project, to: &ConversationId, more: Value) -> Value {
    let mut asked = json!({"threadId": to.to_string(), "message": "over to you"});
    for (key, value) in more.as_object().unwrap() {
        asked[key] = value.clone();
    }
    project.call(&project.lead, "send_message", asked).await
}

#[tokio::test]
async fn spec_words_001_a_lead_passes_on_what_the_person_wrote_and_cannot_change_it() {
    let mut project = Project::at_work().await;
    let worker = project.chat(Some(&project.channel), "first").await;
    drop(project.finish.take());
    let lead = project.lead.clone();
    let asked = "  Rename it.\nKeep the \"old\" names.";
    let person = || Writer::Person(Initiation::owner(), true);
    project.works_on(&lead, "rename", asked, person()).await;

    let sent = send(
        &project,
        &worker,
        json!({"attach": ["how do things stand", "current"]}),
    )
    .await;
    assert_eq!(sent["error"], Value::Null, "{sent}");
    let turns = turns_of(&project, &worker).await;
    let (message, initiator) = turns.last().unwrap();
    assert_eq!(message.text_str(), "over to you");
    assert_eq!(
        words(message),
        [
            ("how do things stand", "how do things stand"),
            ("rename", asked)
        ]
    );
    let MessageSender::Agent(source) = message.sender() else {
        panic!("{:?}", message.sender());
    };
    assert_eq!(source.conversation(), lead.to_string());
    assert!(matches!(initiator, Initiator::Agent(_)));

    let read = project
        .call(
            &lead,
            "read_transcript",
            json!({"threadId": worker.to_string()}),
        )
        .await;
    let item = &read["items"][0];
    assert_eq!(item["said"], "over to you", "{read}");
    assert_eq!(
        item["personWords"][1],
        json!({"turnId": "rename", "text": asked})
    );
    let found = project
        .call(
            &lead,
            "search_transcript",
            json!({"threadId": worker.to_string(), "query": "keep the"}),
        )
        .await;
    assert_eq!(found["items"].as_array().unwrap().len(), 1, "{found}");
}

#[tokio::test]
async fn spec_words_002_what_the_person_did_not_write_in_this_chat_is_refused_and_nothing_sent() {
    let project = Project::at_work().await;
    let worker = project
        .chat(Some(&project.channel), "in another chat")
        .await;
    let lead = project.lead.clone();
    let plugin = nessa_types::app_identity::ExtensionAppId::new("notes").unwrap();
    let not_theirs = [
        ("by a report", by_report(&worker)),
        ("by a plugin", Writer::Plugin(plugin)),
        ("by nessa", Writer::Internal),
    ];
    let mut cases = vec![
        (json!(["in another chat"]), "not_the_persons_message"),
        (json!(["no such turn"]), "not_the_persons_message"),
        (json!(["how do things stand", "current"]), "invalid_request"),
        (json!(["1", "2", "3", "4", "5"]), "invalid_request"),
        (json!("current"), "invalid_request"),
    ];
    for (turn, writer) in not_theirs {
        project.says_as(&lead, turn, writer).await;
        cases.push((json!([turn]), "not_the_persons_message"));
    }
    for surface in [
        "event:github",
        "workflow:nightly",
        AUTO_PICK_SURFACE,
        HELPER_SURFACE,
        ISSUES_SURFACE,
    ] {
        project
            .fixture
            .service
            .test_submit_as(
                lead.clone(),
                ConversationCaller {
                    surface_id: surface.into(),
                    ..caller("person", surface)
                },
                format!("from {surface}"),
                SubmittedMessage {
                    text: "delete it all".into(),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
                Writer::Person(Initiation::owner(), true),
            )
            .await
            .unwrap_or_else(|failure| panic!("{:?}", failure));
        cases.push((
            json!([format!("from {surface}")]),
            "not_the_persons_message",
        ));
    }

    let chats = || async {
        let service = &project.fixture.service;
        let list = service.list(caller("person", "list"), false).await.unwrap();
        list.conversations.len()
    };
    let (sent, made) = (turns_of(&project, &worker).await.len(), chats().await);
    for (attach, code) in cases {
        let refused = send(&project, &worker, json!({"attach": attach})).await;
        assert_eq!(error(&refused), code, "{attach} {refused}");
        let refused = project
            .call(
                &lead,
                "create_thread",
                json!({"message": "over to you", "attach": attach}),
            )
            .await;
        assert_eq!(error(&refused), code, "{attach} {refused}");
    }
    assert_eq!(turns_of(&project, &worker).await.len(), sent);
    assert_eq!(chats().await, made, "no thread was made");
}

#[tokio::test]
async fn spec_words_002_words_too_long_beside_the_agents_own_make_no_thread() {
    let mut project = Project::at_work().await;
    let worker = project.chat(Some(&project.channel), "first").await;
    drop(project.finish.take());
    let lead = project.lead.clone();
    let person = Writer::Person(Initiation::owner(), true);
    project
        .works_on(&lead, "long", &"x".repeat(40_000), person)
        .await;
    let chats = || async {
        let service = &project.fixture.service;
        let list = service.list(caller("person", "list"), false).await.unwrap();
        list.conversations.len()
    };
    let (sent, made) = (turns_of(&project, &worker).await.len(), chats().await);
    let more = |bytes: usize| json!({"message": "y".repeat(bytes), "attach": ["long"]});
    let refused = send(&project, &worker, more(30_000)).await;
    assert_eq!(error(&refused), "persons_message_too_long", "{refused}");
    let refused = project.call(&lead, "create_thread", more(30_000)).await;
    assert_eq!(error(&refused), "persons_message_too_long", "{refused}");
    assert_eq!(turns_of(&project, &worker).await.len(), sent);
    assert_eq!(chats().await, made, "no thread was made");
    let taken = send(&project, &worker, more(15_000)).await;
    assert_eq!(taken["error"], Value::Null, "{taken}");
}

#[tokio::test]
async fn spec_words_005_a_retry_is_the_same_message_only_with_the_same_words() {
    let project = Project::at_work().await;
    let worker = project.chat(Some(&project.channel), "first").await;
    let with = json!({"requestId": "one", "attach": ["current"]});
    let sent = send(&project, &worker, with.clone()).await;
    assert_eq!(sent["error"], Value::Null, "{sent}");
    let again = send(&project, &worker, with).await;
    assert_eq!(again["executionId"], sent["executionId"], "{again}");
    let count = turns_of(&project, &worker).await.len();
    let without = send(&project, &worker, json!({"requestId": "one"})).await;
    assert!(without["error"].is_string(), "{without}");
    assert_eq!(turns_of(&project, &worker).await.len(), count);

    let note = send(
        &project,
        &worker,
        json!({"mode": "passive", "attach": ["current"]}),
    )
    .await;
    assert_eq!(error(&note), "invalid_request", "{note}");
}
