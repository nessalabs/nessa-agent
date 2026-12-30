use super::*;

#[test]
fn the_egress_certificate_lasts_a_day_unless_a_setting_names_another_length() {
    assert_eq!(
        server_certificate_ttl(None).unwrap(),
        SERVER_CERTIFICATE_TTL
    );
    assert_eq!(
        server_certificate_ttl(Some("90".into())).unwrap(),
        Duration::from_secs(90)
    );
    for refused in ["0", "59", "604801", "a day"] {
        assert!(
            server_certificate_ttl(Some(refused.into())).is_err(),
            "{refused}"
        );
    }
}

#[test]
fn workload_roots_include_retiring_root_for_24h_then_drop_it() {
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::{Duration, UNIX_EPOCH};

    #[derive(Default)]
    struct MemorySecrets(Mutex<HashMap<(String, String), Vec<u8>>>);
    impl SandboxSecrets for MemorySecrets {
        fn read(
            &self,
            at: &nessa_sandbox::domain::SecretRef,
        ) -> Result<Option<zeroize::Zeroizing<Vec<u8>>>, nessa_sandbox::application::SecretError>
        {
            Ok(self
                .0
                .lock()
                .unwrap()
                .get(&(at.scope.clone(), at.name.clone()))
                .cloned()
                .map(zeroize::Zeroizing::new))
        }
        fn write(
            &self,
            at: &nessa_sandbox::domain::SecretRef,
            value: &[u8],
        ) -> Result<(), nessa_sandbox::application::SecretError> {
            self.0
                .lock()
                .unwrap()
                .insert((at.scope.clone(), at.name.clone()), value.to_vec());
            Ok(())
        }
        fn delete(
            &self,
            at: &nessa_sandbox::domain::SecretRef,
        ) -> Result<(), nessa_sandbox::application::SecretError> {
            self.0
                .lock()
                .unwrap()
                .remove(&(at.scope.clone(), at.name.clone()));
            Ok(())
        }
    }

    let secrets = MemorySecrets::default();
    let t0 = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    let old_pem = "-----BEGIN CERTIFICATE-----\nOLDROOT\n-----END CERTIFICATE-----";
    let new_pem = "-----BEGIN CERTIFICATE-----\nNEWROOT\n-----END CERTIFICATE-----";

    record_retiring_root(&secrets, old_pem, t0);

    // Within 24h window: both new and retiring roots are trusted.
    let during = trusted_workload_roots(&secrets, new_pem, t0 + Duration::from_secs(3600));
    assert!(during.contains("NEWROOT"));
    assert!(during.contains("OLDROOT"));

    // After 24h window: only the new root is trusted.
    let after = trusted_workload_roots(
        &secrets,
        new_pem,
        t0 + Duration::from_secs(RETIRING_ROOT_GRACE_SECS + 1),
    );
    assert!(after.contains("NEWROOT"));
    assert!(!after.contains("OLDROOT"));
}

#[cfg(unix)]
struct LocalRun {
    _directory: tempfile::TempDir,
    base_url: String,
    ledger: SqlStore,
    tasks: nessa_deployment::infrastructure::TermTasks,
}

#[cfg(unix)]
impl LocalRun {
    async fn start() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let namespace = directory.path().join("namespace");
        let auth = namespace.join("auth");
        nessa_local_storage::create_directory(&auth).unwrap();
        let config = Environment::load(
            &crate::env::MockEnv::new()
                .set("NESSA_STAGE", "ci")
                .set("NESSA_DATA_DIR", namespace.to_str().unwrap()),
        )
        .unwrap();
        SqlStore::sqlite(
            &auth.join(super::super::leader::SECRETS.file()),
            nessa_secrets::infrastructure::SQL_SCHEMA,
            Epoch::FIRST,
        )
        .unwrap();
        let tasks = nessa_deployment::infrastructure::TermTasks::new();
        let base_url = serve_local(&config, &tasks, Arc::new(NoRefusalWatch))
            .unwrap()
            .unwrap()
            .base_url;
        let ledger = SqlStore::sqlite(
            &gateway_env::egress_ledger(config.namespace().unwrap()),
            SCHEMA,
            Epoch::FIRST,
        )
        .unwrap();
        Self {
            _directory: directory,
            base_url,
            ledger,
            tasks,
        }
    }

    fn hold(&self) -> (String, i64) {
        self.ledger
            .write(|tx| {
                let row = tx.query_one(
                    "SELECT holder, until_ms FROM egress_holder WHERE singleton",
                    nessa_data::params![],
                )?;
                Ok::<_, nessa_data::SqlError>((row.get(0)?, row.get(1)?))
            })
            .unwrap()
    }

    fn sleep_past_the_hold(&self) {
        self.ledger
            .write(|tx| {
                tx.execute(
                    "UPDATE egress_holder SET until_ms = 1 WHERE singleton",
                    nessa_data::params![],
                )
            })
            .unwrap();
    }

    async fn holder_other_than(&self, earlier: &str) -> String {
        nessa_timer::clock::timeout(Duration::from_secs(12), async {
            loop {
                let (holder, until) = self.hold();
                if holder != earlier && until > 1 {
                    return holder;
                }
                nessa_timer::clock::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("no new egress term took the ledger")
    }
}

#[cfg(unix)]
#[tokio::test]
async fn the_local_egress_serves_again_after_its_hold_ran_out_while_the_computer_slept() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let run = LocalRun::start().await;
    let first = run.holder_other_than("").await;
    let address = run.base_url.trim_start_matches("http://").to_owned();
    let mut kept = tokio::net::TcpStream::connect(&address).await.unwrap();
    let ask = format!("GET /health HTTP/1.1\r\nHost: {address}\r\n\r\n");
    kept.write_all(ask.as_bytes()).await.unwrap();
    let mut answer = [0u8; 1024];
    assert!(kept.read(&mut answer).await.unwrap() > 0);

    for _ in 0..2 {
        let earlier = run.hold().0;
        run.sleep_past_the_hold();
        run.holder_other_than(&earlier).await;
        let mut again = tokio::net::TcpStream::connect(&address).await.unwrap();
        again.write_all(ask.as_bytes()).await.unwrap();
        let read = nessa_timer::clock::timeout(Duration::from_secs(5), again.read(&mut answer))
            .await
            .unwrap()
            .unwrap();
        assert!(answer[..read].starts_with(b"HTTP/1.1 200"));
    }
    assert_ne!(run.hold().0, first);
    let left = nessa_timer::clock::timeout(Duration::from_secs(5), kept.read(&mut answer))
        .await
        .expect("a connection to the ended egress stays open");
    assert!(matches!(left, Ok(0) | Err(_)));
    run.tasks.end();
}
