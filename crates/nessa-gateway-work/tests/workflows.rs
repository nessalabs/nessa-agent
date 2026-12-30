use std::sync::{atomic::Ordering, Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_auth_ports::domain::{OrganizationId, PrincipalId};
use nessa_conversation::application::{
    AgentToolAudit, AgentToolAuditRecord, AppHoldings, ChannelStore, ChannelsWiring,
    ConversationCaller, ConversationDependencies, ConversationFuture, ConversationLimits,
    ConversationService, ConversationWiring, RequestedConversation, SubmissionMode,
    SubmittedMessage, TurnOrigin,
};
use nessa_conversation::domain::{
    Channel, ChannelDefaults, ChannelFolder, ChannelId, ChannelName, ChannelNotes, ChannelParts,
    ChannelPath, ChannelResources,
};
use nessa_conversation_stores::conversation_test_support::{self, ProviderFactory};
use nessa_conversation_stores::infrastructure::{LocalChannelFolders, LocalChannelStore};
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{AdmittedAs, LaneSizes, Lanes, Refusal, WayIn};
use nessa_gateway_work::workflows::{
    ServiceAgents, ServiceMakers, ShownWorkflows, WorkflowTools, WorkflowsArea,
};
use nessa_mcp_servers::application::BuiltInServer;
use nessa_session_store::RecordStorage;
use nessa_session_view::domain::{ConversationApprovalMode, ConversationId, ConversationModelId};
use nessa_types::{agents::AgentId, app_identity::ExtensionAppId, app_rights::PluginRight};
use nessa_workflows::application::{
    Asker, Keep, Makers, ScriptWork, Scripts, StepProblem, StepWork, StoreProblem, WorkflowParts,
    Workflows,
};
use nessa_workflows::domain::{workflow::StepId, By, Owner, WorkflowId};
use nessa_workflows_keel::{
    in_background, KeelEngine, KeelTimes, SqlWorkflows, WallClock, WorkflowDatabase,
};
use serde_json::{json, Value};
use tokio::sync::{oneshot, watch};

struct Literal;

#[async_trait]
impl Scripts for Literal {
    async fn run(&self, work: ScriptWork) -> Result<Value, StepProblem> {
        serde_json::from_str(&work.code).map_err(|_| StepProblem::ScriptThrew(work.code))
    }
}

struct Anyone(ServiceMakers);

#[async_trait]
impl Makers for Anyone {
    async fn may_start(&self, _: &Owner, _: &str) -> Result<bool, StoreProblem> {
        Ok(true)
    }

    async fn may_ask_in(
        &self,
        owner: &Owner,
        maker: &str,
        session: &str,
    ) -> Result<bool, StoreProblem> {
        self.0.may_ask_in(owner, maker, session).await
    }
}

#[derive(Default)]
struct Audit(Mutex<Vec<AgentToolAuditRecord>>);

impl AgentToolAudit for Audit {
    fn record(&self, record: AgentToolAuditRecord) -> ConversationFuture<'_, ()> {
        self.0.lock().unwrap().push(record);
        Box::pin(async { Ok(()) })
    }
}

struct Installed(u8);

impl AppHoldings for Installed {
    fn holds<'a>(&'a self, _: &'a PrincipalId) -> ConversationFuture<'a, Vec<PluginRight>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn project_of<'a>(&'a self, app: &'a PrincipalId) -> ConversationFuture<'a, Option<ChannelId>> {
        assert_eq!(app.as_str(), PLUGIN);
        let project = ChannelId::from_random([self.0; 10]);
        Box::pin(async move { Ok(Some(project)) })
    }
}

struct Lab {
    _folder: tempfile::TempDir,
    provider: Arc<ProviderFactory>,
    service: Arc<ConversationService>,
    tools: Arc<WorkflowTools>,
    audit: Arc<Audit>,
    shown: ShownWorkflows,
    area: WayIn<StandInWire>,
}

fn lab() -> Lab {
    lab_with_projects(None).0
}

fn lab_with_projects(installed_in: Option<u8>) -> (Lab, Option<Arc<LocalChannelStore>>) {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    let commands = Arc::new(RecordStorage::new(root.join("records")).unwrap());
    let audit = Arc::new(Audit::default());
    let (channels, channels_wiring, app_holdings) = match installed_in {
        Some(installed_in) => {
            let channels =
                Arc::new(LocalChannelStore::open(&root.join("channels.sqlite3")).unwrap());
            let folders = Arc::new(LocalChannelFolders::new(&root, None).unwrap());
            (
                Some(channels.clone()),
                Some(ChannelsWiring {
                    store: channels,
                    folders,
                }),
                Some(Arc::new(Installed(installed_in)) as Arc<dyn AppHoldings>),
            )
        }
        None => (None, None, None),
    };
    let provider = Arc::new(ProviderFactory::default());
    let repository = Arc::new(conversation_test_support::MemoryRepository::default());
    let execution_audit =
        Arc::new(conversation_test_support::RecordingModeExecutionAudit::default());
    let mode_audit = Arc::new(conversation_test_support::RecordingModeAudit::default());
    let service = ConversationService::with_wiring(
        ConversationDependencies {
            input_files: None,
            access_policy: conversation_test_support::access_policy(),
            agents: conversation_test_support::mode_agents(provider.clone(), execution_audit),
            storage: Arc::new(nessa_session_store::InMemoryStorage::new()),
            metadata: repository,
            mode_audit,
            creation_audit: Arc::new(conversation_test_support::AcceptingCreationAudit),
            file_link_audit: Arc::new(conversation_test_support::RecordingFileLinkAudit::default()),
            turn_origin_audit: Arc::new(
                conversation_test_support::RecordingTurnOriginAudit::default(),
            ),
            deletion_audit: Arc::new(conversation_test_support::AcceptingDeletionAudit),
            attachments: None,
            summaries: Arc::new(conversation_test_support::MemorySummaries::default()),
            listing: Arc::new(conversation_test_support::Unlisted),
            provider_sessions: conversation_test_support::claude_erasers(),
            deletion_budgets: conversation_test_support::DELETION_BUDGETS,
            message_commit_clock: Arc::new(
                nessa_agent_ports::agent_execution::sessions::RuntimeMessageCommitClock::new(),
            ),
            clock: Arc::new(conversation_test_support::TestClock),
            environment: nessa_conversation_stores::infrastructure::in_process_environment().into(),
        },
        ConversationLimits {
            max_input_bytes: 8192,
            ..ConversationLimits::default()
        },
        None,
        ConversationWiring {
            commands: Some(commands),
            agent_tool_audit: Some(audit.clone()),
            app_holdings,
            channels: channels_wiring,
            chat_parts: Some(nessa_conversation::application::ChatPartsWiring::disabled()),
            ..ConversationWiring::default()
        },
    )
    .unwrap();
    let service = Arc::new(service);
    let database = WorkflowDatabase::open(&root.join("workflows.sqlite3")).unwrap();
    let store = Arc::new(SqlWorkflows::new(database.clone()));
    let agents = Arc::new(ServiceAgents::new(service.clone()));
    let work = StepWork {
        store: store.clone(),
        scripts: Arc::new(Literal),
        agents: agents.clone(),
    };
    let workflows = Workflows::new(WorkflowParts {
        store,
        engine: Arc::new(KeelEngine::new(database, work)),
        agents,
        scripts: Arc::new(Literal),
        times: Arc::new(KeelTimes::new(Arc::new(WallClock))),
        makers: Arc::new(Anyone(ServiceMakers(service.clone()))),
        in_background,
    });
    let due = workflows.clone();
    tokio::spawn(async move { due.keep_time().await });
    let tools = WorkflowTools::new();
    tools.attach(service.clone(), workflows.clone());
    let shown = ShownWorkflows(workflows.clone());
    let workflows = Some(workflows);
    (
        Lab {
            _folder: folder,
            provider,
            service,
            tools,
            audit,
            shown,
            area: WayIn::new(WorkflowsArea { workflows }.routes(), StandInWire::default()),
        },
        channels,
    )
}

