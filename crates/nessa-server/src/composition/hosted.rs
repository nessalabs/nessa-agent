use std::{
    collections::BTreeSet,
    sync::{Arc, OnceLock},
    time::Duration,
};

use async_trait::async_trait;
use nessa_aws::{
    credentials::wall_ms,
    s3::{S3Bucket, S3Error},
    AwsCredentials, AwsKeys, InstanceRoleKeys, StaticKeys, METADATA_SERVICE,
};
use nessa_gateway::{
    env::{Ec2Settings, Environment},
    sandbox_runner::{RunnerHub, SANDBOX_RUNNER_PATH},
};
use nessa_sandbox::{
    application::{
        ControllerError, PresignedDownload, PresignedUpload, RunnerArchives, RunnerSnapshot,
        SandboxError, SandboxProvider, SandboxSecrets, SandboxStore, SnapshotBlobs,
        SnapshotUploads, SpecTemplate,
    },
    infrastructure::{
        ec2::default_sizes, snapshot_id, Ec2Config, Ec2SandboxProvider, Ec2Size, StoredSecrets,
    },
    EgressRule, HostName, InstanceKey, SandboxSize, SnapshotRef,
};

use crate::core::RunError;

const SNAPSHOTS: &str = "sandbox-snapshots/";
const UPLOAD_TTL: Duration = Duration::from_secs(15 * 60);
const DOWNLOAD_TTL: Duration = Duration::from_secs(15 * 60);
const RECLAIM_AFTER: Duration = Duration::from_secs(2 * 15 * 60);
const RECLAIM_EVERY: Duration = Duration::from_secs(15 * 60);
const AWS_CALL: Duration = Duration::from_secs(60);
const DISK_GIB: u32 = 20;

fn failed(what: &str) -> impl Fn(String) -> RunError + '_ {
    move |error| RunError::Agent(format!("hosted sandboxes: {what}: {error}"))
}

fn unavailable(error: S3Error) -> SandboxError {
    SandboxError::Unavailable(error.to_string())
}

pub(crate) struct S3Snapshots {
    bucket: S3Bucket,
    prefix: String,
    max_bytes: u64,
}

impl S3Snapshots {
    fn key(&self, id: &str) -> String {
        format!("{}{SNAPSHOTS}{id}", self.prefix)
    }
}

#[async_trait]
impl SnapshotBlobs for S3Snapshots {
    async fn upload(&self, id: &str, max_bytes: u64) -> Result<PresignedUpload, SandboxError> {
        let signed = self
            .bucket
            .presigned("PUT", &self.key(id), UPLOAD_TTL)
            .await
            .map_err(unavailable)?;
        Ok(PresignedUpload {
            id: id.to_owned(),
            url: signed.url,
            expires_at_ms: signed.expires_at_ms,
            max_bytes,
        })
    }

    async fn download(&self, snapshot: &SnapshotRef) -> Result<PresignedDownload, SandboxError> {
        let key = self.key(&snapshot.id);
        if self.bucket.size(&key).await.map_err(unavailable)?.is_none() {
            return Err(SandboxError::NotFound);
        }
        let signed = self
            .bucket
            .presigned("GET", &key, DOWNLOAD_TTL)
            .await
            .map_err(unavailable)?;
        Ok(PresignedDownload {
            url: signed.url,
            expires_at_ms: signed.expires_at_ms,
        })
    }

    async fn delete(&self, snapshot: &SnapshotRef) -> Result<(), SandboxError> {
        self.bucket
            .delete(&self.key(&snapshot.id))
            .await
            .map_err(unavailable)
    }
}

#[async_trait]
impl SnapshotUploads for S3Snapshots {
    async fn presign(&self, key: &InstanceKey) -> Result<Option<PresignedUpload>, ControllerError> {
        let id = snapshot_id(key).map_err(ControllerError::Provider)?;
        self.upload(&id, self.max_bytes)
            .await
            .map(Some)
            .map_err(ControllerError::Provider)
    }

    async fn abandon(&self, upload: &PresignedUpload) {
        self.discard(&upload.id).await;
    }
}

