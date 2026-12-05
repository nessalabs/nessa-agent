//! `LocalProcessProvider`: an instance is a folder `<root>/instances/<name>/`
//! and a runner child process started with `--root <folder>/fs` (contracts
//! §2.5). It is idempotent by key natively: one lock is held across each call,
//! and the folder is the key's one record. A destroyed key leaves a tombstone
//! in `<root>/retired/`, so it stays retired across restarts of the host.
//!
//! The process table is on disk for the `local-sandbox-host.mjs` fixture:
//! each folder holds `instance.json` (the key's labels and environment
//! references, never a secret value) and `runner.pid` while its runner lives.
//! Run as an ordinary user, the runner cannot hold turns to the proxy, so the
//! provider reports egress `None`.
mod process;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use async_trait::async_trait;
use nessa_deployment::DeploymentId;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

pub use process::ChildRunners;

use crate::{
    application::{
        Asked, Created, Destroyed, EgressEnforcement, Idempotency, InstanceState, Listed,
        ProviderCapabilities, ProviderKind, SandboxError, SandboxProvider, SandboxRefusal,
        SecretSource, SnapshotBlobs, SnapshotMode, SnapshotRequest,
    },
    domain::{
        EnvValue, InstanceKey, ProviderInstanceId, SandboxId, SandboxSpec, SecretRef, SnapshotRef,
    },
    infrastructure::{
        file_blobs::url_path,
        labels::{snapshot_id, InstanceLabels},
        runner_cli::{archive_answer, archive_arguments, restore_environment, ArchiveTarget},
    },
};

pub const INSTANCE_FILE: &str = "instance.json";
pub const PID_FILE: &str = "runner.pid";

/// What the provider needs from the operating system: start and stop one
/// runner per instance, and run the runner's command line to completion.
/// `ChildRunners` is the real one.
#[async_trait]
pub trait RunnerProcesses: Send + Sync + 'static {
    /// Starts the runner of `name` on `folder` with exactly `environment`, and
    /// writes its pid to `<folder>/runner.pid`.
    async fn spawn(
        &self,
        name: &str,
        folder: &Path,
        environment: &BTreeMap<String, String>,
    ) -> Result<(), SandboxError>;
    /// Whether the runner of `name` is still running; reaps it if not.
    async fn alive(&self, name: &str) -> bool;
    /// Asks the runner of `name` to stop; it is killed after the grace.
    async fn stop(&self, name: &str);
    /// Kills the runner of `name` now and waits for it.
    async fn kill(&self, name: &str);
    /// Runs the runner's command line on `folder` and gives its exit code and
    /// standard output.
    async fn run(&self, folder: &Path, arguments: &[String])
        -> Result<(i32, String), SandboxError>;
}

pub struct LocalProcessConfig {
    pub root: PathBuf,
    pub snapshot_max_bytes: u64,
}

pub struct LocalProcessProvider {
    root: PathBuf,
    snapshot_max_bytes: u64,
    processes: Arc<dyn RunnerProcesses>,
    secrets: Arc<dyn SecretSource>,
    blobs: Arc<dyn SnapshotBlobs>,
    lock: Mutex<BTreeSet<String>>,
    lose_next_answer: AtomicBool,
}

/// An environment entry as `instance.json` keeps it: a secret by reference.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
enum Entry {
    Literal(String),
    Secret { scope: String, name: String },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct InstanceFile {
    labels: BTreeMap<String, String>,
    environment: BTreeMap<String, Entry>,
}

fn io(context: &str) -> impl Fn(std::io::Error) -> SandboxError + '_ {
    move |error| SandboxError::Unavailable(format!("{context}: {error}"))
}

impl LocalProcessProvider {
    pub fn new(
        config: LocalProcessConfig,
        processes: Arc<dyn RunnerProcesses>,
        secrets: Arc<dyn SecretSource>,
        blobs: Arc<dyn SnapshotBlobs>,
    ) -> Self {
        Self {
            root: config.root,
            snapshot_max_bytes: config.snapshot_max_bytes,
            processes,
            secrets,
            blobs,
            lock: Mutex::new(BTreeSet::new()),
            lose_next_answer: AtomicBool::new(false),
        }
    }

    /// The contract's fault hook (case 12): the next call that changes
    /// something takes effect and then loses its answer.
    pub fn lose_next_answer(&self) {
        self.lose_next_answer.store(true, Ordering::SeqCst);
    }

    fn answer<T>(&self, answer: T) -> Result<T, SandboxError> {
        if self.lose_next_answer.swap(false, Ordering::SeqCst) {
            return Err(SandboxError::Uncertain("the answer was lost".to_owned()));
        }
        Ok(answer)
    }

    pub fn instance_folder(&self, key: &InstanceKey) -> PathBuf {
        self.root.join("instances").join(key.name())
    }

    /// The runner's root inside an instance folder.
    pub fn runner_root(&self, key: &InstanceKey) -> PathBuf {
        self.instance_folder(key).join("fs")
    }

