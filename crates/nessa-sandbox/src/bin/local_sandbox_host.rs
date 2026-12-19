#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use nessa_deployment_core::{CellId, DeploymentId, StoreIncarnation};
use nessa_sandbox::{
    application::{
        InstanceState, SandboxError, SandboxProvider, SecretSource, SecretValue, SnapshotRequest,
    },
    infrastructure::{
        boat::fake::FakeBoat,
        ec2::fake::FakeEc2,
        labels::{hex, unhex32},
        local_process::{ChildRunners, LocalProcessConfig, LocalProcessProvider, RunnerProcesses},
        secret_variable_name, FileSnapshotBlobs, MemorySandboxSecrets, StoredSecrets,
    },
    EgressRule, EnvName, EnvValue, Generation, HostName, ImageRef, InstanceKey, SandboxId,
    SandboxLabels, SandboxSize, SandboxSpec, SecretRef, SnapshotRef,
};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[path = "local_sandbox_host/clouds.rs"]
mod clouds;
#[path = "local_sandbox_host/leader.rs"]
mod leader;

use clouds::FakeCloud;
use leader::Leader;

struct EnvironmentSecrets;

#[async_trait]
impl SecretSource for EnvironmentSecrets {
    async fn reveal(&self, secret: &SecretRef) -> Result<SecretValue, SandboxError> {
        std::env::var(secret_variable_name(secret))
            .map(SecretValue::new)
            .map_err(|_| {
                SandboxError::InvalidSpec(format!("no secret {}", secret_variable_name(secret)))
            })
    }
}

fn bootstrap() -> SecretRef {
    SecretRef {
        scope: "deployment".to_owned(),
        name: "sandbox-bootstrap".to_owned(),
    }
}

fn text<'a>(request: &'a Value, field: &str) -> Result<&'a str, String> {
    request[field]
        .as_str()
        .ok_or_else(|| format!("{field} is missing"))
}

fn key(request: &Value) -> Result<InstanceKey, String> {
    Ok(InstanceKey {
        sandbox: SandboxId::for_conversation(text(request, "conversation")?)
            .map_err(|error| error.to_string())?,
        store: StoreIncarnation::parse(text(request, "store")?)
            .map_err(|error| error.to_string())?,
        generation: Generation::new(request["generation"].as_u64().unwrap_or(0))
            .map_err(|error| error.to_string())?,
    })
}

fn image() -> ImageRef {
    ImageRef {
        repository: "local/nessa-sandbox".to_owned(),
        digest: [0; 32],
    }
}

const SIZE: SandboxSize = SandboxSize {
    vcpu_milli: 1000,
    memory_mib: 1024,
    disk_gib: 1,
};

fn spec(request: &Value, key: &InstanceKey) -> Result<SandboxSpec, String> {
    let deployment =
        DeploymentId::new(text(request, "deployment")?).map_err(|error| error.to_string())?;
    Ok(SandboxSpec {
        image: image(),
        size: SIZE,
        egress: vec![EgressRule::Allow {
            host: HostName::new("localhost").map_err(|error| error.to_string())?,
            port: 443,
        }],
        environment: BTreeMap::from([
            (
                EnvName::new("NESSA_SANDBOX").map_err(|error| error.to_string())?,
                EnvValue::Literal(key.sandbox.to_string()),
            ),
            (
                EnvName::new("NESSA_BOOTSTRAP_TOKEN").map_err(|error| error.to_string())?,
                EnvValue::Secret(bootstrap()),
            ),
        ]),
        labels: SandboxLabels {
            deployment,
            cell: CellId::new("local").map_err(|error| error.to_string())?,
            conversation: key.sandbox.conversation().to_owned(),
            store: key.store,
            generation: key.generation,
        },
    })
}

fn snapshot(request: &Value) -> Result<SnapshotRef, String> {
    let shot = &request["snapshot"];
    Ok(SnapshotRef {
        id: text(shot, "id")?.to_owned(),
        generation: Generation::new(shot["generation"].as_u64().unwrap_or(0))
            .map_err(|error| error.to_string())?,
        bytes: shot["bytes"].as_u64().unwrap_or(0),
        sha256: unhex32(text(shot, "sha256")?).ok_or("sha256 is not 64 hex digits")?,
    })
}

