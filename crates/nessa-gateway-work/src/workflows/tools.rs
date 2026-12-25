use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, OnceLock},
};

use nessa_agent_domain::{
    agent_execution::{sessions::SessionId, tools::MAX_STRUCTURED_RESULT_BYTES},
    mcp_skills::{SkillCatalog, SkillDefinition, SkillFile},
};
use nessa_contract_work::shapes::WorkflowForm;
use nessa_conversation::{
    application::{
        derived_id, AgentToolRequest, ConversationError, ConversationService,
        CHANGE_WORKFLOWS_TOOL, READ_WORKFLOWS_TOOL, WORKFLOW_SURFACE_PREFIX,
    },
    mcp_servers::application::{BuiltInFuture, BuiltInServer},
};
use nessa_session_view::domain::ConversationId;
use nessa_workflows::{
    application::{Asker, ChangeProblem, Keep, KeptWorkflow, RunProblem, Workflows},
    domain::{
        gaps::gaps,
        workflow::{StepId, MAX_LINKS, MAX_NAME_CHARS, MAX_STEPS},
        By, Owner, WorkflowId,
    },
};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::watch;

use super::{
    form,
    schedules::{self, ScheduleInput},
    told, tried_on,
};

const SERVER_NAME: &str = "nessa-workflows";
const LIST: &str = "list_workflows";
const READ: &str = "read_workflow";
const SAVE: &str = "save_workflow";
const TRY: &str = "try_script";
const SCHEDULE: &str = "schedule_message";
const SCHEDULES: &str = "list_schedules";
const UNSCHEDULE: &str = "delete_schedule";
const SHOWN_RUNS: usize = 5;
const CRON: &str = "Again and again: five fields, minute hour day-of-month month day-of-week, such as */10 * * * * or 0 9 * * 1-5. At least five minutes apart.";
const ZONE: &str = "The time zone cron is read in, such as Europe/Paris: your person's for a time of day, UTC for every few minutes.";

pub struct WorkflowTools {
    parts: OnceLock<(Arc<ConversationService>, Arc<Workflows>)>,
    skills: Option<SkillCatalog>,
}

impl WorkflowTools {
    pub fn new() -> Arc<Self> {
        let parts = OnceLock::new();
        let skill = SkillDefinition {
            skill_path: SERVER_NAME.to_owned(),
            files: vec![SkillFile::markdown("SKILL.md", SKILL)],
        };
        let skills = SkillCatalog::new(vec![skill]).ok();
        Arc::new(Self { parts, skills })
    }

