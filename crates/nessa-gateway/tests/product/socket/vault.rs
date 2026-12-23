use super::*;
use nessa_vault::{
    application::{Clock as VaultClock, Vault},
    domain::Status,
    infrastructure::{EncryptedFileVault, FileAudit, OsEntropy},
};
// These independent gateway fixtures run the real memory-hard KDF. Share one
// machine's fixture capacity; replies that run the KDF wait VAULT_REPLY;
// concurrency inside a fixture (owner races, cleanup and late replies) remains
// exercised by its own tasks. This is not a production-wide admission policy.
static VAULT_FIXTURE_CAPACITY: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

struct Time;
impl VaultClock for Time {
    fn seconds(&self) -> u64 {
        0
    }
}
fn composed(root: &std::path::Path) -> Arc<crate::product::VaultRoutes> {
    let vault = Vault::new(
        Arc::new(EncryptedFileVault::new(
            root.join("vault"),
            Arc::new(OsEntropy),
        )),
        Arc::new(FileAudit::new(root.join("audit"), Arc::new(Time))),
        Arc::new(Time),
    );
    Arc::new(crate::product::VaultRoutes {
        key_store: Default::default(),
        vault,
        migration: Arc::new(crate::vault::infrastructure::LegacyGithubMigration::new(
            root.to_path_buf(),
            Err(nessa_vault::application::SecretUnavailable::Unavailable),
            Err(nessa_vault::application::SecretUnavailable::Unavailable),
        )),
    })
}
/// How long one vault reply may take. A create, unlock or passphrase change
/// runs the real memory-hard KDF before it answers: about half a second on a CI
/// runner alone, and over TestPeer's one-second deadline when the runner's other
/// test binaries share its cores. This still ends a hung fixture.
const VAULT_REPLY: Duration = Duration::from_secs(10);

async fn ask(peer: &mut TestPeer, id: &str, method: &str, params: Value) -> Value {
    peer.input
        .send(Ok(Message::Text(
            json!({"type":"req","id":id,"method":method,"params":params})
                .to_string()
                .into(),
        )))
        .unwrap();
    loop {
        let message = timeout(VAULT_REPLY, peer.output.recv())
            .await
            .expect("a vault reply within its KDF budget")
            .expect("the socket stays open");
        let Message::Text(text) = message else {
            panic!("response")
        };
        let value: Value = serde_json::from_str(&text).unwrap();
        if value["type"] == "res" && value["id"] == id {
            return value;
        }
    }
}
#[tokio::test]
async fn passphrase_change_requires_the_live_owner_and_seals_before_explicit_reunlock() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    let root = tempfile::tempdir().unwrap();
    let routes = composed(root.path());
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state.with_vault(routes.clone());
    let session = authenticate(&state).await;
    let (socket, mut owner) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state.clone(), session));
    let old = "old synthetic passphrase for socket rotation";
    let new = "replacement synthetic passphrase for socket rotation";
    assert_eq!(
        ask(&mut owner, "1", "vault.setup", json!({"passphrase":old})).await["payload"]["state"],
        "unlocked"
    );
    let name = nessa_vault::domain::EntryName::new("synthetic-credential").unwrap();
    routes
        .vault
        .write(&name, b"generated-synthetic-value")
        .unwrap();
    let bytes = std::fs::read(root.path().join("vault/entries.enc")).unwrap();
    let session = authenticate(&state).await;
    let (socket, mut foreign) = test_socket(None);
    let foreign_task = tokio::spawn(run_authenticated(socket, state, session));
    assert_eq!(
        ask(
            &mut foreign,
            "2",
            "vault.changePassphrase",
            json!({"passphrase":new})
        )
        .await["error"]["code"],
        "vault_session_owned"
    );
    assert_eq!(routes.vault.status(), Ok(Status::Unlocked));
    assert_eq!(
        std::fs::read(root.path().join("vault/entries.enc")).unwrap(),
        bytes
    );
    assert_eq!(
        ask(
            &mut owner,
            "3",
            "vault.changePassphrase",
            json!({"passphrase":"aaaaaaaaaaaaaaa"})
        )
        .await["error"]["code"],
        "vault_passphrase_policy"
    );
    assert_eq!(routes.vault.status(), Ok(Status::Unlocked));
    assert_eq!(
        ask(
            &mut owner,
            "4",
            "vault.changePassphrase",
            json!({"passphrase":new})
        )
        .await["payload"]["state"],
        "locked"
    );
    assert_eq!(routes.vault.status(), Ok(Status::Locked));
    assert!(routes.vault.read(&name).is_err());
    assert_eq!(
        ask(
            &mut owner,
            "5",
            "vault.changePassphrase",
            json!({"passphrase":new})
        )
        .await["error"]["code"],
        "vault_locked"
    );
    assert_eq!(
        ask(&mut owner, "6", "vault.unlock", json!({"passphrase":old})).await["error"]["code"],
        "vault_wrong_passphrase"
    );
    assert_eq!(
        ask(&mut owner, "7", "vault.unlock", json!({"passphrase":new})).await["payload"]["state"],
        "unlocked"
    );
    assert_eq!(
        routes.vault.read(&name).unwrap().unwrap().as_slice(),
        b"generated-synthetic-value"
    );
    drop(owner);
    drop(foreign);
    tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), foreign_task)
        .await
        .unwrap()
        .unwrap();
}
#[tokio::test]
async fn vault_exists_without_agents_and_only_its_own_socket_close_seals_it() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    let root = tempfile::tempdir().unwrap();
    let routes = composed(root.path());
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state.with_vault(routes.clone());
    let session = authenticate(&state).await;
    let (socket, mut first) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state.clone(), session));
    assert_eq!(
        ask(&mut first, "1", "vault.status", json!({})).await["payload"]["state"],
        "unconfigured"
    );
    assert_eq!(
        ask(
            &mut first,
            "2",
            "vault.setup",
            json!({"passphrase":"long disposable test passphrase"})
        )
        .await["payload"]["state"],
        "unlocked"
    );
    let session = authenticate(&state).await;
    let (socket, mut other) = test_socket(None);
    let other_task = tokio::spawn(run_authenticated(socket, state, session));
    assert_eq!(
        ask(
            &mut other,
            "3",
            "vault.unlock",
            json!({"passphrase":"long disposable test passphrase"})
        )
        .await["error"]["code"],
        "vault_session_owned"
    );
    drop(other);
    tokio::time::timeout(Duration::from_secs(5), other_task)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(routes.vault.status(), Ok(Status::Unlocked));
    drop(first);
    tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(routes.vault.status(), Ok(Status::Locked));
}
fn with_key_store(
    root: &std::path::Path,
    keys: &Arc<nessa_vault::test_support::StandInDeviceKeys>,
) -> Arc<crate::product::VaultRoutes> {
    Arc::new(crate::product::VaultRoutes {
        key_store: Default::default(),
        vault: Vault::new(
            Arc::new(
                EncryptedFileVault::new(root.join("vault"), Arc::new(OsEntropy))
                    .with_recovery(keys.clone(), Arc::new(Time)),
            ),
            Arc::new(FileAudit::new(root.join("audit"), Arc::new(Time))),
            Arc::new(Time),
        ),
        migration: composed(root).migration.clone(),
    })
}
async fn connect(
    routes: &Arc<crate::product::VaultRoutes>,
    role: MembershipRole,
) -> (TestPeer, tokio::task::JoinHandle<()>) {
    let (state, _) = fixture(role);
    let state = state.with_vault(routes.clone());
    let session = authenticate(&state).await;
    let (socket, peer) = test_socket(None);
    (peer, tokio::spawn(run_authenticated(socket, state, session)))
}

