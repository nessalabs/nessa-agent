#[cfg(feature = "contract-tests")]
pub mod fake;

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use boat_client::{
    Api, ClientConfig, CreateOptions, CreateSandboxRequest, DeletionOperation, RetryConfig,
    Sandbox, SandboxFile, SandboxState, SandboxesQuery, UpdateSandboxRequest,
};
use nessa_deployment::DeploymentId;
use sha2::{Digest, Sha256};

use crate::{
    application::{
        Asked, Created, Destroyed, EgressEnforcement, Idempotency, InstanceState, Listed,
        ProviderCapabilities, ProviderKind, RunnerArchives, SandboxError, SandboxProvider,
        SandboxRefusal, SecretSource, SecretValue, SnapshotBlobs, SnapshotMode, SnapshotRequest,
    },
    domain::{
        EnvValue, ImageRef, InstanceKey, ProviderInstanceId, SandboxId, SandboxSize, SandboxSpec,
        SnapshotRef,
    },
    infrastructure::{
        boot_environment,
        labels::{hex, InstanceLabels, DEPLOYMENT, KEY, SANDBOX},
        runner_cli::provider_environment,
        runner_upload,
        tagged::{self, after_change, labels_match, Found},
    },
};

pub const RETIRED: &str = "nessa_retired";
pub const BOOT_FILE: &str = "/home/user/.nessa/boot.env";
pub const IMAGE_PREFIX: &str = "nessa-sbx-";
pub const MAX_BOOT_BYTES: usize = 64 * 1024;
pub const KEY_REUSED: &str = "idempotency_key_reused";
pub const KEY_IN_PROGRESS: &str = "idempotency_in_progress";
const PAGE: u32 = 200;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoatSize {
    pub vcpu_milli: u32,
    pub memory_mib: u32,
    pub machine_type: String,
}

pub struct BoatConfig {
    pub base_url: String,
    pub org: Option<String>,
    pub sizes: Vec<BoatSize>,
    pub max_disk_gib: u32,
    pub snapshot_max_bytes: u64,
    pub call_timeout: Duration,
    pub mismatch_retries: u32,
    pub mismatch_backoff: Duration,
    pub deletion_wait: Duration,
    pub deletion_poll: Duration,
    pub egress: EgressEnforcement,
}

pub fn default_sizes() -> Vec<BoatSize> {
    [
        (1000, 2048, "small"),
        (2000, 4096, "default"),
        (4000, 8192, "large"),
        (8000, 16384, "xlarge"),
    ]
    .into_iter()
    .map(|(vcpu_milli, memory_mib, machine_type)| BoatSize {
        vcpu_milli,
        memory_mib,
        machine_type: machine_type.to_owned(),
    })
    .collect()
}

impl Default for BoatConfig {
    fn default() -> Self {
        Self {
            base_url: ClientConfig::DEFAULT_BASE_PATH.to_owned(),
            org: None,
            sizes: default_sizes(),
            max_disk_gib: 32,
            snapshot_max_bytes: 2 * 1024 * 1024 * 1024,
            call_timeout: Duration::from_secs(60),
            mismatch_retries: 5,
            mismatch_backoff: Duration::from_millis(500),
            deletion_wait: Duration::from_secs(30),
            deletion_poll: Duration::from_millis(500),
            egress: EgressEnforcement::InsideOnly,
        }
    }
}

#[async_trait]
pub trait BoatKeys: Send + Sync + 'static {
    async fn key(&self) -> Result<Option<SecretValue>, SandboxError>;
}

struct Client {
    fingerprint: [u8; 32],
    api: Api,
}

pub struct BoatSandboxProvider {
    keys: Arc<dyn BoatKeys>,
    client: Mutex<Option<Client>>,
    secrets: Arc<dyn SecretSource>,
    blobs: Arc<dyn SnapshotBlobs>,
    archives: Arc<dyn RunnerArchives>,
    config: BoatConfig,
}

pub fn image_snapshot(image: &ImageRef) -> String {
    format!("{IMAGE_PREFIX}{}", hex(&image.digest))
}

fn retired(sandbox: &Sandbox) -> bool {
    sandbox.labels.contains_key(RETIRED)
}

