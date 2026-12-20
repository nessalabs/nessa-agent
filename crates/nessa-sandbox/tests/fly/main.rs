mod fake;

use std::{
    collections::BTreeMap,
    io::Write,
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::Duration,
};

use async_trait::async_trait;
use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    response::Response,
    Router,
};
use base64::Engine;
use nessa_sandbox::{
    application::{
        contract_tests::{provider_contract, EgressReport, Fixture, ProviderHarness},
        EgressEnforcement, SandboxError, SandboxProvider, SandboxRefusal, SecretValue,
    },
    infrastructure::{
        runner_cli::{self, digest_answer},
        secret_variable_name, FileSnapshotBlobs, FlyConfig, FlyMachinesProvider,
    },
    ImageRef, InstanceKey, SecretRef,
};
use serde_json::{json, Value};

const APP: &str = "nessa-sandboxes-cell-1";
const TOKEN: &str = "fly-token-never-shown";
const MAX_SNAPSHOT_BYTES: u64 = 64 * 1024;
const CALL_TIMEOUT: Duration = Duration::from_secs(2);

fn secret() -> (SecretRef, String) {
    (
        SecretRef {
            scope: "deployment".to_owned(),
            name: "sandbox-bootstrap".to_owned(),
        },
        "nsb1.claims.signature-never-shown".to_owned(),
    )
}

