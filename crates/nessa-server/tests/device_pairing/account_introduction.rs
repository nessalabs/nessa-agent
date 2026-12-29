use super::introduction::{introduce_on, phone};
use super::owner_routes::{blocking, serve, serve_with, Linking};
use super::product_client::ProductClient;
use super::support::{sockets, Fixture, NOW_MS, WAIT};
use async_trait::async_trait;
use nessa_account_sign_in::{
    application::{Holding, SignedIn},
    infrastructure::stand_in::{sign_in_of, StandInSignIns},
};
use nessa_auth::application::{
    credential_admin::{CredentialIssuePurpose, IssueCredentialOutcome, IssueCredentialRequest},
    dto::{
        CredentialGrantDto, MembershipInputDto, MembershipRoleDto, MembershipStateDto,
        PrincipalInputDto, PrincipalKindDto, ResourceDto,
    },
    ports::PortFuture,
};
use nessa_auth_pairing::{
    adapters::pairing::OsEntropy,
    application::pairing::PairingStore,
    domain::pairing::{AttemptId, InvitationId, PairingInitiator, PairingPhase, TerminalCause},
};
use nessa_cloud_client::{
    contract::{Device, DeviceKind, DeviceList},
    Applied, CallError, CallProblem,
};
use nessa_cloud_sealing::{
    introduction_statement, sign_as_device, signing_half, to_text, IntroductionStatement,
    SigningSecret,
};
use nessa_device_pairing::{
    application::{
        AccountDevices as Choice, AccountDevicesChoice, IntroductionAudit,
        IntroductionAuditOutcome, IntroductionAuditRecord, IntroductionAuditUnavailable,
        LinkingApply, WaitingIntroductions,
    },
    infrastructure::{IntroductionWiring, NativeEnrollmentConnections},
};
use nessa_gateway_cloud::nessa_cloud::{
    application::CloudConnectionWatcher,
    directory::application::{AccountDevices, NewDescription},
    infrastructure::{CloudIntroductionAudit, CloudIntroductionVerifier, DurableNessaCloudAudit},
};
use nessa_protocol::nessa_cloud::encode_hex;
use nessa_protocol::pairing::wire::{
    NativePairingReply, NativePairingStatus, PhoneOnListIntroduction,
};
use nessa_server::app::dependencies::RuntimeDependencies;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use zeroize::Zeroizing;

pub const ACCOUNT: &str = "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const DEVICE: &str = "device_d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1";
const SECOND_DEVICE: &str = "device_d2d2d2d2d2d2d2d2d2d2d2d2d2d2d2d2";
const SIGN_IN: &str = "sign_in_1";

fn signs_as(device: &str) -> SigningSecret {
    let seed = if device == SECOND_DEVICE { 0x18 } else { 0x17 };
    SigningSecret::from_bytes(Zeroizing::new([seed; 32]))
}

struct TwoPhones;
#[async_trait]
impl AccountDevices for TwoPhones {
    fn service_now_ms(&self) -> u64 {
        NOW_MS
    }

    async fn list(&self, _: &Arc<Holding>) -> Result<DeviceList, CallError> {
        let phone = Device {
            device: DEVICE.to_owned(),
            sign_in: SIGN_IN.to_owned(),
            kind: DeviceKind::Phone,
            name: "Ada’s iPhone".to_owned(),
            signing: to_text(&signing_half(&signs_as(DEVICE))),
            sealing: to_text(&[9; 32]),
            reach: None,
            signed_in_at_ms: 1,
            seen_at_ms: 1,
            revision: 1,
        };
        Ok(DeviceList {
            account: ACCOUNT.to_owned(),
            devices: vec![
                Device {
                    device: SECOND_DEVICE.to_owned(),
                    signing: to_text(&signing_half(&signs_as(SECOND_DEVICE))),
                    ..phone.clone()
                },
                phone,
            ],
        })
    }

    async fn describe(&self, _: &Arc<Holding>, _: NewDescription<'_>) -> Result<Device, CallError> {
        Err(CallError::new(CallProblem::Unavailable, Applied::No))
    }

    async fn remove(&self, _: &Arc<Holding>, _: &str) -> Result<(), CallError> {
        Err(CallError::new(CallProblem::Unavailable, Applied::No))
    }
}

fn sign_in(fixture: &Fixture) -> Arc<CloudIntroductionVerifier> {
    bind(fixture, Arc::new(TwoPhones))
}

