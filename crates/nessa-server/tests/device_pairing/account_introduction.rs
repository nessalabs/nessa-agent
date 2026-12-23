use super::introduction::{introduce_on, phone};
use super::owner_routes::{blocking, serve};
use super::product_client::ProductClient;
use super::support::{sockets, Fixture, NOW_MS, WAIT};
use async_trait::async_trait;
use nessa_account_key::application::SignedIn;
use nessa_auth::{
    adapters::pairing::OsEntropy,
    application::{
        credential_admin::{
            CredentialIssuePurpose, IssueCredentialOutcome, IssueCredentialRequest,
        },
        dto::{
            CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
            PrincipalInputDto, PrincipalKindDto, ResourceDto,
        },
        pairing::PairingStore,
    },
    domain::pairing::{AttemptId, PairingPhase},
};
use nessa_cloud_client::contract::DeviceList;
use nessa_device_pairing::infrastructure::{IntroductionWiring, NativeEnrollmentConnections};
use nessa_gateway::nessa_cloud::{
    application::{
        AccountDevices, CloudAccess, CloudCallbackListener, CloudConnectionStore, CloudSignIns,
        DevicesUnread, NessaCloudConnections, PendingCloudCallback, StoreError,
    },
    domain::{AccountToken, AdmissionToken, CloudAccount, CloudTier, VerifiedCloudConnection},
    infrastructure::{
        CloudGatewayIdentity, CloudIntroductionAudit, CloudIntroductionVerifier,
        ConfiguredCloudEndpoint, DurableNessaCloudAudit, Ed25519CloudTokenVerifier,
        NessaCloudConfig,
    },
};
use nessa_protocol::nessa_cloud::{
    devices::IntroductionMessage,
    encode_hex,
    tokens::{sign_token, PHONE_CONTEXT},
};
use nessa_protocol::pairing::wire::{AccountIntroduction, NativePairingReply, NativePairingStatus};
use nessa_server::app::dependencies::RuntimeDependencies;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};

const USER: &str = "user_owner";

struct Unlocked;
impl CloudAccess for Unlocked {
    fn generation(&self) -> Option<u64> {
        Some(1)
    }
}

#[derive(Default)]
struct Stored(Mutex<HashMap<u64, VerifiedCloudConnection>>);
#[async_trait]
impl CloudConnectionStore for Stored {
    async fn load(&self, generation: u64) -> Result<Option<VerifiedCloudConnection>, StoreError> {
        Ok(self.0.lock().unwrap().get(&generation).cloned())
    }
    async fn save(&self, generation: u64, c: &VerifiedCloudConnection) -> Result<(), StoreError> {
        self.0.lock().unwrap().insert(generation, c.clone());
        Ok(())
    }
    async fn delete(&self, generation: u64) -> Result<(), StoreError> {
        self.0.lock().unwrap().remove(&generation);
        Ok(())
    }
}

struct NoCallbacks;
#[async_trait]
impl CloudCallbackListener for NoCallbacks {
    async fn open(&self) -> std::io::Result<Box<dyn PendingCloudCallback>> {
        Err(std::io::ErrorKind::Unsupported.into())
    }
}

struct NoDevices;
#[async_trait]
impl AccountDevices for NoDevices {
    async fn read_now(&self) -> Result<DeviceList, DevicesUnread> {
        Err(DevicesUnread::SignedOut)
    }
}

fn issuer() -> CloudGatewayIdentity {
    CloudGatewayIdentity::from_seed(&[0x42; 32]).unwrap()
}

fn account_phone() -> CloudGatewayIdentity {
    CloudGatewayIdentity::from_seed(&[0x17; 32]).unwrap()
}

fn sign_in(fixture: &Fixture) {
    bind(fixture, Arc::new(NoDevices));
}

pub fn bind(fixture: &Fixture, devices: Arc<dyn AccountDevices>) {
    let config = NessaCloudConfig::parse(
        json!({
            "webUrl": "https://cloud.nessalabs.ai",
            "hooksUrl": "https://eu1.hooks.nessalabs.ai",
            "devicesUrl": "https://devices.nessa.page",
            "pagesUrl": "https://nessa.page",
            "issuerPublicKey": issuer().public_key().to_hex(),
        })
        .to_string()
        .as_bytes(),
    )
    .unwrap();
    let mac = CloudGatewayIdentity::from_seed(&[0x24; 32]).unwrap();
    let stored = Arc::new(Stored::default());
    stored.0.lock().unwrap().insert(
        1,
        VerifiedCloudConnection::new(
            CloudAccount::new(USER.into(), None, None, CloudTier::Free, 4_000_000_000).unwrap(),
            mac.public_key(),
            "https://eu1.hooks.nessalabs.ai".into(),
            AdmissionToken::new("admission.token".into()).unwrap(),
        )
        .unwrap()
        .with_account_token(Some(AccountToken::new("account.token".into()).unwrap())),
    );
    let audit = Arc::new(DurableNessaCloudAudit::new(
        fixture.directory.path().join("nessa-cloud-audit"),
        fixture.time.clone(),
    ));
    let access = Arc::new(Unlocked);
    let connections = Arc::new(NessaCloudConnections::new(
        access.clone(),
        stored,
        Arc::new(ConfiguredCloudEndpoint::new(
            config.clone(),
            mac.public_key(),
        )),
        Arc::new(Ed25519CloudTokenVerifier::from_config(&config)),
        Arc::new(NoCallbacks),
        audit.clone(),
        fixture.time.clone(),
    ));
    fixture.gateway.bind_introductions(IntroductionWiring {
        verifier: Arc::new(CloudIntroductionVerifier::new(
            config.issuer_public_key,
            Arc::new(SignedIn::new(Arc::new(CloudSignIns {
                access,
                connections,
            }))),
            devices,
        )),
        audit: Arc::new(CloudIntroductionAudit::new(audit)),
    });
}

