use std::sync::{atomic::Ordering, Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_agent_domain::agent_execution::sessions::SessionId;
use nessa_auth::domain::PrincipalId;
use nessa_conversation::application::{
    AgentToolAudit, AgentToolAuditRecord, ConversationFuture, ConversationService,
};
use nessa_conversation::mcp_servers::application::BuiltInServer;
use nessa_conversation_stores::conversation_test_support::{self, ProviderFactory};
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{AdmittedAs, LaneSizes, Lanes, Refusal, WayIn};
use nessa_gateway_work::workflows::{ServiceAgents, ShownWorkflows, WorkflowTools, WorkflowsArea};
use nessa_session_store::RecordStorage;
use nessa_session_view::domain::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use nessa_workflows::application::{
    ScriptWork, Scripts, StepProblem, StepWork, WorkflowParts, Workflows,
};
use nessa_workflows::domain::{workflow::StepId, Owner};
use nessa_workflows_keel::{in_background, KeelEngine, SqlWorkflows, WorkflowDatabase};
use serde_json::{json, Value};
use tokio::sync::{oneshot, watch};

struct Literal;

#[async_trait]
impl Scripts for Literal {
    async fn run(&self, work: ScriptWork) -> Result<Value, StepProblem> {
        serde_json::from_str(&work.code).map_err(|_| StepProblem::ScriptThrew(work.code))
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
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("private");
    nessa_local_storage::create_directory(&root).unwrap();
    let (service, provider, _, _, _) = conversation_test_support::mode_fixture();
    let commands = RecordStorage::new(root.join("records")).unwrap();
    service.bind_commands(Arc::new(commands));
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
        in_background,
    });
    let tools = WorkflowTools::new();
    tools.attach(service.clone(), workflows.clone());
    let audit = Arc::new(Audit::default());
    service.bind_agent_tool_audit(audit.clone());
    let shown = ShownWorkflows(workflows.clone());
    let workflows = Some(workflows);
    Lab {
        _folder: folder,
        provider,
        service,
        tools,
        audit,
        shown,
        area: WayIn::new(WorkflowsArea { workflows }.routes(), StandInWire::default()),
    }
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
    _turn: oneshot::Sender<()>,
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
            _turn: turn,
        }
    }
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
        _turn: oneshot::channel().0,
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
