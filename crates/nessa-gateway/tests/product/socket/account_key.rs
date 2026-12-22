use super::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;

use async_trait::async_trait;
use nessa_account_key::application::{AccountKeeper, AccountKeys, DeviceView, SignedIn, Upkept, World};
use nessa_account_key::infrastructure::stand_in::{AlwaysTo, Fault, StandInDirectory, StandInKeyService};
use nessa_account_key::infrastructure::{
    os::OsEntropy, sqlite::EncryptedStore, vault_codes::VaultCodes,
};
use nessa_publish::application::{Caller as Publisher, KeyProblem, PageKeys};
use nessa_shared_docs::domain::key_for_room;
use nessa_vault::application::{
    Caller as VaultCaller, Clock as VaultClock, ObservationClock, Session as VaultSession, Vault,
};
use nessa_vault::domain::{Failure, Passphrase, RecoveryCode};
use nessa_vault::infrastructure::{EncryptedFileVault, FileAudit, OsEntropy as VaultEntropy};
use nessa_vault::test_support::StandInDeviceKeys;

use crate::nessa_cloud::account_key::application::{
    DeviceNames, KnownDevices, NamedDevice, NamedKind, ThisDevice,
};
use crate::nessa_cloud::account_key::infrastructure::{
    CloudSignIns, DurableAccountKeyAudit, KeyClock, NoCopies, ReadersNotKnown,
};
use crate::nessa_cloud::application::{
    AuditUnavailable, CloudAudit, CloudAuditEvent, CloudAuditRecord, CloudCaller,
    CloudConnectionStore, CloudConnectionWatcher, NessaCloudConnections,
};
use crate::nessa_cloud::directory::application::DevicesError;
use crate::nessa_cloud::directory_support::{
    config, Named, NoCallbacks, Time, NOW_MS, USER,
};
use crate::nessa_cloud::domain::{
    AccountToken, AdmissionToken, CloudAccount, CloudTier, GatewayPublicKey,
    VerifiedCloudConnection,
};
use crate::nessa_cloud::infrastructure::{
    ConfiguredCloudEndpoint, Ed25519CloudTokenVerifier, NessaCloudVaultAccess,
    VaultCloudConnectionStore,
};
use crate::nessa_cloud::publish::AccountPageKeys;
use crate::product::account_key::the_page_after;
use crate::product::AccountKeyRoutes;

const TOKEN: &str = "account.secret-token";

struct Wall;

impl ObservationClock for Wall {
    fn unix_millis(&self) -> Result<u64, Failure> {
        Ok(NOW_MS)
    }
}

impl VaultClock for Wall {
    fn seconds(&self) -> u64 {
        NOW_MS / 1000
    }
}

#[derive(Default)]
struct Names {
    listed: Mutex<Vec<NamedDevice>>,
    asked: AtomicUsize,
    never_answers: AtomicBool,
    at_list: AtomicBool,
    reached: tokio::sync::Notify,
    go_on: tokio::sync::Notify,
}

#[async_trait]
impl DeviceNames for Names {
    async fn list(&self, _: &VerifiedCloudConnection) -> Result<Vec<NamedDevice>, DevicesError> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if self.never_answers.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        if self.at_list.load(Ordering::SeqCst) {
            self.reached.notify_one();
            self.go_on.notified().await;
        }
        Ok(self.listed.lock().unwrap().clone())
    }
}

fn cloud_caller() -> CloudCaller {
    CloudCaller {
        organization_id: "organization".into(),
        principal_id: "person".into(),
        credential_id: "credential".into(),
    }
}

#[derive(Default)]
struct CloudHistory {
    refuses_the_end: AtomicBool,
    never_answers: AtomicBool,
}

#[async_trait]
impl CloudAudit for CloudHistory {
    async fn record(&self, record: &CloudAuditRecord) -> Result<(), AuditUnavailable> {
        if self.never_answers.load(Ordering::SeqCst) {
            std::future::pending::<()>().await;
        }
        let ends = matches!(record.event, CloudAuditEvent::Disconnected);
        if ends && self.refuses_the_end.load(Ordering::SeqCst) {
            return Err(AuditUnavailable);
        }
        Ok(())
    }
}