pub fn instance_state(sandbox: &Sandbox) -> InstanceState {
    if retired(sandbox) {
        return InstanceState::Gone;
    }
    match sandbox.state {
        SandboxState::Ready | SandboxState::Idle | SandboxState::Running => InstanceState::Running,
        SandboxState::Archiving => InstanceState::Stopping,
        SandboxState::Archived | SandboxState::Error | SandboxState::Cancelled => {
            InstanceState::Stopped
        }
        SandboxState::Init
        | SandboxState::Provisioning
        | SandboxState::Provisioned
        | SandboxState::Cloning
        | SandboxState::Unknown => InstanceState::Starting,
    }
}

fn found(sandboxes: Vec<Sandbox>) -> Found<Sandbox> {
    tagged::found(sandboxes, retired, |sandbox| {
        (sandbox.created_at.clone(), sandbox.id.clone())
    })
}

fn created(sandbox: &Sandbox) -> Created {
    Created {
        instance: ProviderInstanceId(sandbox.id.clone()),
        state: instance_state(sandbox),
    }
}

const QUOTA: [&str; 5] = [
    "limit_reached",
    "member_limit_reached",
    "trial_compute_limit_reached",
    "billing_required",
    "team_member_cap_reached",
];
const NOTHING_HAPPENED: [&str; 5] = [
    "rate_limited",
    "IP_RATE_LIMIT_EXCEEDED",
    "out_of_capacity",
    "no_ready_machine",
    KEY_IN_PROGRESS,
];
const NOT_FOUND: &str = "not_found";
const NO_SNAPSHOT: &str = "snapshot_not_found";
const SIZE_REFUSED: &str = "trial_machine_class_not_allowed";

fn code(error: &boat_client::Error) -> Option<&str> {
    match error {
        boat_client::Error::Api { code, .. } => Some(code),
        _ => None,
    }
}

fn status(error: &boat_client::Error) -> Option<u16> {
    match error {
        boat_client::Error::Api { status, .. } | boat_client::Error::HttpStatus { status, .. } => {
            Some(*status)
        }
        _ => None,
    }
}

fn answered(error: &boat_client::Error) -> String {
    match error {
        boat_client::Error::Api {
            status,
            code,
            message,
            ..
        } => format!("boat answered {status} {code}: {message}"),
        other => format!("boat: {other}"),
    }
}

fn read_error(error: boat_client::Error) -> SandboxError {
    if code(&error) == Some(NOT_FOUND) || status(&error) == Some(404) {
        return SandboxError::NotFound;
    }
    SandboxError::Unavailable(answered(&error))
}

pub fn write_error(error: boat_client::Error) -> SandboxError {
    use boat_client::Error;
    let detail = answered(&error);
    match &error {
        Error::Config(_) | Error::InvalidSandboxId(_) => SandboxError::Unavailable(detail),
        Error::Http(http) if http.is_connect() => SandboxError::Unavailable(detail),
        Error::Api { status, code, .. } => {
            let code = code.as_str();
            if code == NO_SNAPSHOT {
                SandboxError::Refused(SandboxRefusal::ImageNotAdmitted)
            } else if code == NOT_FOUND || *status == 404 {
                SandboxError::NotFound
            } else if QUOTA.contains(&code) {
                SandboxError::Refused(SandboxRefusal::Quota)
            } else if code == SIZE_REFUSED {
                SandboxError::Refused(SandboxRefusal::SizeNotOffered)
            } else if NOTHING_HAPPENED.contains(&code) {
                SandboxError::Unavailable(detail)
            } else if *status >= 500 {
                SandboxError::Uncertain(detail)
            } else if *status == 400 && (code.starts_with("invalid_") || code.contains("too_")) {
                SandboxError::InvalidSpec(detail)
            } else {
                SandboxError::Unavailable(detail)
            }
        }
        Error::HttpStatus { status, .. } if *status < 500 => SandboxError::Unavailable(detail),
        _ => SandboxError::Uncertain(detail),
    }
}

fn completed(operation: &DeletionOperation) -> bool {
    operation.completed_at.is_some() || operation.status == "completed"
}

impl BoatSandboxProvider {
    pub fn new(
        config: BoatConfig,
        keys: Arc<dyn BoatKeys>,
        secrets: Arc<dyn SecretSource>,
        blobs: Arc<dyn SnapshotBlobs>,
        archives: Arc<dyn RunnerArchives>,
    ) -> Self {
        Self {
            keys,
            client: Mutex::new(None),
            secrets,
            blobs,
            archives,
            config,
        }
    }