fn introduction(fixture: &Fixture, seed: u8, user: &str) -> AccountIntroduction {
    let phone_key = *account_phone().public_key().as_bytes();
    let claims = json!({
        "user_id": user,
        "phone_key": encode_hex(&phone_key),
        "tier": "free",
        "iat": 100,
        "exp": 1_000_000,
    });
    let issuer = issuer();
    let phone_token = sign_token(&serde_json::to_vec(&claims).unwrap(), PHONE_CONTEXT, |m| {
        issuer.sign(m)
    });
    let message = IntroductionMessage {
        native_key: fixture.gateway.identity().public_key(),
        device_key: *phone(seed).device_key().bytes(),
        attempt: [0x55; 16],
        issued_at_ms: NOW_MS,
        phone_token: &phone_token,
        device_name: "Ada’s iPhone",
        platform: "ios",
    };
    let signature = account_phone().sign(&message.bytes().unwrap());
    AccountIntroduction {
        attempt: AttemptId::new([0x55; 16]),
        phone_token: phone_token.clone(),
        phone_key,
        device_name: "Ada’s iPhone".into(),
        platform: "ios".into(),
        issued_at_ms: NOW_MS,
        signature,
    }
}

async fn introduce(fixture: &Fixture, seed: u8, wire: AccountIntroduction) -> NativePairingReply {
    let (server, stream) = sockets();
    let connections = Arc::new(NativeEnrollmentConnections::new(
        fixture.gateway.clone(),
        RuntimeDependencies::default().clock,
    ));
    let serving = connections.clone();
    let served = tokio::spawn(async move { serving.serve(server, OsEntropy).await });
    let pin = fixture.gateway.identity().public_spki();
    let device = tokio::task::spawn_blocking(move || introduce_on(stream, pin, seed, wire));
    let reply = tokio::time::timeout(WAIT, device)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    tokio::time::timeout(WAIT, served)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    connections.shutdown().await;
    reply
}

fn reader(fixture: &Fixture) -> String {
    let IssueCredentialOutcome::Issued { evidence, .. } = fixture
        .registry
        .issue_sync(IssueCredentialRequest {
            purpose: CredentialIssuePurpose::Product,
            request_id: "reader-request".into(),
            issuer_principal_id: "owner".into(),
            credential_id: "reader-credential".into(),
            principal: PrincipalInputDto {
                id: "reader".into(),
                kind: PrincipalKindDto::Agent,
                display_name: None,
            },
            membership: MembershipInputDto {
                id: "reader-membership".into(),
                principal_id: "reader".into(),
                organization_id: "org".into(),
                role: MembershipRoleDto::Member,
                state: MembershipStateDto::Active,
            },
            audience_id: "gateway".into(),
            issued_at: 100,
            expires_at: None,
            grants: vec![CredentialGrantDto {
                action: "conversation.read".into(),
                resource: ResourceDto {
                    organization_id: "org".into(),
                    id: "gateway".into(),
                },
            }],
        })
        .unwrap()
    else {
        panic!("a reader credential is issued");
    };
    String::from_utf8(evidence.expose_bytes().to_vec()).unwrap()
}