    pub fn attach(&self, service: Arc<ConversationService>, workflows: Arc<Workflows>) {
        if self.parts.set((service, workflows)).is_err() {
            tracing::warn!("the workflow tools were attached twice");
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListInput {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ReadInput {
    workflow_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SaveInput {
    workflow_id: Option<String>,
    if_revision: Option<u64>,
    workflow: WorkflowForm,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TryInput {
    code: String,
    #[serde(default)]
    start: Value,
    #[serde(default)]
    steps: BTreeMap<String, Value>,
    #[serde(default)]
    decides: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct UnscheduleInput {
    schedule_id: String,
}

enum Request {
    List,
    Schedule(Box<ScheduleInput>),
    Schedules,
    Unschedule(String),
    Read(WorkflowId),
    Save {
        id: Option<WorkflowId>,
        over: Option<u64>,
        form: Box<WorkflowForm>,
    },
    Try(TryInput),
}

pub(super) type Told = Result<Value, Value>;

pub(super) fn refused(code: &str) -> Value {
    json!({ "error": code })
}

pub(super) fn unavailable(problem: &impl std::fmt::Debug) -> Value {
    tracing::warn!(?problem, "a workflow tool was not answered");
    refused("unavailable")
}

fn known(id: String) -> Result<WorkflowId, Value> {
    WorkflowId::new(id).ok_or_else(|| refused("workflow_not_found"))
}

fn parsed(tool: &str, arguments: Value) -> Result<Request, Value> {
    let invalid =
        |why: serde_json::Error| json!({ "error": "invalid_request", "why": why.to_string() });
    match tool {
        LIST => {
            let ListInput {} = serde_json::from_value(arguments).map_err(invalid)?;
            Ok(Request::List)
        }
        SCHEDULES => {
            let ListInput {} = serde_json::from_value(arguments).map_err(invalid)?;
            Ok(Request::Schedules)
        }
        SCHEDULE => Ok(Request::Schedule(
            serde_json::from_value(arguments).map_err(invalid)?,
        )),
        UNSCHEDULE => {
            let input: UnscheduleInput = serde_json::from_value(arguments).map_err(invalid)?;
            Ok(Request::Unschedule(input.schedule_id))
        }
        READ => {
            let input: ReadInput = serde_json::from_value(arguments).map_err(invalid)?;
            Ok(Request::Read(known(input.workflow_id)?))
        }
        SAVE => {
            let input: SaveInput = serde_json::from_value(arguments).map_err(invalid)?;
            let over = input.if_revision.filter(|revision| *revision != 0);
            if input.workflow_id.is_some() != over.is_some() {
                return Err(json!({
                    "error": "invalid_request",
                    "why": "To change a workflow give its workflowId and, as ifRevision, the revision you read. For a new one leave both out.",
                }));
            }
            Ok(Request::Save {
                id: input.workflow_id.map(known).transpose()?,
                over,
                form: Box::new(input.workflow),
            })
        }
        TRY => Ok(Request::Try(
            serde_json::from_value(arguments).map_err(invalid)?,
        )),
        _ => Err(refused("invalid_request")),
    }
}

pub(super) fn changed(problem: ChangeProblem) -> Value {
    match problem {
        ChangeProblem::NotFound => refused("workflow_not_found"),
        ChangeProblem::RevisionMoved { now: None } => refused("workflow_not_found"),
        ChangeProblem::RevisionMoved { now } => json!({
            "error": "revision_moved",
            "revision": now,
            "why": "It was changed since you read it. Read it again and make your change to what is there now.",
        }),
        ChangeProblem::NoTime(why) => {
            json!({ "error": "workflow_invalid", "why": form::no_time(why) })
        }
        ChangeProblem::NoSuchSession => refused("conversation_not_found"),
        ChangeProblem::TooManyWorkflows => refused("workflow_limit_reached"),
        other => unavailable(&other),
    }
}

async fn newest_run(
    workflows: &Workflows,
    owner: &Owner,
    id: &WorkflowId,
) -> Result<(Vec<Value>, Option<Value>), RunProblem> {
    let runs = workflows.runs(owner, id).await?.newest;
    let newest = match runs.first() {
        Some(run) => Some(json!(told::run(workflows.look(owner, &run.id).await?))),
        None => None,
    };
    let heads = runs.into_iter().take(SHOWN_RUNS).map(told::run_summary);
    Ok((heads.map(|run| json!(run)).collect(), newest))
}

async fn read(workflows: &Workflows, owner: &Owner, id: &WorkflowId) -> Told {
    let kept = workflows.workflow(owner, id).await.map_err(changed)?;
    let KeptWorkflow {
        revision,
        workflow,
        schedule,
        ..
    } = kept;
    let mut form = form::shown(&workflow);
    for step in &mut form.steps {
        step.place = None;
    }
    let runs = newest_run(workflows, owner, id).await;
    let (runs, newest) = runs.map_err(|problem| unavailable(&problem))?;
    let mut shown = json!({
        "workflowId": id.as_str(),
        "revision": revision,
        "workflow": form,
        "missing": told::gaps(&gaps(&workflow)),
        "next": schedule.next().and_then(schedules::said),
        "off": schedule.off().map(told::off),
        "runs": runs,
        "newestRun": newest,
    });
    if shown.to_string().len() > MAX_STRUCTURED_RESULT_BYTES {
        shown["newestRun"] = json!("left out: too long for one answer");
    }
    Ok(shown)
}

pub(super) fn fresh_id(asker: &Asker) -> Result<WorkflowId, Value> {
    WorkflowId::new(&asker.by.request).ok_or_else(|| refused("unavailable"))
}

async fn save(
    workflows: &Workflows,
    asker: &Asker,
    id: Option<WorkflowId>,
    over: Option<u64>,
    mut form: WorkflowForm,
) -> Told {
    if let Some(id) = &id {
        let kept = workflows.workflow(&asker.owner, id).await;
        let kept = form::shown(&kept.map_err(changed)?.workflow);
        let places = kept
            .steps
            .into_iter()
            .map(|step| (step.step_id, step.place));
        let mut places: HashMap<_, _> = places.collect();
        for step in &mut form.steps {
            step.place = places.remove(&step.step_id).flatten();
        }
    }
    let id = id.map_or_else(|| fresh_id(asker), Ok)?;
    let workflow =
        form::read(form).map_err(|why| json!({ "error": "workflow_invalid", "why": why }))?;
    let saved = workflows
        .save(asker, &id, &workflow, over, Keep::Kept)
        .await;
    Ok(json!({
        "workflowId": id.as_str(),
        "revision": saved.map_err(changed)?,
        "missing": told::gaps(&gaps(&workflow)),
    }))
}

async fn act(workflows: &Workflows, asker: Asker, from: &ConversationId, request: Request) -> Told {
    match request {
        Request::Schedule(input) => schedules::set(workflows, &asker, from, *input).await,
        Request::Schedules => schedules::list(workflows, &asker).await,
        Request::Unschedule(id) => schedules::delete(workflows, &asker, &id).await,
        Request::List => {
            let kept = workflows.list(&asker.owner).await.map_err(changed)?;
            let kept = kept.into_iter().map(told::summary);
            let (items, complete) = told::fitting(kept);
            Ok(json!({ "workflows": items, "complete": complete }))
        }
        Request::Read(id) => read(workflows, &asker.owner, &id).await,
        Request::Save { id, over, form } => save(workflows, &asker, id, over, *form).await,
        Request::Try(TryInput {
            code,
            start,
            steps,
            decides,
        }) => {
            let tried = workflows.run_script(tried_on(code, start, steps), decides);
            Ok(json!(told::script(tried.await)))
        }
    }
}

struct Call {
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
}

async fn answered(service: &ConversationService, workflows: &Workflows, asked: Call) -> Told {
    let from = asked.source.clone();
    let request = parsed(&asked.tool, asked.arguments)?;
    let label = match request {
        Request::List | Request::Read(_) | Request::Schedules => READ_WORKFLOWS_TOOL,
        Request::Save { .. } | Request::Try(_) | Request::Schedule(_) | Request::Unschedule(_) => {
            CHANGE_WORKFLOWS_TOOL
        }
    };
    let command = derived_id(&(asked.source.to_string(), &asked.call, &asked.tool));
    let names = AgentToolRequest {
        logical: asked.call.clone(),
        command: command.clone(),
    };
    let admitted = service.admit_agent_tool(
        asked.source,
        asked.call,
        label.to_owned(),
        None,
        names,
        asked.stop,
    );
    let admitted = admitted.await.map_err(|error| match error {
        ConversationError::NotFound => json!({
            "error": "not_allowed",
            "why": "Workflows can be used here only when your person asked for it themselves, in a chat of their own. In a plugin's chat the plugin needs the right to them.",
        }),
        other => unavailable(&other),
    })?;
    let caller = admitted.caller();
    let person = admitted.owned_by().ok_or_else(|| refused("not_allowed"))?;
    let owner = Owner {
        organization: caller.organization_id.as_str().into(),
        person: person.as_str().into(),
    };
    let sent_by = caller.surface_id.strip_prefix(WORKFLOW_SURFACE_PREFIX);
    let who = match (admitted.made_for(), sent_by) {
        (Some(plugin), _) => plugin.as_str().into(),
        (None, Some(id)) => {
            let sender = workflows.workflow(&owner, &known(id.into())?).await;
            let sender = sender.map_err(changed)?;
            if sender.workflow.asks_in(&from.to_string()) {
                caller.principal_id.as_str().into()
            } else {
                sender.maker
            }
        }
        (None, None) => caller.principal_id.as_str().into(),
    };
    let by = By {
        who,
        request: command,
    };
    let asker = Asker { owner, by };
    act(workflows, asker, &from, request).await
}

fn answer(told: Told) -> Value {
    let (value, is_error) = match told {
        Ok(value) => (value, false),
        Err(value) => (value, true),
    };
    json!({ "content": [{ "type": "text", "text": value.to_string() }], "isError": is_error })
}

fn starts_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "description": "When it starts by itself: either atMs, or cron and timeZone. Left out, only your person starts it.",
        "properties": {
            "atMs": { "type": "integer", "minimum": 0, "description": "Once, at this Unix time in milliseconds." },
            "cron": { "type": "string", "description": CRON },
            "timeZone": { "type": "string", "description": ZONE },
        },
    })
}

fn form_schema() -> Value {
    let id = json!({ "type": "string", "pattern": StepId::PATTERN });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["name", "steps", "links"],
        "properties": {
            "name": { "type": "string", "minLength": 1, "maxLength": MAX_NAME_CHARS },
            "starts": starts_schema(),
            "steps": {
                "type": "array",
                "maxItems": MAX_STEPS,
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["stepId", "name", "kind"],
                    "properties": {
                        "stepId": id,
                        "name": { "type": "string", "minLength": 1, "maxLength": MAX_NAME_CHARS, "description": "A few plain words a person reads on the map." },
                        "kind": { "type": "string", "enum": ["start", "script", "agent", "if", "ask", "stop"] },
                        "text": { "type": "string", "description": "agent: what it should do. ask: the question. if: the condition in plain words. Not for the others." },
                        "sessionId": { "type": "string", "description": "agent only: the conversationId of a chat that is asked, as its next turn. Left out, the agent works in a chat of its own." },
                        "code": { "type": "string", "description": "script and if only: one JavaScript function of { start, steps, now }." },
                    },
                },
            },
            "links": {
                "type": "array",
                "maxItems": MAX_LINKS,
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["from", "to"],
                    "properties": {
                        "from": id,
                        "to": id,
                        "when": { "type": "string", "enum": ["yes", "no"], "description": "Only from an if or an ask." },
                    },
                },
            },
        },
    })
}

