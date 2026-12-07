use std::{collections::BTreeMap, sync::Arc, time::Duration};

use nessa_sandbox::{
    application::{SandboxError, SandboxProvider, SecretSource, SecretValue},
    infrastructure::{
        boat::{
            fake::{self as boat_fake, FakeBoat},
            image_snapshot, BoatConfig, BoatKeys, BoatSandboxProvider, BoatSize, RETIRED,
        },
        ec2::{
            fake::{self as ec2_fake, FakeEc2},
            image_tag, AwsKeys, AwsSecret, Ec2Config, Ec2SandboxProvider, Ec2Size, StaticKeys,
        },
        labels::hex,
        secret_variable_name, FileSnapshotBlobs,
    },
    ImageRef, InstanceKey,
};
use serde_json::{json, Value};

use super::{bootstrap, image, key, text, SIZE};

pub const CALL_TIMEOUT: Duration = Duration::from_secs(1);

pub struct Machine {
    pub name: String,
    pub powered: bool,
    pub ended: bool,
    pub environment: BTreeMap<String, String>,
}

pub trait FakeCloud: Send + Sync + 'static {
    fn endpoint(&self) -> String;
    fn admit(&self, image: &ImageRef);
    fn machines(&self) -> Vec<Machine>;
    fn fault(&self, request: &Value);
    fn instances(&self) -> Value;
    fn write_workspace(&self, key: &InstanceKey, path: &str, bytes: &[u8]) -> Option<()>;
    fn workspace_digest(&self, key: &InstanceKey) -> Option<[u8; 32]>;
    fn environment(&self, key: &InstanceKey) -> Option<BTreeMap<String, String>>;
    fn lose_runner(&self, key: &InstanceKey);
    fn provider(
        &self,
        secrets: Arc<dyn SecretSource>,
        snapshots: FileSnapshotBlobs,
        snapshot_max_bytes: u64,
    ) -> Result<Arc<dyn SandboxProvider>, String>;
}

pub fn answer(cloud: &dyn FakeCloud, request: &Value) -> Option<Result<Value, String>> {
    let op = request["op"].as_str()?;
    let running = || "the key has no running instance".to_owned();
    Some(match op {
        "fault" => {
            cloud.fault(request);
            Ok(json!("set"))
        }
        "endpoint" => Ok(json!(cloud.endpoint())),
        "instances" => Ok(cloud.instances()),
        "write" => key(request).and_then(|key| {
            let path = text(request, "path")?;
            let bytes = text(request, "text")?.as_bytes();
            cloud
                .write_workspace(&key, path, bytes)
                .map(|()| json!("written"))
                .ok_or_else(running)
        }),
        "digest" => key(request).and_then(|key| {
            cloud
                .workspace_digest(&key)
                .map(|digest| json!(hex(&digest)))
                .ok_or_else(running)
        }),
        "environment" => key(request).and_then(|key| {
            let environment = cloud.environment(&key).ok_or_else(running)?;
            let expected = std::env::var(secret_variable_name(&bootstrap())).ok();
            Ok(json!({
                "names": environment.keys().collect::<Vec<_>>(),
                "bootstrapDelivered": environment.get("NESSA_BOOTSTRAP_TOKEN") == expected.as_ref(),
            }))
        }),
        _ => return None,
    })
}

fn count(request: &Value, field: &str) -> Option<u32> {
    request[field]
        .as_u64()
        .map(|value| u32::try_from(value).unwrap_or(u32::MAX))
}

pub async fn ec2() -> Result<FakeEc2, String> {
    let ec2 = FakeEc2::serve().await.map_err(|error| error.to_string())?;
    ec2.admit_image(&image_tag(&image()));
    Ok(ec2)
}

impl FakeCloud for FakeEc2 {
    fn endpoint(&self) -> String {
        FakeEc2::endpoint(self)
    }

    fn admit(&self, image: &ImageRef) {
        self.admit_image(&image_tag(image));
    }