#[tokio::test]
async fn spec_vaultshort_012_wire_lifecycle() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    let root = tempfile::tempdir().unwrap();
    let keys = Arc::new(nessa_vault::test_support::StandInDeviceKeys::default());
    let routes = with_key_store(root.path(), &keys);
    let (mut window, task) = connect(&routes, MembershipRole::Admin).await;
    let four = json!({"passphrase":"7391"});
    assert_eq!(
        ask(&mut window, "1", "vault.status", json!({})).await["payload"],
        json!({"state":"unconfigured","shortPassword":true,"retryAfterSeconds":0})
    );
    assert_eq!(
        ask(&mut window, "2", "vault.setup", four.clone()).await["error"]["code"],
        "vault_recovery_code_needed"
    );
    let made = ask(&mut window, "3", "vault.makeRecoveryCode", json!({})).await;
    let code = made["payload"]["code"].as_str().unwrap().to_owned();
    assert_eq!(
        ask(&mut window, "4", "vault.confirmRecoveryCode", json!({"code":"typo"})).await["error"]
            ["code"],
        "vault_recovery_code_invalid"
    );
    assert_eq!(
        ask(
            &mut window,
            "5",
            "vault.confirmRecoveryCode",
            json!({"code":code.to_lowercase()})
        )
        .await["payload"]["state"],
        "unconfigured"
    );
    let open = json!({
        "state":"unlocked","shortPassword":true,"retryAfterSeconds":0,
        "recoveryCodeSetAt":1793030400000u64
    });
    assert_eq!(
        ask(&mut window, "6", "vault.setup", four.clone()).await["payload"],
        open
    );
    drop(window);
    task.await.unwrap();

    let restarted = with_key_store(root.path(), &keys);
    let (mut window, task) = connect(&restarted, MembershipRole::Admin).await;
    assert_eq!(
        ask(&mut window, "1", "vault.unlock", four.clone()).await["payload"],
        open
    );
    drop(window);
    task.await.unwrap();

    keys.wipe();
    let (mut window, task) = connect(&restarted, MembershipRole::Admin).await;
    assert_eq!(
        ask(&mut window, "1", "vault.unlock", four).await["error"]["code"],
        "vault_device_key_missing"
    );
    assert_eq!(
        ask(
            &mut window,
            "2",
            "vault.unlockWithRecoveryCode",
            json!({"code":code})
        )
        .await["payload"],
        open
    );
    assert_eq!(
        ask(&mut window, "3", "vault.makeRecoveryCode", json!({})).await["error"]["code"],
        "vault_password_change_needed"
    );
    drop(window);
    task.await.unwrap();

    let mut kept = Vec::new();
    let mut folders = vec![root.path().to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                kept.extend(std::fs::read(path).unwrap());
            }
        }
    }
    let kept = String::from_utf8_lossy(&kept).to_uppercase();
    assert!(kept.contains("RECOVERY_CODE_MADE"));
    assert!(!kept.contains(&code) && !kept.contains(&code.replace('-', "")));
}

struct UnreadableOldStore;
impl crate::vault::application::Migration for UnreadableOldStore {
    fn capture(
        &self,
    ) -> Result<Box<dyn crate::vault::application::MigrationSnapshot>, nessa_vault::domain::Failure>
    {
        Err(nessa_vault::domain::Failure::MigrationUnavailable)
    }
}

#[tokio::test]
async fn spec_vaultshort_009_an_unfinished_import_does_not_hold_up_the_recovery_code() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    let root = tempfile::tempdir().unwrap();
    let keys = Arc::new(nessa_vault::test_support::StandInDeviceKeys::default());
    let mut routes = with_key_store(root.path(), &keys);
    let four = json!({"passphrase":"7391"});
    let (mut window, task) = connect(&routes, MembershipRole::Admin).await;
    let made = ask(&mut window, "1", "vault.makeRecoveryCode", json!({})).await;
    let code = json!({"code":made["payload"]["code"]});
    ask(&mut window, "2", "vault.confirmRecoveryCode", code.clone()).await;
    assert_eq!(
        ask(&mut window, "3", "vault.setup", four.clone()).await["payload"]["state"],
        "unlocked"
    );
    drop(window);
    task.await.unwrap();

    Arc::get_mut(&mut routes).unwrap().migration = Arc::new(UnreadableOldStore);
    let (mut window, task) = connect(&routes, MembershipRole::Admin).await;
    assert_eq!(
        ask(&mut window, "1", "vault.unlock", four).await["error"]["code"],
        "vault_migration_unavailable"
    );
    assert_eq!(
        ask(&mut window, "2", "vault.unlockWithRecoveryCode", code).await["payload"]["state"],
        "unlocked"
    );
    drop(window);
    task.await.unwrap();
}

#[tokio::test]
async fn a_stalled_key_store_offers_no_short_password_and_holds_up_nothing() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    use nessa_vault::test_support::{KeyStoreMood, StandInDeviceKeys};
    let root = tempfile::tempdir().unwrap();
    let keys = Arc::new(StandInDeviceKeys::default());
    let routes = with_key_store(root.path(), &keys);
    let (mut window, task) = connect(&routes, MembershipRole::Admin).await;
    keys.feels(KeyStoreMood::Slow);
    let long = json!({"passphrase":"long disposable test passphrase"});
    for (method, params, state) in [
        ("vault.setup", long.clone(), "unlocked"),
        ("vault.lock", json!({}), "locked"),
        ("vault.unlock", long, "unlocked"),
    ] {
        let reply = ask(&mut window, method, method, params).await;
        assert_eq!(reply["payload"]["state"], state);
        assert_eq!(reply["payload"]["shortPassword"], false);
    }
    keys.feels(KeyStoreMood::Working);
    assert_eq!(
        ask(&mut window, "again", "vault.status", json!({})).await["payload"]["shortPassword"],
        true
    );
    drop(window);
    task.await.unwrap();
}