    async fn api(&self) -> Result<Api, SandboxError> {
        let key = self.keys.key().await?.ok_or_else(|| {
            SandboxError::Unavailable("this deployment holds no Boat API key".to_owned())
        })?;
        let fingerprint: [u8; 32] = Sha256::digest(key.expose().as_bytes()).into();
        let mut client = self
            .client
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(known) = client
            .as_ref()
            .filter(|known| known.fingerprint == fingerprint)
        {
            return Ok(known.api.clone());
        }
        let mut config = ClientConfig::new(key.expose())
            .and_then(|config| config.with_base_path(&self.config.base_url))
            .map_err(|error| SandboxError::Unavailable(answered(&error)))?
            .with_request_timeout(self.config.call_timeout)
            .with_retry(RetryConfig::disabled());
        if let Some(org) = &self.config.org {
            config = config.with_org(org);
        }
        let api = Api::new(config).map_err(|error| SandboxError::Unavailable(answered(&error)))?;
        *client = Some(Client {
            fingerprint,
            api: api.clone(),
        });
        Ok(api)
    }

    async fn labelled(
        &self,
        api: &Api,
        name: &str,
        value: &str,
    ) -> Result<Vec<Sandbox>, SandboxError> {
        let mut listed = Vec::new();
        let mut cursor = None;
        loop {
            tracing::debug!(operation = "sandboxes", label = name, "boat call");
            let page = api
                .sandboxes(Some(&SandboxesQuery {
                    limit: Some(PAGE),
                    cursor: cursor.take(),
                    label: Some(format!("{name}={value}")),
                    ..SandboxesQuery::default()
                }))
                .await
                .map_err(|error| SandboxError::Unavailable(answered(&error)))?;
            listed.extend(page.sandboxes.into_iter().filter(|sandbox| {
                sandbox.labels.get(name).map(String::as_str) == Some(value)
                    && sandbox.labels.contains_key(KEY)
            }));
            match page
                .page_info
                .and_then(|info| info.has_more.then_some(info.next_cursor))
            {
                Some(Some(next)) => cursor = Some(next),
                _ => return Ok(listed),
            }
        }
    }

    async fn lookup(&self, api: &Api, key: &InstanceKey) -> Result<Vec<Sandbox>, SandboxError> {
        self.labelled(api, KEY, &key.name()).await
    }

    async fn live(&self, api: &Api, key: &InstanceKey) -> Result<Option<Sandbox>, SandboxError> {
        Ok(match found(self.lookup(api, key).await?) {
            Found::Live(sandbox) => Some(sandbox),
            Found::Nothing | Found::Retired => None,
        })
    }

    fn machine_type(&self, size: &SandboxSize) -> Result<&str, SandboxError> {
        if size.disk_gib == 0 || size.disk_gib > self.config.max_disk_gib {
            return Err(SandboxError::Refused(SandboxRefusal::SizeNotOffered));
        }
        self.config
            .sizes
            .iter()
            .find(|offered| {
                offered.vcpu_milli == size.vcpu_milli && offered.memory_mib == size.memory_mib
            })
            .map(|offered| offered.machine_type.as_str())
            .ok_or(SandboxError::Refused(SandboxRefusal::SizeNotOffered))
    }

    fn admitted(&self, key: &InstanceKey, spec: &SandboxSpec) -> Result<&str, SandboxError> {
        labels_match(key, spec)?;
        provider_environment(spec, None)?;
        self.machine_type(&spec.size)
    }

    async fn body(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: Option<&SnapshotRef>,
    ) -> Result<CreateSandboxRequest, SandboxError> {
        let machine_type = self.admitted(key, spec)?.to_owned();
        let restore = match from {
            Some(from) => Some((self.blobs.download(from).await?.url, from.sha256)),
            None => None,
        };
        let mut environment = BTreeMap::new();
        for (name, value) in &spec.environment {
            let value = match value {
                EnvValue::Literal(text) => text.clone(),
                EnvValue::Secret(secret) => self.secrets.reveal(secret).await?.expose().to_owned(),
            };
            environment.insert(name.as_str().to_owned(), value);
        }
        environment.extend(provider_environment(
            spec,
            restore.as_ref().map(|(url, sha256)| (url.as_str(), sha256)),
        )?);
        let boot = boot_environment::text(environment, MAX_BOOT_BYTES, "the Boat boot file")?;
        Ok(CreateSandboxRequest {
            type_: Some(machine_type),
            ttl_seconds: Some(None),
            from: Some(image_snapshot(&spec.image)),
            name: Some(key.name()),
            labels: Some(InstanceLabels::of(key, spec).to_pairs()),
            files: Some(vec![SandboxFile {
                path: BOOT_FILE.to_owned(),
                content: boot,
                encoding: None,
            }]),
            ..CreateSandboxRequest::default()
        })
    }

