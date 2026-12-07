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
use nessa_sandbox::{
    application::{
        contract_tests::{provider_contract, EgressReport, Fixture, ProviderHarness},
        Destroyed, EgressEnforcement, InstanceState, SandboxError, SandboxProvider, SandboxRefusal,
        SecretSource, SecretValue, SnapshotBlobs, SnapshotMode, SnapshotRequest,
    },
    domain::lifecycle,
    infrastructure::{
        boat::{
            fake::{self, FakeBoat},
            image_snapshot, write_error, BoatConfig, BoatKeys, BoatSandboxProvider, BOOT_FILE,
            KEY_REUSED, RETIRED,
        },
        boot_environment, FileSnapshotBlobs,
    },
    EgressRule, EnvName, EnvValue, HostName, ImageRef, InstanceKey, SandboxSpec, SecretRef,
};
use serde_json::Value;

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

fn logged() -> String {
    String::from_utf8_lossy(&log().lock().unwrap()).into_owned()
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

struct Keys {
    key: Mutex<Option<String>>,
    asked: AtomicU64,
}

impl Keys {
    fn holding(key: Option<&str>) -> Arc<Self> {
        Arc::new(Self {
            key: Mutex::new(key.map(str::to_owned)),
            asked: AtomicU64::new(0),
        })
    }

    fn set(&self, key: &str) {
        *self.key.lock().unwrap() = Some(key.to_owned());
    }
}

#[async_trait]
impl BoatKeys for Keys {
    async fn key(&self) -> Result<Option<SecretValue>, SandboxError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Ok(self.key.lock().unwrap().clone().map(SecretValue::new))
    }
}

struct Setup {
    provider: Arc<BoatSandboxProvider>,
    boat: FakeBoat,
    secrets: Arc<Secrets>,
    keys: Arc<Keys>,
    snapshots: tempfile::TempDir,
}

fn config(boat: &FakeBoat) -> BoatConfig {
    BoatConfig {
        base_url: boat.base_url(),
        snapshot_max_bytes: MAX_SNAPSHOT_BYTES,
        call_timeout: CALL_TIMEOUT,
        mismatch_retries: 5,
        mismatch_backoff: Duration::from_millis(20),
        deletion_wait: Duration::from_secs(5),
        deletion_poll: Duration::from_millis(10),
        egress: EgressEnforcement::None,
        ..BoatConfig::default()
    }
}

async fn setup_with(
    secrets: Secrets,
    key: Option<&str>,
    change: impl FnOnce(&mut BoatConfig),
) -> Setup {
    log();
    let boat = FakeBoat::serve().await.unwrap();
    boat.admit_image(&image_snapshot(&image()));
    let snapshots = tempfile::tempdir().unwrap();
    let secrets = Arc::new(secrets);
    let keys = Keys::holding(key);
    let mut config = config(&boat);
    change(&mut config);
    let provider = BoatSandboxProvider::new(
        config,
        keys.clone(),
        secrets.clone(),
        Arc::new(FileSnapshotBlobs::new(snapshots.path()).unwrap()),
        Arc::new(boat.clone()),
    );
    Setup {
        provider: Arc::new(provider),
        boat,
        secrets,
        keys,
        snapshots,
    }
}