const SKILL: &str = include_str!("tools.txt");

impl BuiltInServer for WorkflowTools {
    fn name(&self) -> &str {
        SERVER_NAME
    }

    fn configuration(&self) -> Vec<String> {
        vec!["workflows/1".into()]
    }

    fn skills(&self) -> Option<&SkillCatalog> {
        self.skills.as_ref()
    }

    fn tools(&self) -> Vec<Value> {
        let tool = |name: &str, description: &str, properties: Value, required: &[&str], reads| {
            json!({
                "name": name,
                "description": description,
                "inputSchema": {
                    "type": "object",
                    "properties": properties,
                    "required": required,
                    "additionalProperties": false,
                },
                "annotations": { "readOnlyHint": reads, "destructiveHint": false, "openWorldHint": false },
            })
        };
        let id = json!({ "type": "string", "description": "The workflow's workflowId." });
        vec![
            tool(
                LIST,
                "List your person's workflows: steps Nessa runs one after the other, and shows them on a map.",
                json!({}),
                &[],
                true,
            ),
            tool(
                READ,
                "Read one workflow: its steps and links, its revision, what is still missing before it can run, its last runs, and where each step of the newest run got to and why it failed.",
                json!({ "workflowId": id }),
                &["workflowId"],
                true,
            ),
            tool(
                SAVE,
                "Save a workflow, whole. A new one: leave out workflowId and ifRevision. A change: give both, with the revision you read, and keep the stepId of every step that stays. The answer says what is still missing. Read this server's nessa-workflows skill first. Saving runs nothing now: your person presses Run, or it starts at the time its starts says.",
                json!({
                    "workflowId": id,
                    "ifRevision": { "type": "integer", "minimum": 1, "description": "The revision you read." },
                    "workflow": form_schema(),
                }),
                &["workflow"],
                false,
            ),
            tool(
                SCHEDULE,
                "Send a message to a chat later, once or again and again: to this chat, to check in on your own work or carry on with it, or to another chat of your person's. It arrives as that chat's next turn. Say when with inMinutes, or at, or cron and timeZone. To change one, give its scheduleId and only what changes. End one that repeats with delete_schedule as soon as it has done its job.",
                json!({
                    "text": { "type": "string", "description": "What the message says. Write it so that it makes sense by itself then." },
                    "inMinutes": { "type": "integer", "minimum": 1, "description": "Once, this many minutes from now." },
                    "at": { "type": "string", "description": "Once, at this time with its offset, such as 2026-03-01T09:00:00+01:00." },
                    "cron": { "type": "string", "description": CRON },
                    "timeZone": { "type": "string", "description": ZONE },
                    "conversationId": { "type": "string", "description": "The chat it goes to. Left out, this one." },
                    "name": { "type": "string", "maxLength": MAX_NAME_CHARS, "description": "What your person reads in the list." },
                    "scheduleId": { "type": "string", "description": "The schedule to change. Left out, a new one." },
                }),
                &[],
                false,
            ),
            tool(
                SCHEDULES,
                "List what starts by itself for your person, messages and workflows: when, when next, and why one is off. Also tells the time now.",
                json!({}),
                &[],
                true,
            ),
            tool(
                UNSCHEDULE,
                "End a schedule for good, also from a turn that it started. A workflow your person keeps stays and only stops starting by itself.",
                json!({ "scheduleId": { "type": "string" } }),
                &["scheduleId"],
                false,
            ),
            tool(
                TRY,
                "Run one script on values you give, as a step would, and see what it gives or why it fails. Nothing is kept. Try every script before you save it.",
                json!({
                    "code": { "type": "string", "minLength": 1, "description": "One JavaScript function of { start, steps, now }." },
                    "start": { "description": "What the run would start with." },
                    "steps": { "type": "object", "description": "What the steps before it would have given, by stepId." },
                    "decides": { "type": "boolean", "description": "True for the script of an if: it must give true or false." },
                }),
                &["code"],
                true,
            ),
        ]
    }

    fn call(
        &self,
        session: &SessionId,
        call: String,
        tool: String,
        arguments: Value,
        stop: watch::Receiver<bool>,
    ) -> BuiltInFuture {
        let parts = self.parts.get().cloned();
        let source = ConversationId::new(session.as_str());
        Box::pin(async move {
            let (Some((service, workflows)), Ok(source)) = (parts, source) else {
                return answer(Err(refused("unavailable"))).into();
            };
            let asked = Call {
                source,
                call,
                tool,
                arguments,
                stop,
            };
            answer(answered(&service, &workflows, asked).await).into()
        })
    }
}
