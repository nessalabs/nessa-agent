use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex, MutexGuard},
};

use async_trait::async_trait;
use nessa_deployment_core::DeploymentId;
use sha2::{Digest, Sha256};

use crate::{
    application::{
        Asked, Created, Destroyed, EgressEnforcement, Idempotency, InstanceState, Listed,
        ProviderCapabilities, ProviderKind, SandboxError, SandboxProvider, SandboxRefusal,
        SandboxSecrets, SnapshotMode, SnapshotRequest,
    },
    domain::{
        EnvValue, InstanceKey, ProviderInstanceId, SandboxId, SandboxSpec, SecretRef, SnapshotRef,
    },
};

type Tree = BTreeMap<String, Vec<u8>>;

pub struct MemoryProvider {
    max_snapshot_bytes: u64,
    runner_uploads: bool,
    secrets: Arc<dyn SandboxSecrets>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    instances: BTreeMap<InstanceKey, Instance>,
    retired: BTreeSet<String>,
    snapshots: BTreeMap<String, (SnapshotRef, Tree)>,
    created: u64,
    snapshots_taken: u64,
    lose_next_answer: bool,
    refuse_stops: bool,
}

struct Instance {
    id: ProviderInstanceId,
    deployment: DeploymentId,
    state: InstanceState,
    settles_to: Option<InstanceState>,
    workspace: Tree,
    runner_environment: BTreeMap<String, String>,
}

impl MemoryProvider {
    pub fn new(max_snapshot_bytes: u64, secrets: BTreeMap<SecretRef, String>) -> Self {
        let store = super::MemorySandboxSecrets::new();
        for (at, value) in secrets {
            let _ = store.write(&at, value.as_bytes());
        }
        Self::with_secrets(max_snapshot_bytes, Arc::new(store))
    }

    pub fn with_secrets(max_snapshot_bytes: u64, secrets: Arc<dyn SandboxSecrets>) -> Self {
        Self {
            max_snapshot_bytes,
            runner_uploads: false,
            secrets,
            state: Mutex::new(State::default()),
        }
    }

    pub fn snapshotting_only_through_its_runner(self) -> Self {
        Self {
            runner_uploads: true,
            ..self
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn lose_next_answer(&self) {
        self.state().lose_next_answer = true;
    }

    pub fn refuse_stops(&self, refuse: bool) {
        self.state().refuse_stops = refuse;
    }

    pub fn write_workspace(
        &self,
        key: &InstanceKey,
        path: &str,
        bytes: &[u8],
    ) -> Result<(), SandboxError> {
        let mut state = self.state();
        let instance = state
            .instances
            .get_mut(key)
            .filter(|instance| instance.state == InstanceState::Running)
            .ok_or(SandboxError::NotFound)?;
        instance.workspace.insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }

    pub fn workspace_digest(&self, key: &InstanceKey) -> Result<[u8; 32], SandboxError> {
        self.state()
            .instances
            .get(key)
            .map(|instance| tree_digest(&instance.workspace))
            .ok_or(SandboxError::NotFound)
    }

    pub fn runner_environment(
        &self,
        key: &InstanceKey,
    ) -> Result<BTreeMap<String, String>, SandboxError> {
        self.state()
            .instances
            .get(key)
            .map(|instance| instance.runner_environment.clone())
            .ok_or(SandboxError::NotFound)
    }

    fn answer<T>(&self, state: &mut State, answer: T) -> Result<T, SandboxError> {
        if std::mem::take(&mut state.lose_next_answer) {
            return Err(SandboxError::Uncertain("the answer was lost".to_owned()));
        }
        Ok(answer)
    }

    fn admit(
        &self,
        state: &mut State,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: Option<&SnapshotRef>,
    ) -> Result<Created, SandboxError> {
        if state.retired.contains(&key.name()) {
            return Err(SandboxError::Refused(SandboxRefusal::KeyRetired));
        }
        if let Some(instance) = state.instances.get(key) {
            let created = Created {
                instance: instance.id.clone(),
                state: instance.state,
            };
            return self.answer(state, created);
        }
        if spec.labels.store != key.store
            || spec.labels.generation != key.generation
            || spec.labels.conversation != key.sandbox.conversation()
        {
            return Err(SandboxError::InvalidSpec(
                "labels name another instance key".to_owned(),
            ));
        }
        let workspace = match from {
            None => Tree::new(),
            Some(from) => match state.snapshots.get(&from.id) {
                Some((stored, tree)) if stored == from => tree.clone(),
                _ => return Err(SandboxError::NotFound),
            },
        };
        let mut runner_environment = BTreeMap::new();
        for (name, value) in &spec.environment {
            let value = match value {
                EnvValue::Literal(text) => text.clone(),
                EnvValue::Secret(secret) => self
                    .secrets
                    .read(secret)
                    .ok()
                    .flatten()
                    .and_then(|value| String::from_utf8(value.to_vec()).ok())
                    .ok_or_else(|| {
                        SandboxError::InvalidSpec(format!(
                            "no secret {}/{}",
                            secret.scope, secret.name
                        ))
                    })?,
            };
            runner_environment.insert(name.as_str().to_owned(), value);
        }
        state.created += 1;
        let instance = Instance {
            id: ProviderInstanceId(format!("memory-{}", state.created)),
            deployment: spec.labels.deployment.clone(),
            state: InstanceState::Starting,
            settles_to: Some(InstanceState::Running),
            workspace,
            runner_environment,
        };
        let created = Created {
            instance: instance.id.clone(),
            state: instance.state,
        };
        state.instances.insert(key.clone(), instance);
        self.answer(state, created)
    }
}

fn tree_digest(tree: &Tree) -> [u8; 32] {
    let mut hash = Sha256::new();
    for (path, bytes) in tree {
        hash.update((path.len() as u64).to_be_bytes());
        hash.update(path.as_bytes());
        hash.update((bytes.len() as u64).to_be_bytes());
        hash.update(bytes);
    }
    hash.finalize().into()
}

fn listed(key: &InstanceKey, instance: &Instance) -> Listed {
    Listed {
        key: key.clone(),
        instance: instance.id.clone(),
        state: instance.state,
    }
}

#[async_trait]
impl SandboxProvider for MemoryProvider {
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            kind: ProviderKind::Memory,
            snapshots: if self.runner_uploads {
                SnapshotMode::RunnerUpload {
                    max_bytes: self.max_snapshot_bytes,
                }
            } else {
                SnapshotMode::Native {
                    max_bytes: self.max_snapshot_bytes,
                }
            },
            egress: EgressEnforcement::None,
            idempotency: Idempotency::Native,
        }
    }

