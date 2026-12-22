//! The composed `nessa server` process with native pairing configured: an
//! owner creates and approves through the product socket while a device enrolls
//! through the native listener. Design rows S1, S3, S6, S12 and O1 in
//! `docs/design/auth/device-pairing.md` ("Owner routes and mounting").
//!
//! Unix only: the process is stopped with SIGTERM, as launchd stops it.
use super::product_client::ProductClient;
use super::support::{pending, WAIT};
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_auth::{
    adapters::{
        cedar::CedarPolicyEvaluator,
        local::LocalCredentialStore,
        pairing::{
            FilePairingState, GatewayTrust, ManualCode, NativeIdentity, NativeTransport, OsEntropy,
        },
    },
    application::{
        authorization::AuthorizeAction,
        pairing::{ClientPendingStore, DeviceCredential, GatewayKeyStore, PairingStore},
        ports::{
            AccessError, AccessReader, Clock, CredentialEvidence, CredentialVerifier, Decision,
        },
        session::AuthenticateSession,
    },
    domain::{pairing::TerminalCause, Action, AudienceId, OrganizationId, Resource, ResourceId},
};
use nessa_client_core::pairing::NativeEnrollmentClient;
use nessa_protocol::pairing::wire::NativePairingStatus;
use nessa_server::{
    app::dependencies::RuntimeDependencies, conversation::infrastructure::LocalReceiverAuthority,
};
use serde_json::{json, Value};
use std::{
    io::Write,
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};
use tempfile::TempDir;

/// A throwaway gateway namespace: its data directory, owner credential and ports.
struct Gateway {
    root: TempDir,
    /// The owner credential `auth init --local` writes, as provisioned by default.
    token: String,
    /// Bound product socket. Set by [`Self::start`] from this process's publication.
    product: Option<SocketAddr>,
    /// Config asks the process to bind `127.0.0.1:0` for native enrollment.
    native_enabled: bool,
    /// Bound native socket. Set by [`Self::start`] from the process's own report.
    native: Option<SocketAddr>,
}
impl Gateway {
    /// Initialize local access and write `config.json`, naming a native
    /// listener only when `native` is set. The process binds port 0 itself
    /// and reports the address it got.
    fn new(native: bool) -> Self {
        let config = if native {
            json!({"native": {"listenAddress": "127.0.0.1:0"}})
        } else {
            json!({})
        };
        Self::configured(config, native)
    }
    fn configured(config: Value, native: bool) -> Self {
        let root = tempfile::tempdir().unwrap();
        // The data directory is private, as an installation's is.
        nessa_local_storage::create_directory(&root.path().join("data")).unwrap();
        let token_file = root.path().join("owner.token");
        let init = command(&root.path().join("data"))
            .args(["auth", "init", "--local", "--owner-token-file"])
            .arg(&token_file)
            .output()
            .unwrap();
        assert!(
            init.status.success(),
            "{}",
            String::from_utf8_lossy(&init.stderr)
        );
        let token = std::fs::read_to_string(&token_file)
            .unwrap()
            .trim()
            .to_owned();
        let mut file = nessa_local_storage::open(
            &root.path().join("data/ci/config.json"),
            nessa_local_storage::OpenMode::CreateNew,
        )
        .unwrap();
        file.write_all(config.to_string().as_bytes()).unwrap();
        file.sync_all().unwrap();
        Self {
            root,
            token,
            product: None,
            native_enabled: native,
            native: None,
        }
    }
    fn private_directory(&self) -> PathBuf {
        self.root.path().join("data/ci/native-pairing")
    }
    fn key(&self) -> Vec<u8> {
        std::fs::read(self.private_directory().join("gateway-key")).unwrap()
    }
    /// Start `nessa server` and wait until this process has published the
    /// address it bound. `NESSA_PORT=0` and a native `listenAddress` of
    /// `127.0.0.1:0` make the process the one that chooses the ports, so this
    /// test does not probe a port and drop it before the process binds.
    fn start(&mut self) -> Server {
        let log_path = self.root.path().join("server.log");
        let log = std::fs::File::create(&log_path).unwrap();
        // A reused pid must not observe the previous child's endpoint record.
        remove_endpoint_record(self.root.path());
        let child = command(&self.root.path().join("data"))
            .arg("server")
            .env("NESSA_PORT", "0")
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .unwrap();
        let mut server = Server(Some(child));
        let pid = server.0.as_ref().unwrap().id();
        // `WAIT` is the hang detector for a process that neither publishes
        // its endpoint nor exits. The sleep inside the poll is how often the
        // address is re-read.
        let deadline = Instant::now() + WAIT;
        let endpoint = endpoint_record(self.root.path());
        let product = poll_bound_address(
            &mut server,
            &log_path,
            deadline,
            "the gateway did not publish its address",
            || published_product(&endpoint, pid),
        );
        self.product = Some(product);
        if self.native_enabled {
            let native = poll_bound_address(
                &mut server,
                &log_path,
                deadline,
                "the gateway did not report its native address",
                || reported_native(&log_path),
            );
            self.native = Some(native);
        }
        server
    }
    /// Spawn `nessa server` and return once it has exited. A process that
    /// publishes its endpoint is killed: this start was required to stop.
    fn start_until_exit(&mut self) -> ExitStatus {
        let log_path = self.root.path().join("server.log");
        let log = std::fs::File::create(&log_path).unwrap();
        remove_endpoint_record(self.root.path());
        let mut child = command(&self.root.path().join("data"))
            .arg("server")
            .env("NESSA_PORT", "0")
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .unwrap();
        let pid = child.id();
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                return status;
            }
            if published_product(&endpoint_record(self.root.path()), pid).is_some() {
                let _ = child.kill();
                let _ = child.wait();
                panic!(
                    "the gateway started\n{}",
                    std::fs::read_to_string(&log_path).unwrap_or_default()
                );
            }
            assert!(
                Instant::now() < deadline,
                "the gateway neither started nor stopped\n{}",
                std::fs::read_to_string(&log_path).unwrap_or_default()
            );
            // Same publication poll as `start`.
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    fn product(&self) -> SocketAddr {
        self.product.expect("start publishes the product address")
    }
    fn owner(&self) -> ProductClient {
        ProductClient::connect(self.product(), &self.token)
    }
    fn settled_owner(&self) -> ProductClient {
        let mut owner = self.owner();
        owner.event_within("pairing.waiting", WAIT);
        owner
    }
}