#[tokio::test]
async fn a_wrong_run_of_passwords_tells_every_window_how_long_to_wait() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    let root = tempfile::tempdir().unwrap();
    let routes = composed(root.path());
    let (mut window, task) = connect(&routes, MembershipRole::Admin).await;
    let right = json!({"passphrase":"long disposable test passphrase"});
    ask(&mut window, "1", "vault.setup", right.clone()).await;
    ask(&mut window, "2", "vault.lock", json!({})).await;
    for _ in 0..nessa_vault::contract::FAILED_ATTEMPTS {
        assert_eq!(
            ask(&mut window, "3", "vault.unlock", json!({"passphrase":"wrong"})).await["error"]
                ["code"],
            "vault_wrong_passphrase"
        );
    }
    let (mut other, other_task) = connect(&routes, MembershipRole::Admin).await;
    assert_eq!(
        ask(&mut other, "1", "vault.unlock", right).await["error"]["code"],
        "vault_cooldown"
    );
    assert_eq!(
        ask(&mut other, "2", "vault.status", json!({})).await["payload"],
        json!({
            "state":"locked","shortPassword":false,
            "retryAfterSeconds":nessa_vault::contract::COOLDOWN_SECONDS
        })
    );
    drop((window, other));
    task.await.unwrap();
    other_task.await.unwrap();
}

#[tokio::test]
async fn spec_vaultshort_012_wire_refused() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    let root = tempfile::tempdir().unwrap();
    let keys = Arc::new(nessa_vault::test_support::StandInDeviceKeys::default());
    let routes = with_key_store(root.path(), &keys);
    let (mut member, task) = connect(&routes, MembershipRole::Member).await;
    for (method, params) in [
        ("vault.makeRecoveryCode", json!({})),
        ("vault.confirmRecoveryCode", json!({"code":"anything"})),
        ("vault.unlockWithRecoveryCode", json!({"code":"anything"})),
    ] {
        assert_eq!(
            ask(&mut member, method, method, params).await["error"]["code"],
            "forbidden",
            "{method}"
        );
    }
    drop(member);
    task.await.unwrap();
    assert!(!root.path().join("audit").exists());
}
#[tokio::test]
async fn ordinary_credential_without_manage_permission_cannot_initialize_storage() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    let root = tempfile::tempdir().unwrap();
    let routes = composed(root.path());
    let (state, _) = fixture(MembershipRole::Member);
    let state = state.with_vault(routes.clone());
    let session = authenticate(&state).await;
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state, session));
    assert_eq!(
        ask(
            &mut peer,
            "1",
            "vault.setup",
            json!({"passphrase":"long disposable test passphrase"})
        )
        .await["error"]["code"],
        "forbidden"
    );
    assert_eq!(routes.vault.status(), Ok(Status::Unconfigured));
    drop(peer);
    task.await.unwrap();
}

impl nessa_vault::application::ObservationClock for Time {
    fn unix_millis(&self) -> Result<u64, nessa_vault::domain::Failure> {
        Ok(1793030400000)
    }
}

struct LockAudit {
    file: FileAudit,
    fail: std::sync::atomic::AtomicBool,
}
impl nessa_vault::application::Audit for LockAudit {
    fn record(
        &self,
        record: &nessa_vault::application::AuditRecord,
    ) -> Result<(), nessa_vault::domain::Failure> {
        if record.action == "lock" && self.fail.load(std::sync::atomic::Ordering::SeqCst) {
            Err(nessa_vault::domain::Failure::AuditUnavailable)
        } else {
            nessa_vault::application::Audit::record(&self.file, record)
        }
    }
}
#[derive(Default)]
struct GithubEvidence(
    std::sync::Mutex<Vec<nessa_github_access::GithubAuditRecord>>,
    std::sync::atomic::AtomicBool,
);
#[async_trait::async_trait]
impl nessa_github_access::GithubAudit for GithubEvidence {
    async fn record(
        &self,
        record: &nessa_github_access::GithubAuditRecord,
    ) -> Result<(), nessa_github_access::AuditUnavailable> {
        self.record_cleanup(record)
    }
    fn record_cleanup(
        &self,
        record: &nessa_github_access::GithubAuditRecord,
    ) -> Result<(), nessa_github_access::AuditUnavailable> {
        self.0.lock().unwrap().push(record.clone());
        assert!(
            !self.1.load(std::sync::atomic::Ordering::SeqCst),
            "synthetic cleanup audit panic"
        );
        Ok(())
    }
}
struct PendingGithub;
#[async_trait::async_trait]
impl nessa_github::application::GithubApi for PendingGithub {
    async fn read_repository(
        &self,
        _: &nessa_github::domain::AccessToken,
        _: &nessa_github::domain::GithubRepository,
        _: nessa_github::domain::GithubReadKind,
        _: Option<&str>,
    ) -> nessa_github::application::GithubResponse {
        panic!("locked attempt must not read repository")
    }

