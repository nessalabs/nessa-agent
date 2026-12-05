use std::{collections::BTreeMap, path::PathBuf, sync::Arc, time::Duration};

use async_trait::async_trait;
use nessa_sandbox::{
    application::{
        contract_tests::{provider_contract, EgressReport, ProviderHarness},
        SandboxError, SecretSource, SecretValue,
    },
    infrastructure::{
        local_process::{ChildRunners, LocalProcessConfig, LocalProcessProvider, PID_FILE},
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
        let pid = std::fs::read_to_string(folder.join(PID_FILE)).unwrap();
        let environ = std::fs::read(format!("/proc/{}/environ", pid.trim())).unwrap();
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
    Arc::new(LocalProcessProvider::new(
        LocalProcessConfig {
            root: root.path().join("sandboxes"),
            snapshot_max_bytes: MAX_SNAPSHOT_BYTES,
        },
        Arc::new(ChildRunners::new(RUNNER)),
        Arc::new(Secrets),
        Arc::new(FileSnapshotBlobs::new(root.path().join("snapshots"))),
    ))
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

#[tokio::test(flavor = "multi_thread")]
async fn the_local_process_provider_keeps_the_provider_contract() {
    let root = tempfile::tempdir().unwrap();
    let provider = Arc::new(LocalProcessProvider::new(
        LocalProcessConfig {
            root: root.path().join("sandboxes"),
            snapshot_max_bytes: MAX_SNAPSHOT_BYTES,
        },
        Arc::new(ChildRunners::new(RUNNER)),
        Arc::new(Secrets),
        Arc::new(FileSnapshotBlobs::new(root.path().join("snapshots"))),
    ));
    let image = ImageRef {
        repository: "ghcr.io/nessalabs/sandbox".to_owned(),
        digest: [0xab; 32],
    };
    let harness = Harness {
        provider: provider.clone(),
    };
    provider_contract(provider.as_ref(), &image, &harness).await;
}
