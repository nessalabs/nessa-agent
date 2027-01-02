use super::*;
use nessa_agent_domain::agent_execution::{
    executions::{AgentSource, ExecutionId, Initiation},
    sessions::SessionId,
};
use nessa_agent_tools::conversation_tools::ConversationTools;
use nessa_conversation::application::TestWriter as Writer;
use nessa_conversation::application::{AgentToolAuditRecord, ConversationSummaries};
use nessa_mcp_servers::application::BuiltInServer;
use nessa_session_view::domain::ConversationSummary;
use nessa_session_view::view::{
    ConversationPublishAccess, ConversationPublishAsk, ConversationPublishKind, OwnerAsk,
};
use serde_json::{json, Value};

#[derive(Default)]
struct RecordedTools(Mutex<Vec<AgentToolAuditRecord>>);

impl nessa_conversation::application::AgentToolAudit for RecordedTools {
    fn record(
        &self,
        record: AgentToolAuditRecord,
    ) -> nessa_conversation::application::ConversationFuture<'_, ()> {
        self.0.lock().unwrap().push(record);
        Box::pin(async { Ok(()) })
    }
}

pub(super) struct Project {
    pub(super) fixture: Fixture,
    tools: Arc<ConversationTools>,
    audit: Arc<RecordedTools>,
    pub(super) channel: Channel,
    pub(super) lead: ConversationId,
    calls: std::sync::atomic::AtomicUsize,
    pub(super) finish: Option<tokio::sync::oneshot::Sender<()>>,
}

impl Project {
    pub(super) async fn at_work() -> Self {
        Self::at_work_with(false, |_| ConversationWiring::default()).await
    }

    pub(super) async fn at_work_with(
        owned: bool,
        extra: impl FnOnce(&std::path::Path) -> ConversationWiring,
    ) -> Self {
        let audit = Arc::new(RecordedTools::default());
        let build = |root: &std::path::Path| {
            let mut wiring = extra(root);
            wiring.agent_tool_audit = Some(audit.clone());
            wiring
        };
        let fixture = if owned {
            Fixture::owned_with(build).await
        } else {
            Fixture::with_wiring(build)
        };
        let tools =
            ConversationTools::new(Arc::new(nessa_types::agents::AgentRegistry::compiled()));
        tools.attach(fixture.service.clone());
        let channel = fixture.channel("payments", None).await;
        let lead = channel.coordinator_id();
        let mut project = Self {
            fixture,
            tools,
            audit,
            channel,
            lead: lead.clone(),
            calls: std::sync::atomic::AtomicUsize::new(0),
            finish: None,
        };
        project.opened(&lead, Some(&project.channel.clone())).await;
        project.works(&lead, "how do things stand").await;
        project
    }

    pub(super) async fn opened(&self, id: &ConversationId, channel: Option<&Channel>) {
        self.fixture
            .service
            .create(
                id.clone(),
                caller("person", "open"),
                RequestedConversation {
                    channel: channel.map(|channel| channel.id().clone()),
                    ..RequestedConversation::default()
                },
            )
            .await
            .unwrap();
    }

    pub(super) async fn says(&self, id: &ConversationId, text: &str) {
        self.says_as(id, text, Writer::Person(Initiation::owner(), true))
            .await;
    }

    pub(super) async fn says_as(&self, id: &ConversationId, text: &str, writer: Writer) {
        self.writes_as(id, text, text, writer).await;
    }

    pub(super) async fn writes_as(
        &self,
        id: &ConversationId,
        turn: &str,
        text: &str,
        writer: Writer,
    ) {
        self.fixture
            .service
            .test_submit_as(
                id.clone(),
                caller("person", turn),
                turn.to_owned(),
                SubmittedMessage {
                    text: text.to_owned(),
                    ..SubmittedMessage::default()
                },
                SubmissionMode::Queue,
                writer,
            )
            .await
            .unwrap_or_else(|failure| panic!("{:?}", failure));
    }