    async fn request_device_code(
        &self,
    ) -> Result<
        nessa_github::application::DeviceAuthorization,
        nessa_github::application::ApiFailure,
    > {
        Ok(nessa_github::application::DeviceAuthorization {
            device_code: nessa_github::application::DeviceCode("disposable".into()),
            user_code: "DISPOSABLE".into(),
            verification_uri: "https://github.com/login/device".into(),
            expires_in: Duration::from_secs(900),
            interval: Duration::from_secs(5),
        })
    }
    async fn poll(
        &self,
        _: &nessa_github::application::DeviceCode,
    ) -> Result<nessa_github::application::PollAnswer, nessa_github::application::ApiFailure>
    {
        panic!("locked attempt must not poll")
    }
    async fn account(
        &self,
        _: &nessa_github::domain::AccessToken,
    ) -> Result<nessa_github::domain::GithubAccount, nessa_github::application::ApiFailure> {
        panic!("locked attempt must not fetch account")
    }
}
#[tokio::test]
async fn a_failed_lock_audit_still_retires_github_with_attributed_evidence() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    assert_failed_seal_retires_github(
        "vault.lock",
        json!({}),
        "vault_audit_unavailable",
        SealFailure::KeyAudit,
    )
    .await;
}
#[tokio::test]
async fn a_failed_passphrase_change_sealing_audit_still_retires_github() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    assert_failed_seal_retires_github(
        "vault.changePassphrase",
        json!({"passphrase":"replacement synthetic vault passphrase"}),
        "vault_change_unchanged_audit_unavailable",
        SealFailure::KeyAudit,
    )
    .await;
}
#[tokio::test]
async fn a_panicked_passphrase_change_still_retires_github() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    assert_failed_seal_retires_github(
        "vault.changePassphrase",
        json!({"passphrase":"replacement synthetic vault passphrase"}),
        "vault_change_not_confirmed",
        SealFailure::RepositoryPanic,
    )
    .await;
}
#[tokio::test]
async fn a_vault_locked_because_opening_it_could_not_finish_still_retires_github() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    assert_failed_seal_retires_github(
        "vault.unlock",
        json!({"passphrase":"disposable long vault passphrase"}),
        "vault_migration_unavailable",
        SealFailure::Migration,
    )
    .await;
}
#[derive(Default)]
struct UnfinishedMigration(std::sync::atomic::AtomicBool);
struct Sources(Vec<nessa_vault::domain::EntryName>);
impl crate::vault::application::Migration for UnfinishedMigration {
    fn capture(
        &self,
    ) -> Result<Box<dyn crate::vault::application::MigrationSnapshot>, nessa_vault::domain::Failure>
    {
        let missing = self.0.load(std::sync::atomic::Ordering::SeqCst);
        Ok(Box::new(Sources(if missing {
            vec![nessa_vault::domain::EntryName::new("never-moved").unwrap()]
        } else {
            Vec::new()
        })))
    }
}
impl crate::vault::application::MigrationSnapshot for Sources {
    fn entries(&self) -> &[(nessa_vault::domain::EntryName, nessa_vault::domain::Secret)] {
        &[]
    }
    fn required(&self) -> &[nessa_vault::domain::EntryName] {
        &self.0
    }
    fn retire(&self) -> Result<(), nessa_vault::domain::Failure> {
        Ok(())
    }
}
#[derive(Clone, Copy)]
enum SealFailure {
    KeyAudit,
    Migration,
    RepositoryPanic,
    CleanupPanic(nessa_vault::domain::ChangePublication),
}
#[tokio::test]
async fn a_cleanup_panic_preserves_the_known_passphrase_publication() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    use nessa_vault::domain::{ChangePublication, Failure};
    for (publication, code) in [
        (
            ChangePublication::Committed,
            "vault_changed_audit_unavailable",
        ),
        (
            ChangePublication::Unchanged(Failure::Unavailable),
            "vault_change_unchanged_audit_unavailable",
        ),
    ] {
        assert_failed_seal_retires_github(
            "vault.changePassphrase",
            json!({"passphrase":"replacement synthetic vault passphrase"}),
            code,
            SealFailure::CleanupPanic(publication),
        )
        .await;
    }
}
async fn assert_failed_seal_retires_github(
    method: &str,
    params: Value,
    refusal: &str,
    fault: SealFailure,
) {
    let panic_repository = matches!(fault, SealFailure::RepositoryPanic);
    use nessa_github_access::{EndCause, GithubAuditEvent};
    let root = tempfile::tempdir().unwrap();
    let audit = Arc::new(LockAudit {
        file: FileAudit::new(root.path().join("audit"), Arc::new(Time)),
        fail: std::sync::atomic::AtomicBool::new(false),
    });
    let repository: Arc<dyn nessa_vault::application::Repository> =
        if !matches!(fault, SealFailure::KeyAudit | SealFailure::Migration) {
            Arc::new(ChangeRepository {
                inner: EncryptedFileVault::new(root.path().join("vault"), Arc::new(OsEntropy)),
                publication: match fault {
                    SealFailure::CleanupPanic(value) => value,
                    _ => nessa_vault::domain::ChangePublication::Committed,
                },
                panic: panic_repository,
            })
        } else {
            Arc::new(EncryptedFileVault::new(
                root.path().join("vault"),
                Arc::new(OsEntropy),
            ))
        };
    let vault = Vault::new(repository, audit.clone(), Arc::new(Time));
    let migration = Arc::new(UnfinishedMigration::default());
    let routes = Arc::new(crate::product::VaultRoutes {
        key_store: Default::default(),
        vault: vault.clone(),
        migration: migration.clone(),
    });
    let evidence = Arc::new(GithubEvidence::default());
    let connections = Arc::new(
        nessa_github_access::GithubConnections::load(
            Arc::new(PendingGithub),
            Arc::new(nessa_gateway_work::github::GithubVaultAccess(
                vault.clone(),
            )),
            Arc::new(nessa_gateway_work::github::GithubTokenVault::new(
                root.path().join("github"),
                Arc::new(nessa_vault::application::VaultSecret::new(
                    vault.clone(),
                    nessa_vault::domain::EntryName::new("github-sign-in").unwrap(),
                )),
            )),
            evidence.clone(),
            Arc::new(crate::timer::manual::ManualTimer::default()),
            Arc::new(nessa_gateway_work::github::RunTasks),
        )
        .await,
    );
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state
        .with_vault(routes)
        .with_github(Arc::new(crate::product::GithubRoutes {
            connections,
            install_url: "https://github.com/apps/test/installations/new".into(),
            live: None,
            changes: tokio::sync::Mutex::new(()),
        }));
    let session = authenticate(&state).await;
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state, session));
    assert_eq!(
        ask(
            &mut peer,
            "1",
            "vault.setup",
            json!({"passphrase":"disposable long vault passphrase"})
        )
        .await["ok"],
        true
    );
    assert_eq!(
        ask(&mut peer, "2", "github.connect", json!({})).await["ok"],
        true
    );
    audit.fail.store(
        matches!(fault, SealFailure::KeyAudit),
        std::sync::atomic::Ordering::SeqCst,
    );
    migration.0.store(
        matches!(fault, SealFailure::Migration),
        std::sync::atomic::Ordering::SeqCst,
    );
    evidence.1.store(
        matches!(fault, SealFailure::CleanupPanic(_)),
        std::sync::atomic::Ordering::SeqCst,
    );
    assert_eq!(
        ask(&mut peer, "3", method, params).await["error"]["code"],
        refusal
    );
    if panic_repository {
        assert!(!vault.is_unlocked());
    } else {
        assert_eq!(vault.status(), Ok(Status::Locked));
    }
    {
        let rows = evidence.0.lock().unwrap();
        let ended: Vec<_> = rows
            .iter()
            .filter(|row| {
                matches!(
                    row.event,
                    GithubAuditEvent::ConnectEnded {
                        cause: EndCause::VaultLocked,
                        ..
                    }
                )
            })
            .collect();
        assert_eq!(
            ended.len(),
            1,
            "cleanup must happen even when key audit fails, without a status read triggering it"
        );
        assert_eq!(ended[0].caller, rows[0].caller);
        assert_eq!(ended[0].operation_id, rows[0].operation_id);
    }
    drop(peer);
    task.await.unwrap();
}