    fn machines(&self) -> Vec<Machine> {
        self.lock()
            .instances
            .iter()
            .filter_map(|instance| {
                Some(Machine {
                    name: instance.tags.get("nessa_key")?.clone(),
                    powered: matches!(instance.state.as_str(), "pending" | "running"),
                    ended: matches!(instance.state.as_str(), "shutting-down" | "terminated"),
                    environment: instance.environment.clone(),
                })
            })
            .collect()
    }

    fn fault(&self, request: &Value) {
        let mut state = self.lock();
        if let Some(lag) = count(request, "lag") {
            state.lag = lag;
        }
        if request["loseNext"].as_bool() == Some(true) {
            state.lose_next_change = Some(CALL_TIMEOUT * 2);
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
    }

    fn instances(&self) -> Value {
        Value::Array(
            self.lock()
                .instances
                .iter()
                .map(|instance| {
                    json!({
                        "id": instance.id,
                        "state": instance.state,
                        "gone": matches!(instance.state.as_str(), "shutting-down" | "terminated"),
                        "name": instance.tags.get("nessa_key"),
                        "token": instance.launch.get("ClientToken"),
                        "type": instance.launch.get("InstanceType"),
                        "tags": instance.tags,
                    })
                })
                .collect(),
        )
    }

    fn write_workspace(&self, key: &InstanceKey, path: &str, bytes: &[u8]) -> Option<()> {
        FakeEc2::write_workspace(self, key, path, bytes)
    }

    fn workspace_digest(&self, key: &InstanceKey) -> Option<[u8; 32]> {
        FakeEc2::workspace_digest(self, key)
    }

    fn environment(&self, key: &InstanceKey) -> Option<BTreeMap<String, String>> {
        FakeEc2::environment(self, key)
    }

    fn lose_runner(&self, key: &InstanceKey) {
        self.lock().lost_runners.insert(key.name());
    }

    fn provider(
        &self,
        secrets: Arc<dyn SecretSource>,
        snapshots: FileSnapshotBlobs,
        snapshot_max_bytes: u64,
    ) -> Result<Arc<dyn SandboxProvider>, String> {
        let mut config = Ec2Config::new(ec2_fake::REGION, ec2_fake::LAUNCH_TEMPLATE);
        config.endpoint = FakeEc2::endpoint(self);
        config.sizes = vec![Ec2Size {
            vcpu_milli: SIZE.vcpu_milli,
            memory_mib: SIZE.memory_mib,
            instance_type: "t4g.micro".to_owned(),
        }];
        config.snapshot_max_bytes = snapshot_max_bytes;
        config.call_timeout = CALL_TIMEOUT;
        config.mismatch_backoff = Duration::from_millis(20);
        config.mismatch_retries = 20;
        let keys = StaticKeys(AwsKeys {
            access_key: ec2_fake::ACCESS_KEY.to_owned(),
            secret_key: AwsSecret::new(ec2_fake::SECRET_KEY),
            session_token: None,
            expires_at_ms: None,
        });
        Ec2SandboxProvider::new(
            config,
            Arc::new(keys),
            secrets,
            Arc::new(snapshots),
            Arc::new(self.clone()),
        )
        .map(|provider| Arc::new(provider) as Arc<dyn SandboxProvider>)
        .map_err(|error| format!("{error:?}"))
    }
}

struct FakeBoatKey;

#[async_trait::async_trait]
impl BoatKeys for FakeBoatKey {
    async fn key(&self) -> Result<Option<SecretValue>, SandboxError> {
        Ok(Some(SecretValue::new(boat_fake::API_KEY)))
    }
}

pub async fn boat() -> Result<FakeBoat, String> {
    let boat = FakeBoat::serve().await.map_err(|error| error.to_string())?;
    boat.admit_image(&image_snapshot(&image()));
    Ok(boat)
}

impl FakeCloud for FakeBoat {
    fn endpoint(&self) -> String {
        self.base_url()
    }

    fn admit(&self, image: &ImageRef) {
        self.admit_image(&image_snapshot(image));
    }

