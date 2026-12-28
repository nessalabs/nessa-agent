use std::{
    collections::BTreeSet,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, OnceLock,
    },
    time::Duration,
};

use async_trait::async_trait;
use nessa_aws::{
    credentials::wall_ms,
    s3::{S3Bucket, S3Error},
    AwsCredentials, AwsKeys, InstanceRoleKeys, StaticKeys, METADATA_SERVICE,
};
use nessa_gateway_host::env::{Environment, HostedSandboxes, SandboxCompute};
use nessa_sandbox::{
    application::{
        ControllerError, PresignedDownload, PresignedUpload, RunnerArchives, RunnerSnapshot,
        SandboxError, SandboxProvider, SandboxSecrets, SecretSource, SnapshotBlobs,
        SnapshotUploads, SpecTemplate,
    },
    infrastructure::{snapshot_id, StoredSecrets},
    EgressRule, HostName, InstanceKey, SandboxSize, SnapshotRef,
};
use nessa_sandbox_host::sandbox_runner::{RunnerHub, SANDBOX_RUNNER_PATH};

use crate::core::RunError;

mod boat;
mod ec2;

const SNAPSHOTS: &str = "sandbox-snapshots/";
const UPLOAD_TTL: Duration = Duration::from_secs(15 * 60);
const DOWNLOAD_TTL: Duration = Duration::from_secs(15 * 60);
const UNNAMED_AFTER: Duration = Duration::from_secs(2 * 15 * 60);
const LIST_EVERY: Duration = Duration::from_secs(15 * 60);
const NEVER_LISTED: u64 = u64::MAX;
const AWS_CALL: Duration = Duration::from_secs(60);
const DISK_GIB: u32 = 20;
const SNAPSHOT_MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;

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
    listed_ms: AtomicU64,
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

    async fn discard(&self, upload: &str) -> Result<(), SandboxError> {
        self.bucket
            .delete(&self.key(upload))
            .await
            .map_err(unavailable)
    }

    async fn unnamed(
        &self,
        named: &BTreeSet<String>,
        now_ms: u64,
    ) -> Result<Vec<String>, SandboxError> {
        if !listing_due(self.listed_ms.load(Ordering::SeqCst), now_ms) {
            return Ok(Vec::new());
        }
        let folder = self.key("");
        let held = self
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
            .collect();
        self.listed_ms.store(now_ms, Ordering::SeqCst);
        Ok(unnamed_of(held, named, now_ms))
    }
}