    async fn create(&self, key: &InstanceKey, spec: &SandboxSpec) -> Result<Created, SandboxError> {
        let mut state = self.state();
        self.admit(&mut state, key, spec, None)
    }

    async fn restore(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: &SnapshotRef,
    ) -> Result<Created, SandboxError> {
        let mut state = self.state();
        self.admit(&mut state, key, spec, Some(from))
    }

    async fn start(&self, key: &InstanceKey) -> Result<Asked, SandboxError> {
        let mut state = self.state();
        let instance = state.instances.get_mut(key).ok_or(SandboxError::NotFound)?;
        if matches!(
            instance.state,
            InstanceState::Stopping | InstanceState::Stopped
        ) {
            instance.state = InstanceState::Starting;
            instance.settles_to = Some(InstanceState::Running);
        }
        self.answer(&mut state, Asked::Asked)
    }

    async fn stop(&self, key: &InstanceKey) -> Result<Asked, SandboxError> {
        let mut state = self.state();
        if state.refuse_stops {
            return Err(SandboxError::Unavailable("stops are refused".to_owned()));
        }
        if let Some(instance) = state.instances.get_mut(key) {
            if matches!(
                instance.state,
                InstanceState::Starting | InstanceState::Running
            ) {
                instance.state = InstanceState::Stopping;
                instance.settles_to = Some(InstanceState::Stopped);
            }
        }
        self.answer(&mut state, Asked::Asked)
    }

    async fn state(&self, key: &InstanceKey) -> Result<InstanceState, SandboxError> {
        let mut state = self.state();
        let retired = state.retired.contains(&key.name());
        Ok(match state.instances.get_mut(key) {
            Some(instance) => {
                if let Some(next) = instance.settles_to.take() {
                    instance.state = next;
                }
                instance.state
            }
            None if retired => InstanceState::Gone,
            None => InstanceState::Absent,
        })
    }

    async fn snapshot(
        &self,
        key: &InstanceKey,
        request: SnapshotRequest,
    ) -> Result<SnapshotRef, SandboxError> {
        let mut state = self.state();
        let instance = state.instances.get(key).ok_or(SandboxError::NotFound)?;
        let bytes: u64 = instance
            .workspace
            .iter()
            .map(|(path, contents)| (path.len() + contents.len()) as u64)
            .sum();
        if bytes > self.max_snapshot_bytes {
            return Err(SandboxError::SnapshotTooLarge {
                max_bytes: self.max_snapshot_bytes,
            });
        }
        let tree = instance.workspace.clone();
        state.snapshots_taken += 1;
        let snapshot = SnapshotRef {
            id: request.upload.map_or_else(
                || format!("{}-snapshot-{}", key.name(), state.snapshots_taken),
                |upload| upload.id,
            ),
            generation: key.generation,
            bytes,
            sha256: tree_digest(&tree),
        };
        state
            .snapshots
            .insert(snapshot.id.clone(), (snapshot.clone(), tree));
        self.answer(&mut state, snapshot)
    }

    async fn delete_snapshot(&self, snapshot: &SnapshotRef) -> Result<Asked, SandboxError> {
        let mut state = self.state();
        state.snapshots.remove(&snapshot.id);
        self.answer(&mut state, Asked::Asked)
    }

    async fn destroy(&self, key: &InstanceKey) -> Result<Destroyed, SandboxError> {
        let mut state = self.state();
        let ended = match state.instances.remove(key) {
            Some(_) => Destroyed::Confirmed,
            None => Destroyed::NotFound,
        };
        state.retired.insert(key.name());
        self.answer(&mut state, ended)
    }

    async fn list(&self, sandbox: &SandboxId) -> Result<Vec<Listed>, SandboxError> {
        Ok(self
            .state()
            .instances
            .iter()
            .filter(|(key, _)| &key.sandbox == sandbox)
            .map(|(key, instance)| listed(key, instance))
            .collect())
    }

    async fn list_deployment(
        &self,
        deployment: &DeploymentId,
    ) -> Result<Vec<Listed>, SandboxError> {
        Ok(self
            .state()
            .instances
            .iter()
            .filter(|(_, instance)| &instance.deployment == deployment)
            .map(|(key, instance)| listed(key, instance))
            .collect())
    }
}