#[tokio::test]
async fn a_queued_disconnect_cannot_delete_a_sign_in_restored_by_a_new_unlock() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    use nessa_github_access::GithubTokenStore;
    use nessa_github::domain::{AccessToken, GithubAccount, GithubSignIn, GithubStatus};
    use nessa_vault::application::Caller;
    use nessa_vault::domain::{EntryName, Passphrase};

    let root = tempfile::tempdir().unwrap();
    let vault_routes = composed(root.path());
    let owner = vault_routes.vault.session(
        "github-generation-race".into(),
        Caller {
            principal: "owner".into(),
            credential: "credential".into(),
        },
    );
    let lease = owner.lease();
    let passphrase = "disposable long vault passphrase";
    assert_eq!(
        vault_routes
            .vault
            .create(&lease, Passphrase::new(passphrase.into()).unwrap(), &[]),
        Ok(Status::Unlocked)
    );
    let old_generation = vault_routes.vault.unlocked_generation().unwrap();
    let store = Arc::new(nessa_gateway_work::github::GithubTokenVault::new(
        root.path().join("github"),
        Arc::new(nessa_vault::application::VaultSecret::new(
            vault_routes.vault.clone(),
            EntryName::new("github-sign-in").unwrap(),
        )),
    ));
    let sign_in = GithubSignIn {
        account: GithubAccount {
            id: 7,
            login: "octo".into(),
        },
        token: AccessToken::new("fixture-token".into()).unwrap(),
        refresh_token: None,
    };
    store.save(old_generation, &sign_in).await.unwrap();
    let connections = Arc::new(
        nessa_github_access::GithubConnections::load(
            Arc::new(PendingGithub),
            Arc::new(nessa_gateway_work::github::GithubVaultAccess(
                vault_routes.vault.clone(),
            )),
            store.clone(),
            Arc::new(GithubEvidence::default()),
            Arc::new(crate::timer::manual::ManualTimer::default()),
            Arc::new(nessa_gateway_work::github::RunTasks),
        )
        .await,
    );
    let github = Arc::new(crate::product::GithubRoutes {
        connections: connections.clone(),
        install_url: "https://github.com/apps/test/installations/new".into(),
        live: None,
        changes: tokio::sync::Mutex::new(()),
    });
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state
        .with_vault(vault_routes.clone())
        .with_github(github.clone());
    let session = authenticate(&state).await;

    let held = github.changes.lock().await;
    let frame = RequestFrame::new("old-disconnect", "github.disconnect", &json!({})).unwrap();
    let mut queued = Box::pin(crate::product::github::dispatch(&state, &session, frame));
    assert!(futures_util::poll!(queued.as_mut()).is_pending());

    assert_eq!(vault_routes.vault.lock(&lease), Ok(Status::Locked));
    assert_eq!(
        vault_routes
            .vault
            .unlock(&lease, Passphrase::new(passphrase.into()).unwrap()),
        Ok(Status::Unlocked)
    );
    let new_generation = vault_routes.vault.unlocked_generation().unwrap();
    assert_ne!(old_generation, new_generation);
    connections.restore().await.unwrap();
    assert!(matches!(
        connections.status(),
        GithubStatus::Connected { .. }
    ));
    drop(held);

    let reply = queued.await;
    let nessa_protocol::protocol::OutgoingMessage::Response(response) = reply else {
        panic!("response")
    };
    assert_eq!(
        response.error.as_ref().map(|error| error.code.as_str()),
        Some("vault_locked")
    );
    assert!(matches!(
        connections.status(),
        GithubStatus::Connected { .. }
    ));
    assert_eq!(store.load(new_generation).await.unwrap(), Some(sign_in));
}

#[tokio::test]
async fn an_in_flight_old_unlock_cannot_disable_live_events_or_disconnect_new_selection() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    use crate::github_relay::{
        application::{
            ConnectedGithub, GitHubCredentials, InboxKeySource, LiveSelectionAdmission, RelayStore,
        },
        domain::{Binding, Failure as RelayFailure},
        infrastructure::{SqliteRelayStore, VaultSelectionAdmission},
    };
    use nessa_vault::{application::Caller, domain::Passphrase};
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Condvar, Mutex,
    };

    struct Key;
    impl InboxKeySource for Key {
        fn load(&self) -> Result<Arc<nessa_local_database::DatabaseKey>, RelayFailure> {
            Ok(Arc::new(nessa_local_database::DatabaseKey::new([11; 32])))
        }
    }
    struct Connected;
    #[async_trait::async_trait]
    impl GitHubCredentials for Connected {
        async fn token(&self) -> Result<nessa_github::domain::AccessToken, RelayFailure> {
            Err(RelayFailure::CredentialsUnavailable)
        }
        async fn identify(&self, _: &str) -> Result<Binding, RelayFailure> {
            Err(RelayFailure::CredentialsUnavailable)
        }
    }
    #[async_trait::async_trait]
    impl ConnectedGithub for Connected {
        fn user_id(&self) -> Option<String> {
            Some("11".into())
        }
        async fn repositories(&self) -> Result<Vec<Binding>, RelayFailure> {
            Err(RelayFailure::CredentialsUnavailable)
        }
    }
    struct PausedAdmission {
        inner: VaultSelectionAdmission,
        pause: AtomicBool,
        entered: tokio::sync::Notify,
        released: (Mutex<bool>, Condvar),
    }
    impl PausedAdmission {
        fn arm(&self) {
            *self.released.0.lock().unwrap() = false;
            self.pause.store(true, Ordering::SeqCst);
        }
        fn release(&self) {
            *self.released.0.lock().unwrap() = true;
            self.released.1.notify_one();
        }
    }
    impl LiveSelectionAdmission for PausedAdmission {
        fn commit_in_generation(
            &self,
            generation: u64,
            commit: &mut dyn FnMut() -> Result<(), RelayFailure>,
        ) -> Result<(), RelayFailure> {
            if self.pause.swap(false, Ordering::SeqCst) {
                self.entered.notify_one();
                let mut ready = self.released.0.lock().unwrap();
                while !*ready {
                    ready = self.released.1.wait(ready).unwrap();
                }
            }
            self.inner.commit_in_generation(generation, commit)
        }
    }

    let root = tempfile::tempdir().unwrap();
    let vault_routes = composed(root.path());
    let owner = vault_routes.vault.session(
        "live-selection-race".into(),
        Caller {
            principal: "owner".into(),
            credential: "credential".into(),
        },
    );
    let lease = owner.lease();
    let passphrase = "disposable long vault passphrase";
    assert_eq!(
        vault_routes
            .vault
            .create(&lease, Passphrase::new(passphrase.into()).unwrap(), &[]),
        Ok(Status::Unlocked)
    );
    let admission = Arc::new(PausedAdmission {
        inner: VaultSelectionAdmission(vault_routes.vault.clone()),
        pause: AtomicBool::new(false),
        entered: tokio::sync::Notify::new(),
        released: (Mutex::new(false), Condvar::new()),
    });
    let store = Arc::new(SqliteRelayStore::new(
        root.path().join("private/inbox.sqlite"),
        Arc::new(|| 1_000_000),
        Arc::new(Key),
        admission.clone(),
    ));
    let selected = Binding::new(
        "11".into(),
        "42".into(),
        "nessalabs/nessa-agent".into(),
        uuid::Uuid::new_v4(),
    )
    .unwrap();
    store.bind(&selected, false).await.unwrap();
    let live = Arc::new(crate::github_relay::application::LiveEvents::new(
        Arc::new(Connected),
        store.clone(),
    ));
    let connections = Arc::new(
        nessa_github_access::GithubConnections::load(
            Arc::new(PendingGithub),
            Arc::new(nessa_gateway_work::github::GithubVaultAccess(
                vault_routes.vault.clone(),
            )),
            Arc::new(nessa_gateway_work::github::GithubTokenVault::new(
                root.path().join("github"),
                Arc::new(nessa_vault::application::VaultSecret::new(
                    vault_routes.vault.clone(),
                    nessa_vault::domain::EntryName::new("github-sign-in").unwrap(),
                )),
            )),
            Arc::new(GithubEvidence::default()),
            Arc::new(crate::timer::manual::ManualTimer::default()),
            Arc::new(nessa_gateway_work::github::RunTasks),
        )
        .await,
    );
    let github = Arc::new(crate::product::GithubRoutes {
        connections: connections.clone(),
        install_url: "https://github.com/apps/test/installations/new".into(),
        live: Some(live),
        changes: tokio::sync::Mutex::new(()),
    });
    let (state, _) = fixture(MembershipRole::Admin);
    let state = state.with_vault(vault_routes.clone()).with_github(github);
    let session = authenticate(&state).await;
    for (method, params) in [
        ("github.liveEvents", json!({"enabled":false})),
        ("github.disconnect", json!({})),
    ] {
        admission.arm();
        let entered = admission.entered.notified();
        let frame = RequestFrame::new(method, method, &params).unwrap();
        let mut pending = Box::pin(crate::product::github::dispatch(&state, &session, frame));
        assert!(futures_util::poll!(pending.as_mut()).is_pending());
        tokio::time::timeout(Duration::from_secs(5), entered)
            .await
            .unwrap();
        assert_eq!(vault_routes.vault.lock(&lease), Ok(Status::Locked));
        assert_eq!(
            vault_routes
                .vault
                .unlock(&lease, Passphrase::new(passphrase.into()).unwrap()),
            Ok(Status::Unlocked)
        );
        connections.restore().await.unwrap();
        admission.release();
        let nessa_protocol::protocol::OutgoingMessage::Response(response) = pending.await else {
            panic!("response")
        };
        assert_eq!(
            response.error.as_ref().map(|error| error.code.as_str()),
            Some("vault_locked")
        );
        assert_eq!(store.bindings().await.unwrap(), vec![selected.clone()]);
    }
}

