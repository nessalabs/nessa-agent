pub mod boot;
pub mod credentials;
#[cfg(feature = "contract-tests")]
pub mod fake;
pub mod query;
pub mod sigv4;
mod xml;

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_deployment::DeploymentId;
use sha2::{Digest, Sha256};

pub use credentials::{AwsCredentials, AwsKeys, InstanceRoleKeys, StaticKeys, METADATA_SERVICE};
pub use query::{install_tls_backend, CallError};
use query::{Ec2QueryApi, Instance, Launch};

use crate::{
    application::{
        Asked, Created, Destroyed, EgressEnforcement, Idempotency, InstanceState, Listed,
        ProviderCapabilities, ProviderKind, RunnerArchives, SandboxError, SandboxProvider,
        SandboxRefusal, SecretSource, SnapshotBlobs, SnapshotMode, SnapshotRequest,
    },
    domain::{
        EnvValue, ImageRef, InstanceKey, ProviderInstanceId, SandboxId, SandboxSize, SandboxSpec,
        SnapshotRef,
    },
    infrastructure::{
        labels::{snapshot_id, InstanceLabels, DEPLOYMENT, KEY, SANDBOX},
        runner_cli::provider_environment,
    },
};

pub const IMAGE_TAG: &str = "nessa_image";
pub const NAME_TAG: &str = "Name";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ec2Size {
    pub vcpu_milli: u32,
    pub memory_mib: u32,
    pub instance_type: String,
}

pub struct Ec2Config {
    pub endpoint: String,
    pub region: String,
    pub launch_template: String,
    pub launch_template_version: String,
    pub subnets: Vec<String>,
    pub sizes: Vec<Ec2Size>,
    pub snapshot_max_bytes: u64,
    pub max_disk_gib: u32,
    pub call_timeout: Duration,
    pub mismatch_retries: u32,
    pub mismatch_backoff: Duration,
    pub egress: EgressEnforcement,
}

pub fn default_sizes() -> Vec<Ec2Size> {
    [
        (1000, 2048, "c7g.medium"),
        (1000, 4096, "m7g.medium"),
        (2000, 2048, "t4g.small"),
        (2000, 4096, "t4g.medium"),
        (2000, 8192, "t4g.large"),
        (4000, 16384, "t4g.xlarge"),
    ]
    .into_iter()
    .map(|(vcpu_milli, memory_mib, instance_type)| Ec2Size {
        vcpu_milli,
        memory_mib,
        instance_type: instance_type.to_owned(),
    })
    .collect()
}

impl Ec2Config {
    pub fn new(region: impl Into<String>, launch_template: impl Into<String>) -> Self {
        let region = region.into();
        Self {
            endpoint: format!("https://ec2.{region}.amazonaws.com"),
            region,
            launch_template: launch_template.into(),
            launch_template_version: "$Default".to_owned(),
            subnets: Vec::new(),
            sizes: default_sizes(),
            snapshot_max_bytes: 2 * 1024 * 1024 * 1024,
            max_disk_gib: 50,
            call_timeout: Duration::from_secs(60),
            mismatch_retries: 5,
            mismatch_backoff: Duration::from_millis(500),
            egress: EgressEnforcement::InsideOnly,
        }
    }
}

pub struct Ec2SandboxProvider {
    api: Ec2QueryApi,
    secrets: Arc<dyn SecretSource>,
    blobs: Arc<dyn SnapshotBlobs>,
    archives: Arc<dyn RunnerArchives>,
    launch_template: String,
    launch_template_version: String,
    subnets: Vec<String>,
    sizes: Vec<Ec2Size>,
    snapshot_max_bytes: u64,
    max_disk_gib: u32,
    mismatch_retries: u32,
    mismatch_backoff: Duration,
    egress: EgressEnforcement,
}

pub fn instance_state(state: &str) -> InstanceState {
    match state {
        "running" => InstanceState::Running,
        "stopping" => InstanceState::Stopping,
        "stopped" => InstanceState::Stopped,
        "shutting-down" | "terminated" => InstanceState::Gone,
        _ => InstanceState::Starting,
    }
}

fn gone(instance: &Instance) -> bool {
    instance_state(&instance.state) == InstanceState::Gone
}

enum Found {
    Nothing,
    Retired,
    Live(Instance),
}

