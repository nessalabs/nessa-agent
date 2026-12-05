//! `FlyMachinesProvider`: one Fly app per cell, one Machine per instance key
//! (contracts §2.5). Fly has no idempotency key, so the adapter makes one
//! ("Tagged"): the machine is named `key.name()`, which Fly refuses to give a
//! second live machine, and its metadata carries the key and the spec's labels,
//! which every call lists on, destroyed machines included. The design and its
//! model are `docs/state/services/gateway/sandbox-provider-key.md`.
//!
//! Secrets never pass through here: an `EnvValue::Secret` becomes a Fly app
//! secret reference (`fly_secret_name`) that the machine's process maps into
//! its environment, and the process ignores every other app secret.
//! Snapshots are runner archives (`runner_cli`), uploaded by the runner to a
//! `SnapshotBlobs` address through the Machines exec API.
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
    domain::{
        EnvValue, InstanceKey, ProviderInstanceId, SandboxId, SandboxSpec, SecretRef, SnapshotRef,
    },
    infrastructure::{
        labels::{snapshot_id, InstanceLabels, KEY},
        runner_cli::{archive_answer, archive_arguments, restore_environment, ArchiveTarget},
    },
};

pub const DEFAULT_API: &str = "https://api.machines.dev";
pub const RUNNER_PATH: &str = "/opt/nessa/bin/nessa-sandbox-runner";

