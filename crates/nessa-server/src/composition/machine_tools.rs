use crate::conversation::application::{
    derived_id, AgentToolRequest, AgentToolSource, ConversationError, ConversationService,
    READ_MACHINES_TOOL, USE_MACHINES_TOOL,
};
use crate::mcp_servers::application::{BuiltInFuture, BuiltInServer};
use nessa_compute::domain::{
    Command, ComputeCloud, ComputeError, GroupName, JobName, JobState, Kept, MachineState, Refusal,
};
use nessa_gateway_machines::compute::application::{ComputeDesk, DeskError, Initiator, Place};
use nessa_sdk::sessions::SessionId;
use nessa_session_view::domain::ConversationId;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::watch;

const SERVER_NAME: &str = "nessa-machines";
const STATUS: &str = "machine_status";
const RUN: &str = "run_on_machine";
const JOB: &str = "machine_job";
const SEND: &str = "send_file_to_machine";
const MOST_OUT: usize = 24 * 1024;
const MOST_ERR: usize = 8 * 1024;
const MOST_FILE: usize = 5 * 1024 * 1024;
const LONGEST_SCRIPT: usize = 16 * 1024;
const LONGEST_PATH: usize = 1024;
const USUAL_SECONDS: u64 = 120;
const SEND_TIME: Duration = Duration::from_secs(300);
const SEND_SCRIPT: &str = "set -e; case $to in */*) mkdir -p \"${to%/*}\";; esac; cat >\"$to\"";

pub(super) struct MachineTools {
    desk: Arc<ComputeDesk>,
    conversations: OnceLock<ConversationService>,
}

impl MachineTools {
    pub(super) fn new(desk: Arc<ComputeDesk>) -> Arc<Self> {
        Arc::new(Self {
            desk,
            conversations: OnceLock::new(),
        })
    }

