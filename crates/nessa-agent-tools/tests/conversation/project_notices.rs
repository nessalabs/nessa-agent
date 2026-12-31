use super::project_view::{by_report, Project};
use super::*;
use nessa_agent_domain::agent_execution::{
    executions::{
        AgentSource, ExecutionId, Initiation, Initiator, InvocationStage, SharedInitiator,
    },
    prompts::MessageSender,
};
use nessa_conversation::application::{
    project_notice_delivery_id_for_test, PersonMessage, PinnedStart, ProjectNoticeStore,
    TestWriter as Writer,
};
use nessa_conversation::domain::{ReplyStyle, StyleRole};
use nessa_session_view::view::{AUTO_PICK_SURFACE, HELPER_SURFACE, ISSUES_SURFACE};
use serde_json::Value;
use std::time::Duration;

const PAST_GATHERING: Duration = Duration::from_millis(3600);

struct Notice {
    entries: Vec<Value>,
    from: (String, String),
}

struct Watched {
    project: Project,
    store: Arc<dyn ProjectNoticeStore>,
}

impl Watched {
    async fn at_work() -> Self {
        Self::open(false, false).await
    }

    async fn owned() -> Self {
        Self::open(true, false).await
    }

    async fn owned_with_thread_reports() -> Self {
        Self::open(true, true).await
    }

    async fn open(owned: bool, thread_reports: bool) -> Self {
        let mut kept: Option<Arc<dyn ProjectNoticeStore>> = None;
        let project = Project::at_work_with(owned, |root| {
            let store: Arc<dyn ProjectNoticeStore> =
                Arc::new(LocalProjectNotices::open(&root.join("project-notices.sqlite3")).unwrap());
            kept = Some(store.clone());
            ConversationWiring {
                project_notices: Some(store),
                thread_reports: thread_reports.then(|| {
                    Arc::new(
                        LocalThreadReports::open(&root.join("thread-reports.sqlite3")).unwrap(),
                    )
                        as Arc<dyn nessa_conversation::application::ThreadReportStore>
                }),
                ..ConversationWiring::default()
            }
        })
        .await;
        Self {
            project,
            store: kept.unwrap(),
        }
    }

    async fn notices(&self) -> Vec<Notice> {
        notices_of(&self.project.fixture, &self.project.lead).await
    }

