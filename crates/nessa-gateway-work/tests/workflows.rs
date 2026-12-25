use std::sync::{atomic::Ordering, Arc};
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth::domain::PrincipalId;
use nessa_conversation::application::ConversationService;
use nessa_conversation_stores::conversation_test_support::{self, ProviderFactory};
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{AdmittedAs, LaneSizes, Lanes, Refusal, WayIn};
use nessa_gateway_work::workflows::{ServiceAgents, WorkflowsArea};
use nessa_session_store::RecordStorage;
use nessa_session_view::domain::ConversationId;
use nessa_types::app_identity::ExtensionAppId;
use nessa_workflows::application::{
    ScriptWork, Scripts, StepProblem, StepWork, WorkflowParts, Workflows,
};
use nessa_workflows_keel::{in_background, KeelEngine, SqlWorkflows, WorkflowDatabase};
use serde_json::{json, Value};
use tokio::sync::oneshot;

struct Literal;

#[async_trait]
impl Scripts for Literal {
    async fn run(&self, work: ScriptWork) -> Result<Value, StepProblem> {
        serde_json::from_str(&work.code).map_err(|_| StepProblem::ScriptThrew(work.code))
    }
}

struct Lab {
    _folder: tempfile::TempDir,
    provider: Arc<ProviderFactory>,
    service: Arc<ConversationService>,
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
        in_background,
    });
    let workflows = Some(workflows);
    Lab {
        _folder: folder,
        provider,
        service,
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
        let looked = async {
            loop {
                let run = self
                    .call("workflowRuns.get", json!({ "runId": "run" }))
                    .await;
                if seen(&run) {
                    return run;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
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