    async fn ensure(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: Option<&SnapshotRef>,
    ) -> Result<Created, SandboxError> {
        self.admitted(key, spec)?;
        let api = self.api().await?;
        let options = CreateOptions {
            idempotency_key: Some(key.name()),
            ..CreateOptions::default()
        };
        let mut body = None;
        for attempt in 0..=self.config.mismatch_retries {
            if attempt > 0 {
                nessa_timer::clock::sleep(self.config.mismatch_backoff).await;
            }
            match found(self.lookup(&api, key).await?) {
                Found::Retired => return Err(SandboxError::Refused(SandboxRefusal::KeyRetired)),
                Found::Live(sandbox) => return Ok(created(&sandbox)),
                Found::Nothing => {}
            }
            let body = match &mut body {
                Some(body) => body,
                None => body.insert(self.body(key, spec, from).await?),
            };
            tracing::debug!(operation = "create", key = %key, "boat call");
            match api.create(Some(body.clone()), &options).await {
                Ok(answer) => return self.checked(&api, answer.sandbox).await,
                Err(error) if matches!(code(&error), Some(KEY_REUSED | KEY_IN_PROGRESS)) => {
                    continue
                }
                Err(error) => return Err(write_error(error)),
            }
        }
        Err(SandboxError::Unavailable(format!(
            "Boat holds {key} under another request but does not list its sandbox yet"
        )))
    }

    async fn checked(&self, api: &Api, answered: Sandbox) -> Result<Created, SandboxError> {
        tracing::debug!(operation = "get", "boat call");
        match api.get(&answered.id).await {
            Ok(read) if retired(&read.sandbox) => {
                Err(SandboxError::Refused(SandboxRefusal::KeyRetired))
            }
            Ok(read) => Ok(created(&read.sandbox)),
            Err(error) => match read_error(error) {
                SandboxError::NotFound => Err(SandboxError::Refused(SandboxRefusal::KeyRetired)),
                other => Err(after_change(other)),
            },
        }
    }

    async fn deleted(&self, api: &Api, operation: DeletionOperation) -> bool {
        let deadline = nessa_timer::clock::now() + self.config.deletion_wait;
        let mut operation = operation;
        loop {
            if completed(&operation) {
                return true;
            }
            if operation.status == "failed" || nessa_timer::clock::now() >= deadline {
                return false;
            }
            nessa_timer::clock::sleep(self.config.deletion_poll).await;
            tracing::debug!(operation = "get_deletion_operation", "boat call");
            match api.get_deletion_operation(&operation.id).await {
                Ok(read) => operation = read.operation,
                Err(_) => return false,
            }
        }
    }

    async fn retire(&self, api: &Api, sandbox: &Sandbox) -> Result<bool, SandboxError> {
        if retired(sandbox) {
            return Ok(true);
        }
        let mut labels = sandbox.labels.clone();
        labels.insert(RETIRED.to_owned(), "1".to_owned());
        tracing::debug!(operation = "update", "boat call");
        match api
            .update(
                &sandbox.id,
                UpdateSandboxRequest {
                    labels: Some(Some(labels)),
                    ..UpdateSandboxRequest::default()
                },
            )
            .await
        {
            Ok(_) => Ok(true),
            Err(error) => match write_error(error) {
                SandboxError::NotFound => Ok(false),
                other => Err(other),
            },
        }
    }

    fn listed(sandboxes: Vec<Sandbox>) -> Result<Vec<Listed>, SandboxError> {
        sandboxes
            .into_iter()
            .filter(|sandbox| !retired(sandbox))
            .map(|sandbox| {
                let labels = InstanceLabels::from_pairs(&sandbox.labels).ok_or_else(|| {
                    SandboxError::Unavailable(format!(
                        "sandbox {} carries labels this adapter did not write",
                        sandbox.id
                    ))
                })?;
                Ok(Listed {
                    key: labels.key,
                    state: instance_state(&sandbox),
                    instance: ProviderInstanceId(sandbox.id),
                })
            })
            .collect()
    }
}

