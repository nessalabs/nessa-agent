use std::{collections::BTreeMap, net::IpAddr, sync::Arc, time::Duration};

use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use boat_client::{
    Api, ClientConfig, CommandRequest, CreateOptions, CreateSandboxRequest, FileWriteRequest,
    RetryConfig, Sandbox, SandboxState, SandboxesQuery,
};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::{
    application::ComputeProvider,
    domain::{
        Command, CommandEnd, ComputeCloud, ComputeError, GroupName, Kept, Machine, MachineId,
        MachineSpec, MachineState, MachineTags, Offer, Refusal, Regions,
    },
};

const LONGEST_TIME: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const CALL_TIME: Duration = Duration::from_secs(60);
const PAGE: u32 = 200;
const SHAPES: [&str; 4] = ["small", "default", "large", "xlarge"];
const GROUP: &str = "nessa-group";
const INDEX: &str = "nessa-index";
const UNTIL: &str = "nessa-until";
const ASK: &str = "nessa-ask";
const MOST_OUT: usize = 96 * 1024;
const MOST_ERR: usize = 24 * 1024;
const MOST_WRITTEN: usize = 5 * 1024 * 1024;

const QUOTA: [&str; 2] = ["limit_reached", "member_limit_reached"];
const ACCOUNT: [&str; 5] = [
    "billing_required",
    "trial_compute_limit_reached",
    "trial_machine_class_not_allowed",
    "trial_auto_stop_required",
    "machine_class_plan_required",
];
const NOTHING_HAPPENED: [&str; 5] = [
    "rate_limited",
    "IP_RATE_LIMIT_EXCEEDED",
    "idempotency_in_progress",
    "boat_starting",
    "service_unavailable",
];
const NO_ROOM: [&str; 2] = ["out_of_capacity", "no_ready_machine"];

#[async_trait]
pub trait BoatKeys: Send + Sync + 'static {
    async fn key(&self) -> Result<Zeroizing<String>, ComputeError>;
}

#[derive(Clone)]
pub struct BoatConfig {
    pub api: String,
}

pub struct BoatProvider {
    config: BoatConfig,
    keys: Arc<dyn BoatKeys>,
}

fn said(error: &boat_client::Error) -> String {
    match error {
        boat_client::Error::Api { status, code, .. } => format!("Boat answered {status} {code}"),
        other => format!("Boat: {other}"),
    }
}

fn answered(error: &boat_client::Error) -> (Option<u16>, &str) {
    match error {
        boat_client::Error::Api { status, code, .. } => (Some(*status), code),
        boat_client::Error::HttpStatus { status, .. } => (Some(*status), ""),
        _ => (None, ""),
    }
}

fn refusal(error: &boat_client::Error) -> Option<ComputeError> {
    let (status, code) = answered(error);
    if status == Some(401) {
        return Some(Refusal::KeyRefused.into());
    }
    if status == Some(404) {
        return Some(ComputeError::NotFound);
    }
    if QUOTA.contains(&code) {
        return Some(Refusal::Quota.into());
    }
    if status == Some(402) || ACCOUNT.contains(&code) {
        return Some(Refusal::Account(said(error)).into());
    }
    NO_ROOM
        .contains(&code)
        .then(|| ComputeError::from(Refusal::NoRoom))
}

fn unread(error: boat_client::Error) -> ComputeError {
    refusal(&error).unwrap_or_else(|| ComputeError::Unavailable(said(&error)))
}

fn unchanged(error: boat_client::Error) -> ComputeError {
    if let Some(refused) = refusal(&error) {
        return refused;
    }
    let (status, code) = answered(&error);
    let detail = said(&error);
    let not_sent = match &error {
        boat_client::Error::Config(_) | boat_client::Error::InvalidSandboxId(_) => true,
        boat_client::Error::Http(http) => http.is_connect(),
        _ => false,
    };
    if not_sent || status == Some(429) || NOTHING_HAPPENED.contains(&code) {
        return ComputeError::Unavailable(detail);
    }
    match status {
        Some(status) if status < 500 => Refusal::Rejected(detail).into(),
        _ => ComputeError::Uncertain(detail),
    }
}

