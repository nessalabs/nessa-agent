use super::*;
use crate::test_common::{bootstrap::OwnerBootstrap, http::ServedProduct};
use nessa_auth_pairing::{
    adapters::pairing::NativeIdentity, application::pairing::PrivateKeyMaterial,
    domain::pairing::OwnerPhoneRequestId,
};
use nessa_contract_machines::shapes::{PhoneDiscovery, PhonesAuthorizeParams};
use nessa_product_codecs::owner_phone;
use serde_json::{json, Value};
use std::io::ErrorKind;
use zeroize::Zeroizing;

#[path = "../device_pairing/product_client.rs"]
#[expect(dead_code, reason = "composition tests read no pushed events")]
pub(super) mod client;
use client::ProductClient;

fn credential(registry: &Arc<RegistryFile>) -> String {
    let issued = SignInStore::new(Arc::clone(registry))
        .bootstrap(
            OwnerBootstrap::new(
                SystemClock.unix_seconds() - 1,
                nessa_types::permissions::owner(),
            )
            .credential_id("phone-root")
            .build(),
        )
        .unwrap();
    String::from_utf8(issued.evidence.expose_bytes().to_vec()).unwrap()
}

pub(super) struct OwnerPhoneHarness {
    pub(super) namespace: Namespace,
    pub(super) registry: Arc<RegistryFile>,
    pub(super) receivers: Arc<LocalReceiverAuthority>,
    pub(super) token: String,
    bound: BoundNative,
    serving: ServedProduct,
}

impl OwnerPhoneHarness {
    pub(super) async fn start() -> Self {
        Self::start_with(|_| {}, |commands| commands, |state, _| state).await
    }

    pub(super) async fn start_with(
        configure_inputs: impl FnOnce(&mut NativeInputs),
        configure_commands: impl FnOnce(PairingOwnerCommands) -> PairingOwnerCommands,
        configure_state: impl FnOnce(
            ProductRouteState,
            &Arc<LocalReceiverAuthority>,
        ) -> ProductRouteState,
    ) -> Self {
        Self::start_with_context(
            configure_inputs,
            configure_commands,
            |state, receivers, _, _| configure_state(state, receivers),
        )
        .await
    }

    pub(super) async fn start_with_context(
        configure_inputs: impl FnOnce(&mut NativeInputs),
        configure_commands: impl FnOnce(PairingOwnerCommands) -> PairingOwnerCommands,
        configure_state: impl FnOnce(
            ProductRouteState,
            &Arc<LocalReceiverAuthority>,
            &Namespace,
            &Arc<RegistryFile>,
        ) -> ProductRouteState,
    ) -> Self {
        let namespace = Namespace::new();
        let registry = namespace.registry();
        let token = credential(&registry);
        let mut inputs = namespace.inputs(registry.clone());
        let receivers = inputs.receivers.clone();
        configure_inputs(&mut inputs);
        let (prepared, commands, _peers) = prepared_loopback(inputs).await;
        let commands = Arc::new(configure_commands(commands));
        let state = configure_state(
            paired(product(registry.clone()), commands),
            &receivers,
            &namespace,
            &registry,
        );
        let bound = bind(
            prepared,
            RuntimeDependencies::default().clock,
            state.clone(),
        )
        .await
        .unwrap();
        let serving = ServedProduct::start(state).await;
        Self {
            namespace,
            registry,
            receivers,
            token,
            bound,
            serving,
        }
    }

    pub(super) fn address(&self) -> SocketAddr {
        self.serving.address()
    }

    pub(super) async fn shutdown(self) {
        self.serving.shutdown().await;
        drop(self.bound);
    }
}

pub(super) struct RunningOwnerPhoneHarness {
    pub(super) namespace: Namespace,
    pub(super) registry: Arc<RegistryFile>,
    pub(super) receivers: Arc<LocalReceiverAuthority>,
    pub(super) token: String,
    running: RunningNative,
    failed: watch::Receiver<Option<ErrorKind>>,
    serving: ServedProduct,
}

impl RunningOwnerPhoneHarness {
    pub(super) async fn start() -> Self {
        Self::start_with(|state, _, _, _| state).await
    }

    pub(super) async fn start_with(
        configure_state: impl FnOnce(
            ProductRouteState,
            &Arc<LocalReceiverAuthority>,
            &Namespace,
            &Arc<RegistryFile>,
        ) -> ProductRouteState,
    ) -> Self {
        let harness = OwnerPhoneHarness::start_with_context(|_| {}, |c| c, configure_state).await;
        let (failure, failed) = watch::channel(None);
        let running = start(harness.bound, failure);
        Self {
            namespace: harness.namespace,
            registry: harness.registry,
            receivers: harness.receivers,
            token: harness.token,
            running,
            failed,
            serving: harness.serving,
        }
    }

    pub(super) fn address(&self) -> SocketAddr {
        self.serving.address()
    }

    pub(super) async fn shutdown(mut self) {
        self.running.signal_stop();
        assert!(matches!(
            tokio::time::timeout(WAIT, self.running.join()).await,
            Ok(Ok(()))
        ));
        assert!(self.failed.borrow().is_none());
        self.serving.shutdown().await;
    }
}

