//! `nessa-local-sandbox-host`: the local-process provider on its own, driven
//! one JSON line at a time on stdin, for the stress fixture
//! (`verification/desktop/scripts/lib/local-sandbox-host.mjs`) before a
//! gateway composes the provider (P2-6e).
//!
//! `--root DIR --runner PATH [--snapshot-max-bytes N]`. Each request is
//! `{"id", "op", ...}` and each answer `{"id", "ok": ...}` or
//! `{"id", "error": ...}`. A spec's bootstrap token is the secret
//! `deployment/sandbox-bootstrap`, revealed from the host's environment under
//! its Fly secret name (`NESSA_DEPLOYMENT__SANDBOX_BOOTSTRAP`).
#![cfg_attr(not(test), warn(clippy::disallowed_methods, clippy::disallowed_types))]

use std::{collections::BTreeMap, path::PathBuf, process::ExitCode, sync::Arc};

use async_trait::async_trait;
use nessa_deployment::{CellId, DeploymentId, StoreIncarnation};
use nessa_sandbox::{
    application::{
        InstanceState, SandboxError, SandboxProvider, SecretSource, SecretValue, SnapshotRequest,
    },
    infrastructure::{
        fly_secret_name,
        local_process::{ChildRunners, LocalProcessConfig, LocalProcessProvider},
        FileSnapshotBlobs,
    },
    EgressRule, EnvName, EnvValue, Generation, HostName, ImageRef, InstanceKey, SandboxId,
    SandboxLabels, SandboxSize, SandboxSpec, SecretRef, SnapshotRef,
};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

struct EnvironmentSecrets;

#[async_trait]
impl SecretSource for EnvironmentSecrets {
    async fn reveal(&self, secret: &SecretRef) -> Result<SecretValue, SandboxError> {
        std::env::var(fly_secret_name(secret))
            .map(SecretValue::new)
            .map_err(|_| {
                SandboxError::InvalidSpec(format!("no secret {}", fly_secret_name(secret)))
            })
    }
}

fn bootstrap() -> SecretRef {
    SecretRef {
        scope: "deployment".to_owned(),
        name: "sandbox-bootstrap".to_owned(),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex32(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut bytes = [0u8; 32];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(index * 2..index * 2 + 2)?, 16).ok()?;
    }
    Some(bytes)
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

fn spec(request: &Value, key: &InstanceKey) -> Result<SandboxSpec, String> {
    let deployment =
        DeploymentId::new(text(request, "deployment")?).map_err(|error| error.to_string())?;
    Ok(SandboxSpec {
        image: ImageRef {
            repository: "local/nessa-sandbox".to_owned(),
            digest: [0; 32],
        },
        size: SandboxSize {
            vcpu_milli: 1000,
            memory_mib: 1024,
            disk_gib: 1,
        },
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

async fn answer(provider: &LocalProcessProvider, request: &Value) -> Result<Value, String> {
    let listed = |listed: Vec<nessa_sandbox::application::Listed>| {
        Value::Array(
            listed
                .into_iter()
                .map(|listed| json!({ "name": listed.key.name(), "state": state(listed.state) }))
                .collect(),
        )
    };
    Ok(match text(request, "op")? {
        "create" => {
            let key = key(request)?;
            let created = provider
                .create(&key, &spec(request, &key)?)
                .await
                .map_err(error)?;
            json!({ "instance": created.instance.0, "state": state(created.state) })
        }
        "restore" => {
            let key = key(request)?;
            let created = provider
                .restore(&key, &spec(request, &key)?, &snapshot(request)?)
                .await
                .map_err(error)?;
            json!({ "instance": created.instance.0, "state": state(created.state) })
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

fn main() -> ExitCode {
    let mut root = None;
    let mut runner = None;
    let mut snapshot_max_bytes = 256 * 1024 * 1024;
    let mut words = std::env::args().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--root" => root = words.next().map(PathBuf::from),
            "--runner" => runner = words.next().map(PathBuf::from),
            "--snapshot-max-bytes" => {
                snapshot_max_bytes = words.next().and_then(|n| n.parse().ok()).unwrap_or(0)
            }
            other => {
                eprintln!("unknown argument {other}");
                return ExitCode::from(2);
            }
        }
    }
    let (Some(root), Some(runner)) = (root, runner) else {
        eprintln!(
            "usage: nessa-local-sandbox-host --root DIR --runner PATH [--snapshot-max-bytes N]"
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
        let provider = LocalProcessProvider::new(
            LocalProcessConfig {
                root: root.join("sandboxes"),
                snapshot_max_bytes,
            },
            Arc::new(ChildRunners::new(runner)),
            Arc::new(EnvironmentSecrets),
            Arc::new(FileSnapshotBlobs::new(root.join("snapshots"))),
        );
        let mut lines = BufReader::new(tokio::io::stdin()).lines();
        let mut stdout = tokio::io::stdout();
        while let Ok(Some(line)) = lines.next_line().await {
            let reply = match serde_json::from_str::<Value>(&line) {
                Ok(request) => match answer(&provider, &request).await {
                    Ok(ok) => json!({ "id": request["id"], "ok": ok }),
                    Err(message) => json!({ "id": request["id"], "error": message }),
                },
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
        // Dropping the provider kills every runner it started.
        ExitCode::SUCCESS
    })
}