    fn machines(&self) -> Vec<Machine> {
        self.lock()
            .sandboxes
            .iter()
            .filter_map(|sandbox| {
                let ended = sandbox.labels.contains_key(RETIRED) || sandbox.deleting.is_some();
                Some(Machine {
                    name: sandbox.labels.get("nessa_key")?.clone(),
                    powered: !ended
                        && matches!(
                            sandbox.state.as_str(),
                            "provisioning" | "ready" | "idle" | "running"
                        ),
                    ended,
                    environment: sandbox.environment.clone(),
                })
            })
            .collect()
    }

    fn fault(&self, request: &Value) {
        let mut state = self.lock();
        if let Some(lag) = count(request, "lag") {
            state.lag = lag;
        }
        if request["loseNext"].as_bool() == Some(true) {
            state.lose_next_change = Some(CALL_TIMEOUT * 2);
        }
        if let Some(forgets) = request["forgetTokens"].as_bool() {
            state.forgets_keys = forgets;
        }
        if let Some(polls) = count(request, "deletionPolls") {
            state.deletion_polls = polls;
        }
        if let Some(refused) = count(request, "refusedDeletes") {
            state.refused_deletes = refused;
        }
        if let Some(key) = request["acceptKey"].as_str() {
            state.accepted_key = Some(key.to_owned());
        }
        if let Some(name) = request["hide"].as_str() {
            for sandbox in &mut state.sandboxes {
                if sandbox.labels.get("nessa_key").map(String::as_str) == Some(name) {
                    sandbox.hidden_for = 1;
                }
            }
        }
    }

    fn instances(&self) -> Value {
        let boat = self.lock();
        Value::Array(
            boat.sandboxes
                .iter()
                .map(|sandbox| {
                    let token = boat
                        .keys
                        .iter()
                        .find(|(_, (_, answer))| {
                            answer["sandbox"]["id"].as_str() == Some(sandbox.id.as_str())
                        })
                        .map(|(key, _)| key.clone());
                    json!({
                        "id": sandbox.id,
                        "state": sandbox.state,
                        "gone": sandbox.labels.contains_key(RETIRED),
                        "name": sandbox.labels.get("nessa_key"),
                        "token": token,
                        "type": sandbox.request.get("type"),
                        "tags": sandbox.labels,
                    })
                })
                .collect(),
        )
    }

    fn write_workspace(&self, key: &InstanceKey, path: &str, bytes: &[u8]) -> Option<()> {
        FakeBoat::write_workspace(self, key, path, bytes)
    }

    fn workspace_digest(&self, key: &InstanceKey) -> Option<[u8; 32]> {
        FakeBoat::workspace_digest(self, key)
    }

    fn environment(&self, key: &InstanceKey) -> Option<BTreeMap<String, String>> {
        FakeBoat::environment(self, key)
    }

    fn lose_runner(&self, key: &InstanceKey) {
        self.lock().lost_runners.insert(key.name());
    }

    fn provider(
        &self,
        secrets: Arc<dyn SecretSource>,
        snapshots: FileSnapshotBlobs,
        snapshot_max_bytes: u64,
    ) -> Result<Arc<dyn SandboxProvider>, String> {
        let config = BoatConfig {
            base_url: self.base_url(),
            sizes: vec![BoatSize {
                vcpu_milli: SIZE.vcpu_milli,
                memory_mib: SIZE.memory_mib,
                machine_type: "small".to_owned(),
            }],
            snapshot_max_bytes,
            call_timeout: CALL_TIMEOUT,
            mismatch_backoff: Duration::from_millis(20),
            mismatch_retries: 20,
            deletion_wait: Duration::from_millis(300),
            deletion_poll: Duration::from_millis(20),
            ..BoatConfig::default()
        };
        Ok(Arc::new(BoatSandboxProvider::new(
            config,
            Arc::new(FakeBoatKey),
            secrets,
            Arc::new(snapshots),
            Arc::new(self.clone()),
        )))
    }
}
