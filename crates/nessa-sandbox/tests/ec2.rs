use std::{
    collections::BTreeMap,
    io::Write,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::Duration,
};

use async_trait::async_trait;
use axum::{
    http::{HeaderMap, StatusCode},
    routing::{get, put},
    Router,
};
use nessa_sandbox::{
    application::{
        contract_tests::{provider_contract, EgressReport, Fixture, ProviderHarness},
        Destroyed, EgressEnforcement, InstanceState, SandboxError, SandboxProvider, SandboxRefusal,
        SecretSource, SecretValue, SnapshotBlobs, SnapshotRequest,
    },
    infrastructure::{
        ec2::{
            boot,
            fake::{self, FakeEc2},
            image_tag, AwsCredentials, AwsKeys, AwsSecret, Ec2Config, Ec2SandboxProvider,
            InstanceRoleKeys, StaticKeys, IMAGE_TAG, NAME_TAG,
        },
        runner_cli, FileSnapshotBlobs,
    },
    EgressRule, EnvName, EnvValue, HostName, ImageRef, InstanceKey, SandboxLabels, SandboxSize,
    SandboxSpec, SecretRef,
};

const MAX_SNAPSHOT_BYTES: u64 = 64 * 1024;
const CALL_TIMEOUT: Duration = Duration::from_secs(2);
const SECRET: &str = "nsb1.claims.signature-never-shown";
const A: &str = "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";

fn secret() -> (SecretRef, String) {
    (
        SecretRef {
            scope: "deployment".to_owned(),
            name: "sandbox-bootstrap".to_owned(),
        },
        SECRET.to_owned(),
    )
}

fn image() -> ImageRef {
    ImageRef {
        repository: "nessa/sandbox".to_owned(),
        digest: [0xab; 32],
    }
}

fn log() -> &'static Arc<Mutex<Vec<u8>>> {
    static LOG: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
    LOG.get_or_init(|| {
        let log = Arc::new(Mutex::new(Vec::new()));
        let writer = log.clone();
        let _ = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .with_writer(move || LogWriter(writer.clone()))
            .try_init();
        log
    })
}

struct LogWriter(Arc<Mutex<Vec<u8>>>);

impl Write for LogWriter {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[derive(Default)]
struct Secrets {
    revealed: AtomicU64,
    fresh_each_time: bool,
}

#[async_trait]
impl SecretSource for Secrets {
    async fn reveal(&self, asked: &SecretRef) -> Result<SecretValue, SandboxError> {
        let count = self.revealed.fetch_add(1, Ordering::SeqCst);
        let (known, value) = secret();
        if asked != &known {
            return Err(SandboxError::InvalidSpec(format!(
                "no secret {}",
                asked.name
            )));
        }
        Ok(SecretValue::new(if self.fresh_each_time {
            format!("{value}-{count}")
        } else {
            value
        }))
    }
}

fn keys(secret_key: &str) -> Arc<dyn AwsCredentials> {
    Arc::new(StaticKeys(AwsKeys {
        access_key: fake::ACCESS_KEY.to_owned(),
        secret_key: AwsSecret::new(secret_key),
        session_token: None,
        expires_at_ms: None,
    }))
}

struct Setup {
    provider: Arc<Ec2SandboxProvider>,
    ec2: FakeEc2,
    secrets: Arc<Secrets>,
    snapshots: tempfile::TempDir,
}

fn config(ec2: &FakeEc2) -> Ec2Config {
    let mut config = Ec2Config::new(fake::REGION, fake::LAUNCH_TEMPLATE);
    config.endpoint = ec2.endpoint();
    config.snapshot_max_bytes = MAX_SNAPSHOT_BYTES;
    config.call_timeout = CALL_TIMEOUT;
    config.mismatch_retries = 5;
    config.mismatch_backoff = Duration::from_millis(20);
    config.egress = EgressEnforcement::None;
    config
}

async fn setup_with(secrets: Secrets, change: impl FnOnce(&mut Ec2Config)) -> Setup {
    log();
    let ec2 = FakeEc2::serve().await.unwrap();
    ec2.admit_image(&image_tag(&image()));
    let snapshots = tempfile::tempdir().unwrap();
    let secrets = Arc::new(secrets);
    let mut config = config(&ec2);
    change(&mut config);
    let provider = Ec2SandboxProvider::new(
        config,
        keys(fake::SECRET_KEY),
        secrets.clone(),
        Arc::new(FileSnapshotBlobs::new(snapshots.path()).unwrap()),
        Arc::new(ec2.clone()),
    )
    .unwrap();
    Setup {
        provider: Arc::new(provider),
        ec2,
        secrets,
        snapshots,
    }
}

async fn setup() -> Setup {
    setup_with(Secrets::default(), |_| {}).await
}

struct Harness<'a>(&'a Setup);