fn found(instances: Vec<Instance>) -> Found {
    if instances.iter().any(gone) {
        return Found::Retired;
    }
    instances
        .into_iter()
        .min_by(|a, b| (&a.launched, &a.id).cmp(&(&b.launched, &b.id)))
        .map_or(Found::Nothing, Found::Live)
}

const NOTHING_HAPPENED: [&str; 7] = [
    "RequestLimitExceeded",
    "InsufficientInstanceCapacity",
    "InsufficientHostCapacity",
    "InsufficientReservedInstanceCapacity",
    "InsufficientAddressCapacity",
    "InsufficientCapacity",
    "InsufficientVolumeCapacity",
];
const QUOTA: [&str; 3] = [
    "InstanceLimitExceeded",
    "VcpuLimitExceeded",
    "VolumeLimitExceeded",
];
const NOT_AN_IMAGE: [&str; 3] = [
    "InvalidAMIID.NotFound",
    "InvalidAMIID.Unavailable",
    "InvalidAMIID.Malformed",
];
const NO_INSTANCE: &str = "InvalidInstanceID.NotFound";
const WRONG_STATE: &str = "IncorrectInstanceState";
pub const PARAMETER_MISMATCH: &str = "IdempotentParameterMismatch";
pub const TOKEN_TERMINATED: &str = "IdempotentInstanceTerminated";

fn answered(status: u16, code: &str, message: &str) -> String {
    format!("ec2 answered {status} {code}: {message}")
}

fn read_error(error: CallError) -> SandboxError {
    match error {
        CallError::NotSent(detail) | CallError::Lost(detail) => SandboxError::Unavailable(detail),
        CallError::Api { code, .. } if code == NO_INSTANCE => SandboxError::NotFound,
        CallError::Api {
            status,
            code,
            message,
        } => SandboxError::Unavailable(answered(status, &code, &message)),
    }
}

fn write_error(error: CallError) -> SandboxError {
    match error {
        CallError::NotSent(detail) => SandboxError::Unavailable(detail),
        CallError::Lost(detail) => SandboxError::Uncertain(detail),
        CallError::Api {
            status,
            code,
            message,
        } => {
            let code = code.as_str();
            if code == NO_INSTANCE {
                SandboxError::NotFound
            } else if QUOTA.contains(&code) {
                SandboxError::Refused(SandboxRefusal::Quota)
            } else if NOT_AN_IMAGE.contains(&code) {
                SandboxError::Refused(SandboxRefusal::ImageNotAdmitted)
            } else if NOTHING_HAPPENED.contains(&code) {
                SandboxError::Unavailable(answered(status, code, &message))
            } else if status >= 500 {
                SandboxError::Uncertain(answered(status, code, &message))
            } else if code.starts_with("InvalidParameter")
                || code.starts_with("InvalidBlockDeviceMapping")
                || code.starts_with("InvalidUserData")
                || code == "MissingParameter"
            {
                SandboxError::InvalidSpec(answered(status, code, &message))
            } else {
                SandboxError::Unavailable(answered(status, code, &message))
            }
        }
    }
}

fn after_change(error: SandboxError) -> SandboxError {
    match error {
        SandboxError::Uncertain(detail) => SandboxError::Uncertain(detail),
        other => SandboxError::Uncertain(format!("after the change took effect: {other}")),
    }
}

fn created(instance: &Instance) -> Created {
    Created {
        instance: ProviderInstanceId(instance.id.clone()),
        state: instance_state(&instance.state),
    }
}

pub fn image_tag(image: &ImageRef) -> String {
    image.to_string()
}

impl Ec2SandboxProvider {
    pub fn new(
        config: Ec2Config,
        credentials: Arc<dyn AwsCredentials>,
        secrets: Arc<dyn SecretSource>,
        blobs: Arc<dyn SnapshotBlobs>,
        archives: Arc<dyn RunnerArchives>,
    ) -> Result<Self, SandboxError> {
        let api = Ec2QueryApi::new(
            &config.endpoint,
            &config.region,
            credentials,
            config.call_timeout,
        )
        .map_err(read_error)?;
        Ok(Self {
            api,
            secrets,
            blobs,
            archives,
            launch_template: config.launch_template,
            launch_template_version: config.launch_template_version,
            subnets: config.subnets,
            sizes: config.sizes,
            snapshot_max_bytes: config.snapshot_max_bytes,
            max_disk_gib: config.max_disk_gib,
            mismatch_retries: config.mismatch_retries,
            mismatch_backoff: config.mismatch_backoff,
            egress: config.egress,
        })
    }