fn signed(client: &mut ProductClient, nonce: u8) -> Value {
    let discovery: PhoneDiscovery =
        serde_json::from_value(client.ok("phones.getEndpoint", json!({}))).unwrap();
    let context = owner_phone::context(discovery).unwrap();
    let identity =
        NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new([nonce; 32]))).unwrap();
    let request = context
        .request(
            OwnerPhoneRequestId::new([nonce; 16]).unwrap(),
            identity.device_key(),
        )
        .unwrap();
    serde_json::to_value(PhonesAuthorizeParams {
        original: owner_phone::original(&request).unwrap(),
        signature: identity
            .sign_owner_phone_request(&request)
            .unwrap()
            .into_iter()
            .map(u64::from)
            .collect(),
    })
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn signed_setup_from_empty_ledger_activates_once_and_reads_exact_original() {
    let harness = OwnerPhoneHarness::start().await;
    assert!(
        DeviceStore::new(Arc::clone(&harness.registry))
            .pending_pairings()
            .unwrap()
            .is_empty(),
        "positive must begin without seeded consent"
    );
    let address = harness.address();
    tokio::task::block_in_place(|| {
        let mut client = ProductClient::connect(address, &harness.token);
        let params = signed(&mut client, 61);
        let registry_path = harness.namespace.root().join("auth/credentials.json");
        let before = std::fs::read(&registry_path).unwrap();
        for malformed in [
            json!([]),
            json!(null),
            json!([params["original"], params["signature"]]),
        ] {
            assert_eq!(
                client.refused("phones.authorize", malformed),
                "invalid_request"
            );
        }
        assert!(
            std::fs::read(&registry_path).unwrap() == before,
            "malformed input leaves the complete registry revision and bytes unchanged"
        );
        let initial = client.ok("phones.authorize", params.clone());
        assert_eq!(initial["phase"], "active", "{initial}");
        assert_eq!(initial["original"], params["original"]);
        assert!(initial["credentialId"].is_string());
        assert!(initial["receiver"]["accessEpoch"].is_u64());
        let replay = client.ok("phones.authorize", params);
        assert_eq!(
            replay, initial,
            "same original must not replace invitation, stage or receiver"
        );
        let read = client.ok(
            "phones.getAuthorization",
            json!({ "ofRequestId": initial["original"]["requestId"],
            "originalDigest": initial["originalDigest"] }),
        );
        assert_eq!(read, initial);
        let mut changed = initial["originalDigest"].clone();
        changed[0] = json!((changed[0].as_u64().unwrap() + 1) % 256);
        assert_eq!(
            client.refused(
                "phones.getAuthorization",
                json!({ "ofRequestId": initial["original"]["requestId"],
            "originalDigest": changed })
            ),
            "pairing_conflict"
        );
    });
    assert!(
        DeviceStore::new(Arc::clone(&harness.registry))
            .pending_pairings()
            .unwrap()
            .is_empty(),
        "completed setup leaves no unfinished enrollment"
    );
    harness.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exact_replay_returns_the_stored_original_when_entropy_is_unavailable() {
    use nessa_auth_pairing::adapters::pairing::{rand::Error, CryptoRng, OsEntropy, RngCore};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct RefuseEntropy(Arc<AtomicUsize>);
    impl RngCore for RefuseEntropy {
        fn next_u32(&mut self) -> u32 {
            0
        }
        fn next_u64(&mut self) -> u64 {
            0
        }
        fn fill_bytes(&mut self, bytes: &mut [u8]) {
            bytes.fill(0);
        }
        fn try_fill_bytes(&mut self, _: &mut [u8]) -> Result<(), Error> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Err(Error::from(
                std::num::NonZeroU32::new(Error::CUSTOM_START).unwrap(),
            ))
        }
    }
    impl CryptoRng for RefuseEntropy {}

    let draws = Arc::new(AtomicUsize::new(0));
    let calls = Arc::new(AtomicUsize::new(0));
    let harness = OwnerPhoneHarness::start_with(
        |_| {},
        |commands| {
            let calls = calls.clone();
            let draws = draws.clone();
            commands.with_entropy(Arc::new(move || {
                let n = calls.fetch_add(1, Ordering::SeqCst);
                if n == 0 {
                    Box::new(OsEntropy)
                        as Box<dyn nessa_device_pairing::infrastructure::InvitationEntropy>
                } else {
                    Box::new(RefuseEntropy(draws.clone()))
                        as Box<dyn nessa_device_pairing::infrastructure::InvitationEntropy>
                }
            }))
        },
        |state, _| state,
    )
    .await;
    let address = harness.address();
    tokio::task::block_in_place(|| {
        let mut client = ProductClient::connect(address, &harness.token);
        let params = signed(&mut client, 62);
        let initial = client.ok("phones.authorize", params.clone());
        assert_eq!(initial["phase"], "active", "{initial}");
        let replay = client.ok("phones.authorize", params);
        assert_eq!(replay, initial);
        assert_eq!(draws.load(Ordering::SeqCst), 0);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    });
    harness.shutdown().await;
}

#[path = "owner_phone_expiry.rs"]
mod expiry;
#[path = "owner_phone_route_refusals.rs"]
mod refusals;

#[path = "owner_phone_late_pair.rs"]
mod late_pair;
#[path = "owner_phone_recovery.rs"]
mod recovery;

#[path = "owner_phone_method_admission.rs"]
mod method_admission;