fn endpoint_record(root: &Path) -> PathBuf {
    root.join("data/ci/logs/gateway-endpoint.json")
}

/// Drop a previous child's publication. A reused pid then has no record until this child writes one.
fn remove_endpoint_record(root: &Path) {
    match std::fs::remove_file(endpoint_record(root)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("removing the previous endpoint record failed: {error}"),
    }
}

/// The product address this process published after it bound. The record's
/// `processId` has to be this child, which a neighbor's listener is not.
fn published_product(path: &Path, pid: u32) -> Option<SocketAddr> {
    let value: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if value.get("processId").and_then(Value::as_u64)? != u64::from(pid) {
        return None;
    }
    value
        .get("webSocketUrl")
        .and_then(Value::as_str)
        .and_then(|url| url.strip_prefix("ws://"))
        .and_then(|address| address.parse().ok())
}

/// Wait until `read` yields an address this child still accepts.
///
/// `deadline` is the hang detector. The 50ms sleep is how often `read` is
/// tried again, for the product publication and the native log field alike.
fn poll_bound_address(
    server: &mut Server,
    log_path: &Path,
    deadline: Instant,
    waiting_for: &str,
    mut read: impl FnMut() -> Option<SocketAddr>,
) -> SocketAddr {
    loop {
        if let Some(status) = server.0.as_mut().unwrap().try_wait().unwrap() {
            panic!(
                "the gateway exited during startup: {status}\n{}",
                std::fs::read_to_string(log_path).unwrap_or_default()
            );
        }
        if let Some(address) = read() {
            if TcpStream::connect(address).is_ok()
                && server.0.as_mut().unwrap().try_wait().unwrap().is_none()
            {
                return address;
            }
        }
        if let Some(status) = server.0.as_mut().unwrap().try_wait().unwrap() {
            panic!(
                "the gateway exited during startup: {status}\n{}",
                std::fs::read_to_string(log_path).unwrap_or_default()
            );
        }
        assert!(
            Instant::now() < deadline,
            "{waiting_for}\n{}",
            std::fs::read_to_string(log_path).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The native address the process logged after binding port 0.
///
/// The field is the listener's `local_addr`, written by this process into
/// its own stderr. It is not a port this test probed and released.
fn reported_native(log: &Path) -> Option<SocketAddr> {
    let text = std::fs::read_to_string(log).ok()?;
    let marker = "native_listen_addr=";
    let start = text.rfind(marker)? + marker.len();
    let rest = text[start..].trim_start_matches('"');
    let end = rest.find([' ', '\n', '"']).unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// The running process. Dropping it without `stop` kills it.
struct Server(Option<Child>);
impl Server {
    /// SIGTERM, then the exit status once shutdown has reported.
    fn stop(mut self) -> ExitStatus {
        let mut child = self.0.take().unwrap();
        let pid = libc::pid_t::try_from(child.id()).unwrap();
        assert_eq!(unsafe { libc::kill(pid, libc::SIGTERM) }, 0);
        let deadline = Instant::now() + WAIT;
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < deadline, "the gateway did not stop");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn command(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nessa"));
    command
        .env_clear()
        .env("NESSA_DATA_DIR", root)
        .env("NESSA_STAGE", "ci");
    command
}

fn invitation(status: &Value) -> Value {
    status["invitationId"].clone()
}

/// What the gateway's own stores say about a device, read while the gateway is
/// stopped (it holds the registry's lock while it runs): whether a fresh TLS
/// connection made with the device's saved key authenticates as its issued
/// credential, what that session may do, and the credential's receiver.
struct DeviceAtGateway {
    authenticated: Result<Vec<(String, bool)>, AccessError>,
    receiver_active: bool,
    cleanup_pending: bool,
}
async fn device_at_gateway(gateway: &Gateway, device: DeviceCredential) -> DeviceAtGateway {
    let data = gateway.root.path().join("data/ci");
    #[cfg(unix)]
    let data = data.canonicalize().unwrap();
    let registry = LocalCredentialStore::open(
        data.join("auth"),
        "credentials.v1.json",
        std::sync::Arc::new(nessa_auth::adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
    )
    .unwrap();
    let audience = AudienceId::new(registry.gateway_id().unwrap()).unwrap();
    let keys = FilePairingState::open(&data, Path::new("native-pairing")).unwrap();
    let identity = NativeIdentity::restore(
        keys.restore_gateway_key(&audience, &RuntimeClock)
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    let invitation = device.intent().invitation();
    let credential = device.credential().clone();
    let receiver = device.receiver().as_str().to_owned();
    let (key, pin, _) = device.into_enrollment().into_parts();
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let connect = std::thread::spawn(move || {
        let identity = NativeIdentity::restore(key).unwrap();
        NativeTransport::connect(
            TcpStream::connect(address).unwrap(),
            &identity,
            GatewayTrust::Pinned(pin),
        )
        .map(drop)
    });
    let accepted = NativeTransport::accept(server.accept().unwrap().0, &identity).unwrap();
    connect.join().unwrap().unwrap();
    let verifier = registry.device_verifier(accepted.device_proof());
    let session = AuthenticateSession {
        policy: &nessa_auth::adapters::cedar::CedarPolicyEvaluator::new().unwrap(),
        verifier: &verifier,
        access: &registry,
        clock: &RuntimeClock,
    }
    .execute(
        &CredentialEvidence::new(credential.as_str().as_bytes().to_vec()).unwrap(),
        &audience,
    )
    .await;
    let organization = registry.identity().unwrap().organization_ids[0].clone();
    let resource = Resource::new(
        OrganizationId::new(organization).unwrap(),
        ResourceId::new(audience.as_str()).unwrap(),
    );
    let mut authenticated = Err(AccessError::Unavailable);
    if let Ok(session) = &session {
        assert_eq!(session.context().credential_id(), &credential);
        let mut decisions = Vec::new();
        for action in [
            "conversation.read",
            "conversation.write",
            "credential.manage",
        ] {
            let decision = AuthorizeAction {
                access: &registry,
                clock: &RuntimeClock,
                policy: &CedarPolicyEvaluator::new().unwrap(),
            }
            .execute(session, &Action::new(action).unwrap(), &resource)
            .await
            .unwrap();
            decisions.push((action.to_owned(), decision == Decision::Allow));
        }
        authenticated = Ok(decisions);
    } else if let Err(error) = session {
        authenticated = Err(error);
    }
    let receivers = LocalReceiverAuthority::open(
        &data.join("receiver-access/receiver-access.sqlite3"),
        &CedarPolicyEvaluator::profile_digest(),
        Arc::new(RuntimeClock),
    )
    .unwrap();
    let binding = receivers.binding(&credential).unwrap().unwrap();
    assert_eq!(binding.receiver_id, receiver);
    DeviceAtGateway {
        authenticated,
        receiver_active: binding.active,
        cleanup_pending: registry.read_pairing(invitation).unwrap().cleanup_pending(),
    }
}

/// The wall clock, for reading the gateway's stores as it does.
struct RuntimeClock;
impl Clock for RuntimeClock {
    fn unix_milliseconds(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }
}

/// Rows E1, A9, S7, D5, O1, S3, S12, S17: the composed gateway issues a device
/// a credential the gateway accepts, scoped to `conversation.read`, delivers it
/// on the device's pinned status, and refuses it once the owner revokes it.
/// The revoked credential's receiver is fenced before serving after a killed
/// process, and by an ordinary stop's reconciliation. A SIGTERM with a native
/// peer still connected stops it cleanly.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn mounted_gateway_issues_a_device_credential_and_revokes_it() {
    let mut gateway = Gateway::new(true);
    let server = tokio::task::block_in_place(|| gateway.start());
    let mut native = gateway.native.expect("start reports the native address");
    assert!(
        !gateway.key().is_empty(),
        "the first start publishes the key"
    );
    // The default owner credential pairs devices (design row S17).
    let created = tokio::task::block_in_place(|| gateway.owner().ok("pairing.create", json!({})));
    let id = invitation(&created["status"]);
    let client_root = tempfile::tempdir().unwrap();
    let (_, store) = pending(client_root.path(), "device");
    let client = NativeEnrollmentClient::new(store.clone(), RuntimeDependencies::default().clock);
    let code = ManualCode::parse(created["code"].as_str().unwrap().as_bytes()).unwrap();
    let claimed = tokio::time::timeout(
        WAIT,
        client.enroll(TcpStream::connect(native).unwrap(), code, OsEntropy),
    )
    .await
    .unwrap()
    .unwrap();
    let NativePairingStatus::Claimed(consent) = claimed else {
        panic!("the device claims the invitation: {claimed:?}");
    };
    let approved = tokio::task::block_in_place(|| {
        let mut owner = gateway.owner();
        let status = owner.ok("pairing.status", json!({"invitationId": id}));
        assert_eq!(status["phase"], "claimed");
        let approved = owner.ok(
            "pairing.approve",
            json!({"invitationId": id, "deviceKey": status["claimedDeviceKey"]}),
        );
        assert!(approved.get("activationStopped").is_none(), "{approved}");
        approved["status"].clone()
    });
    assert_eq!(approved["phase"], "active", "{approved}");
    assert_eq!(approved["cleanupPending"], false);
    let credential = approved["credentialId"].as_str().unwrap().to_owned();
    let status = tokio::time::timeout(
        WAIT,
        client.status(
            TcpStream::connect(native).unwrap(),
            Some((*consent).clone()),
        ),
    )
    .await
    .unwrap()
    .unwrap();
    let NativePairingStatus::Active {
        credential: delivered,
        receiver,
        access_epoch,
        ..
    } = &status
    else {
        panic!("the device reads Active: {status:?}");
    };
    assert_eq!(delivered.as_str(), credential);
    assert_eq!(receiver.as_str(), approved["receiver"]["receiverId"]);
    assert_eq!(*access_epoch, 1);
    assert!(store.load_pending().unwrap().is_none());
    assert_eq!(
        store
            .load_credential()
            .unwrap()
            .unwrap()
            .credential()
            .as_str(),
        credential
    );
    client.shutdown().await;
    // A peer that connects and never speaks is woken by shutdown, not waited on
    // for its TLS deadline.
    let held = TcpStream::connect(native).unwrap();
    let stopped = tokio::task::block_in_place(|| server.stop());
    assert!(
        stopped.success(),
        "shutdown confirmed every stage: {stopped}"
    );
    drop(held);

    let issued = device_at_gateway(&gateway, store.load_credential().unwrap().unwrap()).await;
    assert_eq!(
        issued.authenticated,
        Ok(vec![
            ("conversation.read".to_owned(), true),
            ("conversation.write".to_owned(), false),
            ("credential.manage".to_owned(), false),
        ]),
        "the gateway accepts the key as the issued credential, for reading only"
    );
    assert!(issued.receiver_active);
    assert!(!issued.cleanup_pending);

    // Row A9: the owner revokes the credential with the existing method.
    // Nothing reads the enrollment afterwards: an owner read or the device's
    // status would settle its receiver at once (row A13).
    let server = tokio::task::block_in_place(|| gateway.start());
    tokio::task::block_in_place(|| {
        gateway.settled_owner().ok(
            "credential.revoke",
            json!({"requestId": "revoke-device", "credentialId": credential}),
        )
    });
    // Killed, so shutdown's reconciliation never runs: the credential is
    // refused at once, while its receiver's fence is still owed.
    drop(server);
    let ended = device_at_gateway(&gateway, store.load_credential().unwrap().unwrap()).await;
    assert!(
        matches!(
            ended.authenticated,
            Err(AccessError::InvalidCredential | AccessError::CredentialRevoked)
        ),
        "a revoked credential no longer authenticates: {:?}",
        ended.authenticated
    );
    assert!(ended.receiver_active);
    assert!(ended.cleanup_pending);
    // Row S7: the next start settles it before serving. Port 0 assigns a new
    // native address, so the socket from the previous process is not this one.
    let server = tokio::task::block_in_place(|| gateway.start());
    native = gateway.native.expect("start reports the native address");
    let settled = tokio::task::block_in_place(|| {
        gateway
            .settled_owner()
            .ok("pairing.status", json!({"invitationId": id}))
    });
    assert_eq!(settled["phase"], "terminal", "{settled}");
    assert_eq!(settled["terminal"]["cause"], "credential_revoked");
    assert_eq!(settled["cleanupPending"], false);
    // Row A14: the device's status reads the end and removes its credential.
    let client = NativeEnrollmentClient::new(store.clone(), RuntimeDependencies::default().clock);
    let status = tokio::time::timeout(
        WAIT,
        client.status(TcpStream::connect(native).unwrap(), None),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(
        matches!(
            &status,
            NativePairingStatus::Terminal {
                cause: TerminalCause::CredentialRevoked,
                ..
            }
        ),
        "{status:?}"
    );
    assert!(store.load_credential().unwrap().is_none());
    client.shutdown().await;

    // Row D5: a second device, revoked while serving, is settled by an
    // ordinary stop after the drains.
    let created =
        tokio::task::block_in_place(|| gateway.settled_owner().ok("pairing.create", json!({})));
    let second = invitation(&created["status"]);
    let (_, second_store) = pending(client_root.path(), "second-device");
    let client =
        NativeEnrollmentClient::new(second_store.clone(), RuntimeDependencies::default().clock);
    let code = ManualCode::parse(created["code"].as_str().unwrap().as_bytes()).unwrap();
    tokio::time::timeout(
        WAIT,
        client.enroll(TcpStream::connect(native).unwrap(), code, OsEntropy),
    )
    .await
    .unwrap()
    .unwrap();
    let approved = tokio::task::block_in_place(|| {
        let mut owner = gateway.settled_owner();
        let status = owner.ok("pairing.status", json!({"invitationId": second}));
        let approved = owner.ok(
            "pairing.approve",
            json!({"invitationId": second, "deviceKey": status["claimedDeviceKey"]}),
        );
        assert!(approved.get("activationStopped").is_none(), "{approved}");
        approved["status"].clone()
    });
    assert_eq!(approved["phase"], "active", "{approved}");
    assert!(matches!(
        tokio::time::timeout(
            WAIT,
            client.status(TcpStream::connect(native).unwrap(), None)
        )
        .await
        .unwrap()
        .unwrap(),
        NativePairingStatus::Active { .. }
    ));
    let issued = second_store.load_credential().unwrap().unwrap();
    tokio::task::block_in_place(|| {
        gateway.settled_owner().ok(
            "credential.revoke",
            json!({"requestId": "revoke-second", "credentialId": approved["credentialId"]}),
        )
    });
    client.shutdown().await;
    let stopped = tokio::task::block_in_place(|| server.stop());
    assert!(stopped.success(), "{stopped}");
    // Nothing read it after the revocation, so only the stop's
    // reconciliation could have fenced it.
    let ended = device_at_gateway(&gateway, issued).await;
    assert!(ended.authenticated.is_err());
    assert!(
        !ended.receiver_active,
        "shutdown's reconciliation fenced it"
    );
    assert!(!ended.cleanup_pending);
}

/// Row RJ2, through the process: a killed gateway that still owes receiver
/// cleanup does not create a journal on the next start. The exit is the
/// journal's own reason.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_missing_journal_stops_a_gateway_that_still_owes_cleanup() {
    let mut gateway = Gateway::new(true);
    let server = tokio::task::block_in_place(|| gateway.start());
    let native = gateway.native.expect("start reports the native address");
    let created =
        tokio::task::block_in_place(|| gateway.settled_owner().ok("pairing.create", json!({})));
    let id = invitation(&created["status"]);
    let client_root = tempfile::tempdir().unwrap();
    let (_, store) = pending(client_root.path(), "device");
    let client = NativeEnrollmentClient::new(store, RuntimeDependencies::default().clock);
    let code = ManualCode::parse(created["code"].as_str().unwrap().as_bytes()).unwrap();
    tokio::time::timeout(
        WAIT,
        client.enroll(TcpStream::connect(native).unwrap(), code, OsEntropy),
    )
    .await
    .unwrap()
    .unwrap();
    let credential = tokio::task::block_in_place(|| {
        let mut owner = gateway.settled_owner();
        let status = owner.ok("pairing.status", json!({"invitationId": id}));
        let approved = owner.ok(
            "pairing.approve",
            json!({"invitationId": id, "deviceKey": status["claimedDeviceKey"]}),
        );
        assert!(approved.get("activationStopped").is_none(), "{approved}");
        let status = &approved["status"];
        assert_eq!(status["phase"], "active", "{status}");
        status["credentialId"].as_str().unwrap().to_owned()
    });
    tokio::task::block_in_place(|| {
        gateway.settled_owner().ok(
            "credential.revoke",
            json!({"requestId": "revoke-device", "credentialId": credential}),
        )
    });
    client.shutdown().await;
    // Killed, so shutdown's reconciliation never runs and the fence stays owed.
    drop(server);
    let data = gateway.root.path().join("data/ci");
    let registry = LocalCredentialStore::open(
        data.join("auth"),
        "credentials.v1.json",
        std::sync::Arc::new(nessa_auth::adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
    )
    .unwrap();
    assert!(
        registry
            .pending_pairings()
            .unwrap()
            .iter()
            .any(|record| record.cleanup_pending()),
        "the killed gateway still owes receiver cleanup"
    );
    drop(registry);
    let journal = data.join("receiver-access/receiver-access.sqlite3");
    assert!(journal.is_file(), "the journal was written while serving");
    std::fs::remove_file(&journal).unwrap();
    let status = tokio::task::block_in_place(|| gateway.start_until_exit());
    assert_eq!(status.code(), Some(35), "{status}");
    assert!(
        !journal.exists(),
        "startup created a journal while cleanup is owed"
    );
    let log = std::fs::read_to_string(gateway.root.path().join("server.log")).unwrap();
    assert!(log.contains("receiver access journal missing"), "{log}");
}

/// Row S1: without a native section the gateway opens no private state and
/// binds no native socket, and the pairing methods are not configured.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_composed_gateway_names_only_the_relay_this_run_serves() {
    let rows = [
        (
            json!({"native": {"listenAddress": "127.0.0.1:0", "relay": "127.0.0.1:9"}}),
            true,
            Some("127.0.0.1:9"),
        ),
        (
            json!({"native": {"listenAddress": "127.0.0.1:0", "relay": null}}),
            true,
            None,
        ),
        (
            json!({"native": {"listenAddress": "127.0.0.1:0"}}),
            true,
            None,
        ),
        (
            json!({"native": {"enabled": false, "listenAddress": "127.0.0.1:0", "relay": "127.0.0.1:9"}}),
            false,
            None,
        ),
    ];
    for (config, native, served) in rows {
        let mut gateway = Gateway::configured(config.clone(), native);
        let server = tokio::task::block_in_place(|| gateway.start());
        let reach = tokio::task::block_in_place(|| gateway.owner().ok("server.reach", json!({})));
        assert_eq!(
            reach.get("relay").and_then(Value::as_str),
            served,
            "{config}: {reach}"
        );
        if native {
            let tunnel =
                tokio::task::block_in_place(|| gateway.owner().ok("pairing.tunnel", json!({})));
            assert_eq!(
                tunnel.get("relay").and_then(Value::as_str),
                served,
                "{config}: {tunnel}"
            );
        }
        let stopped = tokio::task::block_in_place(|| server.stop());
        assert!(stopped.success(), "{config}: {stopped}");
    }
}

fn assert_only_gateway_key_state(gateway: &Gateway) {
    let mut entries = std::fs::read_dir(gateway.private_directory())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    entries.sort();
    assert_eq!(
        entries,
        [
            "gateway-key",
            "gateway-key-intent.json",
            "gateway-key-outcome.json",
            "pairing-state.lock",
        ]
    );
    let namespace = gateway.root.path().join("data/ci");
    for absent in ["peer-gateways", "peer-gateways-audit", "native-guest"] {
        assert!(
            !namespace.join(absent).exists(),
            "{absent} should not exist when native pairing is disabled"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_disabled_has_no_native_effect() {
    let mut gateway = Gateway::new(false);
    let server = tokio::task::block_in_place(|| gateway.start());
    let refused =
        tokio::task::block_in_place(|| gateway.owner().refused("pairing.create", json!({})));
    assert_eq!(refused, "pairing_not_configured");
    assert!(gateway.native.is_none());
    assert_only_gateway_key_state(&gateway);
    let stopped = tokio::task::block_in_place(|| server.stop());
    assert!(stopped.success(), "{stopped}");
    let registry = LocalCredentialStore::open(
        gateway.root.path().join("data/ci/auth"),
        "credentials.v1.json",
        std::sync::Arc::new(nessa_auth::adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
    )
    .unwrap();
    assert!(registry.pending_pairings().unwrap().is_empty());
}

/// Rows S3, S6: a restart ends an Available invitation as Restarted by the
/// gateway, keeps the same key, and frees the slot for a new code.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_restart_ends_available_and_keeps_the_key() {
    let mut gateway = Gateway::new(true);
    let server = tokio::task::block_in_place(|| gateway.start());
    let created = tokio::task::block_in_place(|| gateway.owner().ok("pairing.create", json!({})));
    let key = gateway.key();
    assert!(tokio::task::block_in_place(|| server.stop()).success());
    let server = tokio::task::block_in_place(|| gateway.start());
    tokio::task::block_in_place(|| {
        let mut owner = gateway.owner();
        let status = owner.ok(
            "pairing.status",
            json!({"invitationId": invitation(&created["status"])}),
        );
        assert_eq!(status["phase"], "terminal");
        assert_eq!(status["terminal"]["cause"], "restarted");
        assert_eq!(status["terminal"]["initiator"], json!({"kind": "system"}));
        owner.ok("pairing.create", json!({}));
    });
    assert_eq!(gateway.key(), key, "the key is restored, not regenerated");
    assert!(tokio::task::block_in_place(|| server.stop()).success());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_disabled_then_enabled_keeps_one_key_and_avoids_org_keys_not_rotated() {
    let mut gateway = Gateway::new(false);
    let statement_key_path = gateway
        .root
        .path()
        .join("data/ci/statement-signer/gateway-key");
    let log_path = gateway.root.path().join("server.log");
    let config_path = gateway.root.path().join("data/ci/config.json");

    let server = tokio::task::block_in_place(|| gateway.start());
    assert!(!gateway.private_directory().exists());
    let key_disabled = std::fs::read(&statement_key_path).unwrap();
    let log_disabled = std::fs::read_to_string(&log_path).unwrap();
    assert!(
        !log_disabled.contains("OrgKeysNotRotated"),
        "unexpected OrgKeysNotRotated on native-disabled boot: {log_disabled}"
    );
    assert!(tokio::task::block_in_place(|| server.stop()).success());

    std::fs::write(
        &config_path,
        json!({"native": {"listenAddress": "127.0.0.1:0"}}).to_string(),
    )
    .unwrap();
    gateway.native_enabled = true;
    let server = tokio::task::block_in_place(|| gateway.start());
    let key_enabled = gateway.key();
    assert_eq!(key_enabled, key_disabled);
    let log_enabled = std::fs::read_to_string(&log_path).unwrap();
    assert!(
        !log_enabled.contains("OrgKeysNotRotated"),
        "unexpected OrgKeysNotRotated on native-enabled boot: {log_enabled}"
    );
    assert!(tokio::task::block_in_place(|| server.stop()).success());

    std::fs::write(&config_path, json!({}).to_string()).unwrap();
    gateway.native_enabled = false;
    let server = tokio::task::block_in_place(|| gateway.start());
    assert_eq!(gateway.key(), key_disabled);
    let log_re_disabled = std::fs::read_to_string(&log_path).unwrap();
    assert!(
        !log_re_disabled.contains("OrgKeysNotRotated"),
        "unexpected OrgKeysNotRotated on native-re-disabled boot: {log_re_disabled}"
    );
    assert!(tokio::task::block_in_place(|| server.stop()).success());
}

/// The actions a credential `token` carries, read from the registry at `data`.
async fn grants(data: &Path, token: &str) -> Vec<String> {
    let store = LocalCredentialStore::open(
        data.join("ci/auth"),
        "credentials.v1.json",
        std::sync::Arc::new(nessa_auth::adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
    )
    .unwrap();
    let gateway = AudienceId::new(store.gateway_id().unwrap()).unwrap();
    let evidence = CredentialEvidence::new(token.trim().as_bytes().to_vec()).unwrap();
    let verified = store.verify(&evidence, &gateway).await.unwrap();
    let mut actions = store
        .read(&verified.credential_id)
        .await
        .unwrap()
        .credential
        .grants()
        .iter()
        .map(|grant| grant.action().as_str().to_owned())
        .collect::<Vec<_>>();
    actions.sort();
    actions
}

const OWNER_GRANTS: [&str; 4] = [
    "conversation.read",
    "conversation.write",
    "credential.manage",
    "server.read",
];

/// Row S17 (panel): the default `nessa-panel` surface carries the owner set,
/// whether `auth init` provisioned it or `provision-surface` without
/// `--grants` provisioned it again.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn default_panel_surface_carries_the_owner_grants() {
    let gateway = Gateway::new(false);
    let data = gateway.root.path().join("data");
    let panel = data.join("ci/auth/surfaces/nessa-panel.token");
    assert_eq!(
        grants(&data, &std::fs::read_to_string(&panel).unwrap()).await,
        OWNER_GRANTS
    );
    assert_eq!(grants(&data, &gateway.token).await, OWNER_GRANTS);
    std::fs::remove_file(&panel).unwrap();
    let again = command(&data)
        .args([
            "auth",
            "provision-surface",
            "--local",
            "--surface-id",
            "nessa-panel",
        ])
        .output()
        .unwrap();
    assert!(
        again.status.success(),
        "{}",
        String::from_utf8_lossy(&again.stderr)
    );
    assert_eq!(
        grants(&data, &std::fs::read_to_string(&panel).unwrap()).await,
        OWNER_GRANTS
    );
}

/// Row S18: an owner credential issued under the earlier three-action set
/// cannot create a code; `auth recover-owner` re-issues it for the same owner
/// with the current set, revoking the old one, and the new one can.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recovered_old_owner_can_pair_devices() {
    let mut gateway = Gateway::new(true);
    let data = gateway.root.path().join("data");
    let (old, owner_principal, organization_id, gateway_id) = {
        let store = LocalCredentialStore::open(
            data.join("ci/auth"),
            "credentials.v1.json",
            std::sync::Arc::new(nessa_auth::adapters::cedar::CedarPolicyEvaluator::new().unwrap()),
        )
        .unwrap();
        let issued = store
            .recover_owner(
                "old-owner".into(),
                &["server.read", "conversation.write", "credential.manage"],
                RuntimeClock.unix_seconds(),
                None,
            )
            .unwrap();
        assert!(
            issued.metadata.principal_id.starts_with("pe_"),
            "{}",
            issued.metadata.principal_id
        );
        (
            String::from_utf8(issued.evidence.expose_bytes().to_vec()).unwrap(),
            issued.metadata.principal_id,
            issued.metadata.organization_id,
            issued.metadata.audience_id,
        )
    };
    gateway.token = old.clone();
    let server = tokio::task::block_in_place(|| gateway.start());
    let refused =
        tokio::task::block_in_place(|| gateway.owner().refused("pairing.create", json!({})));
    assert_eq!(
        refused, "forbidden",
        "the earlier owner set cannot propose a consent"
    );
    assert!(tokio::task::block_in_place(|| server.stop()).success());
    let next_file = gateway.root.path().join("owner-next.token");
    let recovered = command(&data)
        .args(["auth", "recover-owner", "--local", "--owner-token-file"])
        .arg(&next_file)
        .output()
        .unwrap();
    assert!(
        recovered.status.success(),
        "{}",
        String::from_utf8_lossy(&recovered.stderr)
    );
    let next = std::fs::read_to_string(&next_file)
        .unwrap()
        .trim()
        .to_owned();
    assert_eq!(grants(&data, &next).await, OWNER_GRANTS);
    let mut gateway = Gateway {
        token: next,
        ..gateway
    };
    let server = tokio::task::block_in_place(|| gateway.start());
    let native = gateway.native.expect("start reports the native address");
    let created = tokio::task::block_in_place(|| {
        let mut owner = gateway.owner();
        let session = owner.ok("auth.session", json!({}));
        assert_eq!(
            session["principalId"], owner_principal,
            "the owner identity is preserved"
        );
        assert_eq!(session["organizationId"], organization_id);
        assert_eq!(session["gatewayId"], gateway_id);
        owner.ok("pairing.create", json!({}))
    });
    let id = invitation(&created["status"]);
    let client_root = tempfile::tempdir().unwrap();
    let (_, store) = pending(client_root.path(), "device");
    let client = NativeEnrollmentClient::new(store, RuntimeDependencies::default().clock);
    let code = ManualCode::parse(created["code"].as_str().unwrap().as_bytes()).unwrap();
    let claimed = tokio::time::timeout(
        WAIT,
        client.enroll(TcpStream::connect(native).unwrap(), code, OsEntropy),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(
        matches!(claimed, NativePairingStatus::Claimed(_)),
        "the device claims the invitation: {claimed:?}"
    );
    let approved = tokio::task::block_in_place(|| {
        let mut owner = gateway.owner();
        let status = owner.ok("pairing.status", json!({"invitationId": id}));
        assert_eq!(status["phase"], "claimed");
        let approved = owner.ok(
            "pairing.approve",
            json!({"invitationId": id, "deviceKey": status["claimedDeviceKey"]}),
        );
        assert!(approved.get("activationStopped").is_none(), "{approved}");
        approved["status"].clone()
    });
    assert_eq!(approved["phase"], "active", "{approved}");
    client.shutdown().await;
    // The earlier owner credential is revoked.
    let (answer, close) =
        tokio::task::block_in_place(|| refused_authentication(gateway.product(), &old));
    assert_eq!(answer["id"], "1");
    assert_eq!(answer["ok"], false);
    assert_eq!(
        answer["error"]["code"], "unauthorized",
        "a revoked credential is refused as unauthorized: {answer}"
    );
    // Then the session closes with the published `authentication_failed` code.
    let schema: Value = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../protocol/product/v1.json"
    )))
    .unwrap();
    let authentication_failed =
        &schema["$defs"]["SessionCloseReason"]["x-close-policy"]["authentication_failed"];
    assert_eq!(
        Some(u64::from(close)),
        authentication_failed["webSocketCode"].as_u64()
    );
    assert!(tokio::task::block_in_place(|| server.stop()).success());
}

/// Authenticate `credential` on a fresh socket; return the gateway's answer
/// and the close code it ends the session with.
fn refused_authentication(address: SocketAddr, credential: &str) -> (Value, u16) {
    let (mut socket, _) = tungstenite::connect(format!("ws://{address}/session")).unwrap();
    let challenge: Value = loop {
        if let tungstenite::Message::Text(text) = socket.read().unwrap() {
            break serde_json::from_str(&text).unwrap();
        }
    };
    socket
        .send(tungstenite::Message::Text(
            json!({"type": "req", "id": "1", "method": "session.authenticate", "params": {
                "minVersion": 1, "maxVersion": 1, "nonce": challenge["payload"]["nonce"],
                "credential": credential, "client": {"id": "nessa-cli"},
                "surface": {"kind": "cli", "instance": "nessa-cli"}}})
            .to_string()
            .into(),
        ))
        .unwrap();
    let answer: Value = loop {
        if let tungstenite::Message::Text(text) = socket.read().unwrap() {
            break serde_json::from_str(&text).unwrap();
        }
    };
    loop {
        match socket.read().unwrap() {
            tungstenite::Message::Close(Some(frame)) => return (answer, frame.code.into()),
            tungstenite::Message::Close(None) => panic!("the session closed without a reason"),
            _ => continue,
        }
    }
}

/// The public half of a composed gateway's own native key, from its key file
/// (the key's magic, then its seed), and the seed itself.
fn native_key(gateway: &Gateway) -> ([u8; 44], [u8; 32]) {
    let bytes = gateway.key();
    let seed: [u8; 32] = bytes[4..].try_into().unwrap();
    let identity = NativeIdentity::restore(
        nessa_auth::application::pairing::PrivateKeyMaterial::new(zeroize::Zeroizing::new(seed)),
    )
    .unwrap();
    (identity.public_spki(), seed)
}

/// Rows P1, P2 and P5 between two composed processes: gateway B's owner
/// enrolls B into gateway A's peer invitation with `peer.enroll`. A device
/// invitation is refused first and leaves nothing. A sees B's own native key
/// claim; B's record pins A's key and holds no copy of B's private key; B
/// lists the peer and forgets it locally.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_composed_gateway_enrolls_into_another_with_its_own_key() {
    let mut a = Gateway::new(true);
    let mut b = Gateway::new(true);
    let server_a = tokio::task::block_in_place(|| a.start());
    let server_b = tokio::task::block_in_place(|| b.start());
    let native = a
        .native
        .expect("start reports the native address")
        .to_string();
    let (a_pin, _) = native_key(&a);
    let (b_pin, b_seed) = native_key(&b);
    let records = b.root.path().join("data/ci/peer-gateways");
    tokio::task::block_in_place(|| {
        let mut owner_a = a.owner();
        let mut owner_b = b.owner();
        let device = owner_a.ok("pairing.create", json!({}));
        assert_eq!(
            owner_b.refused(
                "peer.enroll",
                json!({"address": native, "code": device["code"]})
            ),
            "peer_wrong_invitation"
        );
        assert_eq!(std::fs::read_dir(&records).unwrap().count(), 0);
        owner_a.ok(
            "pairing.cancel",
            json!({"invitationId": invitation(&device["status"])}),
        );

        let created = owner_a.ok("pairing.create", json!({"enrollee": "gateway"}));
        let enrolled = owner_b.ok(
            "peer.enroll",
            json!({"address": native, "code": created["code"]}),
        );
        assert_eq!(enrolled["phase"], "pending", "{enrolled}");
        assert_eq!(enrolled["peerKey"], json!(&a_pin[12..]));
        let status = owner_a.ok(
            "pairing.status",
            json!({"invitationId": invitation(&created["status"])}),
        );
        assert_eq!(status["phase"], "claimed");
        assert_eq!(status["claimedDeviceKey"], json!(&b_pin[12..]));

        let hex: String = a_pin[12..]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let bytes = std::fs::read(records.join(format!("{hex}.json"))).unwrap();
        let record: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(record["pin"], STANDARD.encode(a_pin));
        assert_eq!(record["gatewayKey"], STANDARD.encode(b_pin));
        assert!(
            !bytes.windows(32).any(|window| window == b_seed)
                && !String::from_utf8_lossy(&bytes).contains(&STANDARD.encode(b_seed)),
            "B's record holds no copy of B's private key"
        );

        let listed = owner_b.ok("peer.list", json!({}));
        assert_eq!(listed["items"].as_array().unwrap().len(), 1, "{listed}");
        assert_eq!(listed["items"][0]["address"], native);
        owner_b.ok("peer.forget", json!({"peerKey": &a_pin[12..]}));
        assert_eq!(owner_b.ok("peer.list", json!({}))["items"], json!([]));
        assert_eq!(std::fs::read_dir(&records).unwrap().count(), 0);
    });
    assert!(tokio::task::block_in_place(|| server_b.stop()).success());
    assert!(tokio::task::block_in_place(|| server_a.stop()).success());
}

#[path = "mounted/same_person.rs"]
mod same_person;