pub(crate) trait Uploaded: Send + Sync + 'static {
    fn uploaded(&self, key: &InstanceKey, upload: &str) -> Option<RunnerSnapshot>;
}

impl Uploaded for RunnerHub {
    fn uploaded(&self, key: &InstanceKey, upload: &str) -> Option<RunnerSnapshot> {
        RunnerHub::uploaded(self, key, upload)
    }
}

#[async_trait]
pub(crate) trait Stored: Send + Sync + 'static {
    async fn size(&self, id: &str) -> Result<Option<u64>, SandboxError>;
    async fn discard(&self, id: &str) -> bool;
    async fn held(&self) -> Result<Vec<Held>, SandboxError>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Held {
    pub id: String,
    pub modified_ms: u64,
}

pub(crate) async fn reclaim(
    stored: &dyn Stored,
    named: &BTreeSet<String>,
    now_ms: u64,
) -> Result<Vec<String>, SandboxError> {
    let settled = u64::try_from(RECLAIM_AFTER.as_millis()).unwrap_or(u64::MAX);
    let mut reclaimed = Vec::new();
    for held in stored.held().await? {
        let left = !named.contains(&held.id) && held.modified_ms.saturating_add(settled) <= now_ms;
        if left && stored.discard(&held.id).await {
            reclaimed.push(held.id);
        }
    }
    Ok(reclaimed)
}

#[async_trait]
impl Stored for S3Snapshots {
    async fn size(&self, id: &str) -> Result<Option<u64>, SandboxError> {
        self.bucket.size(&self.key(id)).await.map_err(unavailable)
    }

    async fn held(&self) -> Result<Vec<Held>, SandboxError> {
        let folder = self.key("");
        Ok(self
            .bucket
            .list(&folder)
            .await
            .map_err(unavailable)?
            .into_iter()
            .filter_map(|object| {
                Some(Held {
                    id: object
                        .key
                        .strip_prefix(&folder)
                        .filter(|id| !id.is_empty())?
                        .to_owned(),
                    modified_ms: object.modified_ms,
                })
            })
            .collect())
    }

    async fn discard(&self, id: &str) -> bool {
        match self.bucket.delete(&self.key(id)).await {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(snapshot = id, %error, "a snapshot upload that was not kept was not deleted");
                false
            }
        }
    }
}

pub(crate) struct RunnerUploads {
    runners: Arc<OnceLock<Arc<dyn Uploaded>>>,
    stored: Arc<dyn Stored>,
}

#[async_trait]
impl RunnerArchives for RunnerUploads {
    async fn archive(
        &self,
        key: &InstanceKey,
        upload: &PresignedUpload,
        max_bytes: u64,
    ) -> Result<RunnerSnapshot, SandboxError> {
        let taken = self
            .runners
            .get()
            .and_then(|runners| runners.uploaded(key, &upload.id))
            .ok_or_else(|| {
                SandboxError::Unavailable(format!(
                    "the runner of {key} has not uploaded snapshot {}",
                    upload.id
                ))
            })?;
        if upload.expires_at_ms <= wall_ms() {
            self.stored.discard(&upload.id).await;
            return Err(SandboxError::Unavailable(format!(
                "the address of snapshot {} ran out before the snapshot was confirmed",
                upload.id
            )));
        }
        let stored = self.stored.size(&upload.id).await?;
        if stored.is_some_and(|bytes| bytes > max_bytes) {
            self.stored.discard(&upload.id).await;
            return Err(SandboxError::SnapshotTooLarge { max_bytes });
        }
        if stored != Some(taken.bytes) {
            self.stored.discard(&upload.id).await;
            return Err(SandboxError::Unavailable(format!(
                "snapshot {} is {stored:?} bytes in the bucket, the runner reported {}",
                upload.id, taken.bytes
            )));
        }
        Ok(taken)
    }
}

pub(crate) struct Hosted {
    pub provider: Arc<dyn SandboxProvider>,
    pub uploads: Arc<dyn SnapshotUploads>,
    pub template: SpecTemplate,
    runners: Arc<OnceLock<Arc<dyn Uploaded>>>,
    stored: Arc<dyn Stored>,
}