    async fn lookup(&self, key: &InstanceKey) -> Result<Vec<Instance>, SandboxError> {
        self.api
            .instances(KEY, &key.name(), KEY)
            .await
            .map_err(read_error)
    }

    async fn live(&self, key: &InstanceKey) -> Result<Option<Instance>, SandboxError> {
        Ok(match found(self.lookup(key).await?) {
            Found::Live(instance) => Some(instance),
            Found::Nothing | Found::Retired => None,
        })
    }

    fn instance_type(&self, size: &SandboxSize) -> Result<&str, SandboxError> {
        if size.disk_gib == 0 || size.disk_gib > self.max_disk_gib {
            return Err(SandboxError::Refused(SandboxRefusal::SizeNotOffered));
        }
        self.sizes
            .iter()
            .find(|offered| {
                offered.vcpu_milli == size.vcpu_milli && offered.memory_mib == size.memory_mib
            })
            .map(|offered| offered.instance_type.as_str())
            .ok_or(SandboxError::Refused(SandboxRefusal::SizeNotOffered))
    }

    fn subnet(&self, key: &InstanceKey) -> Option<String> {
        if self.subnets.is_empty() {
            return None;
        }
        let digest = Sha256::digest(key.name().as_bytes());
        let mut first = [0u8; 8];
        first.copy_from_slice(&digest[..8]);
        let index = u64::from_be_bytes(first) % self.subnets.len() as u64;
        self.subnets.get(usize::try_from(index).ok()?).cloned()
    }

    fn admitted(&self, key: &InstanceKey, spec: &SandboxSpec) -> Result<&str, SandboxError> {
        if spec.labels.store != key.store
            || spec.labels.generation != key.generation
            || spec.labels.conversation != key.sandbox.conversation()
        {
            return Err(SandboxError::InvalidSpec(
                "labels name another instance key".to_owned(),
            ));
        }
        provider_environment(spec, None)?;
        self.instance_type(&spec.size)
    }

    async fn launch(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: Option<&SnapshotRef>,
    ) -> Result<Launch, SandboxError> {
        let instance_type = self.admitted(key, spec)?.to_owned();
        let image = self
            .api
            .images(IMAGE_TAG, &image_tag(&spec.image))
            .await
            .map_err(read_error)?
            .pop()
            .ok_or(SandboxError::Refused(SandboxRefusal::ImageNotAdmitted))?;
        if spec.size.disk_gib < image.root_gib {
            return Err(SandboxError::Refused(SandboxRefusal::SizeNotOffered));
        }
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
        let mut tags = InstanceLabels::of(key, spec).to_pairs();
        tags.insert(NAME_TAG.to_owned(), key.name());
        Ok(Launch {
            client_token: key.name(),
            launch_template: self.launch_template.clone(),
            launch_template_version: self.launch_template_version.clone(),
            image: image.id,
            instance_type,
            subnet: self.subnet(key),
            root_device: image.root_device,
            disk_gib: spec.size.disk_gib,
            user_data: boot::user_data(environment)?,
            tags,
        })
    }

    async fn ensure(
        &self,
        key: &InstanceKey,
        spec: &SandboxSpec,
        from: Option<&SnapshotRef>,
    ) -> Result<Created, SandboxError> {
        self.admitted(key, spec)?;
        let mut launch = None;
        for attempt in 0..=self.mismatch_retries {
            if attempt > 0 {
                nessa_timer::clock::sleep(self.mismatch_backoff).await;
            }
            match found(self.lookup(key).await?) {
                Found::Retired => return Err(SandboxError::Refused(SandboxRefusal::KeyRetired)),
                Found::Live(instance) => return Ok(created(&instance)),
                Found::Nothing => {}
            }
            let launch = match &mut launch {
                Some(launch) => launch,
                None => launch.insert(self.launch(key, spec, from).await?),
            };
            match self.api.run(launch).await {
                Ok(instance) => return self.checked(key, instance).await,
                Err(error) if error.code() == PARAMETER_MISMATCH => continue,
                Err(error) if error.code() == TOKEN_TERMINATED => {
                    return Err(SandboxError::Refused(SandboxRefusal::KeyRetired))
                }
                Err(error) => return Err(write_error(error)),
            }
        }
        Err(SandboxError::Unavailable(format!(
            "EC2 holds {key} under other parameters but does not list its instance yet"
        )))
    }