struct AskSavedMeanwhile {
    records: CloudIntroductionAudit,
    choice: AccountDevicesChoice,
}
impl IntroductionAudit for AskSavedMeanwhile {
    fn record<'a>(
        &'a self,
        record: &'a IntroductionAuditRecord,
    ) -> PortFuture<'a, (), IntroductionAuditUnavailable> {
        Box::pin(async move {
            self.records.record(record).await?;
            if matches!(
                record.outcome,
                IntroductionAuditOutcome::AllowedByChoice { .. }
            ) {
                self.choice.set(Choice::Ask);
            }
            Ok(())
        })
    }
}

pub fn bind(fixture: &Fixture, devices: Arc<dyn AccountDevices>) -> Arc<CloudIntroductionVerifier> {
    bind_recording(fixture, devices, |records| Arc::new(records))
}

fn bind_recording(
    fixture: &Fixture,
    devices: Arc<dyn AccountDevices>,
    recording: impl FnOnce(CloudIntroductionAudit) -> Arc<dyn IntroductionAudit>,
) -> Arc<CloudIntroductionVerifier> {
    let audit = Arc::new(DurableNessaCloudAudit::new(
        fixture.directory.path().join("nessa-cloud-audit"),
        fixture.time.clone(),
    ));
    let signed_in = StandInSignIns::of(Some(sign_in_of(ACCOUNT, "device")));
    let gateway: Arc<dyn WaitingIntroductions> = fixture.gateway.clone();
    let verifier = Arc::new(CloudIntroductionVerifier::new(
        Arc::new(SignedIn::new(Arc::new(signed_in))),
        devices,
        Arc::downgrade(&gateway),
    ));
    fixture.gateway.bind_introductions(IntroductionWiring {
        verifier: verifier.clone(),
        audit: recording(CloudIntroductionAudit::new(audit)),
    });
    verifier
}

fn introduction(fixture: &Fixture, seed: u8, account: &str) -> PhoneOnListIntroduction {
    introduction_of(DEVICE, fixture, seed, account)
}

fn introduction_of(
    device: &str,
    fixture: &Fixture,
    seed: u8,
    account: &str,
) -> PhoneOnListIntroduction {
    let statement = introduction_statement(IntroductionStatement {
        account,
        device,
        sign_in: SIGN_IN,
        native_key: &fixture.gateway.identity().public_key(),
        pairing_key: phone(seed).device_key().bytes(),
        attempt: &[0x55; 16],
        issued_at_ms: NOW_MS,
        name: "Ada’s iPhone",
        platform: "ios",
    });
    PhoneOnListIntroduction {
        attempt: AttemptId::new([0x55; 16]),
        account: account.into(),
        device: device.into(),
        sign_in: SIGN_IN.into(),
        device_name: "Ada’s iPhone".into(),
        platform: "ios".into(),
        issued_at_ms: NOW_MS,
        signature: sign_as_device(&signs_as(device), &statement),
    }
}

async fn introduce(
    fixture: &Fixture,
    seed: u8,
    wire: PhoneOnListIntroduction,
) -> NativePairingReply {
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
                action: "sessions.history".into(),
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
        blocking(|| owner.event("pairings.waitingChanged")),
        json!({"items": []})
    );
    let NativePairingReply::Status(NativePairingStatus::Claimed(consent)) =
        introduce(&fixture, 0x51, introduction(&fixture, 0x51, ACCOUNT)).await
    else {
        panic!("the phone is answered Claimed");
    };
    let id = *consent.public().invitation().bytes();
    let waiting = blocking(|| owner.event("pairings.waitingChanged"));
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
            "phoneKey": signing_half(&signs_as(DEVICE)),
        })
    );
    let pending = blocking(|| owner.ok("pairings.list", json!({})));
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
            "pairings.approve",
            json!({"invitationId": id, "deviceKey": phone(0x51).device_key().bytes()}),
        )
    });
    assert_eq!(approved["status"]["phase"], "active", "{approved}");
    assert_eq!(
        blocking(|| owner.event("pairings.waitingChanged")),
        json!({"items": []})
    );
    let record = fixture
        .devices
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

async fn introduced(fixture: &Fixture, seed: u8) -> InvitationId {
    introduced_as(DEVICE, fixture, seed).await
}