impl Hosted {
    pub(crate) fn attach(&self, hub: Arc<RunnerHub>) {
        let _ = self.runners.set(hub);
    }

    pub(crate) fn reclaiming(
        &self,
        records: Arc<dyn SandboxStore>,
    ) -> impl std::future::Future<Output = ()> + Send + 'static {
        let stored = self.stored.clone();
        async move {
            loop {
                let named = records.list().map(|records| {
                    records
                        .into_iter()
                        .filter_map(|stored| stored.record.snapshot.map(|snapshot| snapshot.id))
                        .collect::<BTreeSet<_>>()
                });
                match named {
                    Ok(named) => match reclaim(stored.as_ref(), &named, wall_ms()).await {
                        Ok(reclaimed) if reclaimed.is_empty() => {}
                        Ok(reclaimed) => {
                            tracing::info!(
                                ?reclaimed,
                                "snapshot objects no sandbox names were deleted"
                            );
                        }
                        Err(error) => {
                            tracing::warn!(%error, "the snapshot bucket was not listed");
                        }
                    },
                    Err(error) => {
                        tracing::warn!(
                            ?error,
                            "the sandbox records were not read; no snapshot object is deleted"
                        );
                    }
                }
                nessa_timer::clock::sleep(RECLAIM_EVERY).await;
            }
        }
    }
}

fn sizes(allowed: &[String]) -> Result<Vec<Ec2Size>, String> {
    let known = default_sizes();
    if allowed.is_empty() {
        return Ok(known);
    }
    let offered: Vec<Ec2Size> = known
        .into_iter()
        .filter(|size| allowed.contains(&size.instance_type))
        .collect();
    if offered.is_empty() {
        return Err(format!(
            "none of the instance types {} is one the provider knows",
            allowed.join(", ")
        ));
    }
    Ok(offered)
}

fn credentials(ec2: &Ec2Settings) -> Result<Arc<dyn AwsCredentials>, String> {
    if let Some(fake) = &ec2.fake_keys {
        return Ok(Arc::new(StaticKeys(AwsKeys {
            access_key: fake.access_key.clone(),
            secret_key: nessa_aws::SecretValue::new(fake.secret_key.clone()),
            session_token: None,
            expires_at_ms: None,
        })));
    }
    InstanceRoleKeys::new(METADATA_SERVICE, AWS_CALL)
        .map(|keys| Arc::new(keys) as Arc<dyn AwsCredentials>)
        .map_err(|error| error.0)
}

