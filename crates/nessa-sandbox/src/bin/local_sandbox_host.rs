#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

use std::{collections::BTreeMap, path::PathBuf, process::ExitCode, sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_deployment::{CellId, DeploymentId, StoreIncarnation};
use nessa_sandbox::{
    application::{
        InstanceState, SandboxError, SandboxProvider, SecretSource, SecretValue, SnapshotRequest,
    },
    infrastructure::{
        ec2::{
            fake::{self, FakeEc2},
            image_tag, AwsKeys, AwsSecret, Ec2Config, Ec2SandboxProvider, Ec2Size, StaticKeys,
        },
        labels::{hex, unhex32},
        local_process::{ChildRunners, LocalProcessConfig, LocalProcessProvider, RunnerProcesses},
        secret_variable_name, FileSnapshotBlobs, MemorySandboxSecrets, StoredSecrets,
    },
    EgressRule, EnvName, EnvValue, Generation, HostName, ImageRef, InstanceKey, SandboxId,
    SandboxLabels, SandboxSize, SandboxSpec, SecretRef, SnapshotRef,
};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[path = "local_sandbox_host/leader.rs"]
mod leader;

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

const EC2_CALL_TIMEOUT: Duration = Duration::from_secs(1);

fn ec2_answer(ec2: &FakeEc2, request: &Value) -> Option<Result<Value, String>> {
    let op = request["op"].as_str()?;
    let running = || "the key has no running instance".to_owned();
    Some(match op {
        "fault" => {
            let mut state = ec2.lock();
            if let Some(lag) = request["lag"].as_u64() {
                state.lag = u32::try_from(lag).unwrap_or(u32::MAX);
            }
            if request["loseNext"].as_bool() == Some(true) {
                state.lose_next_change = Some(EC2_CALL_TIMEOUT * 2);
            }
            if let Some(forgets) = request["forgetTokens"].as_bool() {
                state.forgets_tokens = forgets;
            }
            if let Some(name) = request["hide"].as_str() {
                for instance in &mut state.instances {
                    if instance.tags.get("nessa_key").map(String::as_str) == Some(name) {
                        instance.hidden_for = 1;
                    }
                }
            }
            Ok(json!("set"))
        }
        "endpoint" => Ok(json!(ec2.endpoint())),
        "instances" => Ok(Value::Array(
            ec2.lock()
                .instances
                .iter()
                .map(|instance| {
                    json!({
                        "id": instance.id,
                        "state": instance.state,
                        "name": instance.tags.get("nessa_key"),
                        "token": instance.launch.get("ClientToken"),
                        "type": instance.launch.get("InstanceType"),
                        "tags": instance.tags,
                    })
                })
                .collect(),
        )),
        "write" => key(request).and_then(|key| {
            let path = text(request, "path")?;
            let bytes = text(request, "text")?.as_bytes();
            ec2.write_workspace(&key, path, bytes)
                .map(|()| json!("written"))
                .ok_or_else(running)
        }),
        "digest" => key(request).and_then(|key| {
            ec2.workspace_digest(&key)
                .map(|digest| json!(hex(&digest)))
                .ok_or_else(running)
        }),
        "environment" => key(request).and_then(|key| {
            let environment = ec2.environment(&key).ok_or_else(running)?;
            let expected = std::env::var(secret_variable_name(&bootstrap())).ok();
            Ok(json!({
                "names": environment.keys().collect::<Vec<_>>(),
                "bootstrapDelivered": environment.get("NESSA_BOOTSTRAP_TOKEN") == expected.as_ref(),
            }))
        }),
        _ => return None,
    })
}

const MACHINE_TICK: Duration = Duration::from_millis(50);
const MACHINE_TRUST: &str = "SSL_CERT_FILE";

async fn machines(ec2: FakeEc2, runners: ChildRunners, root: PathBuf) {
    let trust = std::env::var(MACHINE_TRUST).ok();
    loop {
        let seen: Vec<_> = ec2
            .lock()
            .instances
            .iter()
            .filter_map(|instance| {
                Some((
                    instance.tags.get("nessa_key")?.clone(),
                    instance.state.clone(),
                    instance.environment.clone(),
                ))
            })
            .collect();
        for (name, state, mut environment) in seen {
            let folder = root.join(&name);
            let powered = matches!(state.as_str(), "pending" | "running");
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
            if matches!(state.as_str(), "shutting-down" | "terminated") && !alive {
                let _ = tokio::fs::remove_dir_all(&folder).await;
            }
        }
        nessa_timer::clock::sleep(MACHINE_TICK).await;
    }
}

async fn ec2_cell(root: PathBuf, runner: PathBuf, image: &str) -> Result<FakeEc2, String> {
    let image = ImageRef::parse(image).ok_or("--ec2-cell takes repository@sha256:<64 hex>")?;
    let ec2 = FakeEc2::serve().await.map_err(|error| error.to_string())?;
    ec2.admit_image(&image_tag(&image));
    tokio::spawn(machines(
        ec2.clone(),
        ChildRunners::new(runner),
        root.join("instances"),
    ));
    Ok(ec2)
}

fn ec2_provider(
    ec2: &FakeEc2,
    secrets: Arc<dyn SecretSource>,
    snapshots: FileSnapshotBlobs,
    snapshot_max_bytes: u64,
) -> Result<Ec2SandboxProvider, String> {
    let mut config = Ec2Config::new(fake::REGION, fake::LAUNCH_TEMPLATE);
    config.endpoint = ec2.endpoint();
    config.sizes = vec![Ec2Size {
        vcpu_milli: SIZE.vcpu_milli,
        memory_mib: SIZE.memory_mib,
        instance_type: "t4g.micro".to_owned(),
    }];
    config.snapshot_max_bytes = snapshot_max_bytes;
    config.call_timeout = EC2_CALL_TIMEOUT;
    config.mismatch_backoff = Duration::from_millis(20);
    config.mismatch_retries = 20;
    let keys = StaticKeys(AwsKeys {
        access_key: fake::ACCESS_KEY.to_owned(),
        secret_key: AwsSecret::new(fake::SECRET_KEY),
        session_token: None,
        expires_at_ms: None,
    });
    Ec2SandboxProvider::new(
        config,
        Arc::new(keys),
        secrets,
        Arc::new(snapshots),
        Arc::new(ec2.clone()),
    )
    .map_err(|error| format!("{error:?}"))
}

struct Ec2Side {
    ec2: FakeEc2,
    led: Arc<dyn SandboxProvider>,
    secrets: Arc<MemorySandboxSecrets>,
    leader: Option<Leader>,
}

impl Ec2Side {
    async fn answer(&mut self, request: &Value) -> Option<Result<Value, String>> {
        if let Some(answered) = ec2_answer(&self.ec2, request) {
            return Some(answered);
        }
        if !request["op"].as_str()?.starts_with("leader") {
            return None;
        }
        if self.leader.is_none() {
            match Leader::over(
                self.led.clone(),
                self.secrets.clone(),
                self.ec2.clone(),
                request,
            ) {
                Ok(leader) => self.leader = Some(leader),
                Err(error) => return Some(Err(error)),
            }
        }
        self.leader.as_ref()?.answer(request).await
    }
}

async fn ec2_side(
    root: &std::path::Path,
    blobs: FileSnapshotBlobs,
    snapshot_max_bytes: u64,
) -> Result<(Arc<dyn SandboxProvider>, Ec2Side), String> {
    let ec2 = FakeEc2::serve().await.map_err(|error| error.to_string())?;
    ec2.admit_image(&image_tag(&image()));
    let provider = ec2_provider(
        &ec2,
        Arc::new(EnvironmentSecrets),
        blobs,
        snapshot_max_bytes,
    )?;
    let secrets = leader::secrets();
    let led = ec2_provider(
        &ec2,
        Arc::new(StoredSecrets(secrets.clone())),
        FileSnapshotBlobs::new(root.join("leader-snapshots"))
            .map_err(|error| format!("{error:?}"))?,
        snapshot_max_bytes,
    )?;
    Ok((
        Arc::new(provider),
        Ec2Side {
            ec2,
            led: Arc::new(led),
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

enum Ec2 {
    Side(Box<Ec2Side>),
    Cell(FakeEc2),
}

type Hosted = (Option<Arc<dyn SandboxProvider>>, Option<Ec2>);

fn main() -> ExitCode {
    let mut root = None;
    let mut runner = None;
    let mut ec2_fake = false;
    let mut ec2_cell_image = None;
    let mut snapshot_max_bytes = 256 * 1024 * 1024;
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--root" => root = words.next().map(PathBuf::from),
            "--runner" => runner = words.next().map(PathBuf::from),
            "--ec2-fake" => ec2_fake = true,
            "--ec2-cell" => ec2_cell_image = words.next(),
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
        runner.is_some() != ec2_fake && !(ec2_fake && ec2_cell_image.is_some()),
    ) else {
        eprintln!(
            "usage: nessa-local-sandbox-host --root DIR (--runner PATH [--ec2-cell IMAGE] | --ec2-fake) [--snapshot-max-bytes N]"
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
        let built: Result<Hosted, String> = match (runner, ec2_cell_image) {
            (Some(runner), Some(image)) => ec2_cell(root.clone(), runner, &image)
                .await
                .map(|ec2| (None, Some(Ec2::Cell(ec2)))),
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
            (None, _) => ec2_side(&root, blobs, snapshot_max_bytes)
                .await
                .map(|(provider, side)| (Some(provider), Some(Ec2::Side(Box::new(side))))),
        };
        let (provider, mut ec2) = match built {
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
                    let sided = match ec2.as_mut() {
                        Some(Ec2::Side(side)) => side.answer(&request).await,
                        Some(Ec2::Cell(ec2)) => ec2_answer(ec2, &request),
                        None => None,
                    };
                    let answered = match (sided, &provider) {
                        (Some(answered), _) => answered,
                        (None, Some(provider)) => answer(provider, &request).await,
                        (None, None) => Err("the cell answers only the EC2 fake's ops".to_owned()),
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