    fn tombstone(&self, key: &InstanceKey) -> PathBuf {
        self.root.join("retired").join(key.name())
    }

    async fn read_instance(&self, folder: &Path) -> Result<Option<InstanceFile>, SandboxError> {
        match tokio::fs::read(folder.join(INSTANCE_FILE)).await {
            Ok(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|error| {
                SandboxError::Unavailable(format!("{}: {error}", folder.display()))
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(io("instance file")(error)),
        }
    }

    async fn reveal(
        &self,
        environment: &BTreeMap<String, Entry>,
    ) -> Result<BTreeMap<String, String>, SandboxError> {
        let mut revealed = BTreeMap::new();
        for (name, entry) in environment {
            let value = match entry {
                Entry::Literal(text) => text.clone(),
                Entry::Secret { scope, name } => self
                    .secrets
                    .reveal(&SecretRef {
                        scope: scope.clone(),
                        name: name.clone(),
                    })
                    .await?
                    .expose()
                    .to_owned(),
            };
            revealed.insert(name.clone(), value);
        }
        Ok(revealed)
    }

    async fn state_of(
        &self,
        stopping: &mut BTreeSet<String>,
        key: &InstanceKey,
    ) -> Result<InstanceState, SandboxError> {
        let name = key.name();
        if tokio::fs::try_exists(self.tombstone(key))
            .await
            .map_err(io("tombstone"))?
        {
            return Ok(InstanceState::Gone);
        }
        if self
            .read_instance(&self.instance_folder(key))
            .await?
            .is_none()
        {
            return Ok(InstanceState::Absent);
        }
        if self.processes.alive(&name).await {
            return Ok(if stopping.contains(&name) {
                InstanceState::Stopping
            } else {
                InstanceState::Running
            });
        }
        stopping.remove(&name);
        Ok(InstanceState::Stopped)
    }

    async fn admit(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        restore: Option<(String, [u8; 32])>,
    ) -> Result<Created, SandboxError> {
        let mut stopping = self.lock.lock().await;
        let instance = ProviderInstanceId(key.name());
        if tokio::fs::try_exists(self.tombstone(key))
            .await
            .map_err(io("tombstone"))?
        {
            return Err(SandboxError::Refused(SandboxRefusal::KeyRetired));
        }
        let folder = self.instance_folder(key);
        if self.read_instance(&folder).await?.is_some() {
            let state = self.state_of(&mut stopping, key).await?;
            return self.answer(Created { instance, state });
        }
        if spec.labels.store != key.store
            || spec.labels.generation != key.generation
            || spec.labels.conversation != key.sandbox.conversation()
        {
            return Err(SandboxError::InvalidSpec(
                "labels name another instance key".to_owned(),
            ));
        }
        let environment: BTreeMap<String, Entry> = spec
            .environment
            .iter()
            .map(|(name, value)| {
                let entry = match value {
                    EnvValue::Literal(text) => Entry::Literal(text.clone()),
                    EnvValue::Secret(secret) => Entry::Secret {
                        scope: secret.scope.clone(),
                        name: secret.name.clone(),
                    },
                };
                (name.as_str().to_owned(), entry)
            })
            .collect();
        let mut revealed = self.reveal(&environment).await?;
        if let Some((url, sha256)) = restore {
            revealed.extend(restore_environment(&url, &sha256));
        }
        let file = InstanceFile {
            labels: InstanceLabels::of(key, spec).to_pairs(),
            environment,
        };
        let runner_root = folder.join("fs");
        tokio::fs::create_dir_all(&runner_root)
            .await
            .map_err(io("instance folder"))?;
        let text = serde_json::to_vec_pretty(&file)
            .map_err(|error| SandboxError::Unavailable(error.to_string()))?;
        let partial = folder.join(format!("{INSTANCE_FILE}.partial"));
        tokio::fs::write(&partial, text)
            .await
            .map_err(io("instance file"))?;
        tokio::fs::rename(&partial, folder.join(INSTANCE_FILE))
            .await
            .map_err(io("instance file"))?;
        self.processes
            .spawn(&key.name(), &folder, &revealed)
            .await?;
        self.answer(Created {
            instance,
            state: InstanceState::Running,
        })
    }

    async fn listed_where(
        &self,
        keep: impl Fn(&InstanceLabels) -> bool,
    ) -> Result<Vec<Listed>, SandboxError> {
        let mut stopping = self.lock.lock().await;
        let mut entries = match tokio::fs::read_dir(self.root.join("instances")).await {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(io("instances")(error)),
        };
        let mut listed = Vec::new();
        while let Some(entry) = entries.next_entry().await.map_err(io("instances"))? {
            let Some(file) = self.read_instance(&entry.path()).await? else {
                continue;
            };
            // Never left out: a restore destroys what `list_deployment` shows.
            let labels = InstanceLabels::from_pairs(&file.labels).ok_or_else(|| {
                SandboxError::Unavailable(format!(
                    "{} carries labels this provider did not write",
                    entry.path().display()
                ))
            })?;
            if !keep(&labels) {
                continue;
            }
            let state = self.state_of(&mut stopping, &labels.key).await?;
            listed.push(Listed {
                instance: ProviderInstanceId(labels.key.name()),
                key: labels.key,
                state,
            });
        }
        listed.sort_by_key(|listed| listed.key.name());
        Ok(listed)
    }
}

#[async_trait]
impl SandboxProvider for LocalProcessProvider {
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            kind: ProviderKind::LocalProcess,
            snapshots: SnapshotMode::RunnerArchive {
                max_bytes: self.snapshot_max_bytes,
            },
            egress: EgressEnforcement::None,
            idempotency: Idempotency::Native,
        }
    }