struct ChangeRepository {
    inner: EncryptedFileVault,
    publication: nessa_vault::domain::ChangePublication,
    panic: bool,
}
impl nessa_vault::application::Repository for ChangeRepository {
    nessa_vault::passes_on_recovery!(inner);
    fn configured(&self) -> Result<bool, nessa_vault::domain::Failure> {
        self.inner.configured()
    }
    fn unlock(&self, p: &nessa_vault::domain::Passphrase, device: Option<&nessa_vault::domain::DeviceKey>) -> Result<nessa_vault::domain::VaultKey, nessa_vault::domain::Failure> {
        self.inner.unlock(p, device)
    }
    fn read(
        &self,
        k: &nessa_vault::domain::VaultKey,
        n: &nessa_vault::domain::EntryName,
    ) -> Result<Option<nessa_vault::domain::Secret>, nessa_vault::domain::Failure> {
        self.inner.read(k, n)
    }
    fn write(
        &self,
        k: &nessa_vault::domain::VaultKey,
        n: &nessa_vault::domain::EntryName,
        v: &[u8],
    ) -> Result<(), nessa_vault::domain::Failure> {
        self.inner.write(k, n, v)
    }
    fn delete(
        &self,
        k: &nessa_vault::domain::VaultKey,
        n: &nessa_vault::domain::EntryName,
    ) -> Result<(), nessa_vault::domain::Failure> {
        self.inner.delete(k, n)
    }
    fn change_passphrase(&self, _: &nessa_vault::domain::VaultKey, _: &nessa_vault::domain::Passphrase, _: Option<&nessa_vault::domain::DeviceKey>) -> nessa_vault::domain::ChangePublication {
        assert!(!self.panic, "synthetic repository panic after sealing");
        self.publication
    }
}
struct ChangeAudit {
    inner: FileAudit,
    terminal_fail: bool,
}
impl nessa_vault::application::Audit for ChangeAudit {
    fn record(
        &self,
        row: &nessa_vault::application::AuditRecord,
    ) -> Result<(), nessa_vault::domain::Failure> {
        if self.terminal_fail && row.action == "passphrase_change" && row.result != "requested" {
            return Err(nessa_vault::domain::Failure::AuditUnavailable);
        }
        self.inner.record(row)
    }
}
#[tokio::test]
async fn change_wire_preserves_each_publication_fact_independently_of_audit_failure() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    use nessa_vault::domain::{ChangePublication, Failure, Passphrase};
    for (publication, audit_failed, expected) in [
        (ChangePublication::Committed, false, None),
        (
            ChangePublication::Committed,
            true,
            Some("vault_changed_audit_unavailable"),
        ),
        (
            ChangePublication::Unchanged(Failure::Unavailable),
            false,
            Some("vault_change_unchanged"),
        ),
        (
            ChangePublication::Unchanged(Failure::Unavailable),
            true,
            Some("vault_change_unchanged_audit_unavailable"),
        ),
        (
            ChangePublication::Uncertain(Failure::Unavailable),
            false,
            Some("vault_change_not_confirmed"),
        ),
        (
            ChangePublication::Uncertain(Failure::Unavailable),
            true,
            Some("vault_change_not_confirmed_audit_unavailable"),
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        let vault = Vault::new(
            Arc::new(ChangeRepository {
                inner: EncryptedFileVault::new(root.path().join("vault"), Arc::new(OsEntropy)),
                publication,
                panic: false,
            }),
            Arc::new(ChangeAudit {
                inner: FileAudit::new(root.path().join("audit"), Arc::new(Time)),
                terminal_fail: audit_failed,
            }),
            Arc::new(Time),
        );
        let owner = vault.session(
            "synthetic-owner".into(),
            nessa_vault::application::Caller {
                principal: "owner".into(),
                credential: "surface".into(),
            },
        );
        let lease = owner.lease();
        vault
            .create(
                &lease,
                Passphrase::new("synthetic original vault phrase".into()).unwrap(),
                &[],
            )
            .unwrap();
        let routes = Arc::new(crate::product::VaultRoutes {
            key_store: Default::default(),
            vault: vault.clone(),
            migration: composed(root.path()).migration.clone(),
        });
        let (state, _) = fixture(MembershipRole::Admin);
        let mut state = state.with_vault(routes);
        state.accounts.vault_lease = Some(lease);
        let frame = RequestFrame::new(
            "change",
            "vault.changePassphrase",
            &json!({"passphrase":"synthetic replacement vault phrase"}),
        )
        .unwrap();
        let response = crate::product::vault::dispatch(&state, frame).await;
        let value = serde_json::to_value(response).unwrap();
        match expected {
            Some(code) => assert_eq!(
                value["error"]["code"], code,
                "{publication:?}, audit={audit_failed}"
            ),
            None => assert_eq!(value["payload"]["state"], "locked"),
        }
        assert_eq!(vault.status(), Ok(Status::Locked));
    }
}

