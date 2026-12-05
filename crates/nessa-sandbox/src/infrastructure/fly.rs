mod machines;

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_deployment::DeploymentId;
use serde_json::{json, Map, Value};

pub use machines::{install_tls_backend, CallError};
use machines::{name_taken, Machine, MachinesApi};

use crate::{
    application::{
        Asked, Created, Destroyed, EgressEnforcement, Idempotency, InstanceState, Listed,
        ProviderCapabilities, ProviderKind, SandboxError, SandboxProvider, SandboxRefusal,
        SecretValue, SnapshotBlobs, SnapshotMode, SnapshotRequest,
    },
    domain::{EnvValue, InstanceKey, ProviderInstanceId, SandboxId, SandboxSpec, SnapshotRef},
    infrastructure::{
        labels::{secret_variable_name, snapshot_id, InstanceLabels, KEY},
        runner_cli::{archive_answer, archive_arguments, provider_environment, ArchiveTarget},
    },
};

pub const DEFAULT_API: &str = "https://api.machines.dev";
pub const RUNNER_PATH: &str = "/opt/nessa/bin/nessa-sandbox-runner";

pub struct FlyConfig {
    pub api: String,
    pub app: String,
    pub token: SecretValue,
    pub region: Option<String>,
    pub snapshot_max_bytes: u64,
    pub max_disk_gib: u32,
    pub max_cpus: u32,
    pub runner_path: String,
    pub call_timeout: Duration,
    pub archive_timeout: Duration,
    pub conflict_retries: u32,
    pub conflict_backoff: Duration,
    pub egress: EgressEnforcement,
}

impl FlyConfig {
    pub fn new(app: impl Into<String>, token: SecretValue) -> Self {
        Self {
            api: DEFAULT_API.to_owned(),
            app: app.into(),
            token,
            region: None,
            snapshot_max_bytes: 2 * 1024 * 1024 * 1024,
            max_disk_gib: 50,
            max_cpus: 8,
            runner_path: RUNNER_PATH.to_owned(),
            call_timeout: Duration::from_secs(60),
            archive_timeout: Duration::from_secs(300),
            conflict_retries: 5,
            conflict_backoff: Duration::from_millis(500),
            egress: EgressEnforcement::InsideOnly,
        }
    }
}

pub struct FlyMachinesProvider {
    api: MachinesApi,
    blobs: Arc<dyn SnapshotBlobs>,
    region: Option<String>,
    snapshot_max_bytes: u64,
    max_disk_gib: u32,
    max_cpus: u32,
    runner_path: String,
    archive_timeout: Duration,
    conflict_retries: u32,
    conflict_backoff: Duration,
    egress: EgressEnforcement,
}

pub fn instance_state(state: &str) -> InstanceState {
    match state {
        "started" => InstanceState::Running,
        "stopping" | "suspending" => InstanceState::Stopping,
        "stopped" | "suspended" | "failed" => InstanceState::Stopped,
        "destroying" | "destroyed" => InstanceState::Gone,
        _ => InstanceState::Starting,
    }
}

fn destroyed(machine: &Machine) -> bool {
    instance_state(&machine.state) == InstanceState::Gone
}

enum Found {
    Nothing,
    Retired,
    Live(Machine),
}

fn found(machines: Vec<Machine>) -> Found {
    if machines.iter().any(destroyed) {
        return Found::Retired;
    }
    machines
        .into_iter()
        .min_by(|a, b| (&a.created_at, &a.id).cmp(&(&b.created_at, &b.id)))
        .map_or(Found::Nothing, Found::Live)
}

fn read_error(error: CallError) -> SandboxError {
    match error {
        CallError::Status(404, _) => SandboxError::NotFound,
        CallError::NotSent(detail) | CallError::Lost(detail) => SandboxError::Unavailable(detail),
        CallError::Status(status, detail) => {
            SandboxError::Unavailable(format!("fly answered {status}: {detail}"))
        }
    }
}

fn after_change(error: SandboxError) -> SandboxError {
    match error {
        SandboxError::Uncertain(detail) => SandboxError::Uncertain(detail),
        other => SandboxError::Uncertain(format!("after the change took effect: {other}")),
    }
}

