use std::{io::Write, net::IpAddr, path::PathBuf, sync::Arc, time::Duration};

use async_trait::async_trait;
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_local_storage::{create_directory, PrivateTempFile};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::Mutex;
use zeroize::Zeroizing;

use crate::{
    application::ComputeProvider,
    domain::{
        Command, CommandEnd, ComputeCloud, ComputeError, GroupName, Kept, Machine, MachineId,
        MachineSpec, MachineState, MachineTags, Offer, Refusal, Regions, MOST_OUTPUT_BYTES,
    },
    infrastructure::{Program, ProgramEnv, ProgramError, Programs},
};

const HELPER: &str = include_str!("modal/helper.mjs");
const LONGEST_TIME: Duration = Duration::from_secs(24 * 60 * 60);
const CALL_TIME: Duration = Duration::from_secs(120);
const REACH_TIME: Duration = Duration::from_secs(60);
const START_TIME: Duration = Duration::from_secs(30 * 60);
const MOST_ANSWER_BYTES: usize = 8 * 1024 * 1024;
const ADDRESS_SCRIPT: &str = "getent ahostsv6 i6pn.modal.local | head -n 1 | cut -d ' ' -f 1";
pub const DEFAULT_IMAGE: &str = "python:3.12";

const GPUS: [(&str, &[u16]); 11] = [
    ("T4", &[1, 2, 4, 8]),
    ("L4", &[1, 2, 4, 8]),
    ("A10", &[1, 2, 4]),
    ("L40S", &[1, 2, 4, 8]),
    ("A100-40GB", &[1, 2, 4, 8]),
    ("A100-80GB", &[1, 2, 4, 8]),
    ("RTX-PRO-6000", &[1]),
    ("H100", &[1, 2, 4, 8]),
    ("H200", &[1, 2, 4, 8]),
    ("B200", &[1, 2, 4, 8]),
    ("B300", &[1, 2, 4, 8]),
];
const NO_GPU: &str = "cpu";

#[derive(Clone)]
pub struct ModalToken {
    pub id: Zeroizing<String>,
    pub secret: Zeroizing<String>,
}

#[async_trait]
pub trait ModalKeys: Send + Sync + 'static {
    async fn token(&self) -> Result<ModalToken, ComputeError>;
}

#[derive(Clone)]
pub struct ModalConfig {
    pub node: PathBuf,
    pub env: ProgramEnv,
    pub folder: PathBuf,
}

pub struct ModalProvider {
    config: ModalConfig,
    keys: Arc<dyn ModalKeys>,
    programs: Arc<dyn Programs>,
    helper: Mutex<Option<PathBuf>>,
}

#[derive(Serialize)]
struct Asked<'a> {
    token: Token<'a>,
    #[serde(flatten)]
    ask: Ask<'a>,
}

#[derive(Serialize)]
struct Token<'a> {
    id: &'a str,
    secret: &'a str,
}

#[derive(Serialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
enum Ask<'a> {
    List {
        group: Option<&'a str>,
    },
    Start {
        name: String,
        group: &'a str,
        index: u16,
        shape: &'a str,
        gpu: Option<String>,
        region: Option<&'a str>,
        image: &'a str,
        ask: &'a str,
        until: u64,
        time_ms: u64,
        private_network: bool,
    },
    Stop {
        ids: Vec<&'a str>,
    },
    Run {
        id: &'a str,
        script: &'a str,
        input: Zeroizing<String>,
        time_ms: u64,
        keep: usize,
    },
}