#[tokio::test]
async fn nessa_cloud_routes_enforce_cedar_params_and_queued_unlock_generation() {
    use crate::nessa_cloud::{
        application::{
            AuditUnavailable, BundleProblem, CloudAccess, CloudAudit, CloudAuditRecord,
            CloudCallbackListener, CloudConnectionStore, CloudEndpoint, CloudTokenVerifier,
            NessaCloudConnections, PendingCloudCallback, StoreError,
        },
        domain::{
            AdmissionToken, CloudAccount, CloudTier, GatewayPublicKey, SignInProvider,
            VerifiedCloudConnection,
        },
    };
    use async_trait::async_trait;
    use nessa_auth::application::ports::Clock;
    use std::sync::atomic::{AtomicU64, Ordering};
    use tokio::sync::Notify;

    struct ZeroAuthClock;
    impl Clock for ZeroAuthClock {
        fn unix_milliseconds(&self) -> u64 {
            1_750_000_000_000
        }
    }

    struct AtomicGeneration(AtomicU64);
    impl CloudAccess for AtomicGeneration {
        fn generation(&self) -> Option<u64> {
            let gen = self.0.load(Ordering::SeqCst);
            (gen != 0).then_some(gen)
        }
    }

    struct GatedStore {
        saved: std::sync::Mutex<Option<VerifiedCloudConnection>>,
        entered_load: Notify,
        release_load: Notify,
        block_next_load: std::sync::atomic::AtomicBool,
    }

    #[async_trait]
    impl CloudConnectionStore for GatedStore {
        async fn load(
            &self,
            _generation: u64,
        ) -> Result<Option<VerifiedCloudConnection>, StoreError> {
            if self
                .block_next_load
                .swap(false, Ordering::SeqCst)
            {
                self.entered_load.notify_one();
                self.release_load.notified().await;
            }
            Ok(self.saved.lock().unwrap().clone())
        }

        async fn save(
            &self,
            _generation: u64,
            connection: &VerifiedCloudConnection,
        ) -> Result<(), StoreError> {
            *self.saved.lock().unwrap() = Some(connection.clone());
            Ok(())
        }

        async fn delete(&self, _generation: u64) -> Result<(), StoreError> {
            *self.saved.lock().unwrap() = None;
            Ok(())
        }
    }

    struct StaticEndpoint(GatewayPublicKey);
    impl CloudEndpoint for StaticEndpoint {
        fn gateway_public_key(&self) -> GatewayPublicKey {
            self.0
        }
        fn enroll_url(
            &self,
            redirect_uri: &str,
            state: &str,
            sealing: &str,
            provider: Option<SignInProvider>,
        ) -> String {
            let suffix = provider
                .map(|item| format!("&provider={}", item.as_str()))
                .unwrap_or_default();
            format!("https://cloud.nessalabs.ai/desktop/enroll?redirect_uri={redirect_uri}&state={state}&sealing={sealing}{suffix}")
        }
    }

    struct RejectingVerifier;
    impl CloudTokenVerifier for RejectingVerifier {
        fn verify_callback_bundle(
            &self,
            _answer: &[u8],
            _expected_gateway: GatewayPublicKey,
            _now_seconds: u64,
        ) -> Result<VerifiedCloudConnection, BundleProblem> {
            Err(BundleProblem::MalformedJson)
        }
    }

    struct IdlePending;
    #[async_trait]
    impl PendingCloudCallback for IdlePending {
        fn redirect_uri(&self) -> String {
            "http://localhost:43123/nessa-cloud/callback".into()
        }
        async fn arrived(
            &mut self,
        ) -> Option<(
            crate::nessa_cloud::application::CloudCallbackQuery,
            tokio::sync::oneshot::Sender<crate::nessa_cloud::application::CloudCallbackPage>,
        )> {
            std::future::pending().await
        }
    }

    struct StaticCallbacks;
    #[async_trait]
    impl CloudCallbackListener for StaticCallbacks {
        async fn open(&self) -> std::io::Result<Box<dyn PendingCloudCallback>> {
            Ok(Box::new(IdlePending))
        }
    }

    struct CountingAudit(AtomicU64);
    #[async_trait]
    impl CloudAudit for CountingAudit {
        async fn record(&self, _record: &CloudAuditRecord) -> Result<(), AuditUnavailable> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }

    let gateway_key = GatewayPublicKey::from_bytes([7u8; 32]);
    let sample_connection = VerifiedCloudConnection::new(
        CloudAccount::new(
            "user_socket_1".into(),
            Some("octo".into()),
            Some("octo@example.com".into()),
            CloudTier::Free,
            1_800_000_000,
        )
        .unwrap(),
        gateway_key,
        "https://eu1.hooks.nessalabs.ai".into(),
        AdmissionToken::new("a.b".into()).unwrap(),
    )
    .unwrap();

    let access = Arc::new(AtomicGeneration(AtomicU64::new(1)));
    let store = Arc::new(GatedStore {
        saved: std::sync::Mutex::new(Some(sample_connection.clone())),
        entered_load: Notify::new(),
        release_load: Notify::new(),
        block_next_load: std::sync::atomic::AtomicBool::new(false),
    });
    let audit = Arc::new(CountingAudit(AtomicU64::new(0)));
    let connections = Arc::new(NessaCloudConnections::new(
        access.clone(),
        store.clone(),
        Arc::new(StaticEndpoint(gateway_key)),
        Arc::new(RejectingVerifier),
        Arc::new(StaticCallbacks),
        audit.clone(),
        Arc::new(ZeroAuthClock),
    ));

    let (unconfigured_state, authority) = fixture(MembershipRole::Admin);
    let admin_session = authenticate(&unconfigured_state).await;
    let unconfigured_reply = serde_json::to_value(
        crate::product::nessa_cloud::dispatch(
            &unconfigured_state,
            &admin_session,
            RequestFrame::new("u1", "nessaCloud.status", &json!({})).unwrap(),
        )
        .await,
    )
    .unwrap();
    assert_eq!(
        unconfigured_reply["error"]["code"],
        "nessa_cloud_not_configured"
    );

    let state = unconfigured_state.with_nessa_cloud(connections.clone());
    let bad_null = serde_json::to_value(
        crate::product::nessa_cloud::dispatch(
            &state,
            &admin_session,
            RequestFrame::new("bad1", "nessaCloud.signIn", &Value::Null).unwrap(),
        )
        .await,
    )
    .unwrap();
    assert_eq!(bad_null["error"]["code"], "invalid_request");

    let bad_extra = serde_json::to_value(
        crate::product::nessa_cloud::dispatch(
            &state,
            &admin_session,
            RequestFrame::new("bad2", "nessaCloud.signIn", &json!({"extra": true})).unwrap(),
        )
        .await,
    )
    .unwrap();
    assert_eq!(bad_extra["error"]["code"], "invalid_request");

    let sign_in_reply = serde_json::to_value(
        crate::product::nessa_cloud::dispatch(
            &state,
            &admin_session,
            RequestFrame::new("s1", "nessaCloud.signIn", &json!({"provider": "github"})).unwrap(),
        )
        .await,
    )
    .unwrap();
    assert_eq!(sign_in_reply["payload"]["state"], "connected");
    assert_eq!(sign_in_reply["payload"]["signIn"]["state"], "waiting");
    assert_eq!(sign_in_reply["payload"]["signIn"]["provider"], "github");
    assert!(sign_in_reply["payload"]["signIn"]["url"].is_string());
    let own = authority.target_principal.lock().unwrap().insert(
        "credential".into(),
        nessa_auth::domain::PrincipalId::new("colleague").unwrap(),
    );
    let colleague = authenticate(&state).await;
    let seen = crate::product::nessa_cloud::dispatch(
        &state,
        &colleague,
        RequestFrame::new("s2", "nessaCloud.status", &json!({})).unwrap(),
    );
    let seen = serde_json::to_value(seen.await).unwrap();
    assert_eq!(seen["payload"]["signIn"]["state"], "waiting");
    assert!(seen["payload"]["signIn"].get("url").is_none());
    match own {
        Some(own) => authority.target_principal.lock().unwrap().insert("credential".into(), own),
        None => authority.target_principal.lock().unwrap().remove("credential"),
    };

    let cancel_reply = serde_json::to_value(
        crate::product::nessa_cloud::dispatch(
            &state,
            &admin_session,
            RequestFrame::new("c1", "nessaCloud.cancelSignIn", &json!({})).unwrap(),
        )
        .await,
    )
    .unwrap();
    assert!(cancel_reply["payload"]["signIn"].is_null());

    store.block_next_load.store(true, Ordering::SeqCst);
    let state_for_status = state.clone();
    let session_for_status = admin_session.clone();
    let status_task = tokio::spawn(async move {
        crate::product::nessa_cloud::dispatch(
            &state_for_status,
            &session_for_status,
            RequestFrame::new("hold", "nessaCloud.status", &json!({})).unwrap(),
        )
        .await
    });
    store.entered_load.notified().await;

    let audit_before_queued = audit.0.load(Ordering::SeqCst);
    let mut queued_disconnect = Box::pin(crate::product::nessa_cloud::dispatch(
        &state,
        &admin_session,
        RequestFrame::new("old-gen", "nessaCloud.disconnect", &json!({})).unwrap(),
    ));
    assert!(futures_util::poll!(queued_disconnect.as_mut()).is_pending());

    access.0.store(2, Ordering::SeqCst);
    store.release_load.notify_one();
    let _ = status_task.await.unwrap();

    let disconnect_reply = serde_json::to_value(queued_disconnect.await).unwrap();
    assert_eq!(disconnect_reply["error"]["code"], "vault_locked");
    assert_eq!(audit.0.load(Ordering::SeqCst), audit_before_queued);
    assert_eq!(
        store.saved.lock().unwrap().clone(),
        Some(sample_connection)
    );

    let (member_state, _) = fixture(MembershipRole::Member);
    let member_state = member_state.with_nessa_cloud(connections);
    let member_session = authenticate(&member_state).await;
    let (socket, mut peer) = test_socket(None);
    let member_task = tokio::spawn(run_authenticated(socket, member_state, member_session));
    let denied = ask(&mut peer, "m1", "nessaCloud.status", json!({})).await;
    assert_eq!(denied["error"]["code"], "forbidden");
    let denied_hooks = ask(&mut peer, "m2", "nessaCloudHooks.list", json!({})).await;
    assert_eq!(denied_hooks["error"]["code"], "forbidden");
    drop(peer);
    let _ = member_task.await;
}