async fn introduced_as(device: &str, fixture: &Fixture, seed: u8) -> InvitationId {
    let NativePairingReply::Status(NativePairingStatus::Claimed(consent)) = introduce(
        fixture,
        seed,
        introduction_of(device, fixture, seed, ACCOUNT),
    )
    .await
    else {
        panic!("the phone is answered Claimed");
    };
    consent.public().invitation()
}

async fn allowed(fixture: &Fixture, invitation: InvitationId) {
    tokio::time::timeout(WAIT, async {
        while fixture.devices.read_pairing(invitation).unwrap().phase() != PairingPhase::Active {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_078_with_always_an_account_phone_is_allowed_in_the_owners_name() {
    let fixture = Fixture::phone_owner().await;
    sign_in(&fixture);
    let linking = Linking::answering(Ok(LinkingApply::Started));
    let address = serve_with(&fixture, true, Some(linking)).await;
    let token = fixture.owner_token.clone();
    let mut owner = blocking(|| ProductClient::connect(address, &token));
    blocking(|| owner.event("pairings.waitingChanged"));
    let first = introduced(&fixture, 0x51).await;
    let waiting = blocking(|| owner.event("pairings.waitingChanged"));
    assert_eq!(waiting["items"].as_array().unwrap().len(), 1);
    let chosen = blocking(|| {
        owner.ok(
            "pairings.setAccountDevices",
            json!({"requestId": "r", "allow": "always"}),
        )
    });
    assert_eq!(chosen, json!({"allow": "always"}));
    allowed(&fixture, first).await;
    let second = introduced(&fixture, 0x52).await;
    allowed(&fixture, second).await;
    let record = fixture.devices.read_pairing(second).unwrap();
    assert_eq!(record.owner_approved_key(), Some(phone(0x52).device_key()));
    let choices: Vec<Value> = audited(&fixture)
        .into_iter()
        .filter(|record| record["event"] == "phone-allowed-by-choice")
        .collect();
    assert_eq!(choices.len(), 2);
    for choice in &choices {
        assert_eq!(choice["initiator"]["principalId"], "owner");
        assert_eq!(choice["cause"], "account_devices_always");
    }
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_078_ask_saved_while_a_phone_is_being_allowed_holds_for_every_phone() {
    let fixture = Fixture::phone_owner().await;
    let linking = Linking::answering(Ok(LinkingApply::Started));
    let choice = linking.devices.clone();
    bind_recording(&fixture, Arc::new(TwoPhones), |records| {
        Arc::new(AskSavedMeanwhile {
            records,
            choice: choice.clone(),
        })
    });
    let phones = [
        introduced(&fixture, 0x51).await,
        introduced_as(SECOND_DEVICE, &fixture, 0x52).await,
    ];
    choice.set(Choice::Always);
    let address = serve_with(&fixture, true, Some(linking)).await;
    let token = fixture.owner_token.clone();
    let mut owner = blocking(|| ProductClient::connect(address, &token));
    let waiting = blocking(|| owner.event("pairings.waitingChanged"));
    assert_eq!(waiting["items"].as_array().unwrap().len(), 2);
    for phone in phones {
        let record = fixture.devices.read_pairing(phone).unwrap();
        assert_eq!(record.phase(), PairingPhase::Claimed);
    }
    let begun = audited(&fixture)
        .into_iter()
        .filter(|record| record["event"] == "phone-allowed-by-choice");
    assert_eq!(begun.count(), 1, "the second phone is not begun");
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_078_an_allowance_that_cannot_be_recorded_still_asks() {
    let fixture = Fixture::phone_owner().await;
    sign_in(&fixture);
    let linking = Linking::answering(Ok(LinkingApply::Started));
    let address = serve_with(&fixture, true, Some(linking)).await;
    let token = fixture.owner_token.clone();
    let mut owner = blocking(|| ProductClient::connect(address, &token));
    blocking(|| owner.event("pairings.waitingChanged"));
    let phone = introduced(&fixture, 0x51).await;
    blocking(|| owner.event("pairings.waitingChanged"));
    let audit = fixture.directory.path().join("nessa-cloud-audit");
    std::fs::remove_dir_all(&audit).unwrap();
    std::fs::write(&audit, b"in the way").unwrap();
    blocking(|| {
        owner.ok(
            "pairings.setAccountDevices",
            json!({"requestId": "r", "allow": "always"}),
        )
    });
    let waiting = blocking(|| owner.event("pairings.waitingChanged"));
    assert_eq!(waiting["items"].as_array().unwrap().len(), 1);
    let record = fixture.devices.read_pairing(phone).unwrap();
    assert_eq!(record.phase(), PairingPhase::Claimed);
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_054_another_account_is_refused_and_only_an_owner_hears_of_waiting_phones() {
    let fixture = Fixture::phone_owner().await;
    sign_in(&fixture);
    assert!(matches!(
        introduce(
            &fixture,
            0x52,
            introduction(&fixture, 0x52, "account_b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2")
        )
        .await,
        NativePairingReply::IntroductionRefused(
            nessa_auth_pairing::domain::pairing::IntroductionRefusal::NotThisAccount
        )
    ));
    assert!(fixture.devices.pending_pairings().unwrap().is_empty());
    assert_eq!(audited(&fixture)[0]["event"], "phone-introduction-refused");
    assert_eq!(
        audited(&fixture)[0]["detail"]["failure"],
        "not_this_account"
    );
    introduce(&fixture, 0x51, introduction(&fixture, 0x51, ACCOUNT)).await;
    let address = serve(&fixture, true).await;
    let reader = reader(&fixture);
    let heard = blocking(|| {
        let mut client = ProductClient::connect(address, &reader);
        assert_eq!(client.refused("pairings.list", json!({})), "not_allowed");
        client.events_within("pairings.waitingChanged", Duration::from_millis(500))
    });
    assert!(heard.is_empty(), "{heard:?}");
    let token = fixture.owner_token.clone();
    let waiting =
        blocking(|| ProductClient::connect(address, &token).event("pairings.waitingChanged"));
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
        blocking(|| owner.event("pairings.waitingChanged")),
        json!({"items": []})
    );
    let (first, second) = tokio::join!(
        introduce(&fixture, 0x51, introduction(&fixture, 0x51, ACCOUNT)),
        introduce(&fixture, 0x51, introduction(&fixture, 0x51, ACCOUNT)),
    );
    let claimed = |reply: NativePairingReply| match reply {
        NativePairingReply::Status(NativePairingStatus::Claimed(consent)) => {
            consent.public().invitation()
        }
        other => panic!("both asks are answered with the one Claimed record, got {other:?}"),
    };
    let invitation = claimed(first);
    assert_eq!(claimed(second), invitation);
    let pending = fixture.devices.pending_pairings().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].id(), invitation);
    let waiting = blocking(|| owner.event("pairings.waitingChanged"));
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_073_signing_out_ends_what_the_owner_has_not_answered() {
    let fixture = Fixture::phone_owner().await;
    let verifier = sign_in(&fixture);
    let address = serve(&fixture, true).await;
    let token = fixture.owner_token.clone();
    let mut owner = blocking(|| ProductClient::connect(address, &token));
    assert_eq!(
        blocking(|| owner.event("pairings.waitingChanged")),
        json!({"items": []})
    );
    let NativePairingReply::Status(NativePairingStatus::Claimed(consent)) =
        introduce(&fixture, 0x51, introduction(&fixture, 0x51, ACCOUNT)).await
    else {
        panic!("the phone is answered Claimed");
    };
    let waiting = blocking(|| owner.event("pairings.waitingChanged"));
    assert_eq!(waiting["items"].as_array().unwrap().len(), 1);

    verifier.connection_ends().await;

    assert_eq!(
        blocking(|| owner.event("pairings.waitingChanged")),
        json!({"items": []})
    );
    let record = fixture
        .devices
        .read_pairing(consent.public().invitation())
        .unwrap();
    assert_eq!(
        record.terminal(),
        Some((TerminalCause::SignedOut, &PairingInitiator::System))
    );
    let id = *consent.public().invitation().bytes();
    let approved = blocking(|| {
        owner.refused(
            "pairings.approve",
            json!({"invitationId": id, "deviceKey": phone(0x51).device_key().bytes()}),
        )
    });
    assert_eq!(approved, "pairing_conflict");
    assert!(matches!(
        introduce(&fixture, 0x51, introduction(&fixture, 0x51, ACCOUNT)).await,
        NativePairingReply::IntroductionRefused(
            nessa_auth_pairing::domain::pairing::IntroductionRefusal::Unavailable
        )
    ));
    fixture.gateway.shutdown().await;
}