fn step(id: &str, kind: &str) -> Value {
    json!({ "stepId": id, "name": id, "kind": kind })
}

fn form() -> Value {
    let mut write = step("write", "agent");
    write["text"] = "Write a kind reply".into();
    let mut sure = step("sure", "ask");
    sure["text"] = "Send it?".into();
    sure["place"] = json!({ "x": 520, "y": -70 });
    let mut sum = step("sum", "script");
    sum["code"] = "{\"sent\":true}".into();
    json!({
        "name": "Refunds",
        "steps": [step("start", "start"), write, sure, sum, step("stop", "stop")],
        "links": [
            { "from": "start", "to": "write" },
            { "from": "write", "to": "sure" },
            { "from": "sure", "to": "sum", "when": "yes" },
            { "from": "sure", "to": "stop", "when": "no" },
        ],
    })
}

fn owned_by(person: &str) -> Owner {
    Owner {
        organization: "org".into(),
        person: person.into(),
    }
}

fn app(id: &str, person: &str) -> AdmittedAs {
    AdmittedAs::App {
        app: ExtensionAppId::new(id).unwrap(),
        person: PrincipalId::new(person).unwrap(),
        project: None,
    }
}

impl Lab {
    async fn told(&self, admits: AdmittedAs, who: &str, method: &str, params: Value) -> Told {
        let ends = Arc::new(KeptEnds::default());
        let session = person(who, "org");
        let request = self
            .area
            .request(method, "frame".into(), params, connected(session), ends)
            .expect("the area has the method");
        let lanes = Lanes::new(LaneSizes {
            requests: 1,
            controls: 1,
            record_reads: 1,
            upload_begins: 1,
            artifact_reads: 1,
            change_reads: 1,
            deletions: 1,
        });
        let admitted = self.area.admit(&lanes, request).expect("a free lane");
        let mut gate = StandInGate::default();
        gate.admits = Some(admits);
        self.area.answer(admitted, &gate).await
    }

    async fn call(&self, method: &str, params: Value) -> Value {
        match self.told(AdmittedAs::Owner, "owner", method, params).await {
            Told::Answer(answer) => answer,
            Told::Refusal(refusal) => panic!("{method} was refused: {refusal:?}"),
        }
    }

    async fn refusal(&self, method: &str, params: Value) -> Refusal {
        match self.told(AdmittedAs::Owner, "owner", method, params).await {
            Told::Refusal(refusal) => refusal,
            Told::Answer(answer) => panic!("{method} was answered: {answer}"),
        }
    }

    async fn started(&self) {
        let saved = json!({
            "requestId": "r1", "workflowId": "refunds", "form": form(), "ifRevision": 0,
        });
        let saved = self.call("workflows.save", saved).await;
        assert_eq!(saved, json!({ "revision": 1, "gaps": [] }));
        let begun = self.call("workflowRuns.start", start("run")).await;
        assert_eq!(begun["standing"], "running");
    }

    async fn until(&self, seen: impl Fn(&Value) -> bool) -> Value {
        let mut changes = self.shown.changes();
        let looked = async {
            loop {
                let run = self.shown.run(&owned_by("owner"), "run").await.unwrap();
                if seen(&run) {
                    return run;
                }
                changes.changed().await.unwrap();
            }
        };
        match tokio::time::timeout(Duration::from_secs(20), looked).await {
            Ok(run) => run,
            Err(_) => {
                let run = json!({ "runId": "run" });
                panic!("never seen: {}", self.call("workflowRuns.get", run).await)
            }
        }
    }
}

struct Writer<'a> {
    lab: &'a Lab,
    session: SessionId,
    turn: oneshot::Sender<()>,
}

impl Lab {
    async fn writer(&self) -> Writer<'_> {
        self.provider.turn_cancel.store(true, Ordering::SeqCst);
        let (turn, gate) = oneshot::channel();
        *self.provider.execution_gate.lock().unwrap() = Some(gate);
        self.started().await;
        let going = |run: &Value| at(run, "write")["sessionId"].is_string();
        let run = self.until(going).await;
        let session = at(&run, "write")["sessionId"].as_str().unwrap();
        let begun = async {
            while self.provider.executions.lock().unwrap().is_empty() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let begun = tokio::time::timeout(Duration::from_secs(20), begun).await;
        begun.expect("the agent works");
        Writer {
            lab: self,
            session: SessionId::new(session).unwrap(),
            turn,
        }
    }
}

fn caller(action: &str) -> ConversationCaller {
    ConversationCaller {
        organization_id: OrganizationId::new("org").unwrap(),
        principal_id: PrincipalId::new("owner").unwrap(),
        surface_id: "surface".into(),
        action_id: action.into(),
        person: None,
    }
}