struct Computer {
    time: Arc<Time>,
    root: tempfile::TempDir,
    key: GatewayPublicKey,
    vault: Arc<Vault>,
    window: VaultSession,
    connections: Arc<NessaCloudConnections>,
    cloud_audit: Arc<CloudHistory>,
    service: Arc<StandInDirectory>,
    names: Arc<Names>,
    keeper: Arc<AccountKeeper>,
    state: ProductRouteState,
    session: AuthenticatedSession,
}

fn passphrase() -> Passphrase {
    Passphrase::new("a disposable vault test passphrase".into()).unwrap()
}

fn window(vault: &Arc<Vault>) -> VaultSession {
    let caller = VaultCaller {
        principal: "person".into(),
        credential: "credential".into(),
    };
    vault.session(uuid::Uuid::new_v4().to_string(), caller)
}

impl Computer {
    async fn new(cloud: &Arc<StandInKeyService>, time: &Arc<Time>, seed: u8) -> Self {
        let root = tempfile::tempdir().unwrap();
        let wall = Arc::new(Wall);
        let files = EncryptedFileVault::new(root.path().join("vault"), Arc::new(VaultEntropy))
            .with_recovery(Arc::new(StandInDeviceKeys::default()), wall.clone());
        let vault_audit = FileAudit::new(root.path().join("vault-audit"), wall.clone());
        let vault = Vault::new(Arc::new(files), Arc::new(vault_audit), wall);
        let window = window(&vault);
        vault.create(&window.lease(), passphrase(), &[]).unwrap();

        let key = GatewayPublicKey::from_bytes([seed; 32]);
        let access = Arc::new(NessaCloudVaultAccess(vault.clone()));
        let cloud_audit = Arc::new(CloudHistory::default());
        let connections = Arc::new(NessaCloudConnections::new(
            access.clone(),
            Arc::new(VaultCloudConnectionStore(vault.clone())),
            Arc::new(ConfiguredCloudEndpoint::new(config(), key)),
            Arc::new(Ed25519CloudTokenVerifier::from_config(&config())),
            Arc::new(NoCallbacks),
            cloud_audit.clone(),
            time.clone(),
        ));
        let signed_in = Arc::new(SignedIn::new(Arc::new(CloudSignIns {
            access,
            connections: connections.clone(),
        })));
        let watcher: Arc<dyn CloudConnectionWatcher> = signed_in.clone();
        connections.add_watcher(Arc::downgrade(&watcher));

        let store = Arc::new(EncryptedStore::new(
            root.path().join("nessa-cloud/account-key.db"),
            vault.clone(),
            Arc::new(OsEntropy),
        ));
        let codes = VaultCodes::new(vault.clone());
        let service = cloud.directory(USER);
        let keys = Arc::new(AccountKeys::new(World {
            sessions: signed_in.clone(),
            kept: store.clone(),
            people: store.clone(),
            keys_seen: store,
            codes: Arc::new(codes.clone()),
            services: Arc::new(AlwaysTo(service.clone())),
            copies: Arc::new(NoCopies),
            readers: Arc::new(ReadersNotKnown),
            audit: Arc::new(DurableAccountKeyAudit::new(
                root.path().join("audit"),
                time.clone(),
            )),
            clock: Arc::new(KeyClock(time.clone())),
            entropy: Arc::new(OsEntropy),
        }));
        let keeper = Arc::new(AccountKeeper::new(keys, signed_in));
        let names = Arc::new(Names::default());
        let this = ThisDevice {
            machine: Arc::new(Named(Mutex::new(Some(format!("Laptop {seed}"))))),
            platform: "macos",
        };
        let devices = KnownDevices::new(this, names.clone(), connections.clone(), time.clone());

        let (state, authority) = fixture(MembershipRole::Admin);
        *authority.snapshot.lock().unwrap() = snapshot_with(
            MembershipRole::Admin,
            MembershipStatus::Active,
            &["credential.manage"],
        );
        let session = authenticate(&state).await;
        let mut state = state.with_account_key(Arc::new(AccountKeyRoutes {
            keeper: keeper.clone(),
            codes,
            devices: Arc::new(devices),
        }));
        state.accounts.vault_lease = Some(window.lease());
        Self {
            time: time.clone(),
            root,
            key,
            vault,
            window,
            connections,
            cloud_audit,
            service,
            names,
            keeper,
            state,
            session,
        }
    }