fn image() -> ImageRef {
    ImageRef {
        repository: "registry.fly.io/nessa-sandbox".to_owned(),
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

#[derive(Clone)]
struct Proxy {
    upstream: String,
    client: reqwest::Client,
    lose_next: Arc<AtomicBool>,
}

async fn forward(State(proxy): State<Proxy>, request: Request) -> Response {
    let method = request.method().clone();
    let target = format!(
        "{}{}",
        proxy.upstream,
        request
            .uri()
            .path_and_query()
            .map(|part| part.as_str())
            .unwrap_or("/")
    );
    let headers = request.headers().clone();
    let body = to_bytes(request.into_body(), usize::MAX).await.unwrap();
    let mut call = proxy.client.request(method.clone(), target).body(body);
    for name in ["authorization", "content-type"] {
        if let Some(value) = headers.get(name) {
            call = call.header(name, value.as_bytes());
        }
    }
    let answer = call.send().await.unwrap();
    let status = answer.status();
    let bytes = answer.bytes().await.unwrap();
    if method != reqwest::Method::GET && proxy.lose_next.swap(false, Ordering::SeqCst) {
        nessa_timer::clock::sleep(CALL_TIMEOUT * 2).await;
    }
    Response::builder()
        .status(status.as_u16())
        .header("content-type", "application/json")
        .body(Body::from(bytes))
        .unwrap()
}

async fn proxy(upstream: String) -> (SocketAddr, Arc<AtomicBool>) {
    let lose_next = Arc::new(AtomicBool::new(false));
    let state = Proxy {
        upstream,
        client: reqwest::Client::new(),
        lose_next: lose_next.clone(),
    };
    let routes = Router::new().fallback(forward).with_state(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    (address, lose_next)
}

struct Setup {
    provider: Arc<FlyMachinesProvider>,
    fly: fake::Shared,
    upstream: String,
    lose_next: Arc<AtomicBool>,
    _snapshots: tempfile::TempDir,
}

async fn setup(conflict_retries: u32) -> Setup {
    nessa_sandbox::infrastructure::fly::install_tls_backend();
    log();
    let fly = fake::Shared::default();
    let upstream = format!("http://{}", fake::serve(fly.clone()).await);
    let (address, lose_next) = proxy(upstream.clone()).await;
    let snapshots = tempfile::tempdir().unwrap();
    let mut config = FlyConfig::new(APP, SecretValue::new(TOKEN));
    config.api = format!("http://{address}");
    config.snapshot_max_bytes = MAX_SNAPSHOT_BYTES;
    config.call_timeout = CALL_TIMEOUT;
    config.conflict_retries = conflict_retries;
    config.conflict_backoff = Duration::from_millis(20);
    config.egress = EgressEnforcement::None;
    let provider = FlyMachinesProvider::new(
        config,
        Arc::new(FileSnapshotBlobs::new(snapshots.path()).unwrap()),
    )
    .unwrap();
    Setup {
        provider: Arc::new(provider),
        fly,
        upstream,
        lose_next,
        _snapshots: snapshots,
    }
}

struct Harness<'a> {
    setup: &'a Setup,
    http: reqwest::Client,
}

impl Harness<'_> {
    async fn machine(&self, key: &InstanceKey) -> String {
        let url = format!("{}/v1/apps/{APP}/machines", self.setup.upstream);
        let machines: Vec<Value> = self
            .http
            .get(url)
            .bearer_auth(TOKEN)
            .query(&[("metadata.nessa_key", key.name())])
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        machines[0]["id"].as_str().unwrap().to_owned()
    }

    async fn exec(&self, key: &InstanceKey, command: &[&str], stdin: Option<String>) -> Value {
        let id = self.machine(key).await;
        let url = format!("{}/v1/apps/{APP}/machines/{id}/exec", self.setup.upstream);
        let mut body = json!({ "command": command, "timeout": 60 });
        if let Some(stdin) = stdin {
            body["stdin"] = Value::String(stdin);
        }
        let answer: Value = self
            .http
            .post(url)
            .bearer_auth(TOKEN)
            .json(&body)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(answer["exit_code"], 0, "{command:?}: {answer}");
        answer
    }
}

#[async_trait]
impl ProviderHarness for Harness<'_> {
    fn secret(&self) -> (SecretRef, String) {
        secret()
    }

    fn snapshot_max_bytes(&self) -> u64 {
        MAX_SNAPSHOT_BYTES
    }

    async fn write_workspace(&self, key: &InstanceKey, path: &str, bytes: &[u8]) {
        let target = format!("/workspace/{path}");
        let stdin = base64::engine::general_purpose::STANDARD.encode(bytes);
        self.exec(
            key,
            &[
                "/bin/sh",
                "-c",
                "mkdir -p \"$(dirname \"$1\")\" && base64 -d > \"$1\"",
                "sh",
                &target,
            ],
            Some(stdin),
        )
        .await;
    }

    async fn workspace_digest(&self, key: &InstanceKey) -> [u8; 32] {
        let answer = self
            .exec(
                key,
                &[nessa_sandbox::infrastructure::fly::RUNNER_PATH, "digest"],
                None,
            )
            .await;
        digest_answer(answer["stdout"].as_str().unwrap()).unwrap()
    }

    async fn runner_environment(&self, key: &InstanceKey) -> BTreeMap<String, String> {
        let answer = self.exec(key, &["cat", "/proc/1/environ"], None).await;
        answer["stdout"]
            .as_str()
            .unwrap()
            .split('\0')
            .filter_map(|pair| {
                let (name, value) = pair.split_once('=')?;
                Some((name.to_owned(), value.to_owned()))
            })
            .collect()
    }

    async fn adapter_log(&self) -> String {
        String::from_utf8_lossy(&log().lock().unwrap()).into_owned()
    }

    fn lose_next_answer(&self) {
        self.setup.lose_next.store(true, Ordering::SeqCst);
    }

    async fn egress(&self, _key: &InstanceKey) -> Option<EgressReport> {
        None
    }

    async fn hello_within(&self, _key: &InstanceKey, _budget: Duration) -> Option<bool> {
        None
    }
}