fn state(state: InstanceState) -> &'static str {
    match state {
        InstanceState::Absent => "absent",
        InstanceState::Starting => "starting",
        InstanceState::Running => "running",
        InstanceState::Stopping => "stopping",
        InstanceState::Stopped => "stopped",
        InstanceState::Gone => "gone",
    }
}

fn error(error: SandboxError) -> String {
    match error {
        SandboxError::Refused(refusal) => format!("refused:{refusal:?}"),
        SandboxError::NotFound => "notFound".to_owned(),
        SandboxError::SnapshotTooLarge { max_bytes } => format!("snapshotTooLarge:{max_bytes}"),
        SandboxError::Uncertain(detail) => format!("uncertain:{detail}"),
        SandboxError::Unavailable(detail) => format!("unavailable:{detail}"),
        SandboxError::InvalidSpec(detail) => format!("invalidSpec:{detail}"),
    }
}

const MACHINE_TICK: Duration = Duration::from_millis(50);
const MACHINE_TRUST: &str = "SSL_CERT_FILE";

async fn machines(cloud: Arc<dyn FakeCloud>, runners: ChildRunners, root: PathBuf) {
    let trust = std::env::var(MACHINE_TRUST).ok();
    let mut known = BTreeSet::new();
    loop {
        let seen = cloud.machines();
        let listed: BTreeSet<String> = seen.iter().map(|machine| machine.name.clone()).collect();
        let vanished = known
            .difference(&listed)
            .cloned()
            .map(|name| clouds::Machine {
                name,
                powered: false,
                ended: true,
                environment: BTreeMap::new(),
            });
        let every: Vec<clouds::Machine> = seen
            .into_iter()
            .chain(vanished.collect::<Vec<_>>())
            .collect();
        known = listed;
        for machine in every {
            let clouds::Machine {
                name,
                powered,
                ended,
                mut environment,
            } = machine;
            let folder = root.join(&name);
            let alive = runners.alive(&name, &folder).await;
            if powered && !alive {
                if let Some(trust) = &trust {
                    environment.insert(MACHINE_TRUST.to_owned(), trust.clone());
                }
                let made = tokio::fs::create_dir_all(folder.join("fs")).await;
                if let Err(error) = match made {
                    Ok(()) => runners.spawn(&name, &folder, &environment).await,
                    Err(error) => Err(SandboxError::Unavailable(error.to_string())),
                } {
                    eprintln!("nessa-local-sandbox-host: {name}: {error:?}");
                }
            }
            if !powered && alive {
                if let Err(error) = runners.kill(&name, &folder).await {
                    eprintln!("nessa-local-sandbox-host: {name}: {error:?}");
                }
            }
            if ended && !alive {
                let _ = tokio::fs::remove_dir_all(&folder).await;
            }
        }
        nessa_timer::clock::sleep(MACHINE_TICK).await;
    }
}

async fn cell(
    kind: &str,
    root: PathBuf,
    runner: PathBuf,
    image: &str,
) -> Result<Arc<dyn FakeCloud>, String> {
    let image = ImageRef::parse(image).ok_or("--image takes repository@sha256:<64 hex>")?;
    let cloud: Arc<dyn FakeCloud> = match kind {
        "boat" => Arc::new(FakeBoat::serve().await.map_err(|error| error.to_string())?),
        _ => Arc::new(FakeEc2::serve().await.map_err(|error| error.to_string())?),
    };
    cloud.admit(&image);
    tokio::spawn(machines(
        cloud.clone(),
        ChildRunners::new(runner),
        root.join("instances"),
    ));
    Ok(cloud)
}

struct CloudSide {
    cloud: Arc<dyn FakeCloud>,
    led: Arc<dyn SandboxProvider>,
    secrets: Arc<MemorySandboxSecrets>,
    leader: Option<Leader>,
}

impl CloudSide {
    async fn answer(&mut self, request: &Value) -> Option<Result<Value, String>> {
        if let Some(answered) = clouds::answer(self.cloud.as_ref(), request) {
            return Some(answered);
        }
        if !request["op"].as_str()?.starts_with("leader") {
            return None;
        }
        if self.leader.is_none() {
            match Leader::over(
                self.led.clone(),
                self.secrets.clone(),
                self.cloud.clone(),
                request,
            ) {
                Ok(leader) => self.leader = Some(leader),
                Err(error) => return Some(Err(error)),
            }
        }
        self.leader.as_ref()?.answer(request).await
    }
}