#[async_trait]
impl ProviderHarness for Harness<'_> {
    fn secret(&self) -> (SecretRef, String) {
        secret()
    }

    fn snapshot_max_bytes(&self) -> u64 {
        MAX_SNAPSHOT_BYTES
    }

    async fn write_workspace(&self, key: &InstanceKey, path: &str, bytes: &[u8]) {
        self.0.ec2.write_workspace(key, path, bytes).unwrap();
    }

    async fn workspace_digest(&self, key: &InstanceKey) -> [u8; 32] {
        self.0.ec2.workspace_digest(key).unwrap()
    }

    async fn runner_environment(&self, key: &InstanceKey) -> BTreeMap<String, String> {
        self.0.ec2.environment(key).unwrap()
    }

    async fn adapter_log(&self) -> String {
        String::from_utf8_lossy(&log().lock().unwrap()).into_owned()
    }

    fn lose_next_answer(&self) {
        self.0.ec2.lock().lose_next_change = Some(CALL_TIMEOUT * 2);
    }

    async fn egress(&self, _key: &InstanceKey) -> Option<EgressReport> {
        None
    }

    async fn hello_within(&self, _key: &InstanceKey, _budget: Duration) -> Option<bool> {
        None
    }
}

fn spec_for(key: &InstanceKey) -> SandboxSpec {
    let fixture = Fixture::new();
    fixture.spec(key, &fixture.deployment, &image(), &secret().0)
}