    async fn checked(
        &self,
        key: &InstanceKey,
        instance: Instance,
    ) -> Result<Created, SandboxError> {
        if gone(&instance) {
            return Err(SandboxError::Refused(SandboxRefusal::KeyRetired));
        }
        let listed = self.lookup(key).await.map_err(after_change)?;
        if listed.iter().any(gone) {
            self.api
                .terminate(&instance.id)
                .await
                .map_err(|error| after_change(write_error(error)))?;
            return Err(SandboxError::Refused(SandboxRefusal::KeyRetired));
        }
        Ok(created(&instance))
    }

    fn listed(instances: Vec<Instance>) -> Result<Vec<Listed>, SandboxError> {
        instances
            .into_iter()
            .filter(|instance| !gone(instance))
            .map(|instance| {
                let labels = InstanceLabels::from_pairs(&instance.tags).ok_or_else(|| {
                    SandboxError::Unavailable(format!(
                        "instance {} carries tags this adapter did not write",
                        instance.id
                    ))
                })?;
                Ok(Listed {
                    key: labels.key,
                    instance: ProviderInstanceId(instance.id),
                    state: instance_state(&instance.state),
                })
            })
            .collect()
    }
}

#[async_trait]
impl SandboxProvider for Ec2SandboxProvider {
    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            kind: ProviderKind::Ec2,
            snapshots: SnapshotMode::RunnerArchive {
                max_bytes: self.snapshot_max_bytes,
            },
            egress: self.egress,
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
        let instance = self.live(key).await?.ok_or(SandboxError::NotFound)?;
        if instance_state(&instance.state) == InstanceState::Stopped {
            self.api.start(&instance.id).await.map_err(write_error)?;
        }
        Ok(Asked::Asked)
    }

    async fn stop(&self, key: &InstanceKey) -> Result<Asked, SandboxError> {
        if let Some(instance) = self.live(key).await? {
            if matches!(
                instance_state(&instance.state),
                InstanceState::Starting | InstanceState::Running
            ) {
                match self.api.stop(&instance.id).await {
                    Ok(()) => {}
                    Err(error) if error.code() == NO_INSTANCE => {
                        return Err(SandboxError::Unavailable(format!(
                            "EC2 does not know the instance of {key} yet"
                        )))
                    }
                    Err(error) if error.code() == WRONG_STATE => {
                        return Err(SandboxError::Unavailable(format!(
                            "{key} is still {} and cannot be stopped yet",
                            instance.state
                        )))
                    }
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
            Found::Live(instance) => instance_state(&instance.state),
        })
    }

    async fn snapshot(
        &self,
        key: &InstanceKey,
        request: SnapshotRequest,
    ) -> Result<SnapshotRef, SandboxError> {
        let instance = self.live(key).await?.ok_or(SandboxError::NotFound)?;
        if instance_state(&instance.state) != InstanceState::Running {
            return Err(SandboxError::Unavailable(format!(
                "{key} is {}, not running",
                instance.state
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
        let limit = upload.max_bytes.min(self.snapshot_max_bytes);
        let too_large = SandboxError::SnapshotTooLarge { max_bytes: limit };
        let archived = match self.archives.archive(key, &upload, limit).await {
            Ok(archived) if archived.bytes <= limit => archived,
            Ok(_) | Err(SandboxError::SnapshotTooLarge { .. }) => return Err(too_large),
            Err(other) => return Err(other),
        };
        Ok(SnapshotRef {
            id: upload.id,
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
        let instances = self.lookup(key).await?;
        if instances.is_empty() {
            return Ok(Destroyed::Uncertain);
        }
        let mut answer = Destroyed::Confirmed;
        let mut changed = false;
        for instance in instances.iter().filter(|instance| !gone(instance)) {
            match self.api.terminate(&instance.id).await {
                Ok(()) => changed = true,
                Err(CallError::Lost(_)) => answer = Destroyed::Uncertain,
                Err(error) if error.code() == NO_INSTANCE => answer = Destroyed::Uncertain,
                Err(error) if changed => return Err(after_change(write_error(error))),
                Err(error) => return Err(write_error(error)),
            }
        }
        Ok(answer)
    }

    async fn list(&self, sandbox: &SandboxId) -> Result<Vec<Listed>, SandboxError> {
        let instances = self
            .api
            .instances(SANDBOX, sandbox.as_str(), KEY)
            .await
            .map_err(read_error)?;
        Self::listed(instances)
    }

    async fn list_deployment(
        &self,
        deployment: &DeploymentId,
    ) -> Result<Vec<Listed>, SandboxError> {
        let instances = self
            .api
            .instances(DEPLOYMENT, deployment.as_str(), KEY)
            .await
            .map_err(read_error)?;
        Self::listed(instances)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ec2_state_reads_as_a_port_state() {
        for (ec2, ours) in [
            ("pending", InstanceState::Starting),
            ("running", InstanceState::Running),
            ("stopping", InstanceState::Stopping),
            ("stopped", InstanceState::Stopped),
            ("shutting-down", InstanceState::Gone),
            ("terminated", InstanceState::Gone),
        ] {
            assert_eq!(instance_state(ec2), ours, "{ec2}");
        }
    }

    fn instance(id: &str, state: &str, launched: &str) -> Instance {
        Instance {
            id: id.to_owned(),
            state: state.to_owned(),
            launched: launched.to_owned(),
            tags: BTreeMap::new(),
        }
    }

    #[test]
    fn a_lookup_reads_retired_before_live_and_the_oldest_live_instance() {
        let states = [
            "pending",
            "running",
            "stopped",
            "shutting-down",
            "terminated",
        ];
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
            let instances: Vec<Instance> = list
                .iter()
                .rev()
                .map(|(index, state)| {
                    instance(
                        &format!("i-{index}"),
                        state,
                        &format!("2026-12-06T00:00:0{index}.000Z"),
                    )
                })
                .collect();
            let any_gone = list
                .iter()
                .any(|(_, state)| matches!(*state, "shutting-down" | "terminated"));
            match found(instances) {
                Found::Retired => assert!(any_gone, "{list:?}"),
                Found::Live(instance) => {
                    assert!(!any_gone, "{list:?}");
                    assert_eq!(
                        instance.id, "i-0",
                        "{list:?}: the oldest instance is the key's"
                    );
                }
                Found::Nothing => assert!(list.is_empty(), "{list:?}"),
            }
        }
    }

    fn api(status: u16, code: &str) -> CallError {
        CallError::Api {
            status,
            code: code.to_owned(),
            message: String::new(),
        }
    }

    #[test]
    fn spec_esbx_005_every_failed_change_reads_as_what_a_retry_may_assume() {
        let unavailable = |error| matches!(write_error(error), SandboxError::Unavailable(_));
        let uncertain = |error| matches!(write_error(error), SandboxError::Uncertain(_));
        assert!(unavailable(CallError::NotSent(String::new())));
        assert!(uncertain(CallError::Lost(String::new())));
        for code in NOTHING_HAPPENED {
            assert!(unavailable(api(503, code)), "{code}");
            assert!(unavailable(api(500, code)), "{code}");
        }
        for code in ["InternalError", "Unavailable", "InternalFailure", ""] {
            assert!(uncertain(api(500, code)), "{code}");
        }
        for code in QUOTA {
            assert_eq!(
                write_error(api(400, code)),
                SandboxError::Refused(SandboxRefusal::Quota)
            );
        }
        for code in NOT_AN_IMAGE {
            assert_eq!(
                write_error(api(400, code)),
                SandboxError::Refused(SandboxRefusal::ImageNotAdmitted)
            );
        }
        assert_eq!(write_error(api(400, NO_INSTANCE)), SandboxError::NotFound);
        assert_eq!(read_error(api(400, NO_INSTANCE)), SandboxError::NotFound);
        for code in [
            "InvalidParameterValue",
            "InvalidParameterCombination",
            "InvalidBlockDeviceMapping",
            "InvalidUserData.Malformed",
            "MissingParameter",
        ] {
            assert!(
                matches!(write_error(api(400, code)), SandboxError::InvalidSpec(_)),
                "{code}"
            );
        }
        for code in [
            "UnauthorizedOperation",
            "AuthFailure",
            "Unsupported",
            WRONG_STATE,
        ] {
            assert!(unavailable(api(403, code)), "{code}");
        }
    }
}
