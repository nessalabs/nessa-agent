use std::collections::BTreeMap;

use async_trait::async_trait;
use nessa_sandbox::{
    application::contract_tests::{
        provider_contract, sandbox_store_contract, workload_contract, EgressReport, ProviderHarness,
    },
    infrastructure::{MemoryProvider, MemorySandboxStore, MemoryWorkloadIssuer},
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