fn write_error(error: CallError) -> SandboxError {
    match error {
        CallError::NotSent(detail) => SandboxError::Unavailable(detail),
        CallError::Lost(detail) => SandboxError::Uncertain(detail),
        CallError::Status(404, _) => SandboxError::NotFound,
        CallError::Status(429, detail) => {
            SandboxError::Unavailable(format!("rate limited: {detail}"))
        }
        CallError::Status(status, detail) if status >= 500 => {
            SandboxError::Uncertain(format!("fly answered {status}: {detail}"))
        }
        CallError::Status(400, detail) => SandboxError::InvalidSpec(detail),
        CallError::Status(status, detail) => {
            SandboxError::Unavailable(format!("fly answered {status}: {detail}"))
        }
    }
}

impl FlyMachinesProvider {
    pub fn new(config: FlyConfig, blobs: Arc<dyn SnapshotBlobs>) -> Result<Self, SandboxError> {
        let api = MachinesApi::new(&config.api, &config.app, config.token, config.call_timeout)
            .map_err(read_error)?;
        Ok(Self {
            api,
            blobs,
            region: config.region,
            snapshot_max_bytes: config.snapshot_max_bytes,
            max_disk_gib: config.max_disk_gib,
            max_cpus: config.max_cpus,
            runner_path: config.runner_path,
            archive_timeout: config.archive_timeout,
            conflict_retries: config.conflict_retries,
            conflict_backoff: config.conflict_backoff,
            egress: config.egress,
        })
    }

    async fn lookup(&self, key: &InstanceKey) -> Result<Vec<Machine>, SandboxError> {
        self.api
            .list(KEY, &key.name(), true)
            .await
            .map_err(read_error)
    }

    async fn live(&self, key: &InstanceKey) -> Result<Option<Machine>, SandboxError> {
        Ok(match found(self.lookup(key).await?) {
            Found::Live(machine) => Some(machine),
            Found::Nothing | Found::Retired => None,
        })
    }

    fn body(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        restore: Option<(String, [u8; 32])>,
    ) -> Result<Value, SandboxError> {
        if spec.labels.store != key.store
            || spec.labels.generation != key.generation
            || spec.labels.conversation != key.sandbox.conversation()
        {
            return Err(SandboxError::InvalidSpec(
                "labels name another instance key".to_owned(),
            ));
        }
        let cpus = spec.size.vcpu_milli / 1000;
        if cpus == 0
            || spec.size.vcpu_milli % 1000 != 0
            || cpus > self.max_cpus
            || spec.size.disk_gib == 0
            || spec.size.disk_gib > self.max_disk_gib
            || spec.size.memory_mib == 0
            || spec.size.memory_mib % 256 != 0
        {
            return Err(SandboxError::Refused(SandboxRefusal::SizeNotOffered));
        }
        let mut environment = Map::new();
        let mut secrets = Vec::new();
        for (name, value) in &spec.environment {
            match value {
                EnvValue::Literal(text) => {
                    environment.insert(name.as_str().to_owned(), Value::String(text.clone()));
                }
                EnvValue::Secret(secret) => secrets.push(json!({
                    "env_var": name.as_str(),
                    "name": secret_variable_name(secret),
                })),
            }
        }
        for (name, value) in provider_environment(
            spec,
            restore.as_ref().map(|(url, sha256)| (url.as_str(), sha256)),
        )? {
            environment.insert(name, Value::String(value));
        }
        let metadata: Map<String, Value> = InstanceLabels::of(key, spec)
            .to_pairs()
            .into_iter()
            .map(|(name, value)| (name, Value::String(value)))
            .collect();
        let mut body = json!({
            "name": key.name(),
            "config": {
                "image": spec.image.to_string(),
                "guest": {
                    "cpu_kind": "shared",
                    "cpus": cpus,
                    "memory_mb": spec.size.memory_mib,
                },
                "rootfs": { "size_gb": spec.size.disk_gib, "persist": "always" },
                "env": environment,
                "metadata": metadata,
                "restart": { "policy": "no" },
                "auto_destroy": false,
                "processes": [{
                    "ignore_app_secrets": true,
                    "secrets": secrets,
                }],
            },
        });
        if let Some(region) = &self.region {
            body["region"] = Value::String(region.clone());
        }
        Ok(body)
    }