    async fn signs_in(&self) {
        let seconds = NOW_MS / 1000 + 86_400;
        let account =
            CloudAccount::new(USER.into(), None, None, CloudTier::Free, seconds).unwrap();
        let connection = VerifiedCloudConnection::new(
            account,
            self.key,
            "https://eu1.hooks.nessalabs.ai".into(),
            AdmissionToken::new("admission.token".into()).unwrap(),
        )
        .unwrap()
        .with_account_token(Some(AccountToken::new(TOKEN.into()).unwrap()));
        let generation = self.vault.unlocked_generation().unwrap();
        VaultCloudConnectionStore(self.vault.clone())
            .save(generation, &connection)
            .await
            .unwrap();
    }

    fn makes_a_code(&self) -> String {
        let lease = self.window.lease();
        let written = self.vault.make_recovery_code(&lease).unwrap();
        let written = written.written().to_string();
        let typed = RecoveryCode::read(&written).unwrap();
        self.vault.confirm_recovery_code(&lease, &typed).unwrap();
        written
    }

    async fn answers(&self, method: &str, params: Value) -> Value {
        let mut frame = request("asked", method);
        frame.params = params;
        let answer = dispatch(&self.state, &self.session, frame).await;
        serde_json::to_value(answer).unwrap()
    }

    async fn asks(&self, method: &str, params: Value) -> Value {
        let answer = self.answers(method, params).await;
        assert_eq!(answer["ok"], true, "{method}: {answer}");
        answer["payload"].clone()
    }

    async fn refuses(&self, method: &str, params: Value) -> String {
        let answer = self.answers(method, params).await;
        assert_eq!(answer["ok"], false, "{method}: {answer}");
        answer["error"]["code"].as_str().unwrap().to_owned()
    }

    async fn settles(&self) {
        let keys = self.keeper.keys().await.unwrap();
        for _ in 0..20 {
            if keys.keep_up().await.unwrap() == Upkept::Resting {
                break;
            }
        }
        assert_eq!(self.state().await["state"], "ready");
    }

    async fn state(&self) -> Value {
        self.asks("accountKey.status", json!({})).await
    }

    fn device(&self) -> String {
        self.key.device_id()
    }

    fn records(&self) -> Vec<Value> {
        files(&self.root.path().join("audit"))
            .iter()
            .map(|path| serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap())
            .collect()
    }
}

fn files(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    entries.map(|entry| entry.unwrap().path()).collect()
}

async fn two_computers() -> (Computer, Computer, String) {
    let time = Time::at(NOW_MS);
    let cloud = StandInKeyService::new(Arc::new(KeyClock(time.clone())), Arc::new(OsEntropy));
    let first = Computer::new(&cloud, &time, 1).await;
    first.signs_in().await;
    let code = first.makes_a_code();
    let second = Computer::new(&cloud, &time, 2).await;
    second.signs_in().await;
    (first, second, code)
}

async fn has_a_key(computer: &Computer) {
    let made = computer
        .asks("accountKey.create", json!({"requestId": "make"}))
        .await;
    assert_eq!(made["requestId"], "make");
    assert_eq!(made["status"]["state"], "ready");
}

async fn shows_numbers(on: &Computer, new: &Computer) -> (String, String) {
    let asked = new
        .asks("accountKey.requestApproval", json!({"requestId": "ask"}))
        .await;
    let request = &asked["status"]["request"];
    assert_eq!(asked["status"]["state"], "waiting");
    assert_eq!(request["confirmed"], false);
    assert!(request.get("number").is_none());
    let approval = request["approvalId"].as_str().unwrap().to_owned();
    for _ in 0..4 {
        on.asks("accountKey.approvals", json!({})).await;
        new.state().await;
    }
    let shown = new.state().await["request"]["number"].clone();
    (approval, shown.as_str().unwrap().to_owned())
}

