use std::collections::BTreeMap;

use async_trait::async_trait;
use nessa_sandbox::{
    application::contract_tests::{
        provider_contract, sandbox_store_contract, workload_contract, EgressReport, ProviderHarness,
    },
    infrastructure::{
        MemoryProvider, MemorySandboxStore, MemoryWorkloadIssuer, SqlSandboxStore, SQL_SCHEMA,
    },
    ImageRef, InstanceKey, SecretRef,
};

const MAX_SNAPSHOT_BYTES: u64 = 64 * 1024;

fn secret() -> (SecretRef, String) {
    (
        SecretRef {
            scope: "deployment".to_owned(),
            name: "sandbox-bootstrap".to_owned(),
        },
        "nsb1.claims.signature-never-shown".to_owned(),
    )
}

struct Harness<'a>(&'a MemoryProvider);

#[async_trait]
impl ProviderHarness for Harness<'_> {
    fn secret(&self) -> (SecretRef, String) {
        secret()
    }

    fn snapshot_max_bytes(&self) -> u64 {
        MAX_SNAPSHOT_BYTES
    }

    async fn write_workspace(&self, key: &InstanceKey, path: &str, bytes: &[u8]) {
        self.0.write_workspace(key, path, bytes).unwrap();
    }

    async fn workspace_digest(&self, key: &InstanceKey) -> [u8; 32] {
        self.0.workspace_digest(key).unwrap()
    }

    async fn runner_environment(&self, key: &InstanceKey) -> BTreeMap<String, String> {
        self.0.runner_environment(key).unwrap()
    }

    async fn adapter_log(&self) -> String {
        String::new()
    }

    fn lose_next_answer(&self) {
        self.0.lose_next_answer();
    }

    async fn egress(&self, _key: &InstanceKey) -> Option<EgressReport> {
        None
    }

    async fn hello_within(&self, _key: &InstanceKey, _budget: std::time::Duration) -> Option<bool> {
        None
    }
}

#[tokio::test]
async fn the_memory_provider_keeps_the_provider_contract() {
    let (reference, value) = secret();
    let provider = MemoryProvider::new(MAX_SNAPSHOT_BYTES, BTreeMap::from([(reference, value)]));
    let image = ImageRef {
        repository: "ghcr.io/nessalabs/sandbox".to_owned(),
        digest: [0xab; 32],
    };
    provider_contract(&provider, &image, &Harness(&provider)).await;
}

#[test]
fn the_memory_store_keeps_the_store_contract() {
    let first = MemorySandboxStore::new();
    let second = first.same_database();
    sandbox_store_contract(&first, &second);
}

#[tokio::test]
async fn the_memory_issuer_keeps_the_workload_contract() {
    let issuer = MemoryWorkloadIssuer::generate().unwrap();
    workload_contract(&issuer, issuer.root_pem()).await;
}

fn first_epoch() -> nessa_sql::Epoch {
    nessa_sql::Epoch::new(1).unwrap()
}

#[test]
fn the_sqlite_store_keeps_the_store_contract() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("sandboxes.sqlite3");
    let open = || {
        SqlSandboxStore::new(nessa_sql::SqlStore::sqlite(&path, SQL_SCHEMA, first_epoch()).unwrap())
    };
    sandbox_store_contract(&open(), &open());
}

#[test]
fn the_postgres_store_keeps_the_store_contract() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres sandbox store contract did not run");
        return;
    };
    let target = nessa_sql::PostgresTarget {
        database: nessa_sql::BlockingDatabase::open(&url, nessa_sql::PoolOptions::default())
            .unwrap(),
        schema: format!("sandboxes_{}", std::process::id()),
    };
    let open = || {
        SqlSandboxStore::new(
            nessa_sql::SqlStore::postgres(&target, SQL_SCHEMA, first_epoch()).unwrap(),
        )
    };
    sandbox_store_contract(&open(), &open());
}

#[tokio::test]
async fn the_secret_store_issuer_keeps_the_workload_contract() {
    let secrets = std::sync::Arc::new(nessa_sandbox::infrastructure::MemorySandboxSecrets::new());
    let root = nessa_sandbox::infrastructure::write_test_root(secrets.as_ref()).unwrap();
    let issuer = nessa_sandbox::infrastructure::SecretWorkloadIssuer::new(secrets);
    workload_contract(&issuer, &root).await;
}

#[tokio::test]
async fn the_secret_store_issuer_refuses_without_an_imported_root() {
    use nessa_sandbox::application::{IssueError, WorkloadIssuer, WORKLOAD_TTL};
    let secrets = std::sync::Arc::new(nessa_sandbox::infrastructure::MemorySandboxSecrets::new());
    let issuer = nessa_sandbox::infrastructure::SecretWorkloadIssuer::new(secrets);
    let key = InstanceKey {
        sandbox: nessa_sandbox::SandboxId::for_conversation("0b7c2f4e-1a2b-4c3d-8e9f-a0b1c2d3e4f5")
            .unwrap(),
        store: nessa_deployment::StoreIncarnation::from_bytes([1; 16]),
        generation: nessa_sandbox::Generation::FIRST,
    };
    let deployment = nessa_deployment::DeploymentId::new("acme").unwrap();
    assert!(matches!(
        issuer.issue(&key, &deployment, WORKLOAD_TTL).await,
        Err(IssueError::RootUnavailable(_))
    ));
}