pub struct FlyConfig {
    /// `DEFAULT_API`, or a test server.
    pub api: String,
    /// The cell's sandbox app (`NESSA_FLY_APP`).
    pub app: String,
    /// `NESSA_FLY_API_TOKEN`, scoped to the app.
    pub token: SecretValue,
    pub region: Option<String>,
    pub snapshot_max_bytes: u64,
    /// The largest disk a spec may ask for: a machine's root file system.
    pub max_disk_gib: u32,
    pub max_cpus: u32,
    pub runner_path: String,
    /// One API call; longer than Fly's own answer time.
    pub call_timeout: Duration,
    /// How long the runner may take to archive a snapshot.
    pub archive_timeout: Duration,
    /// Lookups after Fly says the name is taken but the list does not show
    /// the machine yet.
    pub conflict_retries: u32,
    pub conflict_backoff: Duration,
    /// What the image's runner enforces: `InsideOnly` with P2-6a's runner,
    /// through its nftables owner match. A test against a fake Machines API,
    /// which runs no runner, says `None`; hosted composition refuses `None`.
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
            max_disk_gib: 8,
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

/// The Fly app secret an `EnvValue::Secret` names: `NESSA_<SCOPE>__<NAME>`,
/// upper case, with every other character an underscore. Whoever writes the
/// secret (the leader, through the Machines secrets API) uses this name.
pub fn fly_secret_name(secret: &SecretRef) -> String {
    let part = |text: &str| -> String {
        text.chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() {
                    character.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect()
    };
    format!("NESSA_{}__{}", part(&secret.scope), part(&secret.name))
}

/// Fly's machine states, read as the port's.
pub fn instance_state(state: &str) -> InstanceState {
    match state {
        "started" => InstanceState::Running,
        "stopping" | "suspending" => InstanceState::Stopping,
        "stopped" | "suspended" | "failed" => InstanceState::Stopped,
        "destroying" | "destroyed" => InstanceState::Gone,
        // created, starting, replacing, updating, and anything new
        _ => InstanceState::Starting,
    }
}

fn destroyed(machine: &Machine) -> bool {
    instance_state(&machine.state) == InstanceState::Gone
}

/// What a lookup of one key found.
enum Found {
    Nothing,
    Retired,
    Live(Machine),
}

/// A destroyed machine of the key retires it, whatever else is listed; among
/// live ones the oldest is the key's (there is at most one while Fly keeps
/// names unique).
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

/// A failed call that changes something: a lost answer or a server error
/// may have taken effect.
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
        let cpus = spec.size.vcpu_milli.div_ceil(1000).max(1);
        if cpus > self.max_cpus
            || spec.size.disk_gib > self.max_disk_gib
            || spec.size.memory_mib == 0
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
                    "name": fly_secret_name(secret),
                })),
            }
        }
        if let Some((url, sha256)) = restore {
            for (name, value) in restore_environment(&url, &sha256) {
                environment.insert(name, Value::String(value));
            }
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

    /// The create path of the model: look the key up; make the machine if
    /// nothing is listed; after a delivered create, look again and undo it
    /// if the key was destroyed meanwhile (`CheckAfterPost`).
    async fn ensure(&self, key: &InstanceKey, body: Value) -> Result<Created, SandboxError> {
        for attempt in 0..=self.conflict_retries {
            if attempt > 0 {
                nessa_timer::clock::sleep(self.conflict_backoff).await;
            }
            match found(self.lookup(key).await?) {
                Found::Retired => return Err(SandboxError::Refused(SandboxRefusal::KeyRetired)),
                Found::Live(machine) => return Ok(created(&machine)),
                Found::Nothing => {}
            }
            match self.api.create(body.clone()).await {
                Ok(machine) => {
                    if let Found::Retired = found(self.lookup(key).await?) {
                        self.api.destroy(&machine.id).await.map_err(write_error)?;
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

    fn listed(machines: Vec<Machine>) -> Vec<Listed> {
        machines
            .into_iter()
            .filter(|machine| !destroyed(machine))
            .filter_map(|machine| {
                let labels = InstanceLabels::from_pairs(&machine.config.metadata)?;
                Some(Listed {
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
        let body = self.body(key, spec, None)?;
        self.ensure(key, body).await
    }

    async fn restore(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: &SnapshotRef,
    ) -> Result<Created, SandboxError> {
        let download = self.blobs.download(from).await?;
        let body = self.body(key, spec, Some((download.url, from.sha256)))?;
        self.ensure(key, body).await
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
        let id = snapshot_id(key)?;
        let upload = match request.upload {
            Some(upload) => upload,
            None => self.blobs.upload(&id, self.snapshot_max_bytes).await?,
        };
        let limit = upload.max_bytes.min(self.snapshot_max_bytes);
        let mut command = vec![self.runner_path.clone()];
        command.extend(archive_arguments(limit, ArchiveTarget::Upload(&upload.url)));
        let answer = self
            .api
            .exec(&machine.id, &command, self.archive_timeout)
            .await
            .map_err(read_error)?;
        let archived = archive_answer(&answer.stdout, limit).map_err(|error| match error {
            SandboxError::SnapshotTooLarge { .. } => SandboxError::SnapshotTooLarge {
                max_bytes: self.snapshot_max_bytes,
            },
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
            // Nothing listed: there may be a machine Fly does not list yet,
            // and an absent key leaves no trace to retire it by.
            return Ok(Destroyed::Uncertain);
        }
        let mut answer = Destroyed::Confirmed;
        for machine in machines.iter().filter(|machine| !destroyed(machine)) {
            match self.api.destroy(&machine.id).await {
                Ok(()) | Err(CallError::Status(404, _)) => {}
                Err(CallError::Lost(_)) => answer = Destroyed::Uncertain,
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
        Ok(Self::listed(machines))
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
        Ok(Self::listed(machines))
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

    #[test]
    fn a_secret_name_is_upper_case_and_plain() {
        let secret = SecretRef {
            scope: "deployment".to_owned(),
            name: "sandbox-bootstrap/sbx-1".to_owned(),
        };
        assert_eq!(
            fly_secret_name(&secret),
            "NESSA_DEPLOYMENT__SANDBOX_BOOTSTRAP_SBX_1"
        );
    }

    fn machine(id: &str, state: &str, created_at: &str) -> Machine {
        serde_json::from_value(json!({"id": id, "state": state, "created_at": created_at})).unwrap()
    }

    #[test]
    fn a_lookup_reads_retired_before_live_and_the_oldest_live_machine() {
        let states = ["created", "started", "stopped", "destroying", "destroyed"];
        // Every list of up to three machines, in every order.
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
