use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_sandbox::{
    application::{
        contract_tests::{provider_contract, EgressReport, ProviderHarness},
        SandboxError, SecretSource, SecretValue,
    },
    infrastructure::{
        local_process::{
            pid_of, ChildRunners, LocalProcessConfig, LocalProcessProvider, RunnerProcesses,
            PID_FILE,
        },
        FileSnapshotBlobs,
    },
    ImageRef, InstanceKey, SecretRef,
};

const MAX_SNAPSHOT_BYTES: u64 = 64 * 1024;
const RUNNER: &str = env!("CARGO_BIN_EXE_nessa-sandbox-stand-in-runner");

fn secret() -> (SecretRef, String) {
    (
        SecretRef {
            scope: "deployment".to_owned(),
            name: "sandbox-bootstrap".to_owned(),
        },
        "nsb1.claims.signature-never-shown".to_owned(),
    )
}

struct Secrets;

#[async_trait]
impl SecretSource for Secrets {
    async fn reveal(&self, reference: &SecretRef) -> Result<SecretValue, SandboxError> {
        let (known, value) = secret();
        if *reference == known {
            Ok(SecretValue::new(value))
        } else {
            Err(SandboxError::InvalidSpec("no such secret".to_owned()))
        }
    }
}

struct Harness {
    provider: Arc<LocalProcessProvider>,
    runner: PathBuf,
    leader: Option<Arc<Leader>>,
}

fn stand_in(provider: &Arc<LocalProcessProvider>) -> Harness {
    Harness {
        provider: provider.clone(),
        runner: PathBuf::from(RUNNER),
        leader: None,
    }
}

#[derive(Default)]
struct Leader {
    greeted: std::sync::Mutex<std::collections::BTreeSet<String>>,
}

impl Leader {
    async fn listen(self: Arc<Self>, listener: tokio::net::TcpListener) {
        use futures_util::StreamExt;
        use nessa_protocol::sandbox_runner::RunnerFrame;
        use tokio_tungstenite::tungstenite::Message;

        while let Ok((stream, _)) = listener.accept().await {
            let leader = Arc::clone(&self);
            tokio::spawn(async move {
                let mut head = [0u8; 512];
                let Ok(read) = stream.peek(&mut head).await else {
                    return;
                };
                let line = String::from_utf8_lossy(&head[..read]).into_owned();
                let Some(name) = line
                    .strip_prefix("GET /")
                    .and_then(|rest| rest.split_whitespace().next())
                    .map(str::to_owned)
                else {
                    return;
                };
                let Ok(mut socket) = tokio_tungstenite::accept_async(stream).await else {
                    return;
                };
                while let Some(Ok(message)) = socket.next().await {
                    let Message::Binary(bytes) = message else {
                        continue;
                    };
                    if let Ok(RunnerFrame::Hello(hello)) = RunnerFrame::decode(&bytes) {
                        assert!(
                            hello.credential.0.starts_with("nsb1."),
                            "the runner says hello with its bootstrap token"
                        );
                        leader.greeted.lock().unwrap().insert(name.clone());
                    }
                }
            });
        }
    }
}

struct Dialing {
    inner: ChildRunners,
    leader: String,
}

#[async_trait]
impl RunnerProcesses for Dialing {
    async fn spawn(
        &self,
        name: &str,
        folder: &std::path::Path,
        environment: &BTreeMap<String, String>,
    ) -> Result<(), SandboxError> {
        let mut environment = environment.clone();
        environment.insert(
            nessa_protocol::sandbox_runner_cli::RUNNER_URL.to_owned(),
            format!("{}/{name}", self.leader),
        );
        self.inner.spawn(name, folder, &environment).await
    }

    async fn alive(&self, name: &str, folder: &std::path::Path) -> bool {
        self.inner.alive(name, folder).await
    }

    async fn stop(&self, name: &str, folder: &std::path::Path) {
        self.inner.stop(name, folder).await
    }

    async fn kill(&self, name: &str, folder: &std::path::Path) -> Result<(), SandboxError> {
        self.inner.kill(name, folder).await
    }

    async fn run(
        &self,
        folder: &std::path::Path,
        arguments: &[String],
    ) -> Result<(i32, String), SandboxError> {
        self.inner.run(folder, arguments).await
    }
}

impl Harness {
    async fn runner_root(&self, key: &InstanceKey) -> PathBuf {
        let root = self.provider.runner_root(key);
        for _ in 0..200 {
            if root.join("ready").exists() {
                break;
            }
            tokio::task::yield_now().await;
            nessa_timer::clock::sleep(Duration::from_millis(25)).await;
        }
        root
    }
}