impl Ask<'_> {
    fn changes(&self) -> bool {
        !matches!(self, Self::List { .. })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Answer<T> {
    Ok(T),
    Error(Told),
}

#[derive(Deserialize)]
struct Told {
    kind: ToldKind,
    detail: String,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum ToldKind {
    KeyRefused,
    Quota,
    NoRoom,
    NotFound,
    Rejected,
    Lost,
}

#[derive(Deserialize)]
struct Sandbox {
    id: String,
    state: String,
    group: String,
    index: String,
    shape: String,
    region: Option<String>,
    ask: String,
    until: String,
}

#[derive(Deserialize)]
struct Ran {
    code: i32,
    stdout: Part,
    stderr: Part,
}

#[derive(Deserialize)]
struct Part {
    bytes: String,
    cut: bool,
}

impl Part {
    fn kept(self) -> Result<Kept, ComputeError> {
        Ok(Kept {
            bytes: STANDARD
                .decode(self.bytes)
                .map_err(|_| ComputeError::Uncertain("the output was not readable".to_owned()))?,
            cut: self.cut,
        })
    }
}

fn whole_seconds(time: Duration) -> u64 {
    let more = u64::from(time.subsec_nanos() > 0);
    time.as_secs().saturating_add(more).saturating_mul(1_000)
}

fn shape(gpu: &str, count: u16) -> String {
    format!("{gpu}x{count}")
}

pub fn offers() -> Vec<Offer> {
    let gpus = GPUS.iter().flat_map(|(gpu, counts)| {
        counts.iter().map(|count| Offer {
            shape: shape(gpu, *count),
            gpu: Some((*gpu).to_owned()),
            gpus: *count,
            cents_per_hour: None,
            regions: Regions::NotTold,
        })
    });
    std::iter::once(Offer {
        shape: NO_GPU.to_owned(),
        gpu: None,
        gpus: 0,
        cents_per_hour: None,
        regions: Regions::NotTold,
    })
    .chain(gpus)
    .collect()
}

fn machine(sandbox: &Sandbox) -> Result<Option<Machine>, ComputeError> {
    if sandbox.group.is_empty() {
        return Ok(None);
    }
    let state = match sandbox.state.as_str() {
        "ready" => MachineState::Ready,
        "terminating" => MachineState::Stopping,
        "terminated" => return Ok(None),
        _ => MachineState::Starting,
    };
    let id = MachineId::parse(&sandbox.id).map_err(|_| {
        ComputeError::Unavailable("Modal named a machine in a way Nessa cannot read".to_owned())
    })?;
    let tags = MachineTags {
        group: &sandbox.group,
        index: Some(&sandbox.index),
        ask: Some(&sandbox.ask),
        until: Some(&sandbox.until),
    };
    Ok(Some(tags.machine(
        id,
        &sandbox.shape,
        sandbox.region.as_deref(),
        state,
    )))
}

fn told(told: Told, changes: bool) -> ComputeError {
    let detail: String = told.detail.chars().take(300).collect();
    match told.kind {
        ToldKind::KeyRefused => Refusal::KeyRefused.into(),
        ToldKind::Quota => Refusal::Quota.into(),
        ToldKind::NoRoom => Refusal::NoRoom.into(),
        ToldKind::NotFound => ComputeError::NotFound,
        ToldKind::Rejected => Refusal::Rejected(detail).into(),
        ToldKind::Lost if changes => ComputeError::Uncertain(detail),
        ToldKind::Lost => ComputeError::Unavailable(detail),
    }
}

impl ModalProvider {
    pub fn new(config: ModalConfig, keys: Arc<dyn ModalKeys>, programs: Arc<dyn Programs>) -> Self {
        Self {
            config,
            keys,
            programs,
            helper: Mutex::new(None),
        }
    }

    async fn helper(&self) -> Result<PathBuf, ComputeError> {
        let mut helper = self.helper.lock().await;
        if let Some(path) = helper.as_ref().filter(|path| path.exists()) {
            return Ok(path.clone());
        }
        let digest = Sha256::digest(HELPER.as_bytes());
        let name: String = digest[..8]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let path = self.config.folder.join(format!("modal-{name}.mjs"));
        create_directory(&self.config.folder)
            .and_then(|()| PrivateTempFile::new_in(&self.config.folder))
            .and_then(|mut file| {
                file.as_file_mut().write_all(HELPER.as_bytes())?;
                file.persist(&path)
            })
            .map_err(|error| {
                ComputeError::Unavailable(format!("Modal's client could not be written: {error}"))
            })?;
        *helper = Some(path.clone());
        Ok(path)
    }

    async fn ask<T: for<'a> Deserialize<'a>>(
        &self,
        ask: Ask<'_>,
        time: Duration,
    ) -> Result<T, ComputeError> {
        let changes = ask.changes();
        let lost = |detail: String| {
            if changes {
                ComputeError::Uncertain(detail)
            } else {
                ComputeError::Unavailable(detail)
            }
        };
        let helper = self.helper().await?;
        let token = self.keys.token().await?;
        let input = serde_json::to_vec(&Asked {
            token: Token {
                id: &token.id,
                secret: &token.secret,
            },
            ask,
        })
        .map_err(|error| ComputeError::Unavailable(error.to_string()))?;
        let mut env = (self.config.env)().await;
        env.push((
            "MODAL_CONFIG_PATH".into(),
            self.config.folder.join("no-modal-config").into(),
        ));
        let ended = self
            .programs
            .run(Program {
                path: self.config.node.clone(),
                args: vec![helper.into()],
                env,
                input: Zeroizing::new(input),
                time,
                keep: MOST_ANSWER_BYTES,
            })
            .await
            .map_err(|error| match error {
                ProgramError::NotStarted(detail) => ComputeError::Unavailable(detail),
                ProgramError::TimedOut => lost("Modal did not answer in time".to_owned()),
                ProgramError::Lost(detail) => lost(detail),
            })?;
        match serde_json::from_slice(&ended.stdout.bytes) {
            Ok(Answer::Ok(answer)) => Ok(answer),
            Ok(Answer::Error(error)) => Err(told(error, changes)),
            Err(_) => Err(lost(format!(
                "Modal's client ended with {:?} and no answer",
                ended.code
            ))),
        }
    }
}

#[async_trait]
impl ComputeProvider for ModalProvider {
    fn cloud(&self) -> ComputeCloud {
        ComputeCloud::Modal
    }

    fn longest_time(&self) -> Duration {
        LONGEST_TIME
    }

    async fn offers(&self) -> Result<Vec<Offer>, ComputeError> {
        Ok(offers())
    }

    async fn list(&self, group: Option<&GroupName>) -> Result<Vec<Machine>, ComputeError> {
        let ask = Ask::List {
            group: group.map(GroupName::as_str),
        };
        let sandboxes: Vec<Sandbox> = self.ask(ask, CALL_TIME).await?;
        let mut machines = Vec::with_capacity(sandboxes.len());
        for sandbox in &sandboxes {
            machines.extend(machine(sandbox)?);
        }
        Ok(machines)
    }

    async fn start(&self, spec: &MachineSpec) -> Result<Machine, ComputeError> {
        let offer = offers()
            .into_iter()
            .find(|offer| offer.shape == spec.shape)
            .ok_or(Refusal::ShapeNotOffered)?;
        let ask = Ask::Start {
            name: spec.group.machine(spec.index),
            group: spec.group.as_str(),
            index: spec.index,
            shape: &spec.shape,
            gpu: offer.gpu.map(|gpu| format!("{gpu}:{}", offer.gpus)),
            region: spec.region.as_deref(),
            image: spec.image.as_deref().unwrap_or(DEFAULT_IMAGE),
            ask: spec.ask.as_str(),
            until: spec.until,
            time_ms: whole_seconds(spec.time),
            private_network: spec.reachable_by_group,
        };
        let sandbox: Sandbox = self.ask(ask, START_TIME).await?;
        machine(&sandbox)?
            .filter(|machine| {
                machine.group == spec.group
                    && machine.index == spec.index
                    && machine.ask == spec.ask
            })
            .ok_or_else(|| {
                ComputeError::Uncertain("Modal answered with another machine".to_owned())
            })
    }

    async fn stop(&self, machines: &[MachineId]) -> Result<(), ComputeError> {
        let ask = Ask::Stop {
            ids: machines.iter().map(MachineId::as_str).collect(),
        };
        let _: Option<()> = self.ask(ask, CALL_TIME).await?;
        Ok(())
    }

    async fn run(&self, machine: &Machine, command: &Command) -> Result<CommandEnd, ComputeError> {
        let ask = Ask::Run {
            id: machine.id.as_str(),
            script: command.script(),
            input: Zeroizing::new(STANDARD.encode(command.input())),
            time_ms: whole_seconds(command.time()),
            keep: MOST_OUTPUT_BYTES,
        };
        let ran: Ran = self.ask(ask, command.time() + REACH_TIME).await?;
        Ok(CommandEnd {
            code: ran.code,
            stdout: ran.stdout.kept()?,
            stderr: ran.stderr.kept()?,
        })
    }

    async fn private_address(&self, machine: &Machine) -> Result<Option<IpAddr>, ComputeError> {
        let command = Command::new(ADDRESS_SCRIPT, Vec::new(), CALL_TIME)?;
        let ran = self.run(machine, &command).await?;
        let said = String::from_utf8_lossy(&ran.stdout.bytes);
        Ok(said.trim().parse().ok())
    }
}
