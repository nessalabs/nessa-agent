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

fn first_epoch() -> nessa_data::Epoch {
    nessa_data::Epoch::new(1).unwrap()
}

#[test]
fn the_sqlite_store_keeps_the_store_contract() {
    let directory = tempfile::tempdir().unwrap();
    let private = directory.path().join("private");
    nessa_local_storage::create_directory(&private).unwrap();
    let path = private.join("sandboxes.sqlite3");
    let open = || {
        SqlSandboxStore::new(
            nessa_data::SqlStore::sqlite(&path, SQL_SCHEMA, first_epoch()).unwrap(),
        )
    };
    sandbox_store_contract(&open(), &open());
}

#[test]
fn the_postgres_store_keeps_the_store_contract() {
    let Ok(url) = std::env::var("NESSA_POSTGRES_URL") else {
        eprintln!("NESSA_POSTGRES_URL is not set; the Postgres sandbox store contract did not run");
        return;
    };
    let target = nessa_data::PostgresTarget {
        database: nessa_data::BlockingDatabase::open(&url, nessa_data::PoolOptions::default())
            .unwrap(),
        schema: format!("sandboxes_{}", std::process::id()),
    };
    let open = || {
        SqlSandboxStore::new(
            nessa_data::SqlStore::postgres(&target, SQL_SCHEMA, first_epoch()).unwrap(),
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
        store: nessa_deployment_core::StoreIncarnation::from_bytes([1; 16]),
        generation: nessa_sandbox::Generation::FIRST,
    };
    let deployment = nessa_deployment_core::DeploymentId::new("acme").unwrap();
    assert!(matches!(
        issuer.issue(&key, &deployment, WORKLOAD_TTL).await,
        Err(IssueError::RootUnavailable(_))
    ));
}

mod root_import {
    use std::{
        sync::Arc,
        time::{Duration, SystemTime},
    };

    use nessa_sandbox::{
        application::{sandbox_root_ca, SandboxSecrets},
        infrastructure::{
            import_recorded, import_root, stored_root, write_test_root, ImportError, ImportedBy,
            MemorySandboxSecrets, SecretWorkloadIssuer, StoredRoot,
        },
    };
    use rcgen::{BasicConstraints, CertificateParams, DnType, IsCa, KeyPair, KeyUsagePurpose};

    fn authority(name: &str) -> CertificateParams {
        let mut params = CertificateParams::default();
        params.distinguished_name.push(DnType::CommonName, name);
        params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        params
    }

    type Case = (
        &'static str,
        String,
        String,
        SystemTime,
        fn(&ImportError) -> bool,
    );

    fn root(name: &str) -> (String, String) {
        let key = KeyPair::generate().unwrap();
        let cert = authority(name).self_signed(&key).unwrap().pem();
        (cert, key.serialize_pem())
    }

    fn by() -> ImportedBy {
        ImportedBy {
            initiator: "operator:dana".to_owned(),
            epoch: 7,
        }
    }

    #[test]
    fn spec_srca_006_a_stored_root_says_whether_its_import_is_recorded() {
        let secrets = MemorySandboxSecrets::new();
        assert_eq!(stored_root(&secrets).unwrap(), StoredRoot::Absent);
        let (first, first_key) = root("first");
        let (second, second_key) = root("second");
        let one = import_root(&secrets, &first, &first_key, SystemTime::now(), &by()).unwrap();
        assert_eq!(
            stored_root(&secrets).unwrap(),
            StoredRoot::Unrecorded(one.clone())
        );
        let owed = import_root(&secrets, &second, &second_key, SystemTime::now(), &by());
        assert_eq!(owed, Err(ImportError::Unrecorded(one.fingerprint.clone())));
        import_recorded(&secrets, &"0".repeat(64)).unwrap();
        assert_eq!(
            stored_root(&secrets).unwrap(),
            StoredRoot::Unrecorded(one.clone()),
            "a root is not replaced while its record is owed, and a record of another root does not answer for it"
        );
        import_recorded(&secrets, &one.fingerprint).unwrap();
        assert_eq!(stored_root(&secrets).unwrap(), StoredRoot::Recorded);
        let two = import_root(&secrets, &second, &second_key, SystemTime::now(), &by()).unwrap();
        assert_eq!(two.replaced, Some(one.fingerprint));
        import_recorded(&secrets, &two.fingerprint).unwrap();
        assert_eq!(stored_root(&secrets).unwrap(), StoredRoot::Recorded);
        let held = secrets.read(&sandbox_root_ca()).unwrap().unwrap();
        assert!(String::from_utf8_lossy(&held).contains(second_key.lines().nth(1).unwrap()));
        write_test_root(&secrets).unwrap();
        assert_eq!(stored_root(&secrets).unwrap(), StoredRoot::Recorded);
        secrets
            .write(&sandbox_root_ca(), format!("{second_key:?}").as_bytes())
            .unwrap();
        let StoredRoot::Unreadable(why) = stored_root(&secrets).unwrap() else {
            panic!("a row that is not a root is unreadable")
        };
        assert!(!why.contains("PRIVATE KEY"), "{why}");
        import_root(&secrets, &second, &second_key, SystemTime::now(), &by())
            .expect("a row that is not a root is replaced");
    }

    #[tokio::test]
    async fn spec_srca_001_an_imported_root_signs_the_next_workload_certificate() {
        let secrets = Arc::new(MemorySandboxSecrets::new());
        let (cert, key) = root("cell root");
        let imported =
            import_root(secrets.as_ref(), &cert, &key, SystemTime::now(), &by()).unwrap();
        assert_eq!(imported.replaced, None);
        assert_eq!(imported.fingerprint.len(), 64);
        let issuer = SecretWorkloadIssuer::new(secrets);
        super::workload_contract(&issuer, &cert).await;
    }

    #[tokio::test]
    async fn spec_srca_001_importing_again_replaces_the_root_and_names_the_one_replaced() {
        let secrets = Arc::new(MemorySandboxSecrets::new());
        let (first, first_key) = root("first");
        let (second, second_key) = root("second");
        let one = import_root(
            secrets.as_ref(),
            &first,
            &first_key,
            SystemTime::now(),
            &by(),
        )
        .unwrap();
        import_recorded(secrets.as_ref(), &one.fingerprint).unwrap();
        let two = import_root(
            secrets.as_ref(),
            &second,
            &second_key,
            SystemTime::now(),
            &by(),
        )
        .unwrap();
        assert_ne!(one.fingerprint, two.fingerprint);
        assert_eq!(two.replaced, Some(one.fingerprint));
        let issuer = SecretWorkloadIssuer::new(secrets);
        super::workload_contract(&issuer, &second).await;
    }

    #[test]
    fn spec_srca_002_a_root_that_could_not_sign_is_refused_and_nothing_is_written() {
        let secrets = MemorySandboxSecrets::new();
        let kept = write_test_root(&secrets).unwrap();
        let now = SystemTime::now();
        let (cert, key) = root("cell root");
        let (_, other_key) = root("other");

        let ca_key = KeyPair::generate().unwrap();
        let ca = authority("parent");
        let issuer = rcgen::Issuer::from_params(&ca, &ca_key);
        let child_key = KeyPair::generate().unwrap();
        let child = authority("child")
            .signed_by(&child_key, &issuer)
            .unwrap()
            .pem();

        let leaf_key = KeyPair::generate().unwrap();
        let leaf = CertificateParams::new(vec!["leaf.example".to_owned()])
            .unwrap()
            .self_signed(&leaf_key)
            .unwrap()
            .pem();

        let idle_key = KeyPair::generate().unwrap();
        let mut idle = authority("signs nothing");
        idle.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        let idle = idle.self_signed(&idle_key).unwrap().pem();

        let cases: Vec<Case> = vec![
            (
                "an authority that may not sign certificates",
                idle,
                idle_key.serialize_pem(),
                now,
                |error| *error == ImportError::NotAnAuthority,
            ),
            (
                "text around the certificate",
                format!("issued by hand\n{cert}"),
                key.clone(),
                now,
                |error| matches!(error, ImportError::Certificate(_)),
            ),
            (
                "two keys",
                cert.clone(),
                format!("{key}{key}"),
                now,
                |error| matches!(error, ImportError::Key(_)),
            ),
            ("another key", cert.clone(), other_key, now, |error| {
                *error == ImportError::OtherKey
            }),
            (
                "an intermediate",
                child,
                child_key.serialize_pem(),
                now,
                |error| *error == ImportError::NotSelfSigned,
            ),
            ("a leaf", leaf, leaf_key.serialize_pem(), now, |error| {
                *error == ImportError::NotAnAuthority
            }),
            (
                "a root not yet in force",
                cert.clone(),
                key.clone(),
                SystemTime::UNIX_EPOCH + Duration::from_secs(1),
                |error| *error == ImportError::NotInForce,
            ),
            (
                "two certificates",
                format!("{cert}{cert}"),
                key.clone(),
                now,
                |error| matches!(error, ImportError::Certificate(_)),
            ),
            ("no key", cert.clone(), cert.clone(), now, |error| {
                matches!(error, ImportError::Key(_))
            }),
            ("a key as the certificate", key.clone(), key, now, |error| {
                matches!(error, ImportError::Certificate(_))
            }),
        ];
        for (name, cert, key, at, expected) in cases {
            let refused = import_root(&secrets, &cert, &key, at, &by()).unwrap_err();
            assert!(expected(&refused), "{name}: {refused:?}");
        }
        let held = secrets.read(&sandbox_root_ca()).unwrap().unwrap();
        assert!(String::from_utf8_lossy(&held).contains(kept.trim_end().lines().nth(1).unwrap()));
    }
}