async fn lets_in(on: &Computer, new: &Computer) {
    let (approval, number) = shows_numbers(on, new).await;
    let said = json!({"requestId": "yes", "approvalId": approval, "number": number});
    new.asks("accountKey.confirmRequest", said.clone()).await;
    on.asks("accountKey.approve", said).await;
    assert_eq!(new.state().await["state"], "changing");
    new.settles().await;
}

#[tokio::test]
async fn spec_keyrun_005_a_second_computer_is_let_in_with_the_number_both_show() {
    let (first, second, _) = two_computers().await;
    assert_eq!(first.state().await["state"], "none");
    has_a_key(&first).await;
    assert_eq!(second.state().await["state"], "missing");
    *first.names.listed.lock().unwrap() = vec![NamedDevice {
        device: second.device(),
        name: "Studio".into(),
        kind: NamedKind::Server,
    }];
    let (approval, number) = shows_numbers(&first, &second).await;
    let listed = first.asks("accountKey.approvals", json!({})).await;
    let row = &listed["approvals"][0];
    assert_eq!(row["approvalId"], approval);
    assert_eq!(row["number"], number);
    assert_eq!(row["deviceName"], "Studio");
    assert_eq!(row["kind"], "server");
    assert_eq!(row["askedAt"], NOW_MS);
    assert!(listed.get("next").is_none());

    let wrong = if number == "000000" { "000001" } else { "000000" };
    let guessed = json!({"requestId": "guess", "approvalId": approval, "number": wrong});
    assert_eq!(
        first.refuses("accountKey.approve", guessed).await,
        "approval_number_wrong"
    );
    let said = json!({"requestId": "yes", "approvalId": approval, "number": number});
    second.asks("accountKey.confirmRequest", said.clone()).await;
    first.asks("accountKey.approve", said).await;
    assert_eq!(second.state().await["state"], "changing");
    second.settles().await;

    let devices = first.asks("accountKey.devices", json!({})).await["devices"].clone();
    let find = |computer: &Computer| {
        let rows = devices.as_array().unwrap().iter();
        rows.filter(|one| one["deviceId"] == computer.device())
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(devices.as_array().unwrap().len(), 2);
    let own = json!({"deviceId": first.device(), "name": "Laptop 1", "kind": "computer", "thisDevice": true});
    let other = json!({"deviceId": second.device(), "name": "Studio", "kind": "server", "thisDevice": false});
    assert_eq!(find(&first), [own]);
    assert_eq!(find(&second), [other]);
}

#[tokio::test]
async fn spec_keyrun_005_the_vault_of_a_new_computer_takes_the_persons_code() {
    let (first, second, code) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    let half = |computer: &Computer| computer.vault.recovery().unwrap().unwrap().public_key;
    assert_eq!(half(&first), half(&second));
    let read = RecoveryCode::read(&code).unwrap();
    assert!(nessa_vault::infrastructure::RecoveryKey::of(&read).is_ok());
}

#[tokio::test]
async fn spec_keyrun_005_a_lost_computer_leaves_only_the_recovery_code() {
    let (first, second, code) = two_computers().await;
    has_a_key(&first).await;
    drop(first);
    let typed = |code: &str| json!({"requestId": code, "recoveryCode": code});
    let other = "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG";
    let wrong = second.refuses("accountKey.recover", typed(other)).await;
    assert_eq!(wrong, "recovery_code_wrong");
    second.asks("accountKey.recover", typed(&code)).await;
    second.settles().await;
}

#[tokio::test]
async fn spec_keyrun_005_each_refusal_has_its_own_code() {
    let (mut first, second, _) = two_computers().await;
    let make = json!({"requestId": "make"});
    assert_eq!(
        second.refuses("accountKey.create", make.clone()).await,
        "recovery_code_missing"
    );
    has_a_key(&first).await;
    let again = json!({"requestId": "again"});
    assert_eq!(
        first.refuses("accountKey.create", again).await,
        "account_key_exists"
    );
    let none = json!({"requestId": "none", "approvalId": "appr_none", "number": "123456"});
    assert_eq!(
        first.refuses("accountKey.approve", none).await,
        "approval_not_found"
    );
    let gone = "device_00000000000000000000000000000009";
    let stranger = json!({"requestId": "gone", "deviceId": gone});
    assert_eq!(
        first.refuses("accountKey.removeDevice", stranger).await,
        "device_not_found"
    );
    let itself = json!({"requestId": "self", "deviceId": first.device()});
    assert_eq!(
        first.refuses("accountKey.removeDevice", itself).await,
        "last_device"
    );
    assert_eq!(
        second.refuses("accountKey.devices", json!({})).await,
        "account_key_missing"
    );
    first.service.fail_next([Fault::Offline]);
    assert_eq!(
        first.refuses("accountKey.status", json!({})).await,
        "nessa_cloud_upstream_unavailable"
    );
    first
        .vault
        .lock(&first.window.lease())
        .unwrap();
    assert_eq!(
        first.refuses("accountKey.status", json!({})).await,
        "vault_locked"
    );
    first.state.accounts.account_key = None;
    has_code(&first, "accountKey.status", json!({}), "nessa_cloud_not_configured").await;
}

#[tokio::test]
async fn spec_keyrun_005_params_outside_the_contract_are_refused() {
    let (first, _, _) = two_computers().await;
    let long = "x".repeat(257);
    let number = |number: &str| json!({"requestId": "a", "approvalId": "b", "number": number});
    for (method, params) in [
        ("accountKey.status", json!({"extra": 1})),
        ("accountKey.create", json!({"requestId": ""})),
        ("accountKey.create", json!({"requestId": long})),
        ("accountKey.approve", number("12345")),
        ("accountKey.confirmRequest", number("12345a")),
        ("accountKey.deny", json!({"requestId": "a", "approvalId": "b c"})),
        ("accountKey.recover", json!({"requestId": "a", "recoveryCode": "short"})),
        ("accountKey.devices", json!({"cursor": "not a cursor"})),
        ("accountKey.approvals", json!({"cursor": ""})),
        ("accountKey.removeDevice", json!({"requestId": "a", "deviceId": "b", "code": "short"})),
        ("accountKey.replaceCode", json!({"requestId": "a", "code": "short"})),
        ("accountKey.acceptReplaced", json!({"requestId": "a", "version": 0})),
    ] {
        has_code(&first, method, params, "invalid_request").await;
    }
}

#[tokio::test]
async fn spec_keyrun_012_a_computer_is_removed_with_the_code_of_the_vault() {
    let (first, second, code) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    let removes = |request: &str| json!({"requestId": request, "deviceId": second.device()});
    let method = "accountKey.removeDevice";
    has_code(&first, method, removes("a"), "recovery_code_needed").await;
    let mut params = removes("b");
    params["code"] = json!("AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG");
    has_code(&first, method, params.clone(), "recovery_code_wrong").await;
    params["requestId"] = json!("c");
    params["code"] = json!(code);
    first.asks(method, params).await;
    first.settles().await;
    assert_eq!(second.state().await["state"], "missing");
}

#[tokio::test]
async fn spec_keyrun_012_a_lost_code_is_replaced_and_the_other_computer_says_yes() {
    let (first, second, old) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    assert!(first.state().await.get("newCodeWaiting").is_none());
    let new = first.makes_a_code();
    assert_eq!(first.state().await["newCodeWaiting"], true);
    let lost = json!({"requestId": "lost"});
    first.asks("accountKey.replaceCode", lost).await;
    first.settles().await;
    assert!(first.state().await.get("newCodeWaiting").is_none());

    let shown = second.state().await;
    assert_eq!((&shown["state"], &shown["version"]), (&json!("replaced"), &json!(2)));
    has_code(&second, "accountKey.devices", json!({}), "account_key_replaced").await;
    let yes = json!({"requestId": "me", "version": 2});
    second.asks("accountKey.acceptReplaced", yes).await;
    second.settles().await;
    let half = |computer: &Computer| computer.vault.recovery().unwrap().unwrap().public_key;
    assert_eq!(half(&first), half(&second));

    let back = json!({"requestId": "back", "recoveryCode": old});
    first.asks("accountKey.recover", back).await;
    assert_eq!(second.state().await["state"], "missing");
    for computer in [&first, &second] {
        for path in files(&computer.root.path().join("audit")) {
            let text = std::fs::read_to_string(path).unwrap();
            assert!(!text.contains(&old) && !text.contains(&new));
        }
    }
}

#[tokio::test]
async fn spec_keyrun_012_a_new_code_with_the_old_one_asks_nobody() {
    let (first, second, old) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    first.makes_a_code();
    let changes = json!({"requestId": "change", "code": old});
    first.asks("accountKey.replaceCode", changes).await;
    first.settles().await;
    assert_eq!(second.state().await["state"], "changing");
    second.settles().await;
    let records = first.records();
    let mut replaced = records.iter().filter(|one| one["action"] == "replace-recovery-code");
    assert_eq!(replaced.next().unwrap()["target"]["withTheOldCode"], true);
}

async fn has_code(on: &Computer, method: &str, params: Value, code: &str) {
    assert_eq!(on.refuses(method, params).await, code, "{method}");
}

#[tokio::test]
async fn spec_keyrun_006_a_request_sent_twice_changes_the_key_once() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    has_a_key(&first).await;
    let made = first.records();
    let made = made.iter().filter(|one| one["action"] == "make-account-key");
    assert_eq!(made.count(), 2);
    let other = json!({"requestId": "make", "on": false, "confirmed": true});
    has_code(&first, "accountKey.setServerAccess", other, "request_conflict").await;
}