async fn cloud_side(
    cloud: Arc<dyn FakeCloud>,
    root: &std::path::Path,
    blobs: FileSnapshotBlobs,
    snapshot_max_bytes: u64,
) -> Result<(Arc<dyn SandboxProvider>, CloudSide), String> {
    let provider = cloud.provider(Arc::new(EnvironmentSecrets), blobs, snapshot_max_bytes)?;
    let secrets = leader::secrets();
    let led = cloud.provider(
        Arc::new(StoredSecrets(secrets.clone())),
        FileSnapshotBlobs::new(root.join("leader-snapshots"))
            .map_err(|error| format!("{error:?}"))?,
        snapshot_max_bytes,
    )?;
    Ok((
        provider,
        CloudSide {
            cloud,
            led,
            secrets,
            leader: None,
        },
    ))
}

async fn answer(provider: &Arc<dyn SandboxProvider>, request: &Value) -> Result<Value, String> {
    let listed = |listed: Vec<nessa_sandbox::application::Listed>| {
        Value::Array(
            listed
                .into_iter()
                .map(|listed| json!({ "name": listed.key.name(), "state": state(listed.state) }))
                .collect(),
        )
    };
    Ok(match text(request, "op")? {
        "race" => {
            let key = key(request)?;
            let spec = spec(request, &key)?;
            let creates: Vec<_> = (0..request["count"].as_u64().unwrap_or(2))
                .map(|_| {
                    let (provider, key, spec) = (provider.clone(), key.clone(), spec.clone());
                    tokio::spawn(async move { provider.create(&key, &spec).await })
                })
                .collect();
            let mut answers = Vec::new();
            for create in creates {
                answers.push(match create.await {
                    Ok(Ok(created)) => json!({ "instance": created.instance.0 }),
                    Ok(Err(refused)) => json!({ "error": error(refused) }),
                    Err(joined) => json!({ "error": joined.to_string() }),
                });
            }
            Value::Array(answers)
        }
        "create" => {
            let key = key(request)?;
            let created = provider
                .create(&key, &spec(request, &key)?)
                .await
                .map_err(error)?;
            json!({ "instance": created.instance.0, "name": key.name(), "state": state(created.state) })
        }
        "restore" => {
            let key = key(request)?;
            let created = provider
                .restore(&key, &spec(request, &key)?, &snapshot(request)?)
                .await
                .map_err(error)?;
            json!({ "instance": created.instance.0, "name": key.name(), "state": state(created.state) })
        }
        "start" => {
            provider.start(&key(request)?).await.map_err(error)?;
            json!("asked")
        }
        "stop" => {
            provider.stop(&key(request)?).await.map_err(error)?;
            json!("asked")
        }
        "state" => json!(state(provider.state(&key(request)?).await.map_err(error)?)),
        "snapshot" => {
            let shot = provider
                .snapshot(&key(request)?, SnapshotRequest::default())
                .await
                .map_err(error)?;
            json!({ "id": shot.id, "generation": shot.generation.get(), "bytes": shot.bytes, "sha256": hex(&shot.sha256) })
        }
        "deleteSnapshot" => {
            provider
                .delete_snapshot(&snapshot(request)?)
                .await
                .map_err(error)?;
            json!("asked")
        }
        "destroy" => json!(format!(
            "{:?}",
            provider.destroy(&key(request)?).await.map_err(error)?
        )),
        "list" => {
            let sandbox = SandboxId::for_conversation(text(request, "conversation")?)
                .map_err(|error| error.to_string())?;
            listed(provider.list(&sandbox).await.map_err(error)?)
        }
        "listDeployment" => {
            let deployment = DeploymentId::new(text(request, "deployment")?)
                .map_err(|error| error.to_string())?;
            listed(provider.list_deployment(&deployment).await.map_err(error)?)
        }
        other => return Err(format!("unknown op {other}")),
    })
}

enum Fake {
    Side(Box<CloudSide>),
    Cell(Arc<dyn FakeCloud>),
}

type Hosted = (Option<Arc<dyn SandboxProvider>>, Option<Fake>);