fn reached(address: &str, default_port: u16) -> Result<EgressRule, String> {
    let (host, port) = match address.rsplit_once(':') {
        Some((host, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => (
            host,
            port.parse()
                .map_err(|_| format!("{address} has no usable port"))?,
        ),
        _ => (address, default_port),
    };
    Ok(EgressRule::Allow {
        host: HostName::new(host).map_err(|error| format!("{host}: {error}"))?,
        port,
    })
}

pub(crate) fn compose(
    config: &Environment,
    ec2: &Ec2Settings,
    secrets: Arc<dyn SandboxSecrets>,
) -> Result<Hosted, RunError> {
    let keys = credentials(ec2).map_err(failed("AWS keys"))?;
    let bucket = S3Bucket::new(
        &ec2.blob_bucket,
        &ec2.region,
        ec2.blob_endpoint.as_deref(),
        keys.clone(),
        AWS_CALL,
    )
    .map_err(failed("blob bucket"))?;
    let blob_host = bucket.host().to_owned();
    let offered = sizes(&ec2.instance_types).map_err(failed("instance types"))?;
    let smallest = offered
        .iter()
        .min_by_key(|size| (size.memory_mib, size.vcpu_milli))
        .cloned()
        .ok_or_else(|| failed("instance types")("no size is offered".to_owned()))?;
    let mut launch = Ec2Config::new(ec2.region.clone(), ec2.launch_template.clone());
    if let Some(endpoint) = &ec2.endpoint {
        launch.endpoint.clone_from(endpoint);
    }
    if let Some(version) = &ec2.launch_template_version {
        launch.launch_template_version.clone_from(version);
    }
    launch.subnets.clone_from(&ec2.subnets);
    launch.sizes = offered;
    launch.call_timeout = AWS_CALL;
    let snapshots = Arc::new(S3Snapshots {
        bucket,
        prefix: ec2.blob_prefix.clone(),
        max_bytes: launch.snapshot_max_bytes,
    });
    let runners = Arc::new(OnceLock::new());
    let provider = Ec2SandboxProvider::new(
        launch,
        keys,
        Arc::new(StoredSecrets(secrets)),
        snapshots.clone(),
        Arc::new(RunnerUploads {
            runners: runners.clone(),
            stored: snapshots.clone(),
        }),
    )
    .map_err(|error| failed("provider")(format!("{error:?}")))?;
    let (runner_url, leader) = match config.public_origin() {
        Some(origin) => (
            format!("{}{SANDBOX_RUNNER_PATH}", origin.socket()),
            reached(origin.authority(), 443),
        ),
        None if ec2.endpoint.is_some() => (
            format!("ws://{}{SANDBOX_RUNNER_PATH}", config.listen_addr()),
            reached(&config.listen_addr(), 80),
        ),
        None => {
            return Err(failed("runner address")(
                "an ec2 sandbox dials the gateway's public address: set NESSA_PUBLIC_ORIGIN"
                    .to_owned(),
            ))
        }
    };
    Ok(Hosted {
        provider: Arc::new(provider),
        stored: snapshots.clone(),
        uploads: snapshots,
        template: SpecTemplate {
            image: ec2.image.clone(),
            size: SandboxSize {
                vcpu_milli: smallest.vcpu_milli,
                memory_mib: smallest.memory_mib,
                disk_gib: DISK_GIB,
            },
            runner_url,
            outside: vec![
                leader.map_err(failed("runner address"))?,
                reached(&blob_host, 443).map_err(failed("blob bucket"))?,
            ],
        },
        runners,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nessa_sandbox::{Generation, SandboxId};
    use std::sync::Mutex;

    struct Runners(Option<(String, RunnerSnapshot)>);

    impl Uploaded for Runners {
        fn uploaded(&self, _: &InstanceKey, upload: &str) -> Option<RunnerSnapshot> {
            self.0
                .as_ref()
                .filter(|(id, _)| id == upload)
                .map(|(_, taken)| taken.clone())
        }
    }

    #[derive(Default)]
    struct Bucket {
        size: Option<u64>,
        held: Vec<Held>,
        discarded: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl Stored for Bucket {
        async fn size(&self, _: &str) -> Result<Option<u64>, SandboxError> {
            Ok(self.size)
        }

        async fn discard(&self, id: &str) -> bool {
            self.discarded.lock().unwrap().push(id.to_owned());
            true
        }

        async fn held(&self) -> Result<Vec<Held>, SandboxError> {
            Ok(self.held.clone())
        }
    }

    fn key() -> InstanceKey {
        InstanceKey {
            sandbox: SandboxId::for_conversation("00000000-0000-4000-8000-000000000001").unwrap(),
            store: nessa_deployment::StoreIncarnation::from_bytes([1; 16]),
            generation: Generation::FIRST,
        }
    }

    fn upload(id: &str, expires_at_ms: u64) -> PresignedUpload {
        PresignedUpload {
            id: id.to_owned(),
            url: "https://blobs.test/x".to_owned(),
            expires_at_ms,
            max_bytes: 100,
        }
    }

    async fn archived(
        reported: Option<(&str, u64)>,
        stored: Option<u64>,
    ) -> (Result<RunnerSnapshot, SandboxError>, Vec<String>) {
        archived_by(reported, stored, u64::MAX).await
    }

    async fn archived_by(
        reported: Option<(&str, u64)>,
        stored: Option<u64>,
        expires_at_ms: u64,
    ) -> (Result<RunnerSnapshot, SandboxError>, Vec<String>) {
        let bucket = Arc::new(Bucket {
            size: stored,
            ..Bucket::default()
        });
        let runners: Arc<OnceLock<Arc<dyn Uploaded>>> = Arc::default();
        let _ = runners.set(Arc::new(Runners(reported.map(|(id, bytes)| {
            (
                id.to_owned(),
                RunnerSnapshot {
                    bytes,
                    sha256: [7; 32],
                },
            )
        }))));
        let archives = RunnerUploads {
            runners,
            stored: bucket.clone(),
        };
        let answer = archives
            .archive(&key(), &upload("s1", expires_at_ms), 100)
            .await;
        let discarded = bucket.discarded.lock().unwrap().clone();
        (answer, discarded)
    }

    #[tokio::test]
    async fn spec_hcmp_003_a_snapshot_is_what_the_runner_reported_and_the_bucket_holds() {
        let (answer, discarded) = archived(Some(("s1", 40)), Some(40)).await;
        assert_eq!(
            answer,
            Ok(RunnerSnapshot {
                bytes: 40,
                sha256: [7; 32]
            })
        );
        assert!(discarded.is_empty());
    }

    #[tokio::test]
    async fn spec_hcmp_003_an_upload_the_runner_never_reported_is_not_a_snapshot() {
        for reported in [None, Some(("another", 40))] {
            let (answer, discarded) = archived(reported, Some(40)).await;
            assert!(matches!(answer, Err(SandboxError::Unavailable(_))));
            assert!(discarded.is_empty());
        }
    }

    #[tokio::test]
    async fn spec_hcmp_003_an_object_larger_or_other_than_reported_is_refused_and_deleted() {
        let (answer, discarded) = archived(Some(("s1", 40)), Some(101)).await;
        assert_eq!(
            answer,
            Err(SandboxError::SnapshotTooLarge { max_bytes: 100 })
        );
        assert_eq!(discarded, ["s1"]);
        for stored in [Some(41), None] {
            let (answer, discarded) = archived(Some(("s1", 40)), stored).await;
            assert!(matches!(answer, Err(SandboxError::Unavailable(_))));
            assert_eq!(discarded, ["s1"]);
        }
    }

    #[tokio::test]
    async fn spec_hcmp_004_an_upload_confirmed_after_its_address_ran_out_is_refused_and_deleted() {
        let (answer, discarded) = archived_by(Some(("s1", 40)), Some(40), wall_ms()).await;
        assert!(matches!(answer, Err(SandboxError::Unavailable(_))));
        assert_eq!(discarded, ["s1"]);
    }

    #[tokio::test]
    async fn spec_hcmp_004_an_object_no_record_names_is_deleted_once_no_address_can_write_it() {
        let settled = u64::try_from(RECLAIM_AFTER.as_millis()).unwrap();
        let now = 10 * settled;
        let held = |id: &str, modified_ms| Held {
            id: id.to_owned(),
            modified_ms,
        };
        let bucket = Bucket {
            held: vec![
                held("named-old", 0),
                held("late-old", now - settled),
                held("late-new", now - settled + 1),
            ],
            ..Bucket::default()
        };
        let named = BTreeSet::from(["named-old".to_owned()]);
        assert_eq!(reclaim(&bucket, &named, now).await.unwrap(), ["late-old"]);
        assert_eq!(*bucket.discarded.lock().unwrap(), ["late-old"]);
    }

    #[test]
    fn spec_hcmp_001_only_known_instance_types_are_offered() {
        assert_eq!(sizes(&[]).unwrap(), default_sizes());
        let one = sizes(&["t4g.small".to_owned(), "x9.huge".to_owned()]).unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].instance_type, "t4g.small");
        assert!(sizes(&["x9.huge".to_owned()]).is_err());
    }

    #[test]
    fn spec_hcmp_001_a_runner_may_reach_the_gateway_and_the_bucket() {
        assert_eq!(
            reached("team.example.com", 443).unwrap(),
            EgressRule::Allow {
                host: HostName::new("team.example.com").unwrap(),
                port: 443
            }
        );
        assert_eq!(
            reached("127.0.0.1:9000", 80).unwrap(),
            EgressRule::Allow {
                host: HostName::new("127.0.0.1").unwrap(),
                port: 9000
            }
        );
    }
}