#[async_trait]
impl ProviderHarness for Harness {
    fn secret(&self) -> (SecretRef, String) {
        secret()
    }

    fn snapshot_max_bytes(&self) -> u64 {
        MAX_SNAPSHOT_BYTES
    }

    async fn write_workspace(&self, key: &InstanceKey, path: &str, bytes: &[u8]) {
        let target = self.runner_root(key).await.join("workspace").join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, bytes).unwrap();
    }

    async fn workspace_digest(&self, key: &InstanceKey) -> [u8; 32] {
        let root = self.runner_root(key).await;
        let output = std::process::Command::new(&self.runner)
            .arg("digest")
            .arg("--root")
            .arg(root)
            .output()
            .unwrap();
        nessa_sandbox::infrastructure::runner_cli::digest_answer(&String::from_utf8_lossy(
            &output.stdout,
        ))
        .unwrap()
    }

    async fn runner_environment(&self, key: &InstanceKey) -> BTreeMap<String, String> {
        let folder = self.provider.instance_folder(key);
        let pid = pid_of(&std::fs::read_to_string(folder.join(PID_FILE)).unwrap()).unwrap();
        let environ = std::fs::read(format!("/proc/{pid}/environ")).unwrap();
        environ
            .split(|byte| *byte == 0)
            .filter_map(|pair| {
                let text = String::from_utf8_lossy(pair);
                let (name, value) = text.split_once('=')?;
                Some((name.to_owned(), value.to_owned()))
            })
            .collect()
    }

    async fn adapter_log(&self) -> String {
        let mut log = String::new();
        let instances = self
            .provider
            .instance_folder(&placeholder())
            .parent()
            .unwrap()
            .to_owned();
        for entry in std::fs::read_dir(instances).into_iter().flatten().flatten() {
            if let Ok(text) = std::fs::read_to_string(entry.path().join("instance.json")) {
                log.push_str(&text);
            }
        }
        log
    }

    fn lose_next_answer(&self) {
        self.provider.lose_next_answer();
    }

    async fn egress(&self, _key: &InstanceKey) -> Option<EgressReport> {
        None
    }

    async fn hello_within(&self, key: &InstanceKey, budget: Duration) -> Option<bool> {
        let leader = self.leader.as_ref()?;
        let deadline = nessa_timer::clock::now() + budget;
        loop {
            if leader.greeted.lock().unwrap().contains(&key.name()) {
                return Some(true);
            }
            if nessa_timer::clock::now() >= deadline {
                return Some(false);
            }
            nessa_timer::clock::sleep(Duration::from_millis(50)).await;
        }
    }
}

fn placeholder() -> InstanceKey {
    nessa_sandbox::application::contract_tests::Fixture::new()
        .key("0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5", 1)
}