#[tokio::test]
async fn spec_keyrun_007_servers_open_things_only_after_the_person_confirmed() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    let on = |request: &str, confirmed: bool| json!({"requestId": request, "on": true, "confirmed": confirmed});
    has_code(&first, "accountKey.setServerAccess", on("a", false), "not_confirmed").await;
    assert_eq!(first.state().await["serverAccess"], false);
    first.asks("accountKey.setServerAccess", on("b", true)).await;
    assert_eq!(first.state().await["serverAccess"], true);
}

#[tokio::test]
async fn spec_keyrun_008_the_history_names_who_did_what_and_holds_no_secret() {
    let (first, second, code) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    let records = first.records();
    let context = first.session.context();
    for action in ["make-account-key", "let-in"] {
        let of: Vec<_> = records.iter().filter(|one| one["action"] == action).collect();
        let outcomes: Vec<_> = of.iter().map(|one| one["outcome"].as_str().unwrap()).collect();
        assert_eq!(of.len(), 2, "{action}");
        assert!(outcomes.contains(&"requested") && outcomes.contains(&"done"));
        assert_eq!(of[0]["operationId"], of[1]["operationId"]);
        for one in of {
            assert_eq!(one["initiator"]["principalId"], context.principal_id().as_str());
            assert_eq!(one["initiator"]["credentialId"], context.credential_id().as_str());
            assert_eq!(one["account"], USER);
            assert_eq!(one["observedAtMs"], NOW_MS);
        }
    }
    let let_in = records.iter().find(|one| one["action"] == "let-in").unwrap();
    assert_eq!(let_in["target"]["device"], second.device());
    for computer in [&first, &second] {
        let texts = files(&computer.root.path().join("audit"));
        for path in texts {
            let text = std::fs::read_to_string(path).unwrap();
            assert!(!text.contains(TOKEN) && !text.contains(&code));
        }
    }
}