    pub(super) async fn works(&mut self, id: &ConversationId, text: &str) {
        self.works_as(id, text, Writer::Person(Initiation::owner(), true))
            .await;
    }

    pub(super) async fn works_as(&mut self, id: &ConversationId, text: &str, writer: Writer) {
        self.works_on(id, text, text, writer).await;
    }

    pub(super) async fn works_on(
        &mut self,
        id: &ConversationId,
        turn: &str,
        text: &str,
        writer: Writer,
    ) {
        let factory = &self.fixture.source.factory;
        let before = factory.executions.lock().unwrap().len();
        let (finish, gate) = tokio::sync::oneshot::channel();
        *factory.execution_gate.lock().unwrap() = Some(gate);
        self.writes_as(id, turn, text, writer).await;
        tokio::time::timeout(std::time::Duration::from_secs(30), async {
            while factory.executions.lock().unwrap().len() == before {
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
        self.finish = Some(finish);
    }

    pub(super) async fn chat(&self, channel: Option<&Channel>, text: &str) -> ConversationId {
        let id = new_id();
        self.opened(&id, channel).await;
        self.says(&id, text).await;
        let service = &self.fixture.service;
        tokio::time::timeout(std::time::Duration::from_secs(30), async {
            let replied = format!("Response: {text}");
            loop {
                let list = service.list(caller("person", "list"), false).await.unwrap();
                if list.conversations.iter().any(|row| {
                    row.conversation_id == id.to_string()
                        && row.preview.as_deref() == Some(replied.as_str())
                }) {
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
        id
    }

    pub(super) async fn call(&self, chat: &ConversationId, tool: &str, arguments: Value) -> Value {
        let call = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (_stop, stopped) = tokio::sync::watch::channel(false);
        self.tools
            .call(
                &SessionId::new(chat.to_string()).unwrap(),
                format!("call-{call}"),
                tool.to_owned(),
                arguments,
                stopped,
            )
            .await
            .result["structuredContent"]
            .clone()
    }

    pub(super) async fn offered(&self, chat: &ConversationId) -> Vec<Value> {
        let session = SessionId::new(chat.to_string()).unwrap();
        self.tools.offered(&session).await
    }

    pub(super) fn last_audited(&self) -> (bool, Vec<String>, Option<String>) {
        let records = self.audit.0.lock().unwrap();
        let last = records.last().unwrap();
        (last.allowed, last.policies.clone(), last.reason.clone())
    }

    async fn listed(&self, arguments: Value) -> Vec<(String, String)> {
        let answer = self.call(&self.lead, "list_threads", arguments).await;
        answer["threads"]
            .as_array()
            .unwrap_or_else(|| panic!("{answer}"))
            .iter()
            .map(|row| {
                let id = ConversationId::new(row["threadId"].as_str().unwrap()).unwrap();
                assert_eq!(row["link"], id.address());
                (
                    row["threadId"].as_str().unwrap().to_owned(),
                    row["state"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }

    async fn asks(&self, chat: &ConversationId, screening: bool) {
        let summaries: &dyn ConversationSummaries = self.fixture.metadata.as_ref();
        let before = summaries.load(chat).await.unwrap().unwrap();
        let ask: OwnerAsk = serde_json::from_value(json!({
            "askId": uuid::Uuid::new_v4().simple().to_string(),
            "question": "Ship it now?",
            "choices": [
                {"label": "Ship", "consequence": "It goes out."},
                {"label": "Wait", "consequence": "It stays."},
            ],
            "recommended": 0,
            "reason": "It is ready.",
            "askedAtMs": before.updated_at_ms(),
            "askedOf": "person",
        }))
        .unwrap();
        let ask = OwnerAsk {
            shown_at_ms: (!screening).then_some(before.updated_at_ms()),
            screening_deadline_ms: screening.then_some(u64::MAX / 4096),
            ..ask
        };
        let next = ConversationSummary::after_asking(Some(&before), ask);
        summaries
            .record(chat, next, self.channel.id().as_str(), None)
            .await
            .unwrap();
    }

    fn opens(&self) -> usize {
        self.fixture.source.asked.lock().unwrap().len()
    }
}

pub(super) fn by_report(of: &ConversationId) -> Writer {
    Writer::Agent(AgentSource::new(of.to_string(), ExecutionId::new("its-turn").unwrap()).unwrap())
}

pub(super) fn error(answer: &Value) -> &str {
    answer["error"]
        .as_str()
        .unwrap_or_else(|| panic!("{answer}"))
        .split(':')
        .next()
        .unwrap()
}

fn row(id: &ConversationId, state: &str) -> (String, String) {
    (id.to_string(), state.to_owned())
}

#[tokio::test]
async fn spec_pview_001_the_lead_lists_its_projects_chats_and_their_states() {
    let project = Project::at_work().await;
    let in_it = Some(&project.channel);
    let quiet = project.chat(in_it, "sort the invoices").await;
    let asking = project.chat(in_it, "ship the checkout").await;
    project.asks(&asking, false).await;
    let screened = project.chat(in_it, "pick a color").await;
    project.asks(&screened, true).await;
    let put_away = project.chat(in_it, "old work").await;
    project
        .fixture
        .service
        .archive(put_away.clone(), caller("person", "archive"), true)
        .await
        .unwrap();
    project.opened(&new_id(), in_it).await;
    let elsewhere = project.fixture.channel("other", None).await;
    project.chat(Some(&elsewhere), "another project").await;
    project.chat(None, "no project").await;

    let opened = project.opens();
    let listed = project.listed(json!({})).await;
    assert_eq!(
        listed[..2],
        [row(&asking, "waiting"), row(&project.lead, "working")]
    );
    let mut rest = listed[2..].to_vec();
    rest.sort();
    let mut idle = vec![row(&quiet, "idle"), row(&screened, "idle")];
    idle.sort();
    assert_eq!(rest, idle);
    assert_eq!(project.opens(), opened, "a listing opens no agent");

    assert_eq!(
        project.listed(json!({"state": "waiting"})).await,
        [row(&asking, "waiting")]
    );
    assert_eq!(
        project.listed(json!({"state": "archived"})).await,
        [row(&put_away, "archived")]
    );
    assert_eq!(
        project.listed(json!({"includeArchived": true})).await.len(),
        5
    );

    let whole = project
        .call(&project.lead, "list_threads", json!({"limit": 2}))
        .await;
    assert_eq!(whole["leftOut"], 2);
    assert_eq!(whole["project"]["projectId"], project.channel.id().as_str());
    assert_eq!(whole["threads"][0]["questions"], json!(["Ship it now?"]));
    assert_eq!(whole["threads"][0]["title"], "ship the checkout");
    assert_eq!(whole["threads"][0]["you"], Value::Null);
    assert_eq!(whole["threads"][1]["you"], true);
    assert!(whole["threads"][1]["workingSinceMs"].is_u64(), "{whole}");
    let audited = project.audit.0.lock().unwrap().last().unwrap().clone();
    assert_eq!(
        (audited.source, audited.target, audited.allowed),
        (project.lead.clone(), None, true)
    );
    assert!(audited.policies.contains(&"owner.read_project".to_owned()));
}

#[tokio::test]
async fn spec_pview_003_a_chat_that_does_not_lead_reads_only_itself() {
    let mut project = Project::at_work().await;
    let in_it = project.channel.clone();
    let quiet = project.chat(Some(&in_it), "sort the invoices").await;
    let worker = project.chat(Some(&in_it), "first").await;
    let _lead_goes_on = project.finish.take();
    project.works(&worker, "second").await;

    let refused = project.call(&worker, "list_threads", json!({})).await;
    assert!(refused["error"]
        .as_str()
        .unwrap()
        .starts_with("not_the_lead"));
    let audited = project.audit.0.lock().unwrap().last().unwrap().clone();
    assert_eq!((audited.source, audited.allowed), (worker.clone(), false));
    for tool in ["read_transcript", "search_transcript"] {
        let mut asked = json!({"threadId": quiet.to_string()});
        if tool == "search_transcript" {
            asked["query"] = json!("invoices");
        }
        let refused = project.call(&worker, tool, asked).await;
        assert!(
            refused["error"]
                .as_str()
                .unwrap()
                .starts_with("not_in_your_project"),
            "{refused}"
        );
    }
    let own = project
        .call(
            &worker,
            "read_transcript",
            json!({"threadId": worker.to_string()}),
        )
        .await;
    assert_eq!(own["items"][0]["said"], "second", "{own}");
}

#[tokio::test]
async fn spec_thread_017_turns_hand_out_their_link() {
    let mut project = Project::at_work().await;
    let in_it = project.channel.clone();
    let worker = project.chat(Some(&in_it), "first").await;
    let _lead_goes_on = project.finish.take();
    project.works(&worker, "second").await;

    let own = project.call(&worker, "read_transcript", json!({})).await;
    let turn = own["items"][0]["turnId"].as_str().unwrap();
    assert_eq!(
        own["items"][0]["link"],
        worker.turn_address(turn, false),
        "{own}"
    );
    let found = project
        .call(&worker, "search_transcript", json!({"query": "first"}))
        .await;
    let earlier = &found["items"][0];
    let replied = earlier["reply"]
        .as_str()
        .is_some_and(|reply| !reply.is_empty());
    assert_eq!(
        earlier["link"],
        worker.turn_address(earlier["turnId"].as_str().unwrap(), replied),
        "{found}"
    );
}

#[tokio::test]
async fn spec_pview_003_a_lead_reads_no_chat_outside_its_project() {
    let project = Project::at_work().await;
    let elsewhere = project.fixture.channel("other", None).await;
    let quiet = project
        .chat(Some(&project.channel), "sort the invoices")
        .await;
    let deleted = project.chat(Some(&project.channel), "gone").await;
    let _ = project
        .fixture
        .service
        .delete(deleted.clone(), caller("person", "delete"))
        .await;
    let outside = [
        project.chat(Some(&elsewhere), "another project").await,
        project.chat(None, "no project").await,
        deleted,
        new_id(),
    ];
    for chat in &outside {
        let refused = project
            .call(
                &project.lead,
                "read_transcript",
                json!({"threadId": chat.to_string()}),
            )
            .await;
        assert!(
            refused["error"]
                .as_str()
                .unwrap()
                .starts_with("not_in_your_project"),
            "{refused}"
        );
    }
    assert_eq!(project.listed(json!({})).await.len(), 2);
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
    let refused = project.call(&project.lead, "list_threads", json!({})).await;
    assert!(refused["error"]
        .as_str()
        .unwrap()
        .starts_with("not_the_lead"));
    let refused = project
        .call(
            &project.lead,
            "read_transcript",
            json!({"threadId": quiet.to_string()}),
        )
        .await;
    assert_eq!(error(&refused), "not_in_your_project");
}

#[tokio::test]
async fn spec_pview_003_a_turn_a_report_started_reads_the_project_too() {
    let mut project = Project::at_work().await;
    let quiet = project
        .chat(Some(&project.channel), "sort the invoices")
        .await;
    drop(project.finish.take());
    let lead = project.lead.clone();
    project
        .works_as(&lead, "the invoices are sorted", by_report(&quiet))
        .await;

    let said = project.call(&lead, "whoami", json!({})).await;
    assert_eq!(said["ownerStartedTurn"], false, "{said}");
    assert_eq!(project.listed(json!({})).await.len(), 2);
    let read = project
        .call(
            &lead,
            "read_transcript",
            json!({"threadId": quiet.to_string()}),
        )
        .await;
    assert_eq!(read["items"][0]["said"], "sort the invoices", "{read}");
}

#[tokio::test]
async fn spec_pview_005_someone_a_chat_is_shared_with_is_not_told_its_project() {
    let project = Project::at_work().await;
    let quiet = project
        .chat(Some(&project.channel), "sort the invoices")
        .await;
    let service = &project.fixture.service;
    let own = caller("person", "whoami");
    let told = service.project_told(&quiet, &own).await.unwrap().unwrap();
    assert_eq!(told.lead.as_ref(), Some(&project.lead));
    let through_a_share = ConversationCaller {
        person: Some(PrincipalId::new("kai").unwrap()),
        ..own
    };
    assert_eq!(
        service
            .project_told(&quiet, &through_a_share)
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn spec_pview_003_a_lead_switched_off_during_its_call_reads_nothing_more() {
    let project = Project::at_work().await;
    let quiet = project
        .chat(Some(&project.channel), "sort the invoices")
        .await;
    let service = &project.fixture.service;
    let (_stop, stopped) = tokio::sync::watch::channel(false);
    let source = service
        .admit_agent_tool(
            project.lead.clone(),
            "held".into(),
            "list_threads".into(),
            None,
            nessa_conversation::application::AgentToolRequest {
                logical: "held".into(),
                command: "held".into(),
            },
            stopped,
        )
        .await
        .unwrap();
    service.check_project_read(&source, &quiet).await.unwrap();
    let asked = nessa_conversation::application::ProjectThreadsAsked {
        state: None,
        archived: false,
        limit: 1,
    };
    let gathering = service.test_lock_conversations().await;
    let mut under_way = std::pin::pin!(service.project_threads(&source, asked));
    let moment = std::time::Duration::from_millis(300);
    assert!(tokio::time::timeout(moment, &mut under_way).await.is_err());
    service
        .set_channel_switch(
            &caller("person", "switch"),
            project.channel.id(),
            nessa_conversation::domain::ChannelSwitch::Coordinator,
            false,
        )
        .await
        .unwrap();
    drop(gathering);
    assert!(matches!(under_way.await, Err(ConversationError::NotFound)));
    assert!(matches!(
        service.check_project_read(&source, &quiet).await,
        Err(ConversationError::NotFound)
    ));
    assert!(matches!(
        service.project_threads(&source, asked).await,
        Err(ConversationError::NotFound)
    ));
}

#[tokio::test]
async fn spec_pview_003_a_chat_deleted_during_a_listing_is_left_out_of_it() {
    let project = Project::at_work().await;
    let gone = project
        .chat(Some(&project.channel), "sort the invoices")
        .await;
    let service = &project.fixture.service;
    let (_stop, stopped) = tokio::sync::watch::channel(false);
    let source = service
        .admit_agent_tool(
            project.lead.clone(),
            "held".into(),
            "list_threads".into(),
            None,
            nessa_conversation::application::AgentToolRequest {
                logical: "held".into(),
                command: "held".into(),
            },
            stopped,
        )
        .await
        .unwrap();
    let asked = nessa_conversation::application::ProjectThreadsAsked {
        state: None,
        archived: true,
        limit: 50,
    };
    let gathering = service.test_lock_conversations().await;
    let mut under_way = std::pin::pin!(service.project_threads(&source, asked));
    let moment = std::time::Duration::from_millis(300);
    assert!(tokio::time::timeout(moment, &mut under_way).await.is_err());
    let mut deletion = std::pin::pin!(service.delete(gone.clone(), caller("person", "delete")));
    let deleting = async {
        loop {
            let record =
                nessa_conversation::application::load_conversation(service.test_metadata(), &gone)
                    .await
                    .unwrap();
            if record.is_none_or(|record| record.deletion().is_some()) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        tokio::select! {
            () = deleting => {}
            _ = &mut deletion => {}
        }
    })
    .await
    .unwrap();
    drop(gathering);
    let listed = under_way.await.unwrap();
    let ids: Vec<_> = listed.threads.into_iter().map(|each| each.id).collect();
    assert_eq!(ids, std::slice::from_ref(&project.lead));
}

#[tokio::test]
async fn spec_pview_001_a_chat_whose_agent_waits_for_a_review_waits_on_the_person() {
    let project = Project::at_work().await;
    let quiet = project
        .chat(Some(&project.channel), "publish the plan")
        .await;
    let reviews = project
        .fixture
        .service
        .test_live_app_reviews(&quiet)
        .await
        .unwrap();
    let epoch = project
        .fixture
        .service
        .test_live_app_epoch(&quiet)
        .await
        .unwrap();
    let _review = reviews
        .open_publish(
            epoch,
            "review".into(),
            &nessa_conversation::application::McpAppRef {
                execution_id: "publish the plan".into(),
                tool_id: "call".into(),
                instance_id: "nessa".into(),
            },
            "nessa",
            ConversationPublishAsk {
                artifact_id: "a".into(),
                version: 1,
                title: "plan.md".into(),
                kind: ConversationPublishKind::Doc,
                access: ConversationPublishAccess::Public,
                name: None,
                together: false,
                page_id: None,
                url: None,
                taken_down: false,
                note: None,
            },
        )
        .unwrap();
    assert_eq!(
        project.listed(json!({})).await,
        [row(&quiet, "waiting"), row(&project.lead, "working")]
    );
}

#[tokio::test]
async fn spec_pview_004_the_lead_reads_and_searches_a_chat_of_its_project() {
    let project = Project::at_work().await;
    let quiet = project
        .chat(Some(&project.channel), "sort the invoices")
        .await;
    let opened = project.opens();
    for (tool, asked) in [
        ("read_transcript", json!({"threadId": quiet.to_string()})),
        (
            "search_transcript",
            json!({"threadId": quiet.to_string(), "query": "INVOICES"}),
        ),
    ] {
        let read = project.call(&project.lead, tool, asked).await;
        assert_eq!(read["items"][0]["said"], "sort the invoices", "{read}");
        let audited = project.audit.0.lock().unwrap().last().unwrap().clone();
        assert_eq!(audited.target.as_ref(), Some(&quiet));
        assert_eq!(audited.source, project.lead);
        assert!(audited.allowed);
        assert!(audited.policies.contains(&"owner.read_project".to_owned()));
    }
    assert_eq!(project.opens(), opened);
    for wrong in [
        json!({"threadId": 4}),
        json!({"threadId": "x"}),
        json!({"threadId": null}),
    ] {
        let refused = project.call(&project.lead, "read_transcript", wrong).await;
        assert_eq!(refused["error"], "invalid_request");
    }
    let outside = new_id();
    project
        .call(
            &project.lead,
            "read_transcript",
            json!({"threadId": outside.to_string()}),
        )
        .await;
    let audited = project.audit.0.lock().unwrap().last().unwrap().clone();
    assert_eq!((audited.target, audited.allowed), (Some(outside), false));
}

#[tokio::test]
async fn spec_pview_005_an_agent_is_told_its_project_and_who_leads_it() {
    let mut project = Project::at_work().await;
    let said = project.call(&project.lead, "whoami", json!({})).await;
    assert_eq!(
        said["project"],
        json!({
            "projectId": project.channel.id().as_str(),
            "name": "design-review",
            "leads": true,
            "leadThreadId": project.lead.to_string(),
        })
    );
    assert_eq!(said["ownerStartedTurn"], true);
    let loose = new_id();
    project.opened(&loose, None).await;
    let _lead_goes_on = project.finish.take();
    project.works(&loose, "alone").await;
    let said = project.call(&loose, "whoami", json!({})).await;
    assert_eq!(said["sessionId"], loose.to_string());
    assert_eq!(said["project"], Value::Null);
}