async fn running(provider: &Ec2SandboxProvider, key: &InstanceKey) {
    for _ in 0..20 {
        if provider.state(key).await.unwrap() == InstanceState::Running {
            return;
        }
    }
    panic!("{key} never ran");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_002_the_provider_contract() {
    let setup = setup().await;
    provider_contract(setup.provider.as_ref(), &image(), &Harness(&setup)).await;
    let ec2 = setup.ec2.lock();
    assert_eq!(ec2.refused_signatures, 0, "every call was signed");
    for instance in &ec2.instances {
        let shown = format!("{:?} {:?}", instance.tags, instance.launch.keys());
        assert!(!shown.contains(SECRET), "a secret reached {shown}");
        assert_eq!(
            instance.launch.get("ClientToken"),
            instance.tags.get("nessa_key"),
            "the client token is the key's name"
        );
        assert_eq!(instance.tags.get(NAME_TAG), instance.tags.get("nessa_key"));
    }
    let log = String::from_utf8_lossy(&log().lock().unwrap()).into_owned();
    assert!(log.contains("aws call"), "the adapter logs its calls");
    assert!(
        !log.contains(fake::SECRET_KEY),
        "the secret key reached the log"
    );
    assert!(!log.contains(SECRET), "a secret value reached the log");
}

async fn race(setup: &Setup, creates: usize) -> Vec<String> {
    let key = Fixture::new().key(A, 1);
    let spec = spec_for(&key);
    let tasks: Vec<_> = (0..creates)
        .map(|_| {
            let provider = setup.provider.clone();
            let (key, spec) = (key.clone(), spec.clone());
            tokio::spawn(async move { provider.create(&key, &spec).await })
        })
        .collect();
    let mut answers = Vec::new();
    for task in tasks {
        answers.push(task.await.unwrap().unwrap().instance.0);
    }
    answers
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_001_racing_creates_make_one_instance() {
    let setup = setup().await;
    setup.ec2.lock().lag = 3;
    let answers = race(&setup, 4).await;
    assert!(
        answers.windows(2).all(|pair| pair[0] == pair[1]),
        "{answers:?}"
    );
    let ec2 = setup.ec2.lock();
    assert_eq!(ec2.instances.len(), 1, "one instance for one key");
    assert_eq!(ec2.instances[0].id, answers[0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_001_a_retry_with_other_user_data_answers_the_first_instance() {
    let setup = setup_with(
        Secrets {
            fresh_each_time: true,
            ..Secrets::default()
        },
        |config| config.mismatch_retries = 20,
    )
    .await;
    setup.ec2.lock().lag = 3;
    let answers = race(&setup, 4).await;
    assert!(
        answers.windows(2).all(|pair| pair[0] == pair[1]),
        "{answers:?}"
    );
    assert!(setup.secrets.revealed.load(Ordering::SeqCst) > 1);
    let ec2 = setup.ec2.lock();
    assert_eq!(ec2.instances.len(), 1, "one instance for one key");
    assert!(
        ec2.requests
            .iter()
            .filter(|action| *action == "RunInstances")
            .count()
            > 1,
        "the other creates were refused for their parameters and read the key again"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn other_parameters_under_a_token_never_listed_are_unavailable() {
    let setup = setup_with(
        Secrets {
            fresh_each_time: true,
            ..Secrets::default()
        },
        |config| config.mismatch_retries = 2,
    )
    .await;
    let key = Fixture::new().key(A, 1);
    let spec = spec_for(&key);
    setup.ec2.lock().lag = 100;
    setup.provider.create(&key, &spec).await.unwrap();
    assert!(matches!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Unavailable(_))
    ));
    assert_eq!(setup.ec2.lock().instances.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_001_a_terminated_answer_is_retired() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    let spec = spec_for(&key);
    setup.provider.create(&key, &spec).await.unwrap();
    setup.provider.destroy(&key).await.unwrap();
    setup.ec2.lock().instances[0].hidden_for = 1;
    assert_eq!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Refused(SandboxRefusal::KeyRetired))
    );
    let ec2 = setup.ec2.lock();
    assert_eq!(
        ec2.instances.len(),
        1,
        "the token answered the first instance"
    );
    assert_eq!(
        ec2.requests.last().map(String::as_str),
        Some("RunInstances"),
        "the answer came from the instance EC2 named, not from a listing"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_001_a_terminated_token_is_retired() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    let spec = spec_for(&key);
    setup.provider.create(&key, &spec).await.unwrap();
    setup.provider.destroy(&key).await.unwrap();
    assert_eq!(
        setup.provider.state(&key).await.unwrap(),
        InstanceState::Gone
    );
    {
        let mut ec2 = setup.ec2.lock();
        assert_eq!(ec2.instances[0].state, "terminated");
        ec2.instances[0].hidden_for = 1;
    }
    assert_eq!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Refused(SandboxRefusal::KeyRetired))
    );
    let ec2 = setup.ec2.lock();
    assert_eq!(ec2.instances.len(), 1);
    assert_eq!(
        ec2.requests.last().map(String::as_str),
        Some("RunInstances")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_003_the_cells_other_instances_are_not_sandboxes() {
    let setup = setup().await;
    let fixture = Fixture::new();
    let key = fixture.key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    let deployment = fixture.deployment.as_str().to_owned();
    let gateway = setup
        .ec2
        .foreign_instance(&[("nessa_deployment", &deployment), ("Name", "gateway")]);
    let listed = setup
        .provider
        .list_deployment(&fixture.deployment)
        .await
        .unwrap();
    assert_eq!(
        listed.iter().map(|listed| &listed.key).collect::<Vec<_>>(),
        [&key]
    );
    assert_eq!(setup.provider.list(&key.sandbox).await.unwrap().len(), 1);
    setup.provider.destroy(&key).await.unwrap();
    let ec2 = setup.ec2.lock();
    let kept = ec2
        .instances
        .iter()
        .find(|instance| instance.id == gateway)
        .unwrap();
    assert_eq!(kept.state, "running");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_004_a_disk_smaller_than_the_images_root_is_refused() {
    let setup = setup().await;
    setup.ec2.lock().image_root_gib = 8;
    let key = Fixture::new().key(A, 1);
    let mut spec = spec_for(&key);
    spec.size.disk_gib = 7;
    assert_eq!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Refused(SandboxRefusal::SizeNotOffered))
    );
    assert!(setup.ec2.lock().instances.is_empty());
    spec.size.disk_gib = 8;
    setup.provider.create(&key, &spec).await.unwrap();
    let ec2 = setup.ec2.lock();
    assert_eq!(
        ec2.instances[0]
            .launch
            .get("BlockDeviceMapping.1.DeviceName")
            .map(String::as_str),
        Some(fake::ROOT_DEVICE)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_005_an_unknown_instance_is_not_taken_for_terminated() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    setup.ec2.lock().unknown_to_changes = true;
    assert_eq!(setup.provider.destroy(&key).await, Ok(Destroyed::Uncertain));
    assert!(matches!(
        setup.provider.stop(&key).await,
        Err(SandboxError::Unavailable(_))
    ));
    setup.ec2.lock().unknown_to_changes = false;
    assert_eq!(setup.provider.destroy(&key).await, Ok(Destroyed::Confirmed));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_001_a_create_after_the_destroy_undoes_itself() {
    let setup = setup().await;
    setup.ec2.lock().forgets_tokens = true;
    let key = Fixture::new().key(A, 1);
    let spec = spec_for(&key);
    setup.provider.create(&key, &spec).await.unwrap();
    setup.provider.destroy(&key).await.unwrap();
    setup.ec2.lock().instances[0].hidden_for = 1;
    assert_eq!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Refused(SandboxRefusal::KeyRetired))
    );
    let ec2 = setup.ec2.lock();
    assert_eq!(ec2.instances.len(), 2, "the late create did reach EC2");
    assert!(
        ec2.instances
            .iter()
            .all(|instance| matches!(instance.state.as_str(), "shutting-down" | "terminated")),
        "and terminated what it made"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_005_a_failed_check_after_the_create_is_uncertain() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    setup.ec2.lock().fail_lists_after_run = true;
    let answer = setup.provider.create(&key, &spec_for(&key)).await;
    assert!(
        matches!(answer, Err(SandboxError::Uncertain(_))),
        "an instance was made, so the answer is Uncertain, not {answer:?}"
    );
    assert_eq!(setup.ec2.lock().instances.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_004_an_image_with_no_ami_is_not_admitted() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    let mut spec = spec_for(&key);
    spec.image.digest[0] ^= 1;
    assert_eq!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Refused(SandboxRefusal::ImageNotAdmitted))
    );
    assert!(setup.ec2.lock().instances.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_004_a_size_outside_the_table_is_refused() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    let mut spec = spec_for(&key);
    spec.size.disk_gib = 500;
    assert_eq!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Refused(SandboxRefusal::SizeNotOffered))
    );
    assert!(setup.ec2.lock().requests.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pending_instance_cannot_be_stopped_yet_and_says_so() {
    let setup = setup().await;
    setup.ec2.lock().settles_slowly = true;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    assert!(matches!(
        setup.provider.stop(&key).await,
        Err(SandboxError::Unavailable(_))
    ));
    setup.ec2.lock().settles_slowly = false;
    running(&setup.provider, &key).await;
    setup.provider.stop(&key).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_006_a_wrong_key_is_refused() {
    log();
    let ec2 = FakeEc2::serve().await.unwrap();
    ec2.admit_image(&image_tag(&image()));
    let snapshots = tempfile::tempdir().unwrap();
    let provider = Ec2SandboxProvider::new(
        config(&ec2),
        keys("another-secret-key"),
        Arc::new(Secrets::default()),
        Arc::new(FileSnapshotBlobs::new(snapshots.path()).unwrap()),
        Arc::new(ec2.clone()),
    )
    .unwrap();
    let key = Fixture::new().key(A, 1);
    let answer = provider.create(&key, &spec_for(&key)).await;
    assert!(
        matches!(&answer, Err(SandboxError::Unavailable(detail)) if detail.contains("AuthFailure")),
        "{answer:?}"
    );
    let ec2 = ec2.lock();
    assert!(ec2.refused_signatures > 0);
    assert!(ec2.instances.is_empty());
}

fn delivered(launch: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let derived = ["nessa_key", "nessa_generation", "nessa_spec", NAME_TAG];
    let dropped: Vec<String> = launch
        .iter()
        .filter(|(name, value)| name.ends_with(".Key") && derived.contains(&value.as_str()))
        .map(|(name, _)| name.trim_end_matches(".Key").to_owned())
        .collect();
    launch
        .iter()
        .filter(|(name, _)| {
            name.as_str() != "ClientToken"
                && !dropped.iter().any(|tag| {
                    name.as_str() == format!("{tag}.Key") || name.as_str() == format!("{tag}.Value")
                })
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_004_every_spec_field_reaches_the_instance_or_is_refused() {
    let setup = setup().await;
    let fixture = Fixture::new();
    let base_key = fixture.key(A, 1);
    let base = spec_for(&base_key);
    let SandboxSpec {
        image: _,
        size:
            SandboxSize {
                vcpu_milli: _,
                memory_mib: _,
                disk_gib: _,
            },
        egress: _,
        environment: _,
        labels:
            SandboxLabels {
                deployment: _,
                cell: _,
                conversation: _,
                store: _,
                generation: _,
            },
    } = &base;
    let mut other_image = image();
    other_image.digest[0] ^= 1;
    setup.ec2.admit_image(&image_tag(&other_image));
    let mut other_repository = image();
    other_repository.repository.push_str("-other");
    setup.ec2.admit_image(&image_tag(&other_repository));
    type Change = fn(&mut SandboxSpec);
    let delivered_changes: Vec<(&str, Change)> = vec![
        ("image digest", |spec| spec.image.digest[0] ^= 1),
        ("image repository", |spec| {
            spec.image.repository.push_str("-other")
        }),
        ("cpus", |spec| spec.size.vcpu_milli = 2000),
        ("memory", |spec| spec.size.memory_mib = 4096),
        ("disk", |spec| spec.size.disk_gib = 16),
        ("another allowed host", |spec| {
            spec.egress.push(EgressRule::Allow {
                host: HostName::new("blobs.acme.example").unwrap(),
                port: 443,
            })
        }),
        ("an allowed port", |spec| {
            spec.egress = vec![EgressRule::Allow {
                host: HostName::new("egress.acme.example").unwrap(),
                port: 8443,
            }]
        }),
        ("a literal", |spec| {
            spec.environment.insert(
                EnvName::new("NESSA_PUBLIC_ORIGIN").unwrap(),
                EnvValue::Literal("https://acme.example".to_owned()),
            );
        }),
        ("deployment label", |spec| {
            spec.labels.deployment = Fixture::new().other_deployment
        }),
        ("cell label", |spec| {
            spec.labels.cell = nessa_deployment_core::CellId::new("cell-other").unwrap()
        }),
    ];
    let refused_changes: Vec<(&str, Change, SandboxError)> = vec![
        (
            "a cpu count no instance type has",
            |spec| spec.size.vcpu_milli = 1500,
            SandboxError::Refused(SandboxRefusal::SizeNotOffered),
        ),
        (
            "memory no instance type has",
            |spec| spec.size.memory_mib = 2049,
            SandboxError::Refused(SandboxRefusal::SizeNotOffered),
        ),
        (
            "a disk beyond the ceiling",
            |spec| spec.size.disk_gib = 51,
            SandboxError::Refused(SandboxRefusal::SizeNotOffered),
        ),
        (
            "a secret nobody holds",
            |spec| {
                spec.environment.insert(
                    EnvName::new("NESSA_BOOTSTRAP_TOKEN").unwrap(),
                    EnvValue::Secret(SecretRef {
                        scope: "deployment".to_owned(),
                        name: "other-token".to_owned(),
                    }),
                );
            },
            SandboxError::InvalidSpec("no secret other-token".to_owned()),
        ),
        (
            "a variable the provider sets",
            |spec| {
                spec.environment.insert(
                    EnvName::new(runner_cli::EGRESS).unwrap(),
                    EnvValue::Literal("[]".to_owned()),
                );
            },
            SandboxError::InvalidSpec(format!("{} is set by the provider", runner_cli::EGRESS)),
        ),
        (
            "an environment beyond the user data",
            |spec| {
                spec.environment.insert(
                    EnvName::new("NESSA_LARGE").unwrap(),
                    EnvValue::Literal("x".repeat(boot::MAX_USER_DATA_BYTES)),
                );
            },
            SandboxError::InvalidSpec(String::new()),
        ),
    ];
    setup.provider.create(&base_key, &base).await.unwrap();
    let launch_of = |key: &InstanceKey| {
        let ec2 = setup.ec2.lock();
        let instance = ec2
            .instances
            .iter()
            .find(|instance| instance.tags.get("nessa_key") == Some(&key.name()))
            .expect("an instance for the key");
        (delivered(&instance.launch), instance.environment.clone())
    };
    let (base_launch, base_environment) = launch_of(&base_key);
    assert_eq!(
        base_environment.get(runner_cli::EGRESS),
        Some(&runner_cli::egress_value(&base.egress))
    );
    assert_eq!(
        base_environment.get("NESSA_BOOTSTRAP_TOKEN").unwrap(),
        SECRET
    );
    assert_eq!(base_launch.get("InstanceType").unwrap(), "c7g.medium");
    assert_eq!(
        base_launch
            .get("BlockDeviceMapping.1.Ebs.VolumeSize")
            .unwrap(),
        "8"
    );
    assert_eq!(
        base_launch.get("LaunchTemplate.LaunchTemplateId").unwrap(),
        fake::LAUNCH_TEMPLATE
    );
    let mut key = base_key.clone();
    for (what, change) in delivered_changes {
        key = key.next_generation().unwrap();
        let mut spec = spec_for(&key);
        change(&mut spec);
        setup.provider.create(&key, &spec).await.unwrap();
        assert_ne!(
            launch_of(&key).0,
            base_launch,
            "{what} changed the spec but not the instance"
        );
    }
    for (what, change, refusal) in refused_changes {
        key = key.next_generation().unwrap();
        let mut spec = spec_for(&key);
        change(&mut spec);
        let answer = setup.provider.create(&key, &spec).await;
        match (&answer, &refusal) {
            (Err(SandboxError::InvalidSpec(_)), SandboxError::InvalidSpec(detail))
                if detail.is_empty() => {}
            _ => assert_eq!(answer, Err(refusal), "{what}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subnet_is_chosen_by_the_key_so_a_retry_sends_the_same_one() {
    let subnets = ["subnet-a", "subnet-b", "subnet-c"];
    let setup = setup_with(Secrets::default(), |config| {
        config.subnets = subnets.iter().map(|subnet| (*subnet).to_owned()).collect()
    })
    .await;
    let fixture = Fixture::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut key = fixture.key(A, 1);
    for _ in 0..12 {
        let spec = spec_for(&key);
        let first = setup.provider.create(&key, &spec).await.unwrap();
        setup.ec2.lock().instances.last_mut().unwrap().hidden_for = 1;
        let again = setup.provider.create(&key, &spec).await.unwrap();
        assert_eq!(first.instance, again.instance, "the retry met no mismatch");
        let subnet = setup
            .ec2
            .lock()
            .instances
            .last()
            .unwrap()
            .launch
            .get("SubnetId")
            .cloned()
            .unwrap();
        assert!(subnets.contains(&subnet.as_str()));
        seen.insert(subnet);
        key = key.next_generation().unwrap();
    }
    assert!(seen.len() > 1, "twelve keys landed in one subnet: {seen:?}");
    assert_eq!(setup.ec2.lock().instances.len(), 12);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_008_a_snapshot_goes_into_the_supplied_upload() {
    let setup = setup().await;
    let blobs = FileSnapshotBlobs::new(setup.snapshots.path()).unwrap();
    let key = Fixture::new().key(A, 1);
    setup.ec2.lock().settles_slowly = true;
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    assert!(
        matches!(
            setup
                .provider
                .snapshot(&key, SnapshotRequest::default())
                .await,
            Err(SandboxError::Unavailable(_))
        ),
        "an instance that is not running yet has no runner to archive"
    );
    setup.ec2.lock().settles_slowly = false;
    running(&setup.provider, &key).await;
    setup.ec2.write_workspace(&key, "a.txt", b"work").unwrap();
    let upload = blobs.upload("chosen", MAX_SNAPSHOT_BYTES).await.unwrap();
    let snapshot = setup
        .provider
        .snapshot(
            &key,
            SnapshotRequest {
                upload: Some(upload),
            },
        )
        .await
        .unwrap();
    assert_eq!(snapshot.id, "chosen");
    let next = key.next_generation().unwrap();
    setup
        .provider
        .restore(&next, &spec_for(&next), &snapshot)
        .await
        .unwrap();
    running(&setup.provider, &next).await;
    assert_eq!(
        setup.ec2.workspace_digest(&next),
        setup.ec2.workspace_digest(&key)
    );
    setup.provider.delete_snapshot(&snapshot).await.unwrap();
    assert!(!blobs.path("chosen").unwrap().exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_009_a_lost_runners_disk_cannot_be_snapshotted() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    running(&setup.provider, &key).await;
    assert!(
        setup
            .provider
            .capabilities()
            .snapshots
            .needs_a_connected_runner(),
        "the controller reads this to give a lost runner's generation up"
    );
    setup.ec2.lock().lost_runners.insert(key.name());
    assert!(matches!(
        setup
            .provider
            .snapshot(&key, SnapshotRequest::default())
            .await,
        Err(SandboxError::Unavailable(_))
    ));
    setup.provider.stop(&key).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_ami_is_found_by_its_image_tag() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    let ec2 = setup.ec2.lock();
    assert_eq!(IMAGE_TAG, "nessa_image");
    assert_eq!(
        ec2.instances[0].launch.get("ImageId"),
        ec2.images
            .iter()
            .find(|image| image.name == format!("nessa/sandbox@sha256:{}", "ab".repeat(32)))
            .map(|image| &image.id)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_awsimg_002_each_deployment_starts_its_own_image_of_one_release() {
    let setup = setup().await;
    setup.ec2.lock().images.clear();
    let fixture = Fixture::new();
    let name = image_tag(&image());
    let ours = setup.ec2.admit_image_of(fixture.deployment.as_str(), &name);
    let key = fixture.key(A, 1);
    let theirs = fixture.key(A, 2);
    let mut their_spec = spec_for(&theirs);
    their_spec.labels.deployment = fixture.other_deployment.clone();
    assert_eq!(
        setup.provider.create(&theirs, &their_spec).await,
        Err(SandboxError::Refused(SandboxRefusal::ImageNotAdmitted))
    );
    let newer = setup
        .ec2
        .admit_image_of(fixture.other_deployment.as_str(), &name);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    setup.provider.create(&theirs, &their_spec).await.unwrap();
    let ec2 = setup.ec2.lock();
    let started: Vec<_> = ec2
        .instances
        .iter()
        .map(|instance| instance.launch.get("ImageId"))
        .collect();
    assert_eq!(started, vec![Some(&ours), Some(&newer)]);
}

#[derive(Clone, Default)]
struct Metadata {
    sessions: Arc<AtomicU64>,
    expiration: Arc<Mutex<String>>,
}

async fn metadata_service(metadata: Metadata) -> String {
    let session = metadata.clone();
    let role = metadata.clone();
    let has_session = |headers: &HeaderMap| {
        headers
            .get("x-aws-ec2-metadata-token")
            .is_some_and(|value| value == "imds-session")
    };
    let routes = Router::new()
        .route(
            "/latest/api/token",
            put(move |headers: HeaderMap| async move {
                if headers
                    .get("x-aws-ec2-metadata-token-ttl-seconds")
                    .is_none()
                {
                    return (StatusCode::BAD_REQUEST, String::new());
                }
                session.sessions.fetch_add(1, Ordering::SeqCst);
                (StatusCode::OK, "imds-session".to_owned())
            }),
        )
        .route(
            "/latest/meta-data/iam/security-credentials/",
            get(move |headers: HeaderMap| async move {
                if has_session(&headers) {
                    (StatusCode::OK, "nessa-gateway\n".to_owned())
                } else {
                    (StatusCode::UNAUTHORIZED, String::new())
                }
            }),
        )
        .route(
            "/latest/meta-data/iam/security-credentials/nessa-gateway",
            get(move |headers: HeaderMap| async move {
                if !has_session(&headers) {
                    return (StatusCode::UNAUTHORIZED, String::new());
                }
                let expiration = role.expiration.lock().unwrap().clone();
                (
                    StatusCode::OK,
                    serde_json::json!({
                        "Code": "Success",
                        "AccessKeyId": fake::ACCESS_KEY,
                        "SecretAccessKey": fake::SECRET_KEY,
                        "Token": "role-session-token",
                        "Expiration": expiration,
                    })
                    .to_string(),
                )
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    format!("http://{address}")
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_006_the_instance_role_signs_and_renews() {
    log();
    let metadata = Metadata::default();
    *metadata.expiration.lock().unwrap() = "2999-01-01T00:00:00Z".to_owned();
    let base = metadata_service(metadata.clone()).await;
    let role = Arc::new(InstanceRoleKeys::new(&base, CALL_TIMEOUT).unwrap());
    let ec2 = FakeEc2::serve().await.unwrap();
    ec2.admit_image(&image_tag(&image()));
    let snapshots = tempfile::tempdir().unwrap();
    let provider = Ec2SandboxProvider::new(
        config(&ec2),
        role.clone(),
        Arc::new(Secrets::default()),
        Arc::new(FileSnapshotBlobs::new(snapshots.path()).unwrap()),
        Arc::new(ec2.clone()),
    )
    .unwrap();
    let key = Fixture::new().key(A, 1);
    provider.create(&key, &spec_for(&key)).await.unwrap();
    assert_eq!(ec2.lock().refused_signatures, 0);
    assert_eq!(
        metadata.sessions.load(Ordering::SeqCst),
        1,
        "one fetch served every call of the create"
    );
    let shown = format!("{:?}", role.keys().await.unwrap());
    assert!(!shown.contains(fake::SECRET_KEY) && !shown.contains("role-session-token"));

    *metadata.expiration.lock().unwrap() = "2000-01-01T00:00:00Z".to_owned();
    let expiring = InstanceRoleKeys::new(&base, CALL_TIMEOUT).unwrap();
    expiring.keys().await.unwrap();
    expiring.keys().await.unwrap();
    assert_eq!(
        metadata.sessions.load(Ordering::SeqCst),
        3,
        "keys about to expire are fetched again"
    );

    let nowhere = InstanceRoleKeys::new("http://127.0.0.1:9", CALL_TIMEOUT).unwrap();
    assert!(nowhere.keys().await.is_err());
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn spec_esbx_007_the_boot_script_hands_the_environment_unchanged() {
    let curl = std::env::var_os("PATH").is_some_and(|path| {
        std::env::split_paths(&path).any(|folder| folder.join("curl").is_file())
    });
    if !curl {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI must have curl to run the boot script"
        );
        eprintln!("curl is missing; the boot script test did not run");
        return;
    }
    let environment = BTreeMap::from([
        (
            "NESSA_RUNNER_URL".to_owned(),
            "wss://acme.example/runner".to_owned(),
        ),
        ("NESSA_BOOTSTRAP_TOKEN".to_owned(), SECRET.to_owned()),
        (
            "NESSA_ODD".to_owned(),
            "it's \"odd\" $(id) `id` \\ a\nb; rm -rf / #".to_owned(),
        ),
        ("NESSA_EMPTY".to_owned(), String::new()),
    ]);
    let fixture = Fixture::new();
    let key = fixture.key(A, 1);
    let mut spec = spec_for(&key);
    for (name, value) in &environment {
        spec.environment.insert(
            EnvName::new(name.clone()).unwrap(),
            EnvValue::Literal(value.clone()),
        );
    }
    let setup = setup().await;
    setup.provider.create(&key, &spec).await.unwrap();
    let user_data = {
        use base64::Engine;
        let ec2 = setup.ec2.lock();
        base64::engine::general_purpose::STANDARD
            .decode(ec2.instances[0].launch.get("UserData").unwrap())
            .unwrap()
    };
    let served = user_data.clone();
    let routes = Router::new()
        .route("/latest/api/token", put(|| async { "boot-session" }))
        .route(
            "/latest/user-data",
            get(move |headers: HeaderMap| async move {
                if headers
                    .get("x-aws-ec2-metadata-token")
                    .is_some_and(|value| value == "boot-session")
                {
                    (StatusCode::OK, served.clone())
                } else {
                    (StatusCode::UNAUTHORIZED, Vec::new())
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../deploy/aws/sandbox/nessa-sandbox-boot");
    let output = tokio::process::Command::new("sh")
        .arg(&script)
        .arg("-0")
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("NESSA_IMDS", format!("http://{address}"))
        .env("NESSA_RUNNER", "env")
        .env("no_proxy", "127.0.0.1")
        .output()
        .await
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut booted: BTreeMap<String, String> = output
        .stdout
        .split(|byte| *byte == 0)
        .filter_map(|pair| {
            let pair = std::str::from_utf8(pair).ok()?;
            let (name, value) = pair.split_once('=')?;
            Some((name.to_owned(), value.to_owned()))
        })
        .collect();
    for (name, value) in &environment {
        assert_eq!(booted.get(name), Some(value), "{name}");
    }
    assert_eq!(
        booted.get(runner_cli::EGRESS),
        Some(&runner_cli::egress_value(&spec.egress))
    );
    for kept in [
        "PATH",
        "no_proxy",
        "NESSA_RUNNER",
        "NESSA_IMDS",
        "PWD",
        "SHLVL",
        "_",
        "OLDPWD",
    ] {
        booted.remove(kept);
    }
    assert_eq!(
        booted,
        boot::environment(std::str::from_utf8(&user_data).unwrap()).unwrap(),
        "the runner's environment is the user data and nothing else"
    );
}