    async fn told(&self, count: usize) -> Vec<Notice> {
        tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                let notices = self.notices().await;
                if notices.len() >= count && self.waiting().await == 0 {
                    return notices;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the lead is told")
    }

    async fn waiting(&self) -> usize {
        self.store.waiting(&self.project.lead).await.unwrap().len()
    }

    async fn let_go(&self) {
        tokio::time::timeout(Duration::from_secs(30), async {
            while self.waiting().await > 0 {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("the notices are let go");
    }
}

async fn notices_of(fixture: &Fixture, lead: &ConversationId) -> Vec<Notice> {
    let agent = fixture
        .service
        .test_resolve_agent(lead, &caller("person", "look"))
        .await
        .unwrap();
    let snapshot = agent.session().snapshot().await.unwrap();
    snapshot
        .invocations
        .iter()
        .filter(|record| {
            record
                .request
                .user_message
                .text_str()
                .starts_with("[Project notice] ")
        })
        .map(|record| {
            assert!(matches!(record.initiation.initiator(), Initiator::Agent(_)));
            let MessageSender::Agent(source) = record.request.user_message.sender() else {
                panic!("{:?}", record.request.user_message.sender());
            };
            Notice {
                entries: record
                    .request
                    .user_message
                    .text_str()
                    .lines()
                    .skip(1)
                    .map(|line| serde_json::from_str(line).unwrap())
                    .collect(),
                from: (
                    source.conversation().to_owned(),
                    source.execution().as_str().to_owned(),
                ),
            }
        })
        .collect()
}

fn told_of(notice: &Notice) -> Vec<(&str, &str)> {
    notice
        .entries
        .iter()
        .map(|entry| {
            (
                entry["threadId"].as_str().unwrap(),
                entry["text"].as_str().unwrap(),
            )
        })
        .collect()
}

fn message(chat: &ConversationId, execution: &str) -> PersonMessage {
    PersonMessage {
        chat: chat.clone(),
        execution: execution.into(),
        caller: caller("person", execution),
    }
}

#[tokio::test]
async fn spec_notice_001_a_lead_is_told_once_it_is_free_of_all_the_person_wrote_elsewhere() {
    let mut watched = Watched::at_work().await;
    let channel = watched.project.channel.clone();
    let logo = watched
        .project
        .chat(Some(&channel), "use the old logo")
        .await;
    let long = format!("ship {}", "é".repeat(3000));
    let checkout = watched.project.chat(Some(&channel), "checkout").await;
    let first = watched.store.waiting(&watched.project.lead).await.unwrap();
    watched.store.settle(vec![first[1].id]).await.unwrap();
    watched
        .project
        .writes_as(
            &checkout,
            "ship",
            &long,
            Writer::Person(Initiation::owner(), true),
        )
        .await;
    tokio::time::sleep(PAST_GATHERING).await;
    assert!(watched.notices().await.is_empty(), "the lead is at work");
    assert_eq!(watched.waiting().await, 2);

    drop(watched.project.finish.take());
    let notices = watched.told(1).await;
    assert_eq!(notices.len(), 1, "both come in one turn");
    let notice = &notices[0];
    let (logo, checkout) = (logo.to_string(), checkout.to_string());
    let told = told_of(notice);
    assert_eq!(told[0], (logo.as_str(), "use the old logo"));
    assert_eq!(told[1].0, checkout);
    assert!(long.starts_with(told[1].1));
    assert_eq!(told.len(), 2, "no agent's reply is told");
    assert_eq!(notice.entries[0]["title"], "use the old logo");
    assert_eq!(notice.entries[0]["turnId"], "use the old logo");
    assert_eq!(notice.entries[0]["cut"], Value::Null);
    assert_eq!(notice.entries[1]["cut"], true);
    assert_eq!(notice.from, (checkout, "ship".to_owned()));
}

#[tokio::test]
async fn spec_notice_002_only_what_the_person_wrote_in_the_projects_other_chats_is_told() {
    let watched = Watched::at_work().await;
    let project = &watched.project;
    let service = &project.fixture.service;
    let elsewhere = project.fixture.channel("other", None).await;
    let other = project.chat(Some(&elsewhere), "another project").await;
    let loose = project.chat(None, "no project").await;
    let worker = project.chat(Some(&project.channel), "first").await;
    let first = watched.store.waiting(&project.lead).await.unwrap();
    assert_eq!(first.len(), 1);
    watched.store.settle(vec![first[0].id]).await.unwrap();

    project.says(&project.lead, "to the lead itself").await;
    project
        .says_as(&worker, "from the lead", by_report(&project.lead))
        .await;
    project
        .says_as(&worker, "from nessa", Writer::Internal)
        .await;
    let guest = Initiation::shared(SharedInitiator::new("bob").unwrap());
    let refused = service
        .test_submit_as(
            worker.clone(),
            caller("person", "from a guest"),
            "from a guest".into(),
            SubmittedMessage {
                text: "from a guest".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
            Writer::Person(guest, true),
        )
        .await;
    assert!(matches!(
        refused,
        Err(ConversationError::DrivePolicyUnenforceable)
    ));
    for surface in [
        "event:github",
        "workflow:nightly",
        AUTO_PICK_SURFACE,
        HELPER_SURFACE,
        ISSUES_SURFACE,
    ] {
        service
            .test_submit_as(
                worker.clone(),
                ConversationCaller {
                    surface_id: surface.into(),
                    ..caller("person", surface)
                },
                format!("from {surface}"),
                SubmittedMessage {
                    text: "a push".into(),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
                Writer::Person(Initiation::owner(), true),
            )
            .await
            .unwrap_or_else(|failure| panic!("{failure:?}"));
    }
    assert_eq!(watched.waiting().await, 0);
    for chat in [&other, &loose] {
        assert!(watched.store.waiting(chat).await.unwrap().is_empty());
    }
    let watchers = watched.store.watchers().await.unwrap();
    assert!(watchers
        .iter()
        .all(|watcher| *watcher == elsewhere.coordinator_id()));
}

#[tokio::test]
async fn spec_notice_003_what_the_lead_may_no_longer_read_is_let_go() {
    let mut watched = Watched::at_work().await;
    let channel = watched.project.channel.clone();
    let gone = watched.project.chat(Some(&channel), "delete me").await;
    let kept = watched.project.chat(Some(&channel), "keep me").await;
    assert_eq!(watched.waiting().await, 2);
    let service = watched.project.fixture.service.clone();
    let _ = service.delete(gone, caller("person", "delete")).await;
    drop(watched.project.finish.take());
    let notices = watched.told(1).await;
    let kept = kept.to_string();
    assert_eq!(told_of(&notices[0]), [(kept.as_str(), "keep me")]);

    watched.project.chat(Some(&channel), "too late").await;
    assert_eq!(watched.waiting().await, 1);
    service
        .set_channel_switch(
            &caller("person", "switch"),
            channel.id(),
            nessa_conversation::domain::ChannelSwitch::Coordinator,
            false,
        )
        .await
        .unwrap();
    watched.let_go().await;
    assert_eq!(watched.notices().await.len(), 1);
    watched.project.chat(Some(&channel), "nobody leads").await;
    assert_eq!(watched.waiting().await, 0);
}

#[tokio::test]
async fn spec_notice_003_a_lead_nobody_ever_wrote_to_is_not_started() {
    let watched = Watched::at_work().await;
    let project = &watched.project;
    let quiet = project.fixture.channel("quiet", None).await;
    project.chat(Some(&quiet), "just a chat").await;
    let lead = quiet.coordinator_id();
    let opened = project.fixture.source.asked.lock().unwrap().len();
    assert_eq!(watched.store.waiting(&lead).await.unwrap().len(), 1);
    tokio::time::timeout(Duration::from_secs(30), async {
        while !watched.store.waiting(&lead).await.unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(
        project.fixture.source.asked.lock().unwrap().len(),
        opened,
        "its agent stays unopened"
    );
}

#[tokio::test]
async fn spec_notice_004_after_a_restart_a_lead_is_told_what_it_was_not_and_nothing_twice() {
    let mut project = Project::at_work().await;
    let channel = project.channel.clone();
    let told = project.chat(Some(&channel), "already told").await;
    let not_told = project.chat(Some(&channel), "not told yet").await;
    drop(project.finish.take());
    let store = project.fixture.project_notices();
    for (chat, turn) in [
        (&told, "already told"),
        (&not_told, "not told yet"),
        (&told, "never admitted"),
    ] {
        store
            .save(&project.lead, &message(chat, turn))
            .await
            .unwrap();
    }
    let saved = store.waiting(&project.lead).await.unwrap();
    store
        .hand_over(vec![saved[0].id], "how do things stand")
        .await
        .unwrap();
    store
        .hand_over(vec![saved[1].id], "lost-with-the-crash")
        .await
        .unwrap();
    project.fixture = project
        .fixture
        .reopen_with(|_| ConversationWiring {
            project_notices: Some(store.clone()),
            ..ConversationWiring::default()
        })
        .await;
    let service = project.fixture.service.clone();
    assert_eq!(service.resume_project_notices().await.unwrap(), 1);
    let watched = Watched { project, store };
    let notices = watched.told(1).await;
    let not_told = not_told.to_string();
    assert_eq!(notices.len(), 1);
    assert_eq!(told_of(&notices[0]), [(not_told.as_str(), "not told yet")]);
}

#[tokio::test]
async fn spec_notice_001_the_newest_sixteen_are_told_and_the_rest_are_counted() {
    let mut watched = Watched::at_work().await;
    let channel = watched.project.channel.clone();
    let chat = watched.project.chat(Some(&channel), "message 0").await;
    for index in 1..18 {
        watched
            .project
            .writes_as(
                &chat,
                &format!("message {index}"),
                &format!("message {index}"),
                Writer::Person(Initiation::owner(), true),
            )
            .await;
    }
    assert_eq!(watched.waiting().await, 18);
    drop(watched.project.finish.take());
    let notices = watched.told(1).await;
    assert_eq!(notices.len(), 1);
    let entries = &notices[0].entries;
    assert_eq!(entries[0]["earlierMessagesLeftOut"], 2);
    assert_eq!(entries.len(), 17);
    assert_eq!(entries[1]["text"], "message 2");
    assert_eq!(entries[16]["text"], "message 17");
}

#[tokio::test]
async fn spec_notice_001_a_message_still_being_sent_is_told_once_its_chat_has_it() {
    let mut watched = Watched::at_work().await;
    let channel = watched.project.channel.clone();
    let chat = watched.project.chat(Some(&channel), "first").await;
    let service = watched.project.fixture.service.clone();
    let being_sent = service
        .test_person_writes(message(&chat, "slow"))
        .await
        .unwrap();
    drop(watched.project.finish.take());
    tokio::time::timeout(Duration::from_secs(30), async {
        while watched.notices().await.is_empty() || watched.waiting().await > 1 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    tokio::time::sleep(PAST_GATHERING).await;
    assert_eq!(watched.waiting().await, 1);
    assert_eq!(watched.notices().await.len(), 1);

    watched.project.says(&chat, "slow").await;
    drop(being_sent);
    let notices = watched.told(2).await;
    assert_eq!(notices.len(), 2);
    let chat = chat.to_string();
    assert_eq!(told_of(&notices[1]), [(chat.as_str(), "slow")]);
}

#[tokio::test]
async fn spec_notice_003_a_message_taken_back_is_let_go() {
    let mut watched = Watched::owned().await;
    let lead_is_done = watched.project.finish.take();
    let channel = watched.project.channel.clone();
    let service = watched.project.fixture.service.clone();
    let chat = watched.project.chat(Some(&channel), "keep this").await;
    watched.project.works(&chat, "a long job").await;
    watched.project.says(&chat, "take this back").await;
    assert_eq!(watched.waiting().await, 3);
    service
        .stop_command(
            service.commands().unwrap(),
            chat.clone(),
            caller("person", "take back"),
            "take this back".into(),
        )
        .await
        .unwrap();
    drop(lead_is_done);
    let notices = watched.told(1).await;
    let told: Vec<_> = told_of(&notices[0]).iter().map(|told| told.1).collect();
    assert_eq!(told, ["keep this", "a long job"]);
}

#[tokio::test]
async fn spec_notice_003_a_lead_that_shows_everything_is_told_nothing() {
    let watched = Watched::at_work().await;
    let project = &watched.project;
    let service = &project.fixture.service;
    let early = project.fixture.channel("early", None).await;
    let lead = early.coordinator_id();
    project
        .fixture
        .reply_styles()
        .pin(
            &lead,
            PinnedStart {
                role: StyleRole::Coordinator,
                style: ReplyStyle::Plain,
                job: Some("the job of an older Nessa".into()),
                steps: None,
                effort: None,
                saved: None,
            },
        )
        .await
        .unwrap();
    service
        .create(
            lead.clone(),
            caller("person", "open early"),
            RequestedConversation {
                channel: Some(early.id().clone()),
                ..RequestedConversation::default()
            },
        )
        .await
        .unwrap();
    project.says(&lead, "hello").await;
    project.chat(Some(&early), "just a chat").await;
    assert_eq!(watched.store.waiting(&lead).await.unwrap().len(), 1);
    tokio::time::timeout(Duration::from_secs(30), async {
        while !watched.store.waiting(&lead).await.unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert!(notices_of(&project.fixture, &lead).await.is_empty());
}

#[tokio::test]
async fn spec_notice_005_a_stopped_lead_is_told_nothing_until_the_person_writes_to_it() {
    let mut watched = Watched::owned().await;
    let channel = watched.project.channel.clone();
    let lead = watched.project.lead.clone();
    let service = watched.project.fixture.service.clone();
    let commands = service.commands().unwrap();
    watched
        .project
        .chat(Some(&channel), "use the old logo")
        .await;
    service
        .stop_command(
            commands.clone(),
            lead.clone(),
            caller("person", "stop"),
            "how do things stand".into(),
        )
        .await
        .unwrap();
    drop(watched.project.finish.take());
    tokio::time::sleep(PAST_GATHERING).await;
    assert!(watched.notices().await.is_empty());
    assert_eq!(watched.waiting().await, 1);

    service
        .submit_command(
            commands,
            lead,
            caller("person", "go on"),
            Initiation::owner(),
            false,
            "go on".into(),
            SubmittedMessage {
                text: "go on".into(),
                ..SubmittedMessage::default()
            },
            SubmissionMode::Queue,
        )
        .await
        .unwrap();
    assert_eq!(watched.told(1).await.len(), 1);
}

#[tokio::test]
async fn spec_notice_005_a_stop_withdraws_a_notice_that_waits_in_the_leads_queue() {
    let mut watched = Watched::owned_with_thread_reports().await;
    let lead = watched.project.lead.clone();
    let service = watched.project.fixture.service.clone();
    let chat = new_id();
    let delivery = project_notice_delivery_id_for_test(&lead, &chat.to_string(), "their turn");
    let source =
        AgentSource::new(chat.to_string(), ExecutionId::new("their turn").unwrap()).unwrap();
    watched
        .project
        .writes_as(
            &lead,
            &delivery,
            "[Project notice] {}",
            Writer::Relayed {
                source,
                _admission: Arc::new(Arc::new(tokio::sync::Mutex::new(())).lock_owned().await),
            },
        )
        .await;
    service
        .stop_command(
            service.commands().unwrap(),
            lead.clone(),
            caller("person", "stop"),
            "how do things stand".into(),
        )
        .await
        .unwrap();
    drop(watched.project.finish.take());
    let agent = service
        .test_resolve_agent(&lead, &caller("person", "look"))
        .await
        .unwrap();
    let snapshot = agent.session().snapshot().await.unwrap();
    let notice = snapshot
        .invocations
        .iter()
        .find(|record| record.request.execution_id.as_str() == delivery)
        .unwrap();
    assert_eq!(
        notice.scheduling.last().unwrap().stage,
        InvocationStage::Cancelled
    );
}