    async fn ensure(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: Option<&SnapshotRef>,
    ) -> Result<Created, SandboxError> {
        self.body(key, spec, None)?;
        let mut body = None;
        for attempt in 0..=self.conflict_retries {
            if attempt > 0 {
                nessa_timer::clock::sleep(self.conflict_backoff).await;
            }
            match found(self.lookup(key).await?) {
                Found::Retired => return Err(SandboxError::Refused(SandboxRefusal::KeyRetired)),
                Found::Live(machine) => return Ok(created(&machine)),
                Found::Nothing => {}
            }
            let body = match &mut body {
                Some(body) => body,
                None => {
                    let restore = match from {
                        Some(from) => Some((self.blobs.download(from).await?.url, from.sha256)),
                        None => None,
                    };
                    body.insert(self.body(key, spec, restore)?)
                }
            };
            match self.api.create(body.clone()).await {
                Ok(machine) => {
                    let checked = self.lookup(key).await.map_err(after_change)?;
                    if let Found::Retired = found(checked) {
                        self.api
                            .destroy(&machine.id)
                            .await
                            .map_err(|error| after_change(write_error(error)))?;
                        return Err(SandboxError::Refused(SandboxRefusal::KeyRetired));
                    }
                    return Ok(created(&machine));
                }
                Err(CallError::Status(status, _)) if name_taken(status) => continue,
                Err(error) => return Err(write_error(error)),
            }
        }
        Err(SandboxError::Unavailable(format!(
            "fly says {key} is taken but does not list its machine yet"
        )))
    }

    fn listed(machines: Vec<Machine>) -> Result<Vec<Listed>, SandboxError> {
        machines
            .into_iter()
            .filter(|machine| !destroyed(machine))
            .map(|machine| {
                let labels =
                    InstanceLabels::from_pairs(&machine.config.metadata).ok_or_else(|| {
                        SandboxError::Unavailable(format!(
                            "machine {} carries labels this adapter did not write",
                            machine.id
                        ))
                    })?;
                Ok(Listed {
                    key: labels.key,
                    instance: ProviderInstanceId(machine.id),
                    state: instance_state(&machine.state),
                })
            })
            .collect()
    }
}

fn created(machine: &Machine) -> Created {
    Created {
        instance: ProviderInstanceId(machine.id.clone()),
        state: instance_state(&machine.state),
    }
}