#[tokio::test]
async fn spec_keyrun_001_signing_out_ends_what_the_methods_answer_for() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    first.connections.disconnect(cloud_caller()).await.unwrap();
    has_code(&first, "accountKey.status", json!({}), "nessa_cloud_not_connected").await;
}

#[tokio::test]
async fn spec_keyrun_001_a_sign_out_whose_history_failed_still_ends_the_answers() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    let generation = first.vault.unlocked_generation().unwrap();
    let store = VaultCloudConnectionStore(first.vault.clone());
    first.cloud_audit.refuses_the_end.store(true, Ordering::SeqCst);
    assert!(first.connections.disconnect(cloud_caller()).await.is_err());
    assert!(store.load(generation).await.unwrap().is_none());
    has_code(&first, "accountKey.status", json!({}), "nessa_cloud_not_connected").await;
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_009_names_never_hold_up_the_list_and_are_asked_for_sparingly() {
    let (first, second, _) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    first.names.asked.store(0, Ordering::SeqCst);
    let name = |rows: &Value| {
        let rows = rows["devices"].as_array().unwrap().iter();
        let mut other = rows.filter(|one| one["thisDevice"] == false);
        other.next().unwrap()["name"].as_str().unwrap().to_owned()
    };
    let device = second.device();
    let fallback = format!("Device {}", &device[device.len() - 4..]);
    let asks = || first.asks("accountKey.devices", json!({}));
    let asked = || first.names.asked.load(Ordering::SeqCst);
    assert_eq!(name(&asks().await), fallback);
    assert_eq!(asked(), 0);
    *first.names.listed.lock().unwrap() = vec![NamedDevice {
        device: second.device(),
        name: "Studio".into(),
        kind: NamedKind::Server,
    }];
    first.time.set(NOW_MS + 30_000);
    assert_eq!(name(&asks().await), "Studio");
    first.time.set(NOW_MS + 300_000);
    assert_eq!(name(&asks().await), "Studio");
    assert_eq!(asked(), 1);
    first.names.never_answers.store(true, Ordering::SeqCst);
    first.time.set(NOW_MS + 330_000);
    assert_eq!(name(&asks().await), "Studio");
    assert_eq!(asked(), 2);
    first.cloud_audit.never_answers.store(true, Ordering::SeqCst);
    let slow_sign_out = first.connections.disconnect(cloud_caller());
    let listing = async {
        tokio::task::yield_now().await;
        tokio::time::timeout(Duration::from_secs(4), asks()).await
    };
    tokio::select! {
        biased;
        _ = slow_sign_out => panic!("the sign-out ended"),
        rows = listing => assert_eq!(name(&rows.unwrap()), "Studio"),
    }
}