#[tokio::test]
async fn spec_ndev_055_nessa_cloud_status_names_the_directory_listing_when_connected() {
    use crate::nessa_cloud::directory::application::{DirectoryInputs, NessaCloudDirectory};
    use crate::nessa_cloud::directory_support::{
        cloud, Devices, Listings, Named, Signer, NOW_MS, USER,
    };
    let signed_in = cloud(Some(USER));
    let directory = Arc::new(NessaCloudDirectory::new(DirectoryInputs {
        connections: signed_in.held(),
        store: Arc::new(Listings::default()),
        client: Arc::new(Devices::default()),
        signer: Some(Arc::new(Signer::new())),
        linking: true,
        relay: Some("relay.nessalabs.ai:443".into()),
        machine: Arc::new(Named(std::sync::Mutex::new(Some("Ada’s Mac".into())))),
        platform: "macos",
        devices_url: "https://devices.nessa.page".into(),
        audit: signed_in.audit.clone(),
        clock: signed_in.clock.clone(),
    }));
    let (state, _) = fixture(MembershipRole::Admin);
    let session = authenticate(&state).await;
    let state = state
        .with_nessa_cloud(signed_in.connections.clone())
        .with_nessa_cloud_directory(directory.clone());
    let status = |id: &'static str| {
        let state = state.clone();
        let session = session.clone();
        async move {
            serde_json::to_value(
                crate::product::nessa_cloud::dispatch(
                    &state,
                    &session,
                    RequestFrame::new(id, "nessaCloud.status", &json!({})).unwrap(),
                )
                .await,
            )
            .unwrap()
        }
    };
    assert_eq!(
        status("s1").await["payload"]["directory"],
        json!({"state": "notListed", "reason": "pending"})
    );
    directory.reconcile().await;
    assert_eq!(
        status("s2").await["payload"]["directory"],
        json!({"state": "listed", "listedAtMs": NOW_MS})
    );
}