fn machine(sandbox: &Sandbox) -> Result<Option<Machine>, ComputeError> {
    let label = |name: &str| sandbox.labels.get(name).map(String::as_str);
    let Some(group) = label(GROUP) else {
        return Ok(None);
    };
    let state = match &sandbox.state {
        SandboxState::Archived | SandboxState::Cancelled => return Ok(None),
        SandboxState::Archiving => MachineState::Stopping,
        SandboxState::Error => MachineState::Broken,
        state if state.is_operable() => MachineState::Ready,
        _ => MachineState::Starting,
    };
    let id = MachineId::parse(&sandbox.id).map_err(|_| {
        ComputeError::Unavailable("Boat named a machine in a way Nessa cannot read".to_owned())
    })?;
    let tags = MachineTags {
        group,
        index: label(INDEX),
        ask: label(ASK),
        until: label(UNTIL),
    };
    let shape = sandbox.type_.as_deref().unwrap_or_default();
    Ok(Some(tags.machine(id, shape, None, state)))
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn wrapped(command: &Command, input: &str) -> String {
    format!(
        "umask 077; d=$(mktemp -d) || exit 97; trap 'rm -rf \"$d\"' EXIT\n\
         mv {input} \"$d/in\" || exit 97\n\
         sh -c {script} <\"$d/in\" >\"$d/out\" 2>\"$d/err\"; code=$?\n\
         echo \"$code $(wc -c <\"$d/out\") $(wc -c <\"$d/err\")\"\n\
         head -c {MOST_OUT} \"$d/out\" | base64 | tr -d '\\n'; echo\n\
         head -c {MOST_ERR} \"$d/err\" | base64 | tr -d '\\n'; echo",
        script = quoted(command.script()),
    )
}

fn unwrapped(stdout: &str) -> Option<CommandEnd> {
    let mut lines = stdout.lines();
    let mut head = lines.next()?.split_whitespace();
    let code = head.next()?.parse().ok()?;
    let mut kept = || -> Option<Kept> {
        let size: usize = head.next()?.parse().ok()?;
        let bytes = STANDARD.decode(lines.next()?).ok()?;
        Some(Kept {
            cut: bytes.len() < size,
            bytes,
        })
    };
    Some(CommandEnd {
        code,
        stdout: kept()?,
        stderr: kept()?,
    })
}

impl BoatProvider {
    pub fn new(config: BoatConfig, keys: Arc<dyn BoatKeys>) -> Self {
        Self { config, keys }
    }

    async fn api(&self) -> Result<Api, ComputeError> {
        let key = self.keys.key().await?;
        let off = |error| ComputeError::Unavailable(said(&error));
        let config = ClientConfig::new(key.as_str())
            .and_then(|config| config.with_base_path(&self.config.api))
            .map_err(off)?
            .with_request_timeout(CALL_TIME)
            .with_retry(RetryConfig::disabled());
        Api::new(config).map_err(off)
    }

    async fn sandboxes(
        &self,
        api: &Api,
        group: Option<&GroupName>,
    ) -> Result<Vec<Sandbox>, ComputeError> {
        let mut found = Vec::new();
        let mut cursor = None;
        loop {
            let page = api
                .sandboxes(Some(&SandboxesQuery {
                    limit: Some(PAGE),
                    cursor: cursor.take(),
                    label: group.map(|group| format!("{GROUP}={group}")),
                    ..SandboxesQuery::default()
                }))
                .await
                .map_err(unread)?;
            found.extend(page.sandboxes);
            match page
                .page_info
                .and_then(|info| info.has_more.then_some(info.next_cursor))
            {
                Some(Some(next)) => cursor = Some(next),
                _ => return Ok(found),
            }
        }
    }
}

#[async_trait]
impl ComputeProvider for BoatProvider {
    fn cloud(&self) -> ComputeCloud {
        ComputeCloud::Boat
    }

    fn longest_time(&self) -> Duration {
        LONGEST_TIME
    }

    async fn offers(&self) -> Result<Vec<Offer>, ComputeError> {
        let offer = |shape: &str| Offer {
            shape: shape.to_owned(),
            gpu: None,
            gpus: 0,
            cents_per_hour: None,
            regions: Regions::NotTold,
        };
        Ok(SHAPES.into_iter().map(offer).collect())
    }

    async fn list(&self, group: Option<&GroupName>) -> Result<Vec<Machine>, ComputeError> {
        let api = self.api().await?;
        let mut machines = Vec::new();
        for sandbox in self.sandboxes(&api, group).await? {
            machines.extend(machine(&sandbox)?);
        }
        machines.retain(|machine| group.is_none_or(|group| machine.group == *group));
        Ok(machines)
    }

    async fn start(&self, spec: &MachineSpec) -> Result<Machine, ComputeError> {
        let seconds = u32::try_from(spec.time.as_secs()).map_err(|_| Refusal::Time)?;
        let name = spec.group.machine(spec.index);
        let labels = [
            (GROUP, spec.group.as_str().to_owned()),
            (INDEX, spec.index.to_string()),
            (UNTIL, spec.until.to_string()),
            (ASK, spec.ask.as_str().to_owned()),
        ];
        let labels: BTreeMap<String, String> = labels
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect();
        let options = CreateOptions {
            idempotency_key: Some(format!("{name}-{}", spec.until)),
            ..CreateOptions::default()
        };
        let request = CreateSandboxRequest {
            type_: Some(spec.shape.clone()),
            ttl_seconds: Some(Some(seconds)),
            no_env: Some(true),
            snapshots: Some(false),
            from: spec.image.clone(),
            name: Some(name),
            labels: Some(labels),
            ..CreateSandboxRequest::default()
        };
        let made = self
            .api()
            .await?
            .create(Some(request), &options)
            .await
            .map_err(unchanged)?;
        machine(&made.sandbox)?
            .filter(|machine| {
                machine.group == spec.group
                    && machine.index == spec.index
                    && machine.ask == spec.ask
            })
            .ok_or_else(|| ComputeError::Uncertain("Boat answered with another machine".to_owned()))
    }

    async fn stop(&self, machines: &[MachineId]) -> Result<(), ComputeError> {
        let api = self.api().await?;
        let mut failed = None;
        for id in machines {
            match api.delete_sandbox(id.as_str()).await.map_err(unchanged) {
                Ok(_) | Err(ComputeError::NotFound) => {}
                Err(error) => failed = Some(error),
            }
        }
        failed.map_or(Ok(()), Err)
    }

    async fn run(&self, machine: &Machine, command: &Command) -> Result<CommandEnd, ComputeError> {
        if command.input().len() > MOST_WRITTEN {
            return Err(Refusal::TooLarge.into());
        }
        let api = self.api().await?;
        let input = format!("/tmp/nessa-in-{}", Uuid::new_v4().simple());
        api.write_file(
            machine.id.as_str(),
            FileWriteRequest {
                path: input.clone(),
                content: STANDARD.encode(command.input()),
                encoding: Some("base64".to_owned()),
            },
        )
        .await
        .map_err(|error| match unchanged(error) {
            ComputeError::Uncertain(why) => ComputeError::Unavailable(why),
            other => other,
        })?;
        let seconds = u32::try_from(command.time().as_secs().max(1)).map_err(|_| Refusal::Time)?;
        let request = CommandRequest::new(wrapped(command, &input)).with_timeout_seconds(seconds);
        let ran = api
            .command(machine.id.as_str(), request)
            .await
            .map_err(unchanged)?;
        if ran.timed_out {
            return Err(ComputeError::Uncertain(
                "the command ran past its time and may still run".to_owned(),
            ));
        }
        unwrapped(&ran.stdout).ok_or_else(|| {
            ComputeError::Uncertain("Boat's answer to the command was not readable".to_owned())
        })
    }

    async fn private_address(&self, _machine: &Machine) -> Result<Option<IpAddr>, ComputeError> {
        Ok(None)
    }
}
