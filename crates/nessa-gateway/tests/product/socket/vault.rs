use super::*;
use nessa_gateway_machines::local_vault::{
    KeptVault, LegacyGithubMigration, Migration, MigrationSnapshot, VaultArea,
};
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
fn composed(root: &std::path::Path) -> KeptVault {
    let vault = Vault::new(
        Arc::new(EncryptedFileVault::new(
            root.join("vault"),
            Arc::new(OsEntropy),
        )),
        Arc::new(FileAudit::new(root.join("audit"), Arc::new(Time))),
        Arc::new(Time),
    );
    KeptVault {
        vault,
        migration: Arc::new(LegacyGithubMigration::new(
            root.to_path_buf(),
            Err(nessa_vault::application::SecretUnavailable::Unavailable),
            Err(nessa_vault::application::SecretUnavailable::Unavailable),
        )),
    }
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
async fn vault_exists_without_agents_and_only_its_own_socket_close_seals_it() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    let root = tempfile::tempdir().unwrap();
    let routes = composed(root.path());
    let (state, _) = fixture(MembershipRole::Admin);
    let state = holding_a_vault(state, &routes);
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
fn holding_a_vault(state: ProductRouteState, kept: &KeptVault) -> ProductRouteState {
    let area = VaultArea::new(Some(kept.clone()), state.accounts.github.clone(), None);
    state
        .with_areas(area.routes())
        .with_connection_work(nessa_gateway_frame::OnConnections::default().and("vault", area))
}
async fn connect(
    routes: &KeptVault,
    role: MembershipRole,
) -> (TestPeer, tokio::task::JoinHandle<()>) {
    let (state, _) = fixture(role);
    let state = holding_a_vault(state, routes);
    let session = authenticate(&state).await;
    let (socket, peer) = test_socket(None);
    (peer, tokio::spawn(run_authenticated(socket, state, session)))
}


#[tokio::test]
async fn spec_vaultshort_012_wire_refused() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    let root = tempfile::tempdir().unwrap();
    let routes = composed(root.path());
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
    let state = holding_a_vault(state, &routes);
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
impl Migration for UnfinishedMigration {
    fn capture(
        &self,
    ) -> Result<Box<dyn MigrationSnapshot>, nessa_vault::domain::Failure>
    {
        let missing = self.0.load(std::sync::atomic::Ordering::SeqCst);
        Ok(Box::new(Sources(if missing {
            vec![nessa_vault::domain::EntryName::new("never-moved").unwrap()]
        } else {
            Vec::new()
        })))
    }
}
impl MigrationSnapshot for Sources {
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
    let routes = KeptVault {
        vault: vault.clone(),
        migration: migration.clone(),
    };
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
    let github = nessa_gateway_work::github::GithubArea {
        github: Some(nessa_gateway_work::github::Github {
            connections: connections.clone(),
            install_url: "https://github.com/apps/test/installations/new".into(),
            live: None,
        }),
        vault: Some(Arc::new(nessa_gateway_work::github::GithubVaultAccess(
            routes.vault.clone(),
        ))),
        clock: state.clock.clone(),
    };
    let state = holding_a_vault(state.with_github(connections.clone()), &routes);
    let state = state.with_areas(github.routes());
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
async fn an_in_flight_old_unlock_cannot_disable_live_events_of_the_new_one() {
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
    let live = crate::github_relay::application::LiveEvents::new(Arc::new(Connected), store.clone());
    admission.arm();
    let entered = admission.entered.notified();
    let generation = vault_routes.vault.unlocked_generation().unwrap();
    let mut pending = Box::pin(live.set(generation, false, "owner", false));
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
    admission.release();
    assert_eq!(pending.await, Err(RelayFailure::VaultLocked));
    assert_eq!(store.bindings().await.unwrap(), vec![selected]);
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

#[derive(Default)]
struct Opened(std::sync::Mutex<Vec<bool>>);

impl nessa_gateway_machines::local_vault::OnVaultOpened for Opened {
    fn opened(&self, lease: nessa_vault::application::Lease) {
        self.0.lock().unwrap().push(lease.is_active());
    }
}

#[tokio::test]
async fn whoever_reads_the_vault_is_told_each_time_it_opens_and_only_then() {
    let _fixture_capacity = VAULT_FIXTURE_CAPACITY.lock().await;
    let root = tempfile::tempdir().unwrap();
    let (state, _) = fixture(MembershipRole::Admin);
    let opened = Arc::new(Opened::default());
    let area = VaultArea::new(Some(composed(root.path())), None, Some(opened.clone()));
    let state = state
        .with_areas(area.routes())
        .with_connection_work(nessa_gateway_frame::OnConnections::default().and("vault", area));
    let session = authenticate(&state).await;
    let (socket, mut peer) = test_socket(None);
    let task = tokio::spawn(run_authenticated(socket, state, session));
    let right = json!({"passphrase": "correct horse battery staple"});
    let wrong = json!({"passphrase": "another horse battery staple"});
    let told = || opened.0.lock().unwrap().len();
    for (method, params, times) in [
        ("vault.status", json!({}), 0),
        ("vault.setup", right.clone(), 1),
        ("vault.status", json!({}), 1),
        ("vault.lock", json!({}), 1),
        ("vault.unlock", wrong, 1),
        ("vault.unlock", right, 2),
    ] {
        ask(&mut peer, method, method, params).await;
        assert_eq!(told(), times, "{method}");
    }
    assert_eq!(*opened.0.lock().unwrap(), [true, true]);
    drop(peer);
    task.await.unwrap();
}