fn local(root: &tempfile::TempDir) -> Arc<LocalProcessProvider> {
    Arc::new(
        LocalProcessProvider::new(
            LocalProcessConfig {
                root: root.path().join("sandboxes"),
                snapshot_max_bytes: MAX_SNAPSHOT_BYTES,
            },
            Arc::new(ChildRunners::new(RUNNER)),
            Arc::new(Secrets),
            Arc::new(FileSnapshotBlobs::new(root.path().join("snapshots")).unwrap()),
        )
        .unwrap(),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn the_runner_keeps_its_egress_rules_across_a_restart() {
    use nessa_sandbox::{application::SandboxProvider, infrastructure::runner_cli};

    let root = tempfile::tempdir().unwrap();
    let provider = local(&root);
    let harness = stand_in(&provider);
    let fixture = nessa_sandbox::application::contract_tests::Fixture::new();
    let key = placeholder();
    let image = ImageRef {
        repository: "ghcr.io/nessalabs/sandbox".to_owned(),
        digest: [0xab; 32],
    };
    let spec = fixture.spec(&key, &fixture.deployment, &image, &secret().0);
    let expected = runner_cli::egress_value(&spec.egress);
    provider.create(&key, &spec).await.unwrap();
    harness.runner_root(&key).await;
    assert_eq!(
        harness
            .runner_environment(&key)
            .await
            .get(runner_cli::EGRESS),
        Some(&expected)
    );
    provider.stop(&key).await.unwrap();
    for _ in 0..200 {
        if provider.state(&key).await.unwrap().at_rest() {
            break;
        }
        nessa_timer::clock::sleep(Duration::from_millis(25)).await;
    }
    std::fs::remove_file(provider.runner_root(&key).join("ready")).ok();
    provider.start(&key).await.unwrap();
    harness.runner_root(&key).await;
    assert_eq!(
        harness
            .runner_environment(&key)
            .await
            .get(runner_cli::EGRESS),
        Some(&expected),
        "a restarted runner keeps the rules it was created with"
    );
    provider.destroy(&key).await.unwrap();
}

struct FailFirstSpawn {
    inner: ChildRunners,
    failed: std::sync::atomic::AtomicBool,
}

#[async_trait]
impl RunnerProcesses for FailFirstSpawn {
    async fn spawn(
        &self,
        name: &str,
        folder: &std::path::Path,
        environment: &BTreeMap<String, String>,
    ) -> Result<(), SandboxError> {
        if !self.failed.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return Err(SandboxError::Unavailable("no process slots".to_owned()));
        }
        self.inner.spawn(name, folder, environment).await
    }

    async fn alive(&self, name: &str, folder: &std::path::Path) -> bool {
        self.inner.alive(name, folder).await
    }

    async fn stop(&self, name: &str, folder: &std::path::Path) {
        self.inner.stop(name, folder).await
    }

    async fn kill(&self, name: &str, folder: &std::path::Path) -> Result<(), SandboxError> {
        self.inner.kill(name, folder).await
    }

    async fn run(
        &self,
        folder: &std::path::Path,
        arguments: &[String],
    ) -> Result<(i32, String), SandboxError> {
        self.inner.run(folder, arguments).await
    }
}

async fn settle(provider: &LocalProcessProvider, key: &InstanceKey) {
    use nessa_sandbox::application::SandboxProvider;
    for _ in 0..200 {
        if provider.state(key).await.unwrap().at_rest() {
            return;
        }
        nessa_timer::clock::sleep(Duration::from_millis(25)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restore_whose_first_boot_failed_still_restores_and_only_once() {
    use nessa_sandbox::application::{SandboxProvider, SnapshotRequest};

    let root = tempfile::tempdir().unwrap();
    let source = local(&root);
    let source_harness = stand_in(&source);
    let fixture = nessa_sandbox::application::contract_tests::Fixture::new();
    let image = ImageRef {
        repository: "ghcr.io/nessalabs/sandbox".to_owned(),
        digest: [0xab; 32],
    };
    let g1 = placeholder();
    let spec = |key: &InstanceKey| fixture.spec(key, &fixture.deployment, &image, &secret().0);
    source.create(&g1, &spec(&g1)).await.unwrap();
    source_harness.runner_root(&g1).await;
    source_harness
        .write_workspace(&g1, "kept.txt", b"from the snapshot")
        .await;
    let snapshot = source
        .snapshot(&g1, SnapshotRequest::default())
        .await
        .unwrap();
    let snapshotted = source_harness.workspace_digest(&g1).await;

    let provider = Arc::new(
        LocalProcessProvider::new(
            LocalProcessConfig {
                root: root.path().join("sandboxes"),
                snapshot_max_bytes: MAX_SNAPSHOT_BYTES,
            },
            Arc::new(FailFirstSpawn {
                inner: ChildRunners::new(RUNNER),
                failed: std::sync::atomic::AtomicBool::new(false),
            }),
            Arc::new(Secrets),
            Arc::new(FileSnapshotBlobs::new(root.path().join("snapshots")).unwrap()),
        )
        .unwrap(),
    );
    let harness = stand_in(&provider);
    let g2 = g1.next_generation().unwrap();
    assert!(provider.restore(&g2, &spec(&g2), &snapshot).await.is_err());
    provider.restore(&g2, &spec(&g2), &snapshot).await.unwrap();
    provider.start(&g2).await.unwrap();
    harness.runner_root(&g2).await;
    assert_eq!(
        harness.workspace_digest(&g2).await,
        snapshotted,
        "the restore survives a failed first boot"
    );

    harness
        .write_workspace(&g2, "kept.txt", b"changed after the restore")
        .await;
    let moved_on = harness.workspace_digest(&g2).await;
    provider.stop(&g2).await.unwrap();
    settle(&provider, &g2).await;
    std::fs::remove_file(provider.runner_root(&g2).join("ready")).ok();
    provider.start(&g2).await.unwrap();
    harness.runner_root(&g2).await;
    assert_eq!(
        harness.workspace_digest(&g2).await,
        moved_on,
        "a restart does not restore over later work"
    );
    for key in [g1, g2] {
        provider.destroy(&key).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_relative_root_puts_the_runner_where_the_provider_reads() {
    use nessa_sandbox::application::{SandboxProvider, SnapshotRequest};

    let relative = PathBuf::from(format!("target/relative-root-{}", std::process::id()));
    let provider = Arc::new(
        LocalProcessProvider::new(
            LocalProcessConfig {
                root: relative.join("sandboxes"),
                snapshot_max_bytes: MAX_SNAPSHOT_BYTES,
            },
            Arc::new(ChildRunners::new(RUNNER)),
            Arc::new(Secrets),
            Arc::new(FileSnapshotBlobs::new(relative.join("snapshots")).unwrap()),
        )
        .unwrap(),
    );
    let harness = stand_in(&provider);
    let fixture = nessa_sandbox::application::contract_tests::Fixture::new();
    let key = placeholder();
    let image = ImageRef {
        repository: "ghcr.io/nessalabs/sandbox".to_owned(),
        digest: [0xab; 32],
    };
    let spec = fixture.spec(&key, &fixture.deployment, &image, &secret().0);
    provider.create(&key, &spec).await.unwrap();
    assert!(provider.instance_folder(&key).is_absolute());
    harness.runner_root(&key).await;
    assert!(provider.runner_root(&key).join("ready").exists());
    harness.write_workspace(&key, "work.txt", b"kept").await;
    let snapshot = provider
        .snapshot(&key, SnapshotRequest::default())
        .await
        .unwrap();
    let next = key.next_generation().unwrap();
    let next_spec = fixture.spec(&next, &fixture.deployment, &image, &secret().0);
    provider
        .restore(&next, &next_spec, &snapshot)
        .await
        .unwrap();
    harness.runner_root(&next).await;
    assert_eq!(
        harness.workspace_digest(&next).await,
        harness.workspace_digest(&key).await
    );
    for key in [key, next] {
        provider.destroy(&key).await.unwrap();
    }
    std::fs::remove_dir_all(&relative).ok();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_snapshot_into_a_supplied_upload_is_named_by_that_upload() {
    use nessa_sandbox::application::{SandboxProvider, SnapshotBlobs, SnapshotRequest};

    let root = tempfile::tempdir().unwrap();
    let provider = local(&root);
    let blobs = FileSnapshotBlobs::new(root.path().join("snapshots")).unwrap();
    let harness = stand_in(&provider);
    let fixture = nessa_sandbox::application::contract_tests::Fixture::new();
    let image = ImageRef {
        repository: "ghcr.io/nessalabs/sandbox".to_owned(),
        digest: [0xab; 32],
    };
    let key = placeholder();
    let spec = |key: &InstanceKey| fixture.spec(key, &fixture.deployment, &image, &secret().0);
    provider.create(&key, &spec(&key)).await.unwrap();
    harness.runner_root(&key).await;
    harness.write_workspace(&key, "work.txt", b"kept").await;
    let upload = blobs.upload("chosen", MAX_SNAPSHOT_BYTES).await.unwrap();
    let snapshot = provider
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
    provider
        .restore(&next, &spec(&next), &snapshot)
        .await
        .unwrap();
    harness.runner_root(&next).await;
    assert_eq!(
        harness.workspace_digest(&next).await,
        harness.workspace_digest(&key).await
    );
    provider.delete_snapshot(&snapshot).await.unwrap();
    assert!(!blobs.path("chosen").unwrap().exists());
    for key in [key, next] {
        provider.destroy(&key).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_host_finds_and_ends_the_runners_its_dead_predecessor_left() {
    use nessa_sandbox::application::{Destroyed, InstanceState, SandboxProvider};

    let root = tempfile::tempdir().unwrap();
    let fixture = nessa_sandbox::application::contract_tests::Fixture::new();
    let image = ImageRef {
        repository: "ghcr.io/nessalabs/sandbox".to_owned(),
        digest: [0xab; 32],
    };
    let key = placeholder();
    let spec = fixture.spec(&key, &fixture.deployment, &image, &secret().0);
    let first = local(&root);
    first.create(&key, &spec).await.unwrap();
    stand_in(&first).runner_root(&key).await;
    let pid_file = first.instance_folder(&key).join(PID_FILE);
    let pid = pid_of(&std::fs::read_to_string(&pid_file).unwrap()).unwrap();
    std::mem::forget(first);

    let second = local(&root);
    assert_eq!(
        second.state(&key).await.unwrap(),
        InstanceState::Running,
        "the runner its predecessor started is still running"
    );
    assert_eq!(second.destroy(&key).await.unwrap(), Destroyed::Confirmed);
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    assert!(
        status.is_empty() || status.contains("State:\tZ"),
        "the runner outlived a confirmed destroy: {status}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_local_process_provider_keeps_the_provider_contract() {
    let root = tempfile::tempdir().unwrap();
    let provider = Arc::new(
        LocalProcessProvider::new(
            LocalProcessConfig {
                root: root.path().join("sandboxes"),
                snapshot_max_bytes: MAX_SNAPSHOT_BYTES,
            },
            Arc::new(ChildRunners::new(RUNNER)),
            Arc::new(Secrets),
            Arc::new(FileSnapshotBlobs::new(root.path().join("snapshots")).unwrap()),
        )
        .unwrap(),
    );
    let image = ImageRef {
        repository: "ghcr.io/nessalabs/sandbox".to_owned(),
        digest: [0xab; 32],
    };
    let harness = stand_in(&provider);
    provider_contract(provider.as_ref(), &image, &harness).await;
}

fn bootstrap_token() -> String {
    use nessa_protocol::sandbox_runner::{BootstrapClaims, RunnerToken, RunnerTokenKind};

    RunnerToken {
        kind: RunnerTokenKind::Bootstrap,
        claims: serde_json::to_vec(&BootstrapClaims {
            deployment: "acme".to_owned(),
            cell: "cell-1".to_owned(),
            sandbox: "sbx-contract".to_owned(),
            store_incarnation: "5a".repeat(16),
            generation: 1,
            exp: u64::MAX,
        })
        .unwrap(),
        signature: vec![0; 64],
    }
    .encode()
}

struct RealSecrets;

#[async_trait]
impl SecretSource for RealSecrets {
    async fn reveal(&self, reference: &SecretRef) -> Result<SecretValue, SandboxError> {
        if *reference == secret().0 {
            Ok(SecretValue::new(bootstrap_token()))
        } else {
            Err(SandboxError::InvalidSpec("no such secret".to_owned()))
        }
    }
}

struct RealHarness(Harness);

#[async_trait]
impl ProviderHarness for RealHarness {
    fn secret(&self) -> (SecretRef, String) {
        (secret().0, bootstrap_token())
    }

    fn snapshot_max_bytes(&self) -> u64 {
        self.0.snapshot_max_bytes()
    }

    async fn write_workspace(&self, key: &InstanceKey, path: &str, bytes: &[u8]) {
        self.0.write_workspace(key, path, bytes).await
    }

    async fn workspace_digest(&self, key: &InstanceKey) -> [u8; 32] {
        self.0.workspace_digest(key).await
    }

    async fn runner_environment(&self, key: &InstanceKey) -> BTreeMap<String, String> {
        self.0.runner_environment(key).await
    }

    async fn adapter_log(&self) -> String {
        self.0.adapter_log().await
    }

    fn lose_next_answer(&self) {
        self.0.lose_next_answer()
    }

    async fn egress(&self, key: &InstanceKey) -> Option<EgressReport> {
        self.0.egress(key).await
    }

    async fn hello_within(&self, key: &InstanceKey, budget: Duration) -> Option<bool> {
        self.0.hello_within(key, budget).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_real_runner_keeps_the_provider_contract_and_says_hello() {
    let runner = std::env::var_os("NESSA_SANDBOX_RUNNER").map(PathBuf::from);
    let as_root = std::fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .any(|line| line.starts_with("Uid:") && line.split_whitespace().nth(2) == Some("0"));
    let skipped = match (&runner, as_root) {
        (None, _) => Some("NESSA_SANDBOX_RUNNER names no runner"),
        (Some(_), true) => Some("as root the runner would put its firewall on this machine"),
        (Some(_), false) => None,
    };
    if let Some(reason) = skipped {
        assert!(
            std::env::var_os("NESSA_REQUIRE_REAL_RUNNER").is_none(),
            "NESSA_REQUIRE_REAL_RUNNER is set and the real runner cannot run: {reason}"
        );
        println!("skipped: {reason}");
        return;
    }
    let runner = runner.unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let leader = Arc::new(Leader::default());
    tokio::spawn(Arc::clone(&leader).listen(listener));
    let root = tempfile::tempdir().unwrap();
    let provider = Arc::new(
        LocalProcessProvider::new(
            LocalProcessConfig {
                root: root.path().join("sandboxes"),
                snapshot_max_bytes: MAX_SNAPSHOT_BYTES,
            },
            Arc::new(Dialing {
                inner: ChildRunners::new(&runner),
                leader: format!("ws://{address}"),
            }),
            Arc::new(RealSecrets),
            Arc::new(FileSnapshotBlobs::new(root.path().join("snapshots")).unwrap()),
        )
        .unwrap(),
    );
    let image = ImageRef {
        repository: "ghcr.io/nessalabs/sandbox".to_owned(),
        digest: [0xab; 32],
    };
    let harness = RealHarness(Harness {
        provider: provider.clone(),
        runner,
        leader: Some(leader),
    });
    provider_contract(provider.as_ref(), &image, &harness).await;
}