impl Lab {
    async fn chat(&self) -> Writer<'_> {
        let (turn, gate) = oneshot::channel();
        *self.provider.execution_gate.lock().unwrap() = Some(gate);
        let id = ConversationId::new(&uuid::Uuid::new_v4().to_string()).unwrap();
        let asked = RequestedConversation::default();
        let made = self.service.create(id.clone(), caller("open"), asked).await;
        made.unwrap();
        let message = SubmittedMessage {
            text: "Watch the build".into(),
            ..SubmittedMessage::default()
        };
        let (mode, name) = (SubmissionMode::Queue, "typed".to_owned());
        let sent = self
            .service
            .submit(id.clone(), caller("ask"), name, message, mode);
        sent.await.unwrap();
        self.asked(1).await;
        Writer {
            lab: self,
            session: SessionId::new(id.to_string()).unwrap(),
            turn,
        }
    }

    async fn asked(&self, count: usize) {
        let asked = async {
            while self.provider.executions.lock().unwrap().len() < count {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        let asked = tokio::time::timeout(Duration::from_secs(20), asked).await;
        asked.expect("the agent is asked");
    }

    async fn kept(&self) -> Vec<Value> {
        let listed = self.call("workflows.list", json!({})).await;
        listed["items"].as_array().unwrap().clone()
    }

    async fn until_kept(&self, count: usize) {
        let mut changes = self.shown.changes();
        let left = async {
            while self.kept().await.len() != count {
                changes.changed().await.unwrap();
            }
        };
        let left = tokio::time::timeout(Duration::from_secs(20), left).await;
        left.expect("as many workflows");
    }
}

fn soon(ms: u64) -> String {
    let at = std::time::SystemTime::now() + Duration::from_millis(ms);
    chrono::DateTime::<chrono::Utc>::from(at).to_rfc3339()
}

impl Writer<'_> {
    async fn uses(&self, call: &str, tool: &str, arguments: Value) -> (Value, bool) {
        let (_going, stop) = watch::channel(false);
        let answer = self
            .lab
            .tools
            .call(&self.session, call.into(), tool.into(), arguments, stop);
        let answer = json!(answer.await.result);
        let told = answer["content"][0]["text"].as_str().unwrap();
        (
            serde_json::from_str(told).unwrap(),
            answer["isError"] == true,
        )
    }
}

fn start(run: &str) -> Value {
    json!({
        "requestId": "r2", "runId": run, "workflowId": "refunds", "ifRevision": 1,
        "inputJson": "{\"amount\":84}",
    })
}

fn at<'a>(run: &'a Value, step: &str) -> &'a Value {
    let steps = run["steps"].as_array().unwrap();
    steps.iter().find(|look| look["stepId"] == step).unwrap()
}