#[async_trait]
impl SandboxProvider for BoatSandboxProvider {
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            kind: ProviderKind::Boat,
            snapshots: SnapshotMode::RunnerUpload {
                max_bytes: self.config.snapshot_max_bytes,
            },
            egress: self.config.egress,
            idempotency: Idempotency::Native,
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
        let api = self.api().await?;
        let sandbox = self.live(&api, key).await?.ok_or(SandboxError::NotFound)?;
        if instance_state(&sandbox) == InstanceState::Stopped {
            tracing::debug!(operation = "resume", key = %key, "boat call");
            api.resume(&sandbox.id, None).await.map_err(write_error)?;
        }
        Ok(Asked::Asked)
    }

    async fn stop(&self, key: &InstanceKey) -> Result<Asked, SandboxError> {
        let api = self.api().await?;
        if let Some(sandbox) = self.live(&api, key).await? {
            if matches!(
                instance_state(&sandbox),
                InstanceState::Starting | InstanceState::Running
            ) {
                tracing::debug!(operation = "stop", key = %key, "boat call");
                match api.stop(&sandbox.id, None).await {
                    Ok(_) => {}
                    Err(error) if status(&error) == Some(409) => {
                        return Err(SandboxError::Unavailable(format!(
                            "{key} is still {} and cannot be stopped yet",
                            sandbox.state.as_str()
                        )))
                    }
                    Err(error) => {
                        return Err(match write_error(error) {
                            SandboxError::NotFound => SandboxError::Unavailable(format!(
                                "Boat does not know the sandbox of {key} yet"
                            )),
                            other => other,
                        })
                    }
                }
            }
        }
        Ok(Asked::Asked)
    }

    async fn state(&self, key: &InstanceKey) -> Result<InstanceState, SandboxError> {
        let api = self.api().await?;
        Ok(match found(self.lookup(&api, key).await?) {
            Found::Nothing => InstanceState::Absent,
            Found::Retired => InstanceState::Gone,
            Found::Live(sandbox) => instance_state(&sandbox),
        })
    }

    async fn snapshot(
        &self,
        key: &InstanceKey,
        request: SnapshotRequest,
    ) -> Result<SnapshotRef, SandboxError> {
        let api = self.api().await?;
        let sandbox = self.live(&api, key).await?.ok_or(SandboxError::NotFound)?;
        if instance_state(&sandbox) != InstanceState::Running {
            return Err(SandboxError::Unavailable(format!(
                "{key} is {}, not running",
                sandbox.state.as_str()
            )));
        }
        runner_upload::snapshot(
            self.blobs.as_ref(),
            self.archives.as_ref(),
            key,
            request,
            self.config.snapshot_max_bytes,
        )
        .await
    }

    async fn delete_snapshot(&self, snapshot: &SnapshotRef) -> Result<Asked, SandboxError> {
        self.blobs.delete(snapshot).await?;
        Ok(Asked::Asked)
    }

    async fn destroy(&self, key: &InstanceKey) -> Result<Destroyed, SandboxError> {
        let api = self.api().await?;
        let sandboxes = self.lookup(&api, key).await?;
        if sandboxes.is_empty() {
            return Ok(Destroyed::Uncertain);
        }
        let mut answer = Destroyed::Confirmed;
        let mut changed = false;
        for sandbox in &sandboxes {
            match self.retire(&api, sandbox).await {
                Ok(true) => changed = true,
                Ok(false) => {
                    answer = Destroyed::Uncertain;
                    continue;
                }
                Err(error) if changed => return Err(after_change(error)),
                Err(error) => return Err(error),
            }
            tracing::debug!(operation = "delete_sandbox", key = %key, "boat call");
            match api.delete_sandbox(&sandbox.id).await {
                Ok(accepted) => {
                    if !self.deleted(&api, accepted.operation).await {
                        answer = Destroyed::Uncertain;
                    }
                }
                Err(error) => match write_error(error) {
                    SandboxError::NotFound | SandboxError::Uncertain(_) => {
                        answer = Destroyed::Uncertain
                    }
                    other => return Err(after_change(other)),
                },
            }
        }
        Ok(answer)
    }

    async fn list(&self, sandbox: &SandboxId) -> Result<Vec<Listed>, SandboxError> {
        let api = self.api().await?;
        Self::listed(self.labelled(&api, SANDBOX, sandbox.as_str()).await?)
    }

    async fn list_deployment(
        &self,
        deployment: &DeploymentId,
    ) -> Result<Vec<Listed>, SandboxError> {
        let api = self.api().await?;
        Self::listed(self.labelled(&api, DEPLOYMENT, deployment.as_str()).await?)
    }
}