fn listing_due(listed_ms: u64, now_ms: u64) -> bool {
    let every = u64::try_from(LIST_EVERY.as_millis()).unwrap_or(u64::MAX);
    listed_ms == NEVER_LISTED || now_ms.abs_diff(listed_ms) >= every
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Held {
    id: String,
    modified_ms: u64,
}

fn unnamed_of(held: Vec<Held>, named: &BTreeSet<String>, now_ms: u64) -> Vec<String> {
    let settled = u64::try_from(UNNAMED_AFTER.as_millis()).unwrap_or(u64::MAX);
    held.into_iter()
        .filter(|held| {
            !named.contains(&held.id) && held.modified_ms.saturating_add(settled) <= now_ms
        })
        .map(|held| held.id)
        .collect()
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
}

#[async_trait]
impl Stored for S3Snapshots {
    async fn size(&self, id: &str) -> Result<Option<u64>, SandboxError> {
        self.bucket.size(&self.key(id)).await.map_err(unavailable)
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
            return Err(SandboxError::Unavailable(format!(
                "the address of snapshot {} ran out before the snapshot was confirmed",
                upload.id
            )));
        }
        let stored = self.stored.size(&upload.id).await?;
        if stored.is_some_and(|bytes| bytes > max_bytes) {
            return Err(SandboxError::SnapshotTooLarge { max_bytes });
        }
        if stored != Some(taken.bytes) {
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
}

impl Hosted {
    pub(crate) fn attach(&self, hub: Arc<RunnerHub>) {
        assert!(self.runners.set(hub).is_ok(), "runners wired once");
    }
}

pub(super) struct Parts {
    secrets: Arc<dyn SecretSource>,
    blobs: Arc<dyn SnapshotBlobs>,
    archives: Arc<dyn RunnerArchives>,
}

pub(super) struct Compute {
    provider: Arc<dyn SandboxProvider>,
    smallest: (u32, u32),
}

pub(super) fn offered<T: Clone>(
    known: Vec<T>,
    allowed: &[String],
    name: impl Fn(&T) -> &str,
) -> Result<Vec<T>, String> {
    if allowed.is_empty() {
        return Ok(known);
    }
    let offered: Vec<T> = known
        .into_iter()
        .filter(|size| allowed.iter().any(|allowed| allowed == name(size)))
        .collect();
    if offered.is_empty() {
        return Err(format!(
            "none of the sizes {} is one the provider knows",
            allowed.join(", ")
        ));
    }
    Ok(offered)
}

fn credentials_with(
    hosted: &HostedSandboxes,
    read_aws_env: impl Fn(&str) -> Option<String>,
) -> Result<Arc<dyn AwsCredentials>, String> {
    if let Some(fake) = &hosted.fake_keys {
        return Ok(Arc::new(StaticKeys(AwsKeys {
            access_key: fake.access_key.clone(),
            secret_key: nessa_aws::SecretValue::new(fake.secret_key.clone()),
            session_token: None,
            expires_at_ms: None,
        })));
    }
    if hosted.compute.emulated() {
        return super::aws::credentials_from(read_aws_env)
            .map_err(|none| format!("{}: {}", none.what, none.why));
    }
    InstanceRoleKeys::new(METADATA_SERVICE, AWS_CALL)
        .map(|keys| Arc::new(keys) as Arc<dyn AwsCredentials>)
        .map_err(|error| error.reason().to_owned())
}

fn reached(address: &str, default_port: u16) -> Result<EgressRule, String> {
    let (host, port) = match address.rsplit_once(':') {
        Some((host, port))
            if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            (
                host,
                port.parse()
                    .map_err(|_| format!("{address} has no usable port"))?,
            )
        }
        _ => (address, default_port),
    };
    Ok(EgressRule::Allow {
        host: HostName::new(host).map_err(|error| format!("{host}: {error}"))?,
        port,
    })
}

pub(crate) fn compose(
    config: &Environment,
    hosted: &HostedSandboxes,
    secrets: Arc<dyn SandboxSecrets>,
) -> Result<Hosted, RunError> {
    compose_with(config, hosted, secrets, |name| std::env::var(name).ok())
}

fn compose_with(
    config: &Environment,
    hosted: &HostedSandboxes,
    secrets: Arc<dyn SandboxSecrets>,
    read_aws_env: impl Fn(&str) -> Option<String>,
) -> Result<Hosted, RunError> {
    let keys = credentials_with(hosted, read_aws_env).map_err(failed("AWS keys"))?;
    let bucket = S3Bucket::new(
        &hosted.blobs.bucket,
        &hosted.blobs.region,
        hosted.blobs.endpoint.as_deref(),
        keys.clone(),
        AWS_CALL,
    )
    .map_err(failed("blob bucket"))?;
    let blob_host = bucket.host().to_owned();
    let blob_default_port = bucket.default_port();
    let snapshots = Arc::new(S3Snapshots {
        bucket,
        prefix: hosted.blobs.prefix.clone(),
        max_bytes: SNAPSHOT_MAX_BYTES,
        listed_ms: AtomicU64::new(NEVER_LISTED),
    });
    let runners = Arc::new(OnceLock::new());
    let parts = Parts {
        secrets: Arc::new(StoredSecrets(secrets.clone())),
        blobs: snapshots.clone(),
        archives: Arc::new(RunnerUploads {
            runners: runners.clone(),
            stored: snapshots.clone(),
        }),
    };
    let compute = match &hosted.compute {
        SandboxCompute::Ec2(settings) => ec2::compute(settings, keys, parts),
        SandboxCompute::Boat(settings) => boat::compute(settings, secrets, parts),
    }
    .map_err(failed("provider"))?;
    let (runner_url, leader) = match config.public_origin() {
        Some(origin) => (
            format!("{}{SANDBOX_RUNNER_PATH}", origin.socket()),
            reached(origin.authority(), 443),
        ),
        None if hosted.compute.faked() || hosted.compute.emulated() => (
            format!("ws://{}{SANDBOX_RUNNER_PATH}", config.listen_addr()),
            reached(&config.listen_addr(), 80),
        ),
        None => {
            return Err(failed("runner address")(
                "a hosted sandbox dials the gateway's public address: set NESSA_PUBLIC_ORIGIN"
                    .to_owned(),
            ))
        }
    };
    let (vcpu_milli, memory_mib) = compute.smallest;
    Ok(Hosted {
        provider: compute.provider,
        uploads: snapshots,
        template: SpecTemplate {
            image: hosted.image.clone(),
            size: SandboxSize {
                vcpu_milli,
                memory_mib,
                disk_gib: DISK_GIB,
            },
            runner_url,
            outside: vec![
                leader.map_err(failed("runner address"))?,
                reached(&blob_host, blob_default_port).map_err(failed("blob bucket"))?,
            ],
        },
        runners,
    })
}

#[cfg(test)]
mod tests {
    use super::super::{identity::cognito_config, stores::secrets::kms_config};
    use super::*;
    use nessa_aws::SecretValue;
    use nessa_gateway_host::env::{HostedMembership, MockEnv, SandboxProviderConfig};
    use nessa_sandbox::{application::SecretError, domain::SecretRef, Generation, SandboxId};
    use zeroize::Zeroizing;

    struct NoopSecrets;

    impl SandboxSecrets for NoopSecrets {
        fn read(&self, _: &SecretRef) -> Result<Option<Zeroizing<Vec<u8>>>, SecretError> {
            Ok(None)
        }

        fn write(&self, _: &SecretRef, _: &[u8]) -> Result<(), SecretError> {
            Ok(())
        }

        fn delete(&self, _: &SecretRef) -> Result<(), SecretError> {
            Ok(())
        }
    }

    struct Runners(Option<(String, RunnerSnapshot)>);

    impl Uploaded for Runners {
        fn uploaded(&self, _: &InstanceKey, upload: &str) -> Option<RunnerSnapshot> {
            self.0
                .as_ref()
                .filter(|(id, _)| id == upload)
                .map(|(_, taken)| taken.clone())
        }
    }

    struct Bucket(Option<u64>);

    #[async_trait]
    impl Stored for Bucket {
        async fn size(&self, _: &str) -> Result<Option<u64>, SandboxError> {
            Ok(self.0)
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
    ) -> Result<RunnerSnapshot, SandboxError> {
        archived_by(reported, stored, u64::MAX).await
    }

    async fn archived_by(
        reported: Option<(&str, u64)>,
        stored: Option<u64>,
        expires_at_ms: u64,
    ) -> Result<RunnerSnapshot, SandboxError> {
        let runners: Arc<OnceLock<Arc<dyn Uploaded>>> = Arc::default();
        assert!(
            runners
                .set(Arc::new(Runners(reported.map(|(id, bytes)| {
                    (
                        id.to_owned(),
                        RunnerSnapshot {
                            bytes,
                            sha256: [7; 32],
                        },
                    )
                }))))
                .is_ok(),
            "runners wired once"
        );
        let archives = RunnerUploads {
            runners,
            stored: Arc::new(Bucket(stored)),
        };
        archives
            .archive(&key(), &upload("s1", expires_at_ms), 100)
            .await
    }

    #[tokio::test]
    async fn spec_hcmp_003_a_snapshot_is_what_the_runner_reported_and_the_bucket_holds() {
        assert_eq!(
            archived(Some(("s1", 40)), Some(40)).await,
            Ok(RunnerSnapshot {
                bytes: 40,
                sha256: [7; 32]
            })
        );
    }

    #[tokio::test]
    async fn spec_hcmp_003_an_upload_the_runner_never_reported_is_not_a_snapshot() {
        for reported in [None, Some(("another", 40))] {
            assert!(matches!(
                archived(reported, Some(40)).await,
                Err(SandboxError::Unavailable(_))
            ));
        }
    }

    #[tokio::test]
    async fn spec_hcmp_003_an_object_larger_or_other_than_reported_is_refused() {
        assert_eq!(
            archived(Some(("s1", 40)), Some(101)).await,
            Err(SandboxError::SnapshotTooLarge { max_bytes: 100 })
        );
        for stored in [Some(41), None] {
            assert!(matches!(
                archived(Some(("s1", 40)), stored).await,
                Err(SandboxError::Unavailable(_))
            ));
        }
    }

    #[tokio::test]
    async fn spec_hcmp_004_an_upload_confirmed_after_its_address_ran_out_is_refused() {
        assert!(matches!(
            archived_by(Some(("s1", 40)), Some(40), wall_ms()).await,
            Err(SandboxError::Unavailable(_))
        ));
    }

    #[test]
    fn spec_hcmp_004_the_folder_is_listed_at_most_every_fifteen_minutes() {
        let every = u64::try_from(LIST_EVERY.as_millis()).unwrap();
        assert!(listing_due(NEVER_LISTED, 0));
        assert!(!listing_due(5_000, 5_000));
        assert!(!listing_due(5_000, 5_000 + every - 1));
        assert!(listing_due(5_000, 5_000 + every));
        assert!(!listing_due(every, 1));
        assert!(listing_due(every + 1, 1));
    }

    #[test]
    fn spec_hcmp_004_an_object_is_unnamed_once_no_record_names_it_and_no_address_can_write_it() {
        let settled = u64::try_from(UNNAMED_AFTER.as_millis()).unwrap();
        let now = 10 * settled;
        let held = |id: &str, modified_ms| Held {
            id: id.to_owned(),
            modified_ms,
        };
        let named = BTreeSet::from(["named-old".to_owned()]);
        assert_eq!(
            unnamed_of(
                vec![
                    held("named-old", 0),
                    held("late-old", now - settled),
                    held("late-new", now - settled + 1),
                ],
                &named,
                now
            ),
            ["late-old"]
        );
    }

    #[test]
    fn spec_hcmp_001_only_known_sizes_are_offered() {
        let known = || vec!["small".to_owned(), "large".to_owned()];
        assert_eq!(offered(known(), &[], String::as_str).unwrap(), known());
        assert_eq!(
            offered(
                known(),
                &["large".to_owned(), "huge".to_owned()],
                String::as_str
            )
            .unwrap(),
            ["large"]
        );
        assert!(offered(known(), &["huge".to_owned()], String::as_str).is_err());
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

    #[tokio::test]
    async fn aws_endpoint_url_routes_every_composed_aws_client_to_one_base() {
        let base = "http://127.0.0.1:4566";
        let pool_id = "us-east-1_Emulated0";
        let issuer = format!("{base}/{pool_id}");
        let env = MockEnv::new()
            .set("NESSA_STAGE", "prod")
            .set("AWS_ENDPOINT_URL", base)
            .set("NESSA_IDENTITY_PROVIDER", "cognito")
            .set("NESSA_IDENTITY_ISSUER", &issuer)
            .set("NESSA_IDENTITY_CLIENT_ID", "client-1")
            .set("NESSA_IDENTITY_USER_POOL_ID", pool_id)
            .set("NESSA_IDENTITY_ADMIN_ROLE", "admins")
            .set("NESSA_SANDBOX_PROVIDER", "ec2")
            .set("NESSA_EC2_REGION", "us-east-1")
            .set("NESSA_EC2_LAUNCH_TEMPLATE", "lt-12345678")
            .set("NESSA_EC2_SUBNETS", "subnet-a")
            .set(
                "NESSA_SANDBOX_IMAGE",
                format!("nessa/sandbox@sha256:{}", "ab".repeat(32)),
            )
            .set("NESSA_BLOB_REGION", "us-east-1")
            .set("NESSA_BLOB_BUCKET", "team-blobs")
            .set("NESSA_BLOB_PREFIX", "d_nessa/");
        let config = Environment::load(&env).unwrap();

        let kms = kms_config(&config, "us-east-1".into());
        assert_eq!(kms.endpoint.as_deref(), Some(base));

        let kms_explicit =
            Environment::load(&MockEnv::new().set("NESSA_KMS_ENDPOINT", "http://127.0.0.1:4599"))
                .unwrap();
        assert_eq!(
            kms_config(&kms_explicit, "us-east-1".into())
                .endpoint
                .as_deref(),
            Some("http://127.0.0.1:4599")
        );

        let identity = config.hosted_identity().unwrap();
        let HostedMembership::Listing(pool) = identity.membership() else {
            panic!("cognito is a listing");
        };
        let cognito = cognito_config(pool, identity);
        assert_eq!(cognito.endpoint.as_deref(), Some(base));
        assert_eq!(cognito.issuer, issuer);

        let Some(SandboxProviderConfig::Hosted(hosted)) = config.sandbox_provider() else {
            panic!("ec2 is hosted");
        };
        let SandboxCompute::Ec2(ec2_settings) = &hosted.compute else {
            panic!("compute is ec2");
        };
        let (ec2_launch, _) = ec2::config(ec2_settings).unwrap();
        assert_eq!(ec2_launch.endpoint, base);

        let keys = Arc::new(StaticKeys(AwsKeys {
            access_key: "test".into(),
            secret_key: SecretValue::new("secret"),
            session_token: None,
            expires_at_ms: None,
        }));
        let bucket = S3Bucket::new(
            &hosted.blobs.bucket,
            &hosted.blobs.region,
            hosted.blobs.endpoint.as_deref(),
            keys,
            AWS_CALL,
        )
        .unwrap();
        assert_eq!(bucket.host(), "127.0.0.1:4566");
        let signed = bucket
            .presigned("GET", "d_nessa/sandbox-snapshots/s1", DOWNLOAD_TTL)
            .await
            .unwrap();
        assert!(signed.url.starts_with(&format!("{base}/team-blobs/")));

        for endpoint in [
            kms.endpoint.as_deref().unwrap(),
            cognito.endpoint.as_deref().unwrap(),
            cognito.issuer.as_str(),
            ec2_launch.endpoint.as_str(),
            bucket.host(),
            signed.url.as_str(),
        ] {
            assert!(!endpoint.contains("amazonaws.com"), "{endpoint}");
        }

        let emulator_keys = |name: &str| match name {
            "AWS_ACCESS_KEY_ID" => Some("AKIAEMULATOR".to_owned()),
            "AWS_SECRET_ACCESS_KEY" => Some("emulator-secret".to_owned()),
            _ => None,
        };
        let half_set_key =
            |name: &str| (name == "AWS_ACCESS_KEY_ID").then(|| "AKIAONLY".to_owned());

        let selected_keys = credentials_with(hosted, emulator_keys).unwrap();
        assert_eq!(
            selected_keys.keys().await.unwrap().access_key,
            "AKIAEMULATOR"
        );
        let bucket_with_selected = S3Bucket::new(
            &hosted.blobs.bucket,
            &hosted.blobs.region,
            hosted.blobs.endpoint.as_deref(),
            selected_keys,
            AWS_CALL,
        )
        .unwrap();
        let selected_signed = bucket_with_selected
            .presigned("PUT", "d_nessa/sandbox-snapshots/s1", UPLOAD_TTL)
            .await
            .unwrap();
        assert!(
            selected_signed
                .url
                .starts_with(&format!("{base}/team-blobs/")),
            "{}",
            selected_signed.url
        );
        assert!(
            selected_signed
                .url
                .contains("X-Amz-Credential=AKIAEMULATOR%2F"),
            "{}",
            selected_signed.url
        );

        let composed = compose_with(&config, hosted, Arc::new(NoopSecrets), emulator_keys).unwrap();
        assert_eq!(
            composed.template.outside,
            vec![
                EgressRule::Allow {
                    host: HostName::new("127.0.0.1").unwrap(),
                    port: config.port,
                },
                EgressRule::Allow {
                    host: HostName::new("127.0.0.1").unwrap(),
                    port: 4566,
                },
            ]
        );
        assert!(compose_with(&config, hosted, Arc::new(NoopSecrets), half_set_key).is_err());

        let port_80_env = env.set("AWS_ENDPOINT_URL", "http://127.0.0.1:80").set(
            "NESSA_IDENTITY_ISSUER",
            format!("http://127.0.0.1/{pool_id}"),
        );
        let port_80_config = Environment::load(&port_80_env).unwrap();
        let Some(SandboxProviderConfig::Hosted(port_80_hosted)) = port_80_config.sandbox_provider()
        else {
            panic!("ec2 is hosted");
        };
        let port_80_composed = compose_with(
            &port_80_config,
            port_80_hosted,
            Arc::new(NoopSecrets),
            emulator_keys,
        )
        .unwrap();
        assert_eq!(
            port_80_composed.template.outside[1],
            EgressRule::Allow {
                host: HostName::new("127.0.0.1").unwrap(),
                port: 80,
            }
        );

        let boat_config = Environment::load(
            &MockEnv::new()
                .set("NESSA_STAGE", "ci")
                .set("AWS_ENDPOINT_URL", "http://127.0.0.1:4566")
                .set("NESSA_SANDBOX_PROVIDER", "boat")
                .set("NESSA_BOAT_ENDPOINT", "http://127.0.0.1:8080")
                .set("NESSA_BLOB_ENDPOINT", "http://127.0.0.1:9000")
                .set(
                    "NESSA_SANDBOX_IMAGE",
                    format!("nessa/sandbox@sha256:{}", "ab".repeat(32)),
                )
                .set("NESSA_BLOB_REGION", "auto")
                .set("NESSA_BLOB_BUCKET", "team-blobs")
                .set("NESSA_BLOB_PREFIX", "d_nessa/"),
        )
        .unwrap();
        let Some(SandboxProviderConfig::Hosted(boat_hosted)) = boat_config.sandbox_provider()
        else {
            panic!("boat is hosted");
        };
        let boat_composed = compose_with(
            &boat_config,
            boat_hosted,
            Arc::new(NoopSecrets),
            half_set_key,
        )
        .unwrap();
        assert_eq!(
            boat_composed.template.outside[1],
            EgressRule::Allow {
                host: HostName::new("127.0.0.1").unwrap(),
                port: 9000,
            }
        );
    }
}