fn stands(step: &'static str, standing: &'static str) -> impl Fn(&Value) -> bool {
    move |run| at(run, step)["standing"] == standing
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_016_an_agent_a_question_and_a_script() {
    let lab = lab();
    lab.started().await;
    let asking = lab.until(stands("sure", "asking")).await;
    let write = at(&asking, "write");
    let reply = write["gave"].as_str().unwrap();
    assert!(
        reply.starts_with("\"Response: Write a kind reply"),
        "{reply}"
    );
    assert_eq!(reply.chars().count(), 240);
    let whole = json!({ "runId": "run", "stepId": "write" });
    let whole = lab.call("workflowRuns.getStep", whole).await;
    let whole: String = serde_json::from_str(whole["json"].as_str().unwrap()).unwrap();
    assert!(whole.contains("\"amount\": 84"), "{whole}");
    let session = ConversationId::new(write["sessionId"].as_str().unwrap()).unwrap();
    assert!(lab.service.conversation_exists(&session).await.unwrap());

    let yes = json!({ "requestId": "r3", "runId": "run", "stepId": "sure", "yes": true });
    assert_eq!(
        lab.call("workflowRuns.answer", yes.clone()).await,
        json!({})
    );
    let done = lab.until(|run| run["standing"] == "done").await;
    assert_eq!(at(&done, "sure")["way"], "yes");
    assert_eq!(at(&done, "sum")["gave"], "{\"sent\":true}");
    assert_eq!(at(&done, "stop")["standing"], "passed_by");
    assert_eq!(lab.provider.executions.lock().unwrap().len(), 1);
    assert_eq!(lab.call("workflowRuns.answer", yes).await, json!({}));
    let no = json!({ "requestId": "r4", "runId": "run", "stepId": "sure", "yes": false });
    let refused = lab.refusal("workflowRuns.answer", no).await;
    assert_eq!(refused.code, "workflow_answered");
    let again = lab.call("workflowRuns.start", start("run")).await;
    assert_eq!(again["standing"], "done");
    let runs = json!({ "workflowId": "refunds" });
    let runs = lab.call("workflowRuns.list", runs).await;
    assert_eq!(runs["items"].as_array().unwrap().len(), 1);
    assert_eq!(runs["complete"], true);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_016_stop_reaches_the_agent() {
    let lab = lab();
    lab.provider.turn_cancel.store(true, Ordering::SeqCst);
    let (_never, gate) = oneshot::channel();
    *lab.provider.execution_gate.lock().unwrap() = Some(gate);
    lab.started().await;
    let begun = tokio::time::timeout(
        Duration::from_secs(20),
        lab.provider.execution_started.notified(),
    );
    begun.await.unwrap();
    let stop = json!({ "requestId": "r5", "runId": "run" });
    assert_eq!(lab.call("workflowRuns.stop", stop.clone()).await, json!({}));
    let stopped = lab.until(|run| run["standing"] == "stopped").await;
    assert_eq!(at(&stopped, "write")["standing"], "cut_off");
    assert_eq!(at(&stopped, "sure")["standing"], "next");
    assert_eq!(lab.provider.cancel_calls.load(Ordering::SeqCst), 1);
    let refused = lab.refusal("workflowRuns.stop", stop.clone()).await;
    assert_eq!(refused.code, "workflow_run_ended");
    let refused = lab.refusal("workflowRuns.retry", stop).await;
    assert_eq!(refused.code, "workflow_run_not_failed");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_016_an_agent_is_told_what_fits_in_a_message() {
    let lab = lab();
    let mut long = form();
    long["steps"][3]["code"] = format!("\"{}\"", "é".repeat(7000)).into();
    long["links"] = json!([
        { "from": "start", "to": "sum" },
        { "from": "sum", "to": "write" },
        { "from": "write", "to": "sure" },
        { "from": "sure", "to": "stop", "when": "yes" },
        { "from": "sure", "to": "stop", "when": "no" },
    ]);
    let save = json!({
        "requestId": "r1", "workflowId": "refunds", "form": long, "ifRevision": 0,
    });
    lab.call("workflows.save", save).await;
    lab.call("workflowRuns.start", start("run")).await;
    lab.until(stands("sure", "asking")).await;
    let whole = json!({ "runId": "run", "stepId": "write" });
    let whole = lab.call("workflowRuns.getStep", whole).await;
    let whole = whole["json"].as_str().unwrap();
    assert!(whole.contains("cut here, "), "{whole}");
    assert!(whole.contains("amount"), "{whole}");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_007_a_step_waits_for_the_next_start_when_nessa_closes() {
    let lab = lab();
    lab.service.retire("server_shutdown", "bye").await.unwrap();
    lab.started().await;
    lab.until(stands("write", "now")).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let run = json!({ "runId": "run" });
    let run = lab.call("workflowRuns.get", run).await;
    assert_eq!(run["standing"], "running");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_017_a_plugin_works_with_its_persons_workflows() {
    let lab = lab();
    let save = json!({
        "requestId": "r1", "workflowId": "refunds", "form": form(), "ifRevision": 0,
    });
    let as_app = |who: &'static str| app("workflows", who);
    let saved = lab.told(
        as_app("owner"),
        "app:owner:workflows",
        "workflows.save",
        save,
    );
    assert!(matches!(saved.await, Told::Answer(_)));
    let listed = lab.call("workflows.list", json!({})).await;
    assert_eq!(listed["items"][0]["workflowId"], "refunds");
    let other = lab.told(
        as_app("other"),
        "app:other:workflows",
        "workflows.list",
        json!({}),
    );
    let Told::Answer(other) = other.await else {
        panic!("a list")
    };
    assert_eq!(other["items"], json!([]));
    let visitor = AdmittedAs::Visitor {
        person: PrincipalId::new("owner").unwrap(),
    };
    let visitor = lab.told(visitor, "owner", "workflows.list", json!({}));
    let Told::Refusal(refused) = visitor.await else {
        panic!("a visitor was answered")
    };
    assert_eq!(refused.code, "not_allowed");
}

const PLUGIN: &str = "app:owner:workflows";

impl Lab {
    async fn with_projects(installed_in: u8) -> (Self, Arc<LocalChannelStore>) {
        let (lab, channels) = lab_with_projects(Some(installed_in));
        let channels = channels.unwrap();
        let root = lab._folder.path().join("private");
        for (at, plugin) in [
            (1, Some("app:owner:other")),
            (2, None),
            (7, Some(PLUGIN)),
            (8, Some(PLUGIN)),
        ] {
            let parts = ChannelParts {
                name: ChannelName::new(&format!("Project {at}")).unwrap(),
                folder: ChannelFolder {
                    path: ChannelPath::new(root.clone()).unwrap(),
                    made: false,
                },
                defaults: ChannelDefaults {
                    agent: AgentId::CLAUDE,
                    model: ConversationModelId::new("a-model-of-before").unwrap(),
                    mode: ConversationApprovalMode::Auto,
                },
                notes: ChannelNotes::new("").unwrap(),
                resources: ChannelResources::new(Vec::new()).unwrap(),
            };
            let (id, owner) = (ChannelId::from_random([at; 10]), caller("project").owner());
            let made = Channel::new(id, owner, parts, format!("project-{at}"), 1).unwrap();
            let plugin = plugin.map(|plugin| PrincipalId::new(plugin).unwrap());
            channels.create(made.made_for(plugin)).await.unwrap();
        }
        (lab, channels)
    }

    async fn as_plugin(&self, method: &str, params: Value) -> Value {
        let told = self.told(app("workflows", "owner"), PLUGIN, method, params);
        match told.await {
            Told::Answer(answer) => answer,
            _ => panic!("{method} was refused"),
        }
    }

    async fn project_of_the_step(&self, channels: &LocalChannelStore) -> Option<ChannelId> {
        let mut changes = self.shown.changes();
        let looked = async {
            loop {
                let of = json!({ "workflowId": "refunds" });
                let runs = self.call("workflowRuns.list", of).await;
                if let Some(run) = runs["items"][0]["runId"].as_str() {
                    let run = self.call("workflowRuns.get", json!({ "runId": run })).await;
                    if at(&run, "write")["standing"] == "done" {
                        return at(&run, "write")["sessionId"].as_str().unwrap().to_owned();
                    }
                }
                changes.changed().await.unwrap();
            }
        };
        let session = tokio::time::timeout(Duration::from_secs(20), looked).await;
        let Ok(session) = session else {
            let run = json!({ "runId": "run" });
            panic!("never ended: {}", self.call("workflowRuns.get", run).await)
        };
        let session = ConversationId::new(&session).unwrap();
        channels.channel_of(&session).await.unwrap()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_036_in_the_plugins_project() {
    let (lab, channels) = Lab::with_projects(7).await;
    let save =
        json!({ "requestId": "r1", "workflowId": "refunds", "form": form(), "ifRevision": 0 });
    lab.as_plugin("workflows.save", save).await;
    lab.as_plugin("workflowRuns.start", start("run")).await;
    let place = lab.project_of_the_step(&channels).await;
    assert_eq!(place, Some(ChannelId::from_random([7; 10])));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_036_also_when_it_began_by_itself() {
    let (lab, channels) = Lab::with_projects(7).await;
    let mut due = form();
    let soon = std::time::SystemTime::now() + Duration::from_millis(1500);
    let soon = soon.duration_since(std::time::UNIX_EPOCH).unwrap();
    due["starts"] = json!({ "atMs": soon.as_millis() as u64 });
    let save = json!({ "requestId": "r1", "workflowId": "refunds", "form": due, "ifRevision": 0 });
    lab.as_plugin("workflows.save", save).await;
    let place = lab.project_of_the_step(&channels).await;
    assert_eq!(place, Some(ChannelId::from_random([7; 10])));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_036_fails_while_the_plugins_work_is_being_ended() {
    let (lab, _) = Lab::with_projects(7).await;
    let save =
        json!({ "requestId": "r1", "workflowId": "refunds", "form": form(), "ifRevision": 0 });
    lab.as_plugin("workflows.save", save).await;
    let plugin = ConversationCaller {
        principal_id: PrincipalId::new(PLUGIN).unwrap(),
        ..caller("end")
    };
    lab.service.fence_principal(&plugin).await;
    lab.as_plugin("workflowRuns.start", start("run")).await;
    let failed = lab.until(|run| at(run, "write")["standing"] == "failed");
    assert_eq!(
        at(&failed.await, "write")["failure"],
        json!("agent_unavailable")
    );
    assert!(lab.provider.executions.lock().unwrap().is_empty());
    let made = lab.service.principal_activity(&plugin).await.unwrap();
    assert_eq!(made.kept, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_036_in_none_when_that_project_is_gone() {
    let (lab, channels) = Lab::with_projects(9).await;
    let save =
        json!({ "requestId": "r1", "workflowId": "refunds", "form": form(), "ifRevision": 0 });
    lab.as_plugin("workflows.save", save).await;
    lab.as_plugin("workflowRuns.start", start("run")).await;
    assert_eq!(lab.project_of_the_step(&channels).await, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_036_a_persons_in_none() {
    let (lab, channels) = Lab::with_projects(7).await;
    lab.started().await;
    assert_eq!(lab.project_of_the_step(&channels).await, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_018_each_refusal_says_why() {
    let lab = lab();
    let save = |form: Value, over: u64| json!({ "requestId": "r1", "workflowId": "refunds", "form": form, "ifRevision": over });
    let mut odd = form();
    odd["steps"][0]["code"] = "1".into();
    let refused = lab.refusal("workflows.save", save(odd, 0)).await;
    assert_eq!(refused.code, "workflow_invalid");
    let why = refused.details.as_ref().unwrap();
    assert_eq!(why, &json!({ "problem": "step_parts", "stepId": "start" }));
    let mut far = form();
    far["steps"][2]["place"]["x"] = 32_768.into();
    let refused = lab.refusal("workflows.save", save(far, 0)).await;
    let why = refused.details.as_ref().unwrap();
    assert_eq!(why, &json!({ "problem": "step_parts", "stepId": "sure" }));
    let mut circle = form();
    circle["links"] = json!([{ "from": "sum", "to": "sum" }]);
    let refused = lab.refusal("workflows.save", save(circle, 0)).await;
    assert_eq!(refused.details.as_ref().unwrap()["problem"], "circle");

    let mut unfinished = form();
    unfinished["links"].as_array_mut().unwrap().pop();
    let saved = lab.call("workflows.save", save(unfinished, 0)).await;
    let gaps = json!([
        { "stepId": "sure", "missing": "no_leads_nowhere" },
        { "stepId": "stop", "missing": "nothing_leads_here" },
    ]);
    assert_eq!(saved["gaps"], gaps);
    let refused = lab.refusal("workflowRuns.start", start("run")).await;
    assert_eq!(refused.code, "workflow_unfinished");
    let refused = lab.refusal("workflows.save", save(form(), 0)).await;
    assert_eq!(refused.code, "revision_moved");
    assert_eq!(refused.details.as_ref().unwrap()["revision"], 1);
    let saved = lab.call("workflows.save", save(form(), 1)).await;
    assert_eq!(saved["revision"], 2);
    let refused = lab.refusal("workflowRuns.start", start("run")).await;
    assert_eq!(refused.code, "revision_moved");
    let kept = json!({ "workflowId": "refunds" });
    let kept = lab.call("workflows.get", kept).await;
    assert_eq!(kept["form"], form());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_023_an_agent_writes_one() {
    let lab = lab();
    let agent = lab.writer().await;
    let mut written = form();
    written["name"] = "Orders".into();
    written["links"].as_array_mut().unwrap().pop();
    let save = json!({ "workflow": written });
    let (made, refused) = agent.uses("c1", "save_workflow", save.clone()).await;
    assert!(!refused, "{made}");
    assert_eq!(made["revision"], 1);
    assert_eq!(
        made["missing"],
        json!([
            { "stepId": "sure", "missing": "no_leads_nowhere" },
            { "stepId": "stop", "missing": "nothing_leads_here" },
        ])
    );
    let id = made["workflowId"].clone();
    let kept = lab.call("workflows.get", json!({ "workflowId": id })).await;
    assert_eq!(kept["form"]["name"], "Orders");
    assert_eq!(kept["gaps"], made["missing"]);
    let (listed, _) = agent.uses("c2", "list_workflows", json!({})).await;
    assert_eq!(listed["workflows"].as_array().unwrap().len(), 2);

    let refunds = json!({ "workflowId": "refunds" });
    let (read, refused) = agent.uses("c3", "read_workflow", refunds).await;
    assert!(!refused, "{read}");
    assert_eq!(read["revision"], 1);
    assert_eq!(read["missing"], json!([]));
    assert_eq!(read["runs"][0]["standing"], "running");
    assert_eq!(at(&read["newestRun"], "write")["standing"], "now");
    let shown = read["workflow"].clone();
    assert!(shown["steps"][2].get("place").is_none(), "{shown}");

    let mut changed = shown;
    changed["name"] = "Refunds, kindly".into();
    let save = json!({ "workflowId": "refunds", "ifRevision": 1, "workflow": changed });
    let (saved, refused) = agent.uses("c4", "save_workflow", save).await;
    assert!(!refused, "{saved}");
    let refunds = json!({ "workflowId": "refunds" });
    let kept = lab.call("workflows.get", refunds).await;
    assert_eq!(kept["form"]["name"], "Refunds, kindly");
    assert_eq!(
        kept["form"]["steps"][2]["place"],
        json!({ "x": 520, "y": -70 })
    );

    let used = lab.audit.0.lock().unwrap();
    assert_eq!(used.len(), 4);
    assert!(used.iter().all(|record| record.allowed));
    assert_eq!(used[0].command, id.as_str().unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_023_over_a_newer_one() {
    let lab = lab();
    let agent = lab.writer().await;
    let mut mine = form();
    mine["name"] = "Mine".into();
    let save = json!({
        "requestId": "r9", "workflowId": "refunds", "form": mine, "ifRevision": 1,
    });
    lab.call("workflows.save", save).await;
    let save =
        |over: u64| json!({ "workflowId": "refunds", "ifRevision": over, "workflow": form() });
    let (told, refused) = agent.uses("c1", "save_workflow", save(1)).await;
    assert!(refused);
    assert_eq!(
        (&told["error"], &told["revision"]),
        (&json!("revision_moved"), &json!(2))
    );
    let refunds = json!({ "workflowId": "refunds" });
    let kept = lab.call("workflows.get", refunds).await;
    assert_eq!(kept["form"]["name"], "Mine");
    let (saved, refused) = agent.uses("c2", "save_workflow", save(2)).await;
    assert!(!refused, "{saved}");
    let gone = json!({ "workflowId": "gone", "ifRevision": 1, "workflow": form() });
    let (told, refused) = agent.uses("c3", "save_workflow", gone).await;
    assert!(refused);
    assert_eq!(told["error"], "workflow_not_found");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_023_told_what_is_wrong() {
    let lab = lab();
    let agent = lab.writer().await;
    let mut round = form();
    round["links"][2]["to"] = "write".into();
    let mut unknown = form();
    unknown["steps"][1]["kind"] = "robot".into();
    let mut hyphen = form();
    hyphen["steps"][1]["stepId"] = "check-amount".into();
    let half = json!({ "workflowId": "refunds", "workflow": form() });
    let asks = |workflow: Value| json!({ "workflow": workflow });
    for (at, (asked, code, why)) in [
        (asks(round), "workflow_invalid", "circle"),
        (asks(hyphen), "workflow_invalid", "check-amount"),
        (asks(unknown), "invalid_request", "robot"),
        (half, "invalid_request", "ifRevision"),
    ]
    .into_iter()
    .enumerate()
    {
        let (told, refused) = agent.uses(&format!("c{at}"), "save_workflow", asked).await;
        assert!(refused);
        assert_eq!(told["error"], code, "{told}");
        assert!(told["why"].to_string().contains(why), "{told}");
    }
    let listed = lab.call("workflows.list", json!({})).await;
    assert_eq!(listed["items"].as_array().unwrap().len(), 1);
}

#[test]
fn spec_workflow_023_the_tool_asks_for_the_ids_that_are_taken() {
    let tools = WorkflowTools::new().tools();
    let save = tools.iter().find(|tool| tool["name"] == "save_workflow");
    let steps = &save.unwrap()["inputSchema"]["properties"]["workflow"]["properties"]["steps"];
    let pattern = &steps["items"]["properties"]["stepId"]["pattern"];
    let pattern = regex::Regex::new(pattern.as_str().unwrap()).unwrap();
    let (longest, longer) = ("x".repeat(40), "x".repeat(41));
    for id in [
        "a",
        "_1",
        "find_order",
        "a-b",
        "1st",
        "",
        "é",
        &longest,
        &longer,
    ] {
        assert_eq!(pattern.is_match(id), StepId::new(id).is_some(), "{id}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_023_no_tool_runs_one() {
    let lab = lab();
    let tools = lab.tools.tools();
    let names = tools.iter().map(|tool| tool["name"].as_str().unwrap());
    assert_eq!(
        names.collect::<Vec<_>>(),
        [
            "list_workflows",
            "read_workflow",
            "save_workflow",
            "schedule_message",
            "list_schedules",
            "delete_schedule",
            "try_script"
        ]
    );
    assert!(lab.tools.skills().is_some());
    let agent = lab.writer().await;
    let (told, refused) = agent.uses("c1", "start_workflow", json!({})).await;
    assert!(refused);
    assert_eq!(told["error"], "invalid_request");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_024_only_in_a_turn_that_goes_on() {
    let lab = lab();
    let session = SessionId::new(uuid::Uuid::new_v4().to_string()).unwrap();
    let agent = Writer {
        lab: &lab,
        session,
        turn: oneshot::channel().0,
    };
    for tool in ["list_workflows", "save_workflow"] {
        let asked = match tool {
            "save_workflow" => json!({ "workflow": form() }),
            _ => json!({}),
        };
        let (told, refused) = agent.uses(tool, tool, asked).await;
        assert!(refused);
        assert_eq!(told["error"], "not_allowed");
    }
    let listed = lab.call("workflows.list", json!({})).await;
    assert_eq!(listed["items"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_025_gives_and_fails() {
    let lab = lab();
    let run =
        |code: &str| json!({ "code": code, "startJson": "{\"amount\":84}", "stepsJson": "{}" });
    let gave = lab.call("workflows.runScript", run("[1]")).await;
    assert_eq!(gave, json!({ "json": "[1]" }));
    let failed = lab.call("workflows.runScript", run("boom")).await;
    assert_eq!(
        failed,
        json!({ "failure": "script_threw", "reason": "boom" })
    );
    let bad = json!({ "code": "1", "stepsJson": "[1]" });
    let refused = lab.refusal("workflows.runScript", bad).await;
    assert_eq!(refused.code, "invalid_request");
    let agent = lab.writer().await;
    let asked = json!({ "code": "boom", "steps": { "a": 1 } });
    let (told, refused) = agent.uses("c1", "try_script", asked).await;
    assert!(!refused);
    assert_eq!(told, failed);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_025_a_condition_and_nothing_kept() {
    let lab = lab();
    let run = |code: &str| json!({ "code": code, "decides": true });
    let gave = lab.call("workflows.runScript", run("true")).await;
    assert_eq!(gave, json!({ "json": "true" }));
    let failed = lab.call("workflows.runScript", run("1")).await;
    assert_eq!(failed, json!({ "failure": "not_yes_or_no" }));
    let listed = lab.call("workflows.list", json!({})).await;
    assert_eq!(listed["items"], json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_027_as_the_reads_answer_and_only_to_its_person() {
    let lab = lab();
    let me = owned_by("owner");
    let empty = json!({ "items": [], "complete": true });
    assert_eq!(lab.shown.list(&me).await.unwrap(), empty);
    lab.started().await;
    lab.until(stands("sure", "asking")).await;
    let runs = json!({ "workflowId": "refunds" });
    let run = json!({ "runId": "run" });
    for (shown, read, params) in [
        (lab.shown.list(&me).await, "workflows.list", json!({})),
        (
            lab.shown.runs(&me, "refunds").await,
            "workflowRuns.list",
            runs,
        ),
        (lab.shown.run(&me, "run").await, "workflowRuns.get", run),
    ] {
        assert_eq!(shown.unwrap(), lab.call(read, params).await, "{read}");
    }
    let other = owned_by("other");
    assert_eq!(lab.shown.list(&other).await.unwrap(), empty);
    let (runs, run) = (
        lab.shown.runs(&other, "refunds").await,
        lab.shown.run(&other, "run").await,
    );
    assert_eq!(runs.unwrap_err(), "workflow_not_found");
    assert_eq!(run.unwrap_err(), "workflow_run_not_found");
    assert_eq!(
        lab.shown.run(&me, "a/b").await.unwrap_err(),
        "invalid_request"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_027_each_step_wakes_whoever_follows() {
    let lab = lab();
    let mut changes = lab.shown.changes();
    let mut one = form();
    one["steps"] = json!([step("start", "start"), one["steps"][3]]);
    one["links"] = json!([{ "from": "start", "to": "sum" }]);
    let saved = json!({
        "requestId": "r1", "workflowId": "refunds", "form": one, "ifRevision": 0,
    });
    lab.call("workflows.save", saved).await;
    assert!(changes.has_changed().unwrap());
    lab.call("workflowRuns.start", start("run")).await;
    lab.until(|run| run["standing"] == "done").await;
    let stop = json!({ "requestId": "r9", "workflowId": "refunds" });
    changes.mark_unchanged();
    lab.call("workflows.list", json!({})).await;
    assert!(!changes.has_changed().unwrap());
    lab.call("workflows.delete", stop).await;
    assert!(changes.has_changed().unwrap());
    let gone = lab.shown.runs(&owned_by("owner"), "refunds").await;
    assert_eq!(gone.unwrap_err(), "workflow_not_found");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_033_checks_in_on_itself_once_and_gone() {
    let lab = lab();
    let agent = lab.chat().await;
    let asked = json!({ "text": "Is the build done?", "inMinutes": 10 });
    let (made, refused) = agent.uses("c1", "schedule_message", asked).await;
    assert!(!refused, "{made}");
    assert_eq!(made["name"], "Is the build done?");
    assert_eq!(made["conversationId"], agent.session.as_str());
    assert!(made["next"].is_string() && made["off"].is_null(), "{made}");
    let (listed, _) = agent.uses("c2", "list_schedules", json!({})).await;
    assert_eq!(listed["schedules"], json!([made]));
    assert!(listed["now"].is_string());

    let moved = json!({ "scheduleId": made["scheduleId"], "at": soon(300) });
    let (moved, refused) = agent.uses("c3", "schedule_message", moved).await;
    assert!(!refused, "{moved}");
    assert_eq!(moved["text"], "Is the build done?");
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(lab.provider.executions.lock().unwrap().len(), 1);
    let id = ConversationId::new(agent.session.as_str()).unwrap();
    drop(agent.turn);
    lab.asked(2).await;
    lab.until_kept(0).await;
    let chat = lab.service.conversation_exists(&id).await;
    assert!(chat.unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_033_changes_and_deletes_it() {
    let lab = lab();
    let agent = lab.chat().await;
    let (cron, zone) = ("*/10 * * * *", "UTC");
    let every = json!({ "text": "Look again", "cron": cron, "timeZone": zone, "name": "Look" });
    let (made, refused) = agent.uses("c1", "schedule_message", every).await;
    assert!(!refused, "{made}");
    let when = json!({ "cron": cron, "timeZone": zone });
    assert_eq!((&made["name"], &made["starts"]), (&json!("Look"), &when));
    let id = made["scheduleId"].clone();
    let other = json!({ "scheduleId": id, "text": "Look once more" });
    let (changed, _) = agent.uses("c2", "schedule_message", other).await;
    assert_eq!(changed["text"], "Look once more");
    assert_eq!(
        (&changed["starts"], &changed["next"]),
        (&when, &made["next"])
    );
    let gone = json!({ "scheduleId": id });
    let (told, refused) = agent.uses("c3", "delete_schedule", gone.clone()).await;
    assert!(!refused, "{told}");
    assert!(lab.kept().await.is_empty());
    let (told, refused) = agent.uses("c4", "delete_schedule", gone).await;
    assert_eq!(
        (&told["error"], refused),
        (&json!("schedule_not_found"), true)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_033_taken_over_by_the_person() {
    let lab = lab();
    let agent = lab.chat().await;
    let mut timed = form();
    timed["starts"] = json!({ "cron": "0 9 * * 1", "timeZone": "Europe/Paris" });
    let save = |form: Value, over: u64| json!({ "requestId": "r1", "workflowId": "refunds", "form": form, "ifRevision": over });
    lab.call("workflows.save", save(timed.clone(), 0)).await;
    let kept = lab
        .call("workflows.get", json!({ "workflowId": "refunds" }))
        .await;
    assert_eq!(kept["form"], timed);
    let read = json!({ "workflowId": "refunds" });
    let (read, _) = agent.uses("c0", "read_workflow", read).await;
    assert!(read["next"].is_string() && read["off"].is_null(), "{read}");
    assert!(kept["nextAtMs"].is_u64(), "{kept}");
    assert_eq!(lab.kept().await[0]["starts"], timed["starts"]);
    let change = json!({ "scheduleId": "refunds", "text": "no" });
    let (told, refused) = agent.uses("c1", "schedule_message", change).await;
    assert_eq!((&told["error"], refused), (&json!("not_a_message"), true));
    let mut mine = asks_in(agent.session.as_str());
    mine["steps"][1]["place"] = json!({ "x": 300, "y": 40 });
    let mut saving = save(mine.clone(), 0);
    saving["workflowId"] = "mine".into();
    lab.call("workflows.save", saving).await;
    let change = json!({ "scheduleId": "mine", "text": "Look closer", "inMinutes": 9 });
    let (told, refused) = agent.uses("c3", "schedule_message", change).await;
    assert!(!refused, "{told}");
    let changed = json!({ "workflowId": "mine" });
    let changed = lab.call("workflows.get", changed).await;
    mine["steps"][1]["text"] = "Look closer".into();
    mine["starts"] = changed["form"]["starts"].clone();
    assert_eq!(changed["form"], mine);
    let gone = json!({ "workflowId": "mine", "requestId": "r9" });
    lab.call("workflows.delete", gone).await;
    let gone = json!({ "scheduleId": "refunds" });
    let (told, refused) = agent.uses("c2", "delete_schedule", gone).await;
    assert!(!refused, "{told}");
    let kept = lab.kept().await;
    assert_eq!((kept.len(), kept[0].get("nextAtMs")), (1, None));
    assert!(kept[0].get("starts").is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_033_told_what_is_wrong() {
    let lab = lab();
    let agent = lab.chat().await;
    let refusals = [
        (json!({ "text": "a" }), "invalid_request"),
        (json!({ "inMinutes": 5 }), "invalid_request"),
        (
            json!({ "text": "a", "inMinutes": 5, "at": soon(1000) }),
            "invalid_request",
        ),
        (
            json!({ "text": "a", "cron": "0 9 * * *" }),
            "invalid_request",
        ),
        (json!({ "text": "a", "at": "tomorrow" }), "invalid_request"),
        (
            json!({ "text": "a", "at": "2020-01-01T00:00:00Z" }),
            "time_has_passed",
        ),
        (
            json!({ "text": "a", "cron": "* * * * *", "timeZone": "UTC" }),
            "workflow_invalid",
        ),
        (
            json!({ "text": "a", "cron": "0 9 * * *", "timeZone": "Home" }),
            "workflow_invalid",
        ),
        (
            json!({ "text": "a", "inMinutes": 5, "conversationId": "there" }),
            "conversation_not_found",
        ),
        (
            json!({ "text": "a", "inMinutes": 5, "conversationId": uuid::Uuid::new_v4().to_string() }),
            "conversation_not_found",
        ),
        (
            json!({ "text": "a", "inMinutes": 5, "scheduleId": "gone" }),
            "schedule_not_found",
        ),
    ];
    for (at, (asked, code)) in refusals.into_iter().enumerate() {
        let call = format!("c{at}");
        let used = agent.uses(&call, "schedule_message", asked.clone());
        let (told, refused) = used.await;
        assert_eq!((&told["error"], refused), (&json!(code), true), "{asked}");
    }
    assert!(lab.kept().await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_033_acts_for_the_maker_of_what_started_its_turn() {
    let lab = lab();
    let (turn, gate) = oneshot::channel();
    *lab.provider.execution_gate.lock().unwrap() = Some(gate);
    let mut write = step("write", "agent");
    write["text"] = "Look again".into();
    let form = json!({
        "name": "Look", "steps": [step("start", "start"), write],
        "links": [{ "from": "start", "to": "write" }],
    });
    let saved = json!({
        "requestId": "r1", "workflowId": "refunds", "ifRevision": 0, "form": form,
    });
    lab.call("workflows.save", saved).await;
    let id = WorkflowId::new("refunds").unwrap();
    let owner = Owner {
        organization: "org".into(),
        person: "owner".into(),
    };
    let kept = lab.shown.0.workflow(&owner, &id).await.unwrap();
    let by = By {
        who: "app-helper".into(),
        request: "r2".into(),
    };
    let plugin = Asker { owner, by };
    let keep = Keep::Kept;
    let taken = lab
        .shown
        .0
        .save(&plugin, &id, &kept.workflow, Some(1), keep);
    taken.await.unwrap();
    let mut run = start("run");
    run["ifRevision"] = 2.into();
    lab.call("workflowRuns.start", run).await;
    let waits = lab.until(stands("write", "now")).await;
    lab.asked(1).await;
    let session = at(&waits, "write")["sessionId"].as_str().unwrap();
    let agent = Writer {
        lab: &lab,
        session: SessionId::new(session).unwrap(),
        turn,
    };
    let later = json!({ "text": "Look", "inMinutes": 9 });
    let (told, refused) = agent.uses("c1", "schedule_message", later).await;
    let not_the_plugins = json!("conversation_not_found");
    assert_eq!((&told["error"], refused), (&not_the_plugins, true));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_033_goes_on_when_a_plugin_saved_what_was_there() {
    let lab = lab();
    let mut agent = lab.chat().await;
    let form = asks_in(agent.session.as_str());
    let saved = json!({
        "requestId": "r1", "workflowId": "refunds", "ifRevision": 0, "form": form,
    });
    lab.call("workflows.save", saved).await;
    let id = WorkflowId::new("refunds").unwrap();
    let owner = Owner {
        organization: "org".into(),
        person: "owner".into(),
    };
    let kept = lab.shown.0.workflow(&owner, &id).await.unwrap().workflow;
    let by = By {
        who: "app-helper".into(),
        request: "r2".into(),
    };
    let plugin = Asker { owner, by };
    let (workflows, keep) = (&lab.shown.0, Keep::Kept);
    let moved = workflows.save(&plugin, &id, &kept, Some(1), keep).await;
    assert_eq!(moved, Ok(2));

    let (turn, gate) = oneshot::channel();
    *lab.provider.execution_gate.lock().unwrap() = Some(gate);
    drop(std::mem::replace(&mut agent.turn, turn));
    let mut run = start("run");
    run["ifRevision"] = 2.into();
    lab.call("workflowRuns.start", run).await;
    lab.until(stands("write", "now")).await;
    lab.asked(2).await;
    let later = json!({ "text": "Look", "inMinutes": 9 });
    let (told, refused) = agent.uses("c1", "schedule_message", later).await;
    assert!(!refused, "{told}");
}

fn asks_in(chat: &str) -> Value {
    let mut write = step("write", "agent");
    write["text"] = "Look again".into();
    write["sessionId"] = chat.into();
    json!({
        "name": "Look",
        "steps": [step("start", "start"), write],
        "links": [{ "from": "start", "to": "write" }],
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_032_only_its_turn_stops() {
    let lab = lab();
    let agent = lab.chat().await;
    let saved = json!({
        "requestId": "r1", "workflowId": "refunds", "ifRevision": 0,
        "form": asks_in(agent.session.as_str()),
    });
    lab.call("workflows.save", saved).await;
    lab.call("workflowRuns.start", start("run")).await;
    let waits = lab.until(stands("write", "now")).await;
    assert_eq!(at(&waits, "write")["sessionId"], agent.session.as_str());
    tokio::time::sleep(Duration::from_millis(300)).await;
    let stop = json!({ "requestId": "r5", "runId": "run" });
    lab.call("workflowRuns.stop", stop).await;
    lab.until(|run| run["standing"] == "stopped").await;
    assert_eq!(lab.provider.cancel_calls.load(Ordering::SeqCst), 0);
    let (listed, refused) = agent.uses("c1", "list_schedules", json!({})).await;
    assert!(!refused, "{listed}");
    drop(agent.turn);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(lab.provider.executions.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_workflow_032_the_next_turn_and_the_chat_is_gone() {
    let lab = lab();
    let agent = lab.chat().await;
    let chat = agent.session.as_str().to_owned();
    let saved = json!({
        "requestId": "r1", "workflowId": "refunds", "ifRevision": 0, "form": asks_in(&chat),
    });
    lab.call("workflows.save", saved).await;
    drop(agent.turn);
    lab.call("workflowRuns.start", start("run")).await;
    lab.until(|run| run["standing"] == "done").await;
    let gave = json!({ "runId": "run", "stepId": "write" });
    let gave = lab.call("workflowRuns.getStep", gave).await;
    let gave = gave["json"].as_str().unwrap();
    assert!(gave.contains("not typed by your person"), "{gave}");
    assert!(gave.contains("amount"), "{gave}");
    let id = ConversationId::new(&chat).unwrap();
    let turn = lab.provider.executions.lock().unwrap()[1].clone();
    let reader = caller("read");
    let read = lab.service.read_turn_chain(&reader, id.clone(), turn, 0);
    let workflow = "refunds".to_owned();
    assert_eq!(
        read.await.unwrap().turns[0].origin,
        TurnOrigin::Workflow { workflow }
    );

    let unknown = asks_in(&uuid::Uuid::new_v4().to_string());
    let saving = |form: Value| {
        json!({
            "requestId": "r3", "workflowId": "refunds", "ifRevision": 1, "form": form,
        })
    };
    let refused = lab.refusal("workflows.save", saving(unknown)).await;
    assert_eq!(refused.code, "workflow_session_refused");
    lab.service.delete(id, caller("delete")).await.unwrap();
    let mut form = asks_in(&chat);
    form["name"] = "Still there".into();
    lab.call("workflows.save", saving(form)).await;
    let mut again = start("again");
    again["ifRevision"] = 2.into();
    let refused = lab.refusal("workflowRuns.start", again.clone()).await;
    assert_eq!(refused.code, "workflow_session_refused");
    again.as_object_mut().unwrap().remove("inputJson");
    lab.call("workflowRuns.start", again).await;
    let failed = async {
        loop {
            let run = lab
                .call("workflowRuns.get", json!({ "runId": "again" }))
                .await;
            if run["standing"] == "failed" {
                return run;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let failed = tokio::time::timeout(Duration::from_secs(20), failed).await;
    let failed = failed.unwrap();
    assert_eq!(at(&failed, "write")["failure"], "agent_unavailable");
}