async fn setup() -> Setup {
    setup_with(Secrets::default(), Some(fake::API_KEY), |_| {}).await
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
        self.0.boat.write_workspace(key, path, bytes).unwrap();
    }

    async fn workspace_digest(&self, key: &InstanceKey) -> [u8; 32] {
        self.0.boat.workspace_digest(key).unwrap()
    }

    async fn runner_environment(&self, key: &InstanceKey) -> BTreeMap<String, String> {
        self.0.boat.environment(key).unwrap()
    }

    async fn adapter_log(&self) -> String {
        logged()
    }

    fn lose_next_answer(&self) {
        self.0.boat.lock().lose_next_change = Some(CALL_TIMEOUT * 2);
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

async fn running(provider: &BoatSandboxProvider, key: &InstanceKey) {
    for _ in 0..20 {
        if provider.state(key).await.unwrap() == InstanceState::Running {
            return;
        }
    }
    panic!("{key} never ran");
}

fn boot_file(request: &Value) -> Option<BTreeMap<String, String>> {
    let files = request.get("files")?.as_array()?;
    let [file] = files.as_slice() else {
        return None;
    };
    if file.get("path")?.as_str()? != BOOT_FILE {
        return None;
    }
    boot_environment::environment(file.get("content")?.as_str()?)
}

fn without_files(request: &Value) -> String {
    let mut shown = request.clone();
    if let Some(object) = shown.as_object_mut() {
        object.remove("files");
    }
    shown.to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_002_the_provider_contract() {
    let setup = setup().await;
    provider_contract(setup.provider.as_ref(), &image(), &Harness(&setup)).await;
    let boat = setup.boat.lock();
    assert_eq!(boat.refused_keys, 0, "every call carried the key");
    assert!(!boat.keys.is_empty(), "every create carried a key");
    for (key, (_, answer)) in &boat.keys {
        assert_eq!(
            answer["sandbox"]["labels"]["nessa_key"].as_str(),
            Some(key.as_str()),
            "the idempotency key is the instance key's name"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_006_the_key_is_never_shown() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    running(&setup.provider, &key).await;
    setup.provider.destroy(&key).await.unwrap();
    let log = logged();
    assert!(log.contains("boat call"), "the adapter logs its calls");
    assert!(!log.contains(fake::API_KEY), "the API key reached the log");
    let boat = setup.boat.lock();
    for (_, answer) in boat.keys.values() {
        assert!(!answer.to_string().contains(fake::API_KEY));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_007_secrets_are_never_shown() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    running(&setup.provider, &key).await;
    assert!(!logged().contains(SECRET), "a secret value reached the log");
    let boat = setup.boat.lock();
    for sandbox in &boat.sandboxes {
        let shown = format!("{:?} {}", sandbox.labels, without_files(&sandbox.request));
        assert!(!shown.contains(SECRET), "a secret reached {shown}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_007_the_environment_is_one_boot_file() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    let boat = setup.boat.lock();
    let request = &boat.sandboxes[0].request;
    assert!(request.get("env").is_none(), "Boat's env is never used");
    assert!(request.get("setupScript").is_none());
    let environment = boot_file(request).expect("one boot file at the boot path");
    let (variable, value) = environment
        .iter()
        .find(|(_, value)| value.as_str() == SECRET)
        .expect("the secret reaches the runner");
    assert!(EnvName::new(variable.clone()).is_ok(), "{variable}");
    assert_eq!(value, SECRET);
    assert_eq!(environment, boat.sandboxes[0].environment);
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
async fn spec_bsbx_001_racing_creates_make_one_sandbox() {
    let setup = setup().await;
    setup.boat.lock().lag = 3;
    let answers = race(&setup, 4).await;
    assert!(
        answers.windows(2).all(|pair| pair[0] == pair[1]),
        "{answers:?}"
    );
    let boat = setup.boat.lock();
    assert_eq!(boat.sandboxes.len(), 1, "one sandbox for one key");
    assert_eq!(boat.sandboxes[0].id, answers[0]);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_001_a_retry_with_another_body_answers_the_first_sandbox() {
    let setup = setup_with(
        Secrets {
            fresh_each_time: true,
            ..Secrets::default()
        },
        Some(fake::API_KEY),
        |config| config.mismatch_retries = 20,
    )
    .await;
    setup.boat.lock().lag = 3;
    let answers = race(&setup, 4).await;
    assert!(
        answers.windows(2).all(|pair| pair[0] == pair[1]),
        "{answers:?}"
    );
    assert!(setup.secrets.revealed.load(Ordering::SeqCst) > 1);
    let boat = setup.boat.lock();
    assert_eq!(boat.sandboxes.len(), 1, "one sandbox for one key");
    assert!(
        boat.requests
            .iter()
            .filter(|request| *request == "create")
            .count()
            > 1,
        "the other creates were refused for their body and read the key again"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn another_body_under_a_key_never_listed_is_unavailable() {
    let setup = setup_with(
        Secrets {
            fresh_each_time: true,
            ..Secrets::default()
        },
        Some(fake::API_KEY),
        |config| config.mismatch_retries = 2,
    )
    .await;
    let key = Fixture::new().key(A, 1);
    let spec = spec_for(&key);
    setup.boat.lock().lag = 100;
    setup.provider.create(&key, &spec).await.unwrap();
    assert!(matches!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Unavailable(_))
    ));
    assert_eq!(setup.boat.lock().sandboxes.len(), 1);
}

async fn destroy_slowly(setup: &Setup, key: &InstanceKey) {
    setup.boat.lock().deletion_polls = 1000;
    assert_eq!(
        setup.provider.destroy(key).await.unwrap(),
        Destroyed::Uncertain,
        "a deletion still pending is uncertain"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_001_a_sandbox_being_deleted_reads_gone() {
    let setup = setup_with(Secrets::default(), Some(fake::API_KEY), |config| {
        config.deletion_wait = Duration::from_millis(50)
    })
    .await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    destroy_slowly(&setup, &key).await;
    assert_eq!(
        setup.provider.state(&key).await.unwrap(),
        InstanceState::Gone
    );
    let listed = setup.provider.list(&key.sandbox).await.unwrap();
    assert_eq!(listed.len(), 1, "a sandbox Boat still holds stays listed");
    assert_ne!(listed[0].state, InstanceState::Gone);
    assert_eq!(
        setup.provider.create(&key, &spec_for(&key)).await,
        Err(SandboxError::Refused(SandboxRefusal::KeyRetired))
    );
    let boat = setup.boat.lock();
    let order: Vec<&str> = boat
        .requests
        .iter()
        .map(String::as_str)
        .filter(|request| matches!(*request, "update" | "delete_sandbox"))
        .collect();
    assert_eq!(
        order.first().copied(),
        Some("update"),
        "the retired label goes on before the delete: {order:?}"
    );
    assert_eq!(boat.sandboxes.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_010_a_refused_delete_is_swept_again() {
    let setup = setup().await;
    let fixture = Fixture::new();
    let key = fixture.key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    setup.boat.lock().refused_deletes = 1;
    assert!(
        setup.provider.destroy(&key).await.is_err(),
        "a refused delete is not a destroy"
    );
    {
        let boat = setup.boat.lock();
        assert_eq!(boat.sandboxes.len(), 1, "Boat still holds the sandbox");
        assert!(boat.sandboxes[0].labels.contains_key(RETIRED));
    }
    assert_eq!(
        setup.provider.state(&key).await.unwrap(),
        InstanceState::Gone,
        "the key is retired"
    );
    let listed = setup
        .provider
        .list_deployment(&fixture.deployment)
        .await
        .unwrap();
    let orphans = lifecycle::orphans(None, &listed);
    assert_eq!(
        orphans.iter().map(|orphan| &orphan.key).collect::<Vec<_>>(),
        vec![&key],
        "the sweep sees the sandbox Boat still holds"
    );
    assert_eq!(
        setup.provider.destroy(&orphans[0].key).await.unwrap(),
        Destroyed::Confirmed
    );
    assert!(
        setup.boat.lock().sandboxes.is_empty(),
        "the sweep deleted it"
    );
    assert!(setup
        .provider
        .list_deployment(&fixture.deployment)
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_001_a_replayed_retired_sandbox_is_retired() {
    let setup = setup_with(Secrets::default(), Some(fake::API_KEY), |config| {
        config.deletion_wait = Duration::from_millis(50)
    })
    .await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    destroy_slowly(&setup, &key).await;
    setup.boat.lock().failing_lists = false;
    for sandbox in &mut setup.boat.lock().sandboxes {
        sandbox.hidden_for = 100;
    }
    assert_eq!(
        setup.provider.create(&key, &spec_for(&key)).await,
        Err(SandboxError::Refused(SandboxRefusal::KeyRetired)),
        "a replayed answer is read before it is believed"
    );
    assert_eq!(setup.boat.lock().sandboxes.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_001_a_replayed_deleted_sandbox_is_retired() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    assert_eq!(
        setup.provider.destroy(&key).await.unwrap(),
        Destroyed::Confirmed
    );
    assert!(setup.boat.lock().sandboxes.is_empty(), "Boat deleted it");
    assert_eq!(
        setup.provider.state(&key).await.unwrap(),
        InstanceState::Absent,
        "a deleted sandbox vanishes from the listing"
    );
    assert_eq!(
        setup.provider.create(&key, &spec_for(&key)).await,
        Err(SandboxError::Refused(SandboxRefusal::KeyRetired)),
        "Boat replays the key's first answer, which names a deleted sandbox"
    );
    assert!(setup.boat.lock().sandboxes.is_empty(), "nothing was made");
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_003_the_accounts_other_sandboxes_are_not_team_sandboxes() {
    let setup = setup().await;
    let fixture = Fixture::new();
    let key = fixture.key(A, 1);
    let deployment = fixture.deployment.as_str();
    let sandbox = key.sandbox.to_string();
    let theirs = [
        setup.boat.foreign_sandbox(&[]),
        setup
            .boat
            .foreign_sandbox(&[("nessa_deployment", deployment)]),
        setup.boat.foreign_sandbox(&[("nessa_sandbox", &sandbox)]),
    ];
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    let listed = setup
        .provider
        .list_deployment(&fixture.deployment)
        .await
        .unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].key, key);
    assert_eq!(setup.provider.list(&key.sandbox).await.unwrap().len(), 1);
    setup.provider.stop(&key).await.unwrap();
    setup.provider.destroy(&key).await.unwrap();
    let boat = setup.boat.lock();
    for id in theirs {
        let sandbox = boat.sandboxes.iter().find(|sandbox| sandbox.id == id);
        assert_eq!(
            sandbox.map(|sandbox| sandbox.state.as_str()),
            Some("running"),
            "{id} was touched"
        );
        assert!(!sandbox.unwrap().labels.contains_key(RETIRED));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_004_an_image_with_no_snapshot_is_not_admitted() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    let mut spec = spec_for(&key);
    spec.image.digest[0] ^= 1;
    assert_eq!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Refused(SandboxRefusal::ImageNotAdmitted))
    );
    assert!(setup.boat.lock().sandboxes.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_004_a_size_outside_the_table_is_refused() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    type Change = fn(&mut SandboxSpec);
    let changes: [(&str, Change); 4] = [
        ("cpus", |spec| spec.size.vcpu_milli = 3000),
        ("memory", |spec| spec.size.memory_mib = 3072),
        ("no disk", |spec| spec.size.disk_gib = 0),
        ("disk", |spec| spec.size.disk_gib = 33),
    ];
    for (name, change) in changes {
        let mut spec = spec_for(&key);
        change(&mut spec);
        assert_eq!(
            setup.provider.create(&key, &spec).await,
            Err(SandboxError::Refused(SandboxRefusal::SizeNotOffered)),
            "{name}"
        );
    }
    assert_eq!(setup.secrets.revealed.load(Ordering::SeqCst), 0);
    assert!(setup.boat.lock().requests.is_empty(), "nothing was asked");
}

fn delivered(request: &Value) -> (Value, Value, BTreeMap<String, String>) {
    (
        request["type"].clone(),
        request["from"].clone(),
        boot_file(request).unwrap(),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_004_every_spec_field_reaches_the_sandbox_or_is_refused() {
    let setup = setup().await;
    let fixture = Fixture::new();
    let mut other_image = image();
    other_image.digest[0] ^= 1;
    setup.boat.admit_image(&image_snapshot(&other_image));
    type Change = fn(&mut SandboxSpec);
    let changes: Vec<(&str, Change)> = vec![
        ("image digest", |spec| spec.image.digest[0] ^= 1),
        ("size", |spec| {
            spec.size.vcpu_milli = 2000;
            spec.size.memory_mib = 4096;
        }),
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
                EnvName::new("NESSA_EXTRA").unwrap(),
                EnvValue::Literal("one".to_owned()),
            );
        }),
    ];
    let base_key = fixture.key(A, 1);
    setup
        .provider
        .create(&base_key, &spec_for(&base_key))
        .await
        .unwrap();
    let base = delivered(&setup.boat.lock().sandboxes[0].request);
    for (index, (name, change)) in changes.into_iter().enumerate() {
        let key = fixture.key(A, u64::try_from(index).unwrap() + 2);
        let mut spec = spec_for(&key);
        change(&mut spec);
        setup.provider.create(&key, &spec).await.unwrap();
        let boat = setup.boat.lock();
        let request = &boat.sandboxes.last().unwrap().request;
        assert_ne!(delivered(request), base, "{name} did not reach the sandbox");
    }
    let key = fixture.key(A, 20);
    let mut spec = spec_for(&key);
    spec.size.disk_gib = 16;
    setup.provider.create(&key, &spec).await.unwrap();
    {
        let boat = setup.boat.lock();
        let spec_label = |request: &Value| request["labels"]["nessa_spec"].clone();
        assert_ne!(
            spec_label(&boat.sandboxes.last().unwrap().request),
            spec_label(&boat.sandboxes[0].request),
            "the disk Boat sizes itself is held by the spec label"
        );
    }
    let key = fixture.key(A, 21);
    let mut spec = spec_for(&key);
    spec.labels.generation = key.generation.next().unwrap();
    assert!(matches!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::InvalidSpec(_))
    ));
    let mut spec = spec_for(&key);
    spec.environment.insert(
        EnvName::new("NESSA_RUNNER_EGRESS").unwrap(),
        EnvValue::Literal("everything".to_owned()),
    );
    assert!(matches!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::InvalidSpec(_))
    ));
}

fn api(status: u16, code: &str) -> boat_client::Error {
    boat_client::Error::Api {
        retry_after: None,
        status,
        code: code.to_owned(),
        message: String::new(),
        request_id: String::new(),
        details: None,
    }
}

#[test]
fn spec_bsbx_005_every_failed_change_reads_as_what_a_retry_may_assume() {
    let unavailable = |error| matches!(write_error(error), SandboxError::Unavailable(_));
    let uncertain = |error| matches!(write_error(error), SandboxError::Uncertain(_));
    for (status, code) in [
        (429, "rate_limited"),
        (429, "IP_RATE_LIMIT_EXCEEDED"),
        (503, "out_of_capacity"),
        (503, "no_ready_machine"),
        (409, "idempotency_in_progress"),
        (401, "unauthorized"),
        (403, "forbidden"),
        (409, "invalid_state"),
    ] {
        assert!(unavailable(api(status, code)), "{status} {code}");
    }
    for (status, code) in [(500, "internal"), (502, "bad_gateway"), (500, "")] {
        assert!(uncertain(api(status, code)), "{status} {code}");
    }
    assert!(uncertain(boat_client::Error::HttpStatus {
        status: 502,
        body: String::new(),
        retry_after: None,
    }));
    assert!(unavailable(boat_client::Error::HttpStatus {
        status: 403,
        body: String::new(),
        retry_after: None,
    }));
    assert!(uncertain(boat_client::Error::ResponseTooLarge { limit: 1 }));
    for (status, code) in [
        (429, "limit_reached"),
        (429, "member_limit_reached"),
        (429, "trial_compute_limit_reached"),
        (402, "billing_required"),
        (402, "team_member_cap_reached"),
    ] {
        assert_eq!(
            write_error(api(status, code)),
            SandboxError::Refused(SandboxRefusal::Quota),
            "{code}"
        );
    }
    assert_eq!(
        write_error(api(404, "snapshot_not_found")),
        SandboxError::Refused(SandboxRefusal::ImageNotAdmitted)
    );
    assert_eq!(
        write_error(api(403, "trial_machine_class_not_allowed")),
        SandboxError::Refused(SandboxRefusal::SizeNotOffered)
    );
    assert_eq!(write_error(api(404, "not_found")), SandboxError::NotFound);
    for code in ["invalid_name", "invalid_labels", "invalid_json"] {
        assert!(
            matches!(write_error(api(400, code)), SandboxError::InvalidSpec(_)),
            "{code}"
        );
    }
    assert!(!matches!(
        write_error(api(409, KEY_REUSED)),
        SandboxError::Uncertain(_)
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_005_every_failed_change_reads_as_what_a_retry_may_assume_on_the_wire() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    setup.boat.lock().lose_next_change = Some(CALL_TIMEOUT * 2);
    assert!(matches!(
        setup.provider.create(&key, &spec_for(&key)).await,
        Err(SandboxError::Uncertain(_))
    ));
    let again = setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    assert_eq!(setup.boat.lock().sandboxes.len(), 1);
    assert_eq!(again.instance.0, setup.boat.lock().sandboxes[0].id);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_005_a_refused_key_is_unavailable() {
    let setup = setup_with(Secrets::default(), Some("boat_not_the_key"), |_| {}).await;
    let key = Fixture::new().key(A, 1);
    match setup.provider.create(&key, &spec_for(&key)).await {
        Err(SandboxError::Unavailable(detail)) => {
            assert!(detail.contains("401"), "{detail}");
            assert!(!detail.contains("boat_not_the_key"), "{detail}");
        }
        other => panic!("a refused key is unavailable, not {other:?}"),
    }
    let boat = setup.boat.lock();
    assert!(boat.refused_keys > 0);
    assert!(boat.sandboxes.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_006_no_key_makes_nothing() {
    let setup = setup_with(Secrets::default(), None, |_| {}).await;
    let key = Fixture::new().key(A, 1);
    assert!(matches!(
        setup.provider.create(&key, &spec_for(&key)).await,
        Err(SandboxError::Unavailable(_))
    ));
    assert!(matches!(
        setup.provider.state(&key).await,
        Err(SandboxError::Unavailable(_))
    ));
    assert!(matches!(
        setup.provider.destroy(&key).await,
        Err(SandboxError::Unavailable(_))
    ));
    assert!(setup.boat.lock().requests.is_empty(), "nothing was asked");
    assert_eq!(setup.secrets.revealed.load(Ordering::SeqCst), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_006_a_rotated_key_is_used_at_once() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    setup.boat.lock().accepted_key = Some("boat_rotated_key".to_owned());
    assert!(matches!(
        setup.provider.state(&key).await,
        Err(SandboxError::Unavailable(_))
    ));
    setup.keys.set("boat_rotated_key");
    assert_ne!(
        setup.provider.state(&key).await.unwrap(),
        InstanceState::Absent
    );
    assert!(setup.keys.asked.load(Ordering::SeqCst) >= 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_008_a_snapshot_goes_into_the_supplied_upload() {
    let setup = setup().await;
    assert!(matches!(
        setup.provider.capabilities().snapshots,
        SnapshotMode::RunnerUpload { .. }
    ));
    let blobs = FileSnapshotBlobs::new(setup.snapshots.path()).unwrap();
    let key = Fixture::new().key(A, 1);
    setup.boat.lock().settles_slowly = true;
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    assert!(
        matches!(
            setup
                .provider
                .snapshot(&key, SnapshotRequest::default())
                .await,
            Err(SandboxError::Unavailable(_))
        ),
        "a sandbox that is not running yet has no runner to archive"
    );
    setup.boat.lock().settles_slowly = false;
    running(&setup.provider, &key).await;
    setup.boat.write_workspace(&key, "a.txt", b"work").unwrap();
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
        setup.boat.workspace_digest(&next),
        setup.boat.workspace_digest(&key)
    );
    setup.provider.delete_snapshot(&snapshot).await.unwrap();
    assert!(!blobs.path("chosen").unwrap().exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_009_a_stop_keeps_the_disk_and_a_start_resumes_it() {
    let setup = setup().await;
    let key = Fixture::new().key(A, 1);
    let next = key.next_generation().unwrap();
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    setup
        .provider
        .create(&next, &spec_for(&next))
        .await
        .unwrap();
    running(&setup.provider, &key).await;
    running(&setup.provider, &next).await;
    setup.boat.write_workspace(&key, "a.txt", b"kept").unwrap();
    let before = setup.boat.workspace_digest(&key);
    setup.provider.stop(&key).await.unwrap();
    for _ in 0..3 {
        if setup.provider.state(&key).await.unwrap() == InstanceState::Stopped {
            break;
        }
    }
    assert_eq!(
        setup.provider.state(&key).await.unwrap(),
        InstanceState::Stopped
    );
    assert_eq!(
        setup.provider.state(&next).await.unwrap(),
        InstanceState::Running,
        "a stop never touches another generation"
    );
    setup.provider.start(&key).await.unwrap();
    running(&setup.provider, &key).await;
    assert_eq!(setup.boat.workspace_digest(&key), before);
    assert!(setup.boat.lock().requests.iter().any(|r| r == "resume"));
}

#[tokio::test(flavor = "multi_thread")]
async fn spec_bsbx_009_a_start_of_a_retired_key_is_not_found() {
    let setup = setup_with(Secrets::default(), Some(fake::API_KEY), |config| {
        config.deletion_wait = Duration::from_millis(50)
    })
    .await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    destroy_slowly(&setup, &key).await;
    assert_eq!(
        setup.provider.start(&key).await,
        Err(SandboxError::NotFound)
    );
    assert!(!setup.boat.lock().requests.iter().any(|r| r == "resume"));
}