    pub(super) fn attach(&self, service: ConversationService) {
        assert!(
            self.conversations.set(service).is_ok(),
            "conversations wired once"
        );
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StatusInput {
    cloud: String,
    group: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunInput {
    cloud: String,
    group: String,
    #[serde(default)]
    machine: u16,
    script: String,
    seconds: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum JobAction {
    Start,
    Read,
    Stop,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JobInput {
    cloud: String,
    group: String,
    #[serde(default)]
    machine: u16,
    job: String,
    action: JobAction,
    script: Option<String>,
    from: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendInput {
    cloud: String,
    group: String,
    #[serde(default)]
    machine: u16,
    path: String,
    to: String,
}

enum Request {
    Status {
        cloud: ComputeCloud,
        group: GroupName,
    },
    Run {
        place: Place,
        command: Command,
    },
    StartJob {
        place: Place,
        job: JobName,
        script: String,
    },
    ReadJob {
        place: Place,
        job: JobName,
        from: u64,
    },
    StopJob {
        place: Place,
        job: JobName,
    },
    Send {
        place: Place,
        path: String,
        script: String,
    },
}

#[derive(Debug, Eq, PartialEq)]
struct Refused(String);

fn refused(code: &str) -> Refused {
    Refused(code.to_owned())
}

impl From<DeskError> for Refused {
    fn from(error: DeskError) -> Self {
        match error {
            DeskError::NotConfigured | DeskError::NotConnected => refused(
                "not_connected: this provider's account is not connected; the person can connect it in Settings",
            ),
            DeskError::VaultLocked => refused("vault_locked: Nessa's passwords are locked"),
            DeskError::Compute(error) => error.into(),
            DeskError::AlreadyConnected | DeskError::InUse | DeskError::StorageUnavailable => {
                refused("unavailable")
            }
        }
    }
}

impl From<ComputeError> for Refused {
    fn from(error: ComputeError) -> Self {
        let code = match &error {
            ComputeError::NotFound => "not_found: no such machine or job, or its time is up",
            ComputeError::Uncertain(_) => "uncertain: it may have run; look before trying again",
            ComputeError::Unavailable(_) => "not_now: nothing ran; try again in a moment",
            ComputeError::Refused(Refusal::JobDiffers) => {
                "job_differs: another script ran under this name; pick a new name"
            }
            ComputeError::Refused(_) => "refused",
            _ => "unavailable",
        };
        Refused(format!("{code} ({error})"))
    }
}

fn cloud_of(name: &str) -> Result<ComputeCloud, Refused> {
    ComputeCloud::parse(name).ok_or_else(|| refused("invalid_cloud"))
}

fn place(cloud: &str, group: &str, machine: u16) -> Result<Place, Refused> {
    Ok(Place {
        cloud: cloud_of(cloud)?,
        group: GroupName::parse(group).map_err(|_| refused("invalid_group"))?,
        machine,
    })
}

fn script(text: String) -> Result<String, Refused> {
    if text.trim().is_empty() || text.len() > LONGEST_SCRIPT {
        return Err(refused("invalid_script"));
    }
    Ok(text)
}

fn send_script(to: &str) -> Result<String, Refused> {
    if to.is_empty() || to.len() > LONGEST_PATH || to.ends_with('/') || to.contains('\0') {
        return Err(refused("invalid_path"));
    }
    Ok(format!("to='{}'; {SEND_SCRIPT}", to.replace('\'', "'\\''")))
}

fn parsed(tool: &str, arguments: Value) -> Result<Request, Refused> {
    let invalid = |_| refused("invalid_request");
    match tool {
        STATUS => {
            let input: StatusInput = serde_json::from_value(arguments).map_err(invalid)?;
            let Place { cloud, group, .. } = place(&input.cloud, &input.group, 0)?;
            Ok(Request::Status { cloud, group })
        }
        RUN => {
            let input: RunInput = serde_json::from_value(arguments).map_err(invalid)?;
            let time = Duration::from_secs(input.seconds.unwrap_or(USUAL_SECONDS));
            Ok(Request::Run {
                place: place(&input.cloud, &input.group, input.machine)?,
                command: Command::new(&script(input.script)?, Vec::new(), time)?,
            })
        }
        JOB => {
            let input: JobInput = serde_json::from_value(arguments).map_err(invalid)?;
            let place = place(&input.cloud, &input.group, input.machine)?;
            let job = JobName::parse(&input.job).map_err(|_| refused("invalid_job"))?;
            match (input.action, input.script, input.from) {
                (JobAction::Start, Some(text), None) => Ok(Request::StartJob {
                    place,
                    job,
                    script: script(text)?,
                }),
                (JobAction::Read, None, from) => Ok(Request::ReadJob {
                    place,
                    job,
                    from: from.unwrap_or(0),
                }),
                (JobAction::Stop, None, None) => Ok(Request::StopJob { place, job }),
                _ => Err(refused("invalid_request")),
            }
        }
        SEND => {
            let input: SendInput = serde_json::from_value(arguments).map_err(invalid)?;
            Ok(Request::Send {
                place: place(&input.cloud, &input.group, input.machine)?,
                path: input.path,
                script: send_script(&input.to)?,
            })
        }
        _ => Err(refused("invalid_request")),
    }
}

fn admitted_as(request: &Request) -> &'static str {
    match request {
        Request::Status { .. } | Request::ReadJob { .. } => READ_MACHINES_TOOL,
        Request::Run { .. }
        | Request::StartJob { .. }
        | Request::StopJob { .. }
        | Request::Send { .. } => USE_MACHINES_TOOL,
    }
}

fn text(kept: &Kept, most: usize) -> (String, bool) {
    let shown = &kept.bytes[..kept.bytes.len().min(most)];
    let cut = kept.cut || shown.len() < kept.bytes.len();
    (String::from_utf8_lossy(shown).into_owned(), cut)
}

async fn status(
    desk: &ComputeDesk,
    cloud: ComputeCloud,
    group: &GroupName,
) -> Result<Value, Refused> {
    let group = desk.group(cloud, group).await?;
    let ready = group.ready();
    let machines: Vec<Value> = group
        .machines
        .iter()
        .map(|machine| {
            let state = match machine.state {
                MachineState::Starting => "starting",
                MachineState::Ready => "ready",
                MachineState::Stopping => "stopping",
                MachineState::Broken => "broken",
            };
            json!({ "machine": machine.index, "shape": machine.shape, "state": state, "endsAtSeconds": machine.until })
        })
        .collect();
    Ok(json!({ "ready": ready, "machines": machines }))
}

async fn act(
    desk: &ComputeDesk,
    service: &ConversationService,
    source: &AgentToolSource,
    request: Request,
    by: &Initiator,
) -> Result<Value, Refused> {
    match request {
        Request::Status { cloud, group } => status(desk, cloud, &group).await,
        Request::Run { place, command } => {
            let end = desk.run(&place, &command, by).await?;
            let (stdout, out_cut) = text(&end.stdout, MOST_OUT);
            let (stderr, err_cut) = text(&end.stderr, MOST_ERR);
            Ok(
                json!({ "code": end.code, "stdout": stdout, "stderr": stderr, "cut": out_cut || err_cut }),
            )
        }
        Request::StartJob { place, job, script } => {
            desk.start_job(&place, &job, &script, by).await?;
            Ok(json!({ "started": true }))
        }
        Request::ReadJob { place, job, from } => {
            let read = desk.read_job(&place, &job, from, MOST_OUT).await?;
            let next = from.saturating_add(read.output.len() as u64);
            let mut shown = json!({
                "output": String::from_utf8_lossy(&read.output),
                "next": next,
                "more": next < read.output_bytes,
            });
            let state = match read.state {
                JobState::Running => "running",
                JobState::Ended(code) => {
                    shown["code"] = json!(code);
                    "ended"
                }
                JobState::Stopped => "stopped",
                JobState::Lost => "lost",
            };
            shown["state"] = json!(state);
            Ok(shown)
        }
        Request::StopJob { place, job } => {
            desk.stop_job(&place, &job, by).await?;
            Ok(json!({ "stopped": true }))
        }
        Request::Send {
            place,
            path,
            script,
        } => {
            let bytes = service
                .read_folder_file(source, &path, MOST_FILE)
                .await
                .map_err(|error| refused(error.code()))?;
            let size = bytes.len();
            let command = Command::new(&script, bytes, SEND_TIME)?;
            let end = desk.run(&place, &command, by).await?;
            if end.code != 0 {
                return Err(Refused(format!(
                    "not_written: {}",
                    text(&end.stderr, 1024).0
                )));
            }
            Ok(json!({ "sent": size }))
        }
    }
}

async fn run(
    service: ConversationService,
    desk: Arc<ComputeDesk>,
    source: ConversationId,
    call: String,
    tool: String,
    arguments: Value,
    stop: watch::Receiver<bool>,
) -> Result<Value, Refused> {
    let request = parsed(&tool, arguments)?;
    let command = derived_id(&(source.to_string(), &call, &tool));
    let admitted = service
        .admit_agent_tool(
            source,
            call.clone(),
            admitted_as(&request).to_owned(),
            None,
            AgentToolRequest {
                logical: call,
                command,
            },
            stop,
        )
        .await
        .map_err(|error| match error {
            ConversationError::NotFound => refused(
                "machines_not_allowed: only a chat of a Nessa plugin that may rent machines can use one",
            ),
            _ => refused("unavailable"),
        })?;
    let principal = admitted
        .made_for()
        .ok_or_else(|| refused("machines_not_allowed"))?;
    let by = Initiator::Agent {
        principal: principal.as_str().to_owned(),
        chat: admitted.conversation().to_string(),
    };
    act(&desk, &service, &admitted, request, &by).await
}

impl BuiltInServer for MachineTools {
    fn name(&self) -> &str {
        SERVER_NAME
    }

    fn configuration(&self) -> Vec<String> {
        vec!["machines/1".into()]
    }

    fn tools(&self) -> Vec<Value> {
        let tool = |name: &str, description: &str, more: Value, required: &[&str], reads: bool| {
            let mut properties = json!({
                "cloud": {"type": "string", "enum": ComputeCloud::ALL.map(ComputeCloud::as_str)},
                "group": {"type": "string", "description": "The name the machine was rented under."},
            });
            if let (Some(all), Value::Object(more)) = (properties.as_object_mut(), more) {
                all.extend(more);
            }
            let required: Vec<&str> = ["cloud", "group"]
                .into_iter()
                .chain(required.iter().copied())
                .collect();
            json!({
                "name": name,
                "description": description,
                "inputSchema": {
                    "type": "object",
                    "properties": properties,
                    "required": required,
                    "additionalProperties": false,
                },
                "annotations": {"readOnlyHint": reads, "destructiveHint": !reads, "idempotentHint": reads, "openWorldHint": !reads},
            })
        };
        let machine = json!({"type": "integer", "minimum": 0, "maximum": 63, "description": "Its place in the group; 0 when left out."});
        vec![
            tool(
                STATUS,
                "See the machine a Nessa plugin rented for this chat: whether it is ready, and endsAtSeconds, when it stops by itself (Unix seconds). In a chat of no such plugin every machine tool is refused (machines_not_allowed). No tool rents or gives back a machine: the person does.",
                json!({}),
                &[],
                true,
            ),
            tool(
                RUN,
                "Run a short POSIX shell script on the rented machine and wait for its end. Each call starts in the home folder; what is written there stays until the machine stops. Longer work goes in machine_job.",
                json!({
                    "machine": machine,
                    "script": {"type": "string", "minLength": 1, "maxLength": LONGEST_SCRIPT},
                    "seconds": {"type": "integer", "minimum": 1, "maximum": 600, "description": "How long it may take; 120 when left out."},
                }),
                &["script"],
                false,
            ),
            tool(
                JOB,
                "Work on the rented machine that goes on after the call: start a script under a name, read its state and output from a byte on (next says where to go on), or stop it. Starting the same name and script again is the same run.",
                json!({
                    "machine": machine,
                    "job": {"type": "string", "description": "A name of up to 40 lower-case letters, digits and dashes."},
                    "action": {"type": "string", "enum": ["start", "read", "stop"]},
                    "script": {"type": "string", "minLength": 1, "maxLength": LONGEST_SCRIPT, "description": "For start only."},
                    "from": {"type": "integer", "minimum": 0, "description": "For read only."},
                }),
                &["job", "action"],
                false,
            ),
            tool(
                SEND,
                "Copy one file of at most 5 MiB from this chat's folder to the rented machine. For more, pack it into an archive, or let the machine download it.",
                json!({
                    "machine": machine,
                    "path": {"type": "string", "description": "The file, inside this chat's folder."},
                    "to": {"type": "string", "maxLength": LONGEST_PATH, "description": "Where on the machine; a relative path is in its home folder. Folders are made as needed."},
                }),
                &["path", "to"],
                false,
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
        let service = self.conversations.get().cloned();
        let desk = self.desk.clone();
        let source = ConversationId::new(session.as_str());
        Box::pin(async move {
            let (Some(service), Ok(source)) = (service, source) else {
                return answer(Err(refused("unavailable"))).into();
            };
            answer(run(service, desk, source, call, tool, arguments, stop).await).into()
        })
    }
}

fn answer(result: Result<Value, Refused>) -> Value {
    match result {
        Ok(value) => {
            json!({"isError": false, "content": [{"type": "text", "text": value.to_string()}], "structuredContent": value})
        }
        Err(Refused(why)) => {
            json!({"isError": true, "content": [{"type": "text", "text": why}]})
        }
    }
}

#[cfg(all(test, unix))]
#[path = "../../tests/composition/machine_tools.rs"]
mod tests;