    async fn create(&self, key: &InstanceKey, spec: &SandboxSpec) -> Result<Created, SandboxError> {
        self.admit(key, spec, None).await
    }

    async fn restore(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: &SnapshotRef,
    ) -> Result<Created, SandboxError> {
        let download = self.blobs.download(from).await?;
        self.admit(key, spec, Some((download.url, from.sha256)))
            .await
    }

    async fn start(&self, key: &InstanceKey) -> Result<Asked, SandboxError> {
        let mut stopping = self.lock.lock().await;
        let folder = self.instance_folder(key);
        let file = self
            .read_instance(&folder)
            .await?
            .ok_or(SandboxError::NotFound)?;
        if self.state_of(&mut stopping, key).await? == InstanceState::Stopped {
            let environment = self.reveal(&file.environment).await?;
            self.processes
                .spawn(&key.name(), &folder, &environment)
                .await?;
        }
        self.answer(Asked::Asked)
    }

    async fn stop(&self, key: &InstanceKey) -> Result<Asked, SandboxError> {
        let mut stopping = self.lock.lock().await;
        if self.state_of(&mut stopping, key).await? == InstanceState::Running {
            stopping.insert(key.name());
            self.processes.stop(&key.name()).await;
        }
        self.answer(Asked::Asked)
    }

    async fn state(&self, key: &InstanceKey) -> Result<InstanceState, SandboxError> {
        let mut stopping = self.lock.lock().await;
        self.state_of(&mut stopping, key).await
    }

    async fn snapshot(
        &self,
        key: &InstanceKey,
        request: SnapshotRequest,
    ) -> Result<SnapshotRef, SandboxError> {
        let _held = self.lock.lock().await;
        let folder = self.instance_folder(key);
        if self.read_instance(&folder).await?.is_none() {
            return Err(SandboxError::NotFound);
        }
        let id = snapshot_id(key)?;
        let upload = match request.upload {
            Some(upload) => upload,
            None => self.blobs.upload(&id, self.snapshot_max_bytes).await?,
        };
        let limit = upload.max_bytes.min(self.snapshot_max_bytes);
        let target = match url_path(&upload.url) {
            Some(path) => ArchiveTarget::Out(path.to_str().ok_or_else(|| {
                SandboxError::InvalidSpec("the snapshot path is not UTF-8".to_owned())
            })?),
            None => ArchiveTarget::Upload(&upload.url),
        };
        let (code, stdout) = self
            .processes
            .run(&folder, &archive_arguments(limit, target))
            .await?;
        let archived = archive_answer(&stdout, limit).map_err(|error| match error {
            SandboxError::SnapshotTooLarge { .. } => {
                SandboxError::SnapshotTooLarge { max_bytes: limit }
            }
            other if code != 0 => {
                SandboxError::Unavailable(format!("the runner's archive exited {code}: {other}"))
            }
            other => other,
        })?;
        self.answer(SnapshotRef {
            id,
            generation: key.generation,
            bytes: archived.bytes,
            sha256: archived.sha256,
        })
    }

    async fn delete_snapshot(&self, snapshot: &SnapshotRef) -> Result<Asked, SandboxError> {
        self.blobs.delete(snapshot).await?;
        self.answer(Asked::Asked)
    }

    async fn destroy(&self, key: &InstanceKey) -> Result<Destroyed, SandboxError> {
        let mut stopping = self.lock.lock().await;
        let name = key.name();
        self.processes.kill(&name).await;
        stopping.remove(&name);
        let tombstone = self.tombstone(key);
        tokio::fs::create_dir_all(tombstone.parent().unwrap_or(&self.root))
            .await
            .map_err(io("retired"))?;
        tokio::fs::write(&tombstone, b"")
            .await
            .map_err(io("tombstone"))?;
        match tokio::fs::remove_dir_all(self.instance_folder(key)).await {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(io("instance folder")(error)),
        }
        self.answer(Destroyed::Confirmed)
    }

    async fn list(&self, sandbox: &SandboxId) -> Result<Vec<Listed>, SandboxError> {
        self.listed_where(|labels| &labels.key.sandbox == sandbox)
            .await
    }

    async fn list_deployment(
        &self,
        deployment: &DeploymentId,
    ) -> Result<Vec<Listed>, SandboxError> {
        self.listed_where(|labels| &labels.deployment == deployment)
            .await
    }
}