#[tokio::test]
async fn spec_keyrun_001_no_list_is_given_after_signing_out_while_names_were_read() {
    let (first, second, _) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    first.time.set(NOW_MS + 30_000);
    first.names.at_list.store(true, Ordering::SeqCst);
    let (refused, ()) = tokio::join!(
        first.refuses("accountKey.devices", json!({})),
        async {
            first.names.reached.notified().await;
            first.connections.disconnect(cloud_caller()).await.unwrap();
            first.names.go_on.notify_one();
        }
    );
    assert_eq!(refused, "nessa_cloud_not_connected");
}

#[test]
fn spec_keyrun_010_a_list_longer_than_a_page_is_read_once_each() {
    let rows: Vec<_> = (0..120)
        .rev()
        .map(|number| DeviceView {
            device: format!("device_{number}"),
            this: false,
        })
        .collect();
    let mut cursor: Option<String> = None;
    let mut read = Vec::new();
    loop {
        let (page, next) = the_page_after(rows.clone(), cursor.as_deref());
        assert!(page.len() <= 50);
        read.extend(page);
        cursor = next;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(read, rows);
    let (exactly, next) = the_page_after(rows[..50].to_vec(), None);
    assert_eq!((exactly.len(), next), (50, None));
}

const ROOM: &str = "room_00000000000000000000000000000001";
const OTHER_ROOM: &str = "room_00000000000000000000000000000002";

fn publisher() -> Publisher {
    Publisher {
        organization: "organization".into(),
        principal: "person".into(),
        credential: "credential".into(),
        agent: None,
    }
}

fn page_keys(computer: &Computer) -> AccountPageKeys {
    AccountPageKeys::new(Some(computer.keeper.clone()))
}

#[tokio::test]
async fn spec_pagepub_016_every_computer_of_the_person_gets_the_rooms_one_key() {
    let (first, second, _) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    let of = async |computer: &Computer, room: &str| {
        let keys = page_keys(computer);
        keys.ready(&publisher(), USER).await.unwrap();
        keys.key_for_room(&publisher(), USER, room).await.unwrap()
    };
    let made = of(&first, ROOM).await;
    assert_eq!(made.key.key, key_for_room(ROOM));
    for again in [of(&first, ROOM).await, of(&second, ROOM).await] {
        assert_eq!(again.key, made.key);
        assert_eq!(again.secret.expose(), made.secret.expose());
    }
    let other = of(&second, OTHER_ROOM).await;
    assert_ne!(other.key.key, made.key.key);
    assert_ne!(other.secret.expose(), made.secret.expose());

    let makes = first.records();
    let named = makes
        .iter()
        .filter(|record| record.to_string().contains(&made.key.key));
    assert!(named.clone().count() >= 2);
    for record in named {
        assert!(record.to_string().contains("credential"));
    }
}

#[tokio::test]
async fn spec_pagepub_016_without_an_account_key_here_nothing_is_made() {
    let (first, second, _) = two_computers().await;
    let refused = async |computer: &Computer, problem: KeyProblem| {
        let keys = page_keys(computer);
        assert_eq!(keys.ready(&publisher(), USER).await, Err(problem));
        let made = keys.key_for_room(&publisher(), USER, ROOM).await;
        assert_eq!(made.err(), Some(problem));
    };
    refused(&first, KeyProblem::Missing).await;
    has_a_key(&first).await;
    refused(&second, KeyProblem::Missing).await;
    first.vault.lock(&first.window.lease()).unwrap();
    refused(&first, KeyProblem::Locked).await;
    for computer in [&first, &second] {
        let records = computer.records();
        assert!(!records.iter().any(|one| one["action"] == "make-artifact-key"));
    }
}

#[tokio::test]
async fn spec_pagepub_016_a_key_is_only_for_the_account_that_publishes() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    let keys = page_keys(&first);
    let before = first.records().len();
    let someone = "user_someone_else";
    assert_eq!(
        keys.ready(&publisher(), someone).await,
        Err(KeyProblem::NotConnected)
    );
    let made = keys.key_for_room(&publisher(), someone, ROOM).await;
    assert_eq!(made.err(), Some(KeyProblem::NotConnected));
    assert_eq!(first.records().len(), before);
}

