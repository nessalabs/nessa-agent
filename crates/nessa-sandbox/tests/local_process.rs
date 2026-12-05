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
        let output = std::process::Command::new(RUNNER)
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

    async fn hello_within(&self, _key: &InstanceKey, _budget: Duration) -> Option<bool> {
        None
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
    let harness = Harness {
        provider: provider.clone(),
    };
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
    let source_harness = Harness {
        provider: source.clone(),
    };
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
    let harness = Harness {
        provider: provider.clone(),
    };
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
    let harness = Harness {
        provider: provider.clone(),
    };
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
    let harness = Harness {
        provider: provider.clone(),
    };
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
    Harness {
        provider: first.clone(),
    }
    .runner_root(&key)
    .await;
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
    let harness = Harness {
        provider: provider.clone(),
    };
    provider_contract(provider.as_ref(), &image, &harness).await;
}