pub fn audited(fixture: &Fixture) -> Vec<Value> {
    let mut records: Vec<Value> =
        std::fs::read_dir(fixture.directory.path().join("nessa-cloud-audit"))
            .unwrap()
            .map(|entry| {
                serde_json::from_slice(&std::fs::read(entry.unwrap().path()).unwrap()).unwrap()
            })
            .collect();
    records.sort_by_key(|record| record["event"].as_str().unwrap().to_owned());
    records
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_053_an_account_phone_introduces_itself_and_the_owner_approves_it() {
    let fixture = Fixture::phone_owner().await;
    sign_in(&fixture);
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    let mut owner = blocking(|| ProductClient::connect(address, &token));
    assert_eq!(
        blocking(|| owner.event("pairing.waiting")),
        json!({"items": []})
    );
    let NativePairingReply::Status(NativePairingStatus::Claimed(consent)) =
        introduce(&fixture, 0x51, introduction(&fixture, 0x51, USER)).await
    else {
        panic!("the phone is answered Claimed");
    };
    let id = *consent.public().invitation().bytes();
    let waiting = blocking(|| owner.event("pairing.waiting"));
    let item = &waiting["items"][0];
    assert_eq!(waiting["items"].as_array().unwrap().len(), 1);
    assert_eq!(item["invitationId"], json!(id));
    assert_eq!(item["phase"], "claimed");
    assert_eq!(item["class"], "gateway-owner-conversation-read-write");
    assert_eq!(
        item["claimedDeviceKey"],
        json!(phone(0x51).device_key().bytes())
    );
    assert_eq!(
        item["introduction"],
        json!({
            "source": "nessaCloud",
            "deviceName": "Ada’s iPhone",
            "platform": "ios",
            "phoneKey": account_phone().public_key().as_bytes(),
        })
    );
    let pending = blocking(|| owner.ok("pairing.pending", json!({})));
    assert!(
        pending["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|pending| pending["invitationId"] == json!(id)
                && pending["introduction"].is_object())
    );
    let approved = blocking(|| {
        owner.ok(
            "pairing.approve",
            json!({"invitationId": id, "deviceKey": phone(0x51).device_key().bytes()}),
        )
    });
    assert_eq!(approved["status"]["phase"], "active", "{approved}");
    assert_eq!(
        blocking(|| owner.event("pairing.waiting")),
        json!({"items": []})
    );
    let record = fixture
        .registry
        .read_pairing(consent.public().invitation())
        .unwrap();
    assert_eq!(record.phase(), PairingPhase::Active);
    assert_eq!(record.owner_approved_key(), Some(phone(0x51).device_key()));
    let audit = audited(&fixture);
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0]["event"], "phone-introduced");
    assert_eq!(
        audit[0]["initiator"]["principalId"],
        format!("device:{}", encode_hex(phone(0x51).device_key().bytes()))
    );
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_054_another_account_is_refused_and_only_an_owner_hears_of_waiting_phones() {
    let fixture = Fixture::phone_owner().await;
    sign_in(&fixture);
    assert!(matches!(
        introduce(&fixture, 0x52, introduction(&fixture, 0x52, "user_other")).await,
        NativePairingReply::IntroductionRefused(
            nessa_auth::domain::pairing::IntroductionRefusal::NotThisAccount
        )
    ));
    assert!(fixture.registry.pending_pairings().unwrap().is_empty());
    assert_eq!(audited(&fixture)[0]["event"], "phone-introduction-refused");
    assert_eq!(
        audited(&fixture)[0]["detail"]["failure"],
        "not_this_account"
    );
    introduce(&fixture, 0x51, introduction(&fixture, 0x51, USER)).await;
    let address = serve(&fixture, true).await;
    let reader = reader(&fixture);
    let heard = blocking(|| {
        let mut client = ProductClient::connect(address, &reader);
        assert_eq!(client.refused("pairing.pending", json!({})), "forbidden");
        client.events_within("pairing.waiting", Duration::from_millis(500))
    });
    assert!(heard.is_empty(), "{heard:?}");
    let token = fixture.owner_token.clone();
    let waiting = blocking(|| ProductClient::connect(address, &token).event("pairing.waiting"));
    assert_eq!(waiting["items"].as_array().unwrap().len(), 1);
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spec_ndev_059_two_identical_asks_at_once_share_one_record() {
    let fixture = Fixture::phone_owner().await;
    sign_in(&fixture);
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    let mut owner = blocking(|| ProductClient::connect(address, &token));
    assert_eq!(
        blocking(|| owner.event("pairing.waiting")),
        json!({"items": []})
    );
    let (first, second) = tokio::join!(
        introduce(&fixture, 0x51, introduction(&fixture, 0x51, USER)),
        introduce(&fixture, 0x51, introduction(&fixture, 0x51, USER)),
    );
    let claimed = |reply: NativePairingReply| match reply {
        NativePairingReply::Status(NativePairingStatus::Claimed(consent)) => {
            consent.public().invitation()
        }
        other => panic!("both asks are answered with the one Claimed record, got {other:?}"),
    };
    let invitation = claimed(first);
    assert_eq!(claimed(second), invitation);
    let pending = fixture.registry.pending_pairings().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].id(), invitation);
    let waiting = blocking(|| owner.event("pairing.waiting"));
    assert_eq!(waiting["items"].as_array().unwrap().len(), 1, "{waiting}");
    assert_eq!(
        waiting["items"][0]["invitationId"],
        json!(invitation.bytes())
    );
    let audit = audited(&fixture);
    assert!(
        audit
            .iter()
            .all(|record| record["event"] == "phone-introduced"),
        "neither ask is refused: {audit:?}"
    );
    fixture.gateway.shutdown().await;
}