#[tokio::test]
async fn spec_pagepub_016_what_was_known_before_is_not_enough_to_say_yes() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    let ready = async |computer: &Computer| page_keys(computer).ready(&publisher(), USER).await;
    assert_eq!(ready(&first).await, Ok(()));
    first.service.fail_next([Fault::SignedOut]);
    assert_eq!(ready(&first).await, Err(KeyProblem::NotConnected));
    first.service.fail_next([Fault::SlowDown]);
    for _ in 0..2 {
        assert_eq!(ready(&first).await, Err(KeyProblem::Unavailable));
        assert_eq!(first.state().await["state"], "ready");
    }
    let off = AccountPageKeys::new(None);
    let told = off.ready(&publisher(), USER).await;
    assert_eq!(told, Err(KeyProblem::Unavailable));
}

#[tokio::test]
async fn spec_pagepub_016_a_computer_that_was_removed_makes_no_key() {
    let (first, second, code) = two_computers().await;
    has_a_key(&first).await;
    lets_in(&first, &second).await;
    let removes = json!({"requestId": "gone", "deviceId": first.device(), "code": code});
    second.asks("accountKey.removeDevice", removes).await;
    let keys = page_keys(&first);
    assert_eq!(
        keys.ready(&publisher(), USER).await,
        Err(KeyProblem::Missing)
    );
}

#[tokio::test]
async fn spec_pagepub_016_a_key_is_made_only_on_record_with_the_agent_that_asked() {
    let (first, _, _) = two_computers().await;
    has_a_key(&first).await;
    let keys = page_keys(&first);
    let agent = Publisher {
        agent: Some("codex".into()),
        ..publisher()
    };
    keys.key_for_room(&agent, USER, ROOM).await.unwrap();
    let makes = first.records();
    let mut makes = makes
        .iter()
        .filter(|record| record["action"] == "make-artifact-key");
    assert!(makes.clone().count() > 0);
    assert!(makes.all(|record| record["initiator"]["agentId"] == "codex"));

    let audit = first.root.path().join("audit");
    std::fs::rename(&audit, first.root.path().join("audit-before")).unwrap();
    std::fs::write(&audit, "in the way").unwrap();
    let told = keys.ready(&agent, USER).await;
    assert_eq!(told, Err(KeyProblem::AuditUnavailable));
    let made = keys.key_for_room(&agent, USER, OTHER_ROOM).await;
    assert_eq!(made.err(), Some(KeyProblem::AuditUnavailable));
}