async fn set_app_secret(setup: &Setup, name: &str, value: &str) {
    reqwest::Client::new()
        .post(format!("{}/v1/apps/{APP}/secrets/{name}", setup.upstream))
        .bearer_auth(TOKEN)
        .json(&json!({ "value": value }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_fly_provider_keeps_the_provider_contract() {
    let setup = setup(5).await;
    let (reference, value) = secret();
    set_app_secret(&setup, &secret_variable_name(&reference), &value).await;
    set_app_secret(&setup, "NESSA_DEPLOYMENT__OTHER", "someone-elses").await;
    let harness = Harness {
        setup: &setup,
        http: reqwest::Client::new(),
    };
    provider_contract(setup.provider.as_ref(), &image(), &harness).await;
    let fly = setup.fly.lock().unwrap();
    for machine in &fly.machines {
        assert!(
            machine.ignore_app_secrets,
            "{} would see every app secret",
            machine.name
        );
    }
    let log = String::from_utf8_lossy(&log().lock().unwrap()).into_owned();
    assert!(log.contains("fly call"), "the adapter logs its calls");
    assert!(!log.contains(TOKEN), "the API token reached the log");
}

const A: &str = "0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5";

fn spec_for(key: &InstanceKey) -> nessa_sandbox::SandboxSpec {
    let fixture = Fixture::new();
    fixture.spec(key, &fixture.deployment, &image(), &secret().0)
}

#[tokio::test(flavor = "multi_thread")]
async fn racing_creates_while_the_list_lags_make_one_machine() {
    let setup = setup(20).await;
    setup.fly.lock().unwrap().lag = 3;
    let key = Fixture::new().key(A, 1);
    let spec = spec_for(&key);
    let creates: Vec<_> = (0..4)
        .map(|_| {
            let provider = setup.provider.clone();
            let (key, spec) = (key.clone(), spec.clone());
            tokio::spawn(async move { provider.create(&key, &spec).await })
        })
        .collect();
    let mut answers = Vec::new();
    for create in creates {
        answers.push(create.await.unwrap().unwrap().instance);
    }
    assert!(
        answers.windows(2).all(|pair| pair[0] == pair[1]),
        "{answers:?}"
    );
    let fly = setup.fly.lock().unwrap();
    assert_eq!(fly.machines.len(), 1, "one machine for one key");
    assert_eq!(fly.machines[0].id, answers[0].0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_create_that_lands_after_the_destroy_undoes_itself() {
    let setup = setup(5).await;
    let key = Fixture::new().key(A, 1);
    let spec = spec_for(&key);
    setup.provider.create(&key, &spec).await.unwrap();
    setup.provider.destroy(&key).await.unwrap();
    setup.fly.lock().unwrap().machines[0].hidden_for = 1;
    assert_eq!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Refused(SandboxRefusal::KeyRetired))
    );
    let fly = setup.fly.lock().unwrap();
    assert_eq!(fly.machines.len(), 2, "the late create did reach Fly");
    assert!(
        fly.machines
            .iter()
            .all(|machine| machine.state == "destroyed"),
        "and destroyed what it made"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_taken_but_never_listed_is_unavailable() {
    let setup = setup(2).await;
    let key = Fixture::new().key(A, 1);
    let spec = spec_for(&key);
    setup.fly.lock().unwrap().lag = 100;
    setup.provider.create(&key, &spec).await.unwrap();
    assert!(matches!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Unavailable(_))
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_size_beyond_the_app_is_refused() {
    let setup = setup(0).await;
    let key = Fixture::new().key(A, 1);
    let mut spec = spec_for(&key);
    spec.size.disk_gib = 500;
    assert_eq!(
        setup.provider.create(&key, &spec).await,
        Err(SandboxError::Refused(SandboxRefusal::SizeNotOffered))
    );
    assert!(setup.fly.lock().unwrap().requests.is_empty());
}

fn delivered(config: &Value) -> Value {
    let mut config = config.clone();
    if let Some(metadata) = config["metadata"].as_object_mut() {
        for derived in ["nessa_key", "nessa_generation", "nessa_spec"] {
            metadata.remove(derived);
        }
    }
    config
}

#[tokio::test(flavor = "multi_thread")]
async fn every_spec_field_reaches_the_machine_or_is_refused() {
    use nessa_sandbox::{EgressRule, EnvName, EnvValue, HostName, SandboxLabels, SandboxSize};

    let setup = setup(0).await;
    let fixture = Fixture::new();
    let base_key = fixture.key(A, 1);
    let base = spec_for(&base_key);
    let nessa_sandbox::SandboxSpec {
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
    type Change = fn(&mut nessa_sandbox::SandboxSpec);
    let delivered_changes: Vec<(&str, Change)> = vec![
        ("image digest", |spec| spec.image.digest[0] ^= 1),
        ("image repository", |spec| {
            spec.image.repository.push_str("-other")
        }),
        ("whole cpus", |spec| spec.size.vcpu_milli = 2000),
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
        ("a secret reference", |spec| {
            spec.environment.insert(
                EnvName::new("NESSA_BOOTSTRAP_TOKEN").unwrap(),
                EnvValue::Secret(SecretRef {
                    scope: "deployment".to_owned(),
                    name: "other-token".to_owned(),
                }),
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
            "part of a cpu",
            |spec| spec.size.vcpu_milli = 1500,
            SandboxError::Refused(SandboxRefusal::SizeNotOffered),
        ),
        (
            "memory off Fly's step",
            |spec| spec.size.memory_mib = 2049,
            SandboxError::Refused(SandboxRefusal::SizeNotOffered),
        ),
        (
            "a disk beyond the app's ceiling",
            |spec| spec.size.disk_gib = 51,
            SandboxError::Refused(SandboxRefusal::SizeNotOffered),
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
    ];
    setup.provider.create(&base_key, &base).await.unwrap();
    let config_of = |key: &InstanceKey| {
        let fly = setup.fly.lock().unwrap();
        let machine = fly
            .machines
            .iter()
            .find(|machine| machine.name == key.name())
            .expect("a machine for the key");
        delivered(&machine.config)
    };
    let base_config = config_of(&base_key);
    assert_eq!(
        base_config["env"][runner_cli::EGRESS],
        Value::String(runner_cli::egress_value(&base.egress))
    );
    let mut key = base_key.clone();
    for (what, change) in delivered_changes {
        key = key.next_generation().unwrap();
        let mut spec = spec_for(&key);
        change(&mut spec);
        setup.provider.create(&key, &spec).await.unwrap();
        assert_ne!(
            config_of(&key),
            base_config,
            "{what} changed the spec but not the machine"
        );
    }
    for (what, change, refusal) in refused_changes {
        key = key.next_generation().unwrap();
        let mut spec = spec_for(&key);
        change(&mut spec);
        assert_eq!(
            setup.provider.create(&key, &spec).await,
            Err(refusal),
            "{what}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_may_take_longer_than_one_call() {
    use nessa_sandbox::application::SnapshotRequest;

    let setup = setup(0).await;
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
    setup.lose_next.store(true, Ordering::SeqCst);
    let started = std::time::Instant::now();
    let snapshot = setup
        .provider
        .snapshot(&key, SnapshotRequest::default())
        .await;
    assert!(started.elapsed() > CALL_TIMEOUT);
    assert!(
        snapshot.is_ok(),
        "an archive within its own budget outlives the call timeout, not {snapshot:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_into_a_supplied_upload_is_named_by_that_upload() {
    use nessa_sandbox::application::{SnapshotBlobs, SnapshotRequest};

    let setup = setup(0).await;
    let blobs = FileSnapshotBlobs::new(setup._snapshots.path()).unwrap();
    let key = Fixture::new().key(A, 1);
    setup.provider.create(&key, &spec_for(&key)).await.unwrap();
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
    setup.provider.delete_snapshot(&snapshot).await.unwrap();
    assert!(!blobs.path("chosen").unwrap().exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_check_that_fails_after_the_create_is_uncertain() {
    let setup = setup(0).await;
    let key = Fixture::new().key(A, 1);
    setup.fly.lock().unwrap().fail_lists_after_create = true;
    let answer = setup.provider.create(&key, &spec_for(&key)).await;
    assert!(
        matches!(answer, Err(SandboxError::Uncertain(_))),
        "a machine was made, so the answer is Uncertain, not {answer:?}"
    );
    assert_eq!(setup.fly.lock().unwrap().machines.len(), 1);
}