fn main() -> ExitCode {
    let mut root = None;
    let mut runner = None;
    let mut fake = None;
    let mut cell_kind = None;
    let mut cell_image = None;
    let mut snapshot_max_bytes = 256 * 1024 * 1024;
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--root" => root = words.next().map(PathBuf::from),
            "--runner" => runner = words.next().map(PathBuf::from),
            "--fake" => fake = words.next(),
            "--cell" => cell_kind = words.next(),
            "--image" => cell_image = words.next(),
            "--snapshot-max-bytes" => {
                snapshot_max_bytes = words.next().and_then(|n| n.parse().ok()).unwrap_or(0)
            }
            other => {
                eprintln!("unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }
    let (Some(root), true) = (
        root,
        runner.is_some() != fake.is_some()
            && !(fake.is_some() && cell_kind.is_some())
            && cell_kind.is_some() == cell_image.is_some()
            && matches!(fake.as_deref(), None | Some("ec2" | "boat"))
            && matches!(cell_kind.as_deref(), None | Some("ec2" | "boat")),
    ) else {
        eprintln!(
            "usage: nessa-local-sandbox-host --root DIR (--runner PATH [--cell ec2|boat --image IMAGE] | --fake ec2|boat) [--snapshot-max-bytes N]"
        );
        return ExitCode::from(2);
    };
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return ExitCode::from(1);
    };
    runtime.block_on(async move {
        let blobs = match FileSnapshotBlobs::new(root.join("snapshots")) {
            Ok(blobs) => blobs,
            Err(error) => {
                eprintln!("nessa-local-sandbox-host: {error:?}");
                return ExitCode::from(2);
            }
        };
        let built: Result<Hosted, String> = match (runner, cell_kind.zip(cell_image)) {
            (Some(runner), Some((kind, image))) => cell(&kind, root.clone(), runner, &image)
                .await
                .map(|cloud| (None, Some(Fake::Cell(cloud)))),
            (Some(runner), None) => LocalProcessProvider::new(
                LocalProcessConfig {
                    root: root.join("sandboxes"),
                    snapshot_max_bytes,
                },
                Arc::new(ChildRunners::new(runner)),
                Arc::new(EnvironmentSecrets),
                Arc::new(blobs),
            )
            .map(|provider| (Some(Arc::new(provider) as Arc<dyn SandboxProvider>), None))
            .map_err(|error| format!("{error:?}")),
            (None, _) => {
                let cloud: Result<Arc<dyn FakeCloud>, String> = match fake.as_deref() {
                    Some("boat") => clouds::boat().await.map(|boat| Arc::new(boat) as _),
                    _ => clouds::ec2().await.map(|ec2| Arc::new(ec2) as _),
                };
                match cloud {
                    Ok(cloud) => cloud_side(cloud, &root, blobs, snapshot_max_bytes)
                        .await
                        .map(|(provider, side)| (Some(provider), Some(Fake::Side(Box::new(side))))),
                    Err(error) => Err(error),
                }
            }
        };
        let (provider, mut fake) = match built {
            Ok(built) => built,
            Err(error) => {
                eprintln!("nessa-local-sandbox-host: {error}");
                return ExitCode::from(2);
            }
        };
        let mut lines = BufReader::new(tokio::io::stdin()).lines();
        let mut stdout = tokio::io::stdout();
        while let Ok(Some(line)) = lines.next_line().await {
            let reply = match serde_json::from_str::<Value>(&line) {
                Ok(request) => {
                    let sided = match fake.as_mut() {
                        Some(Fake::Side(side)) => side.answer(&request).await,
                        Some(Fake::Cell(cloud)) => clouds::answer(cloud.as_ref(), &request),
                        None => None,
                    };
                    let answered = match (sided, &provider) {
                        (Some(answered), _) => answered,
                        (None, Some(provider)) => answer(provider, &request).await,
                        (None, None) => {
                            Err("the cell answers only its fake cloud's ops".to_owned())
                        }
                    };
                    match answered {
                        Ok(ok) => json!({ "id": request["id"], "ok": ok }),
                        Err(message) => json!({ "id": request["id"], "error": message }),
                    }
                }
                Err(parse) => json!({ "id": null, "error": format!("not JSON: {parse}") }),
            };
            if stdout
                .write_all(format!("{reply}\n").as_bytes())
                .await
                .and(stdout.flush().await)
                .is_err()
            {
                break;
            }
        }
        ExitCode::SUCCESS
    })
}