#[async_trait]
impl SandboxProvider for FlyMachinesProvider {
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            kind: ProviderKind::FlyMachines,
            snapshots: SnapshotMode::RunnerArchive {
                max_bytes: self.snapshot_max_bytes,
            },
            egress: self.egress,
            idempotency: Idempotency::Tagged,
        }
    }

    async fn create(&self, key: &InstanceKey, spec: &SandboxSpec) -> Result<Created, SandboxError> {
        self.ensure(key, spec, None).await
    }

    async fn restore(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: &SnapshotRef,
    ) -> Result<Created, SandboxError> {
        self.ensure(key, spec, Some(from)).await
    }

    async fn start(&self, key: &InstanceKey) -> Result<Asked, SandboxError> {
        let machine = self.live(key).await?.ok_or(SandboxError::NotFound)?;
        if instance_state(&machine.state) == InstanceState::Stopped {
            self.api.start(&machine.id).await.map_err(write_error)?;
        }
        Ok(Asked::Asked)
    }

    async fn stop(&self, key: &InstanceKey) -> Result<Asked, SandboxError> {
        if let Some(machine) = self.live(key).await? {
            if matches!(
                instance_state(&machine.state),
                InstanceState::Starting | InstanceState::Running
            ) {
                match self.api.stop(&machine.id).await {
                    Ok(()) | Err(CallError::Status(404, _)) => {}
                    Err(error) => return Err(write_error(error)),
                }
            }
        }
        Ok(Asked::Asked)
    }

    async fn state(&self, key: &InstanceKey) -> Result<InstanceState, SandboxError> {
        Ok(match found(self.lookup(key).await?) {
            Found::Nothing => InstanceState::Absent,
            Found::Retired => InstanceState::Gone,
            Found::Live(machine) => instance_state(&machine.state),
        })
    }

    async fn snapshot(
        &self,
        key: &InstanceKey,
        request: SnapshotRequest,
    ) -> Result<SnapshotRef, SandboxError> {
        let machine = self.live(key).await?.ok_or(SandboxError::NotFound)?;
        if instance_state(&machine.state) != InstanceState::Running {
            return Err(SandboxError::Unavailable(format!(
                "{key} is {}, not running",
                machine.state
            )));
        }
        let upload = match request.upload {
            Some(upload) => upload,
            None => {
                self.blobs
                    .upload(&snapshot_id(key)?, self.snapshot_max_bytes)
                    .await?
            }
        };
        let id = upload.id.clone();
        let limit = upload.max_bytes.min(self.snapshot_max_bytes);
        let mut command = vec![self.runner_path.clone()];
        command.extend(archive_arguments(limit, ArchiveTarget::Upload(&upload.url)));
        let answer = self
            .api
            .exec(&machine.id, &command, self.archive_timeout)
            .await
            .map_err(read_error)?;
        let archived = archive_answer(&answer.stdout, limit).map_err(|error| match error {
            SandboxError::SnapshotTooLarge { .. } => {
                SandboxError::SnapshotTooLarge { max_bytes: limit }
            }
            other if answer.exit_code != 0 => SandboxError::Unavailable(format!(
                "the runner's archive exited {}: {other}; {}",
                answer.exit_code,
                answer.stderr.chars().take(200).collect::<String>()
            )),
            other => other,
        })?;
        Ok(SnapshotRef {
            id,
            generation: key.generation,
            bytes: archived.bytes,
            sha256: archived.sha256,
        })
    }

    async fn delete_snapshot(&self, snapshot: &SnapshotRef) -> Result<Asked, SandboxError> {
        self.blobs.delete(snapshot).await?;
        Ok(Asked::Asked)
    }

    async fn destroy(&self, key: &InstanceKey) -> Result<Destroyed, SandboxError> {
        let machines = self.lookup(key).await?;
        if machines.is_empty() {
            return Ok(Destroyed::Uncertain);
        }
        let mut answer = Destroyed::Confirmed;
        let mut changed = false;
        for machine in machines.iter().filter(|machine| !destroyed(machine)) {
            match self.api.destroy(&machine.id).await {
                Ok(()) | Err(CallError::Status(404, _)) => changed = true,
                Err(CallError::Lost(_)) => answer = Destroyed::Uncertain,
                Err(error) if changed => return Err(after_change(write_error(error))),
                Err(error) => return Err(write_error(error)),
            }
        }
        Ok(answer)
    }

    async fn list(&self, sandbox: &SandboxId) -> Result<Vec<Listed>, SandboxError> {
        let machines = self
            .api
            .list("nessa_sandbox", sandbox.as_str(), false)
            .await
            .map_err(read_error)?;
        Self::listed(machines)
    }

    async fn list_deployment(
        &self,
        deployment: &DeploymentId,
    ) -> Result<Vec<Listed>, SandboxError> {
        let machines = self
            .api
            .list("nessa_deployment", deployment.as_str(), false)
            .await
            .map_err(read_error)?;
        Self::listed(machines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fly_state_reads_as_a_port_state() {
        for (fly, ours) in [
            ("created", InstanceState::Starting),
            ("starting", InstanceState::Starting),
            ("replacing", InstanceState::Starting),
            ("started", InstanceState::Running),
            ("stopping", InstanceState::Stopping),
            ("suspending", InstanceState::Stopping),
            ("stopped", InstanceState::Stopped),
            ("suspended", InstanceState::Stopped),
            ("failed", InstanceState::Stopped),
            ("destroying", InstanceState::Gone),
            ("destroyed", InstanceState::Gone),
        ] {
            assert_eq!(instance_state(fly), ours, "{fly}");
        }
    }

    fn machine(id: &str, state: &str, created_at: &str) -> Machine {
        serde_json::from_value(json!({"id": id, "state": state, "created_at": created_at})).unwrap()
    }

    #[test]
    fn a_lookup_reads_retired_before_live_and_the_oldest_live_machine() {
        let states = ["created", "started", "stopped", "destroying", "destroyed"];
        let mut lists: Vec<Vec<(usize, &str)>> = vec![vec![]];
        for _ in 0..3 {
            let mut longer = Vec::new();
            for list in &lists {
                for state in states {
                    let mut next = list.clone();
                    next.push((list.len(), state));
                    longer.push(next);
                }
            }
            lists.extend(longer);
        }
        for list in lists {
            let machines: Vec<Machine> = list
                .iter()
                .rev()
                .map(|(index, state)| {
                    machine(
                        &format!("m{index}"),
                        state,
                        &format!("2026-12-05T00:00:0{index}Z"),
                    )
                })
                .collect();
            let any_gone = list.iter().any(|(_, state)| state.starts_with("destroy"));
            match found(machines) {
                Found::Retired => assert!(any_gone, "{list:?}"),
                Found::Live(machine) => {
                    assert!(!any_gone, "{list:?}");
                    assert_eq!(
                        machine.id, "m0",
                        "{list:?}: the oldest machine is the key's"
                    );
                }
                Found::Nothing => assert!(list.is_empty(), "{list:?}"),
            }
        }
    }
}
