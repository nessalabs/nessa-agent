use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex, Weak,
};

use async_trait::async_trait;
use nessa_account_key::{
    application::{Holding, SignedIn},
    infrastructure::cloud::CloudCalls,
};
use nessa_auth_pairing::{
    application::pairing::PairingStoreError, application::pairing::VerifiedIntroduction,
    domain::pairing::AttemptId, domain::pairing::DeviceKey, domain::pairing::IntroductionRefusal,
    domain::pairing::InvitationId,
};
use nessa_auth_ports::application::ports::PortFuture;
use nessa_cloud_client::{
    Applied, CallError, CallProblem, Clock as CloudClock, CloudClient, DeviceCard, ServiceAddress,
};
use nessa_cloud_contract::{Device, DeviceKind, DeviceList};
use nessa_cloud_sealing::{
    introduction_statement, sign_as_device, signing_half, to_text, IntroductionStatement,
    SigningSecret,
};
use nessa_device_pairing::application::{
    IntroductionAudit, IntroductionAuditOutcome, IntroductionAuditRecord, IntroductionVerifier,
    WaitingIntroductions,
};
use nessa_protocol::nessa_cloud::fingerprint::short_fingerprint_of;
use nessa_protocol::pairing::wire::PhoneOnListIntroduction;
use nessa_timer::{clock::sleep, Moment, Sleep, Timer, TokioTimer};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::seat::{caller, Seat, NOW_MS};
use crate::nessa_cloud::{
    application::CloudAuditEvent,
    directory::{
        application::{AccountDevices, NewDescription},
        infrastructure::CloudDevices,
    },
    infrastructure::{phone_introductions, CloudIntroductionAudit, CloudIntroductionVerifier},
};

const GATEWAY: [u8; 32] = [0x4b; 32];
const DEVICE_KEY: [u8; 32] = [0x44; 32];
const ACCOUNT: &str = "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const DEVICE: &str = "device_d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1";
const SIGN_IN: &str = "sign_in_1";

struct Devices {
    list: Mutex<Result<DeviceList, CallProblem>>,
    reads: Mutex<usize>,
    never_answers: bool,
    service_now_ms: Mutex<u64>,
    once_read_ms: u64,
}

impl Devices {
    fn listing(devices: Vec<Device>) -> Self {
        Self {
            list: Mutex::new(Ok(DeviceList {
                account: ACCOUNT.to_owned(),
                devices,
            })),
            reads: Mutex::new(0),
            never_answers: false,
            service_now_ms: Mutex::new(NOW_MS),
            once_read_ms: NOW_MS,
        }
    }

    fn unread(why: CallProblem) -> Self {
        Self {
            list: Mutex::new(Err(why)),
            ..Self::listing(vec![])
        }
    }
}

#[async_trait]
impl AccountDevices for Devices {
    fn service_now_ms(&self) -> u64 {
        *self.service_now_ms.lock().unwrap()
    }

    async fn list(&self, _: &Arc<Holding>) -> Result<DeviceList, CallError> {
        *self.reads.lock().unwrap() += 1;
        if self.never_answers {
            sleep(std::time::Duration::from_secs(3_600)).await;
        }
        *self.service_now_ms.lock().unwrap() = self.once_read_ms;
        let list = self.list.lock().unwrap().clone();
        list.map_err(|problem| CallError::new(problem, Applied::No))
    }

    async fn describe(&self, _: &Arc<Holding>, _: NewDescription<'_>) -> Result<Device, CallError> {
        Err(CallError::new(CallProblem::Unavailable, Applied::No))
    }

    async fn remove(&self, _: &Arc<Holding>, _: &str) -> Result<(), CallError> {
        Err(CallError::new(CallProblem::Unavailable, Applied::No))
    }
}

struct NobodyWaits;

impl WaitingIntroductions for NobodyWaits {
    fn end_with_sign_in(&self) -> PortFuture<'_, (), PairingStoreError> {
        Box::pin(async { Ok(()) })
    }
}

struct EndsCounted {
    signed_in: Arc<SignedIn>,
    ends: AtomicUsize,
    checked_meanwhile: AtomicUsize,
}

impl WaitingIntroductions for EndsCounted {
    fn end_with_sign_in(&self) -> PortFuture<'_, (), PairingStoreError> {
        Box::pin(async {
            self.ends.fetch_add(1, Ordering::SeqCst);
            if self.signed_in.present().is_some() {
                self.checked_meanwhile.fetch_add(1, Ordering::SeqCst);
            }
            Ok(())
        })
    }
}

fn nobody_waits() -> Weak<dyn WaitingIntroductions> {
    Weak::<NobodyWaits>::new()
}

fn secret(byte: u8) -> SigningSecret {
    SigningSecret::from_bytes(Zeroizing::new([byte; 32]))
}

fn row() -> Device {
    Device {
        device: DEVICE.to_owned(),
        sign_in: SIGN_IN.to_owned(),
        kind: DeviceKind::Phone,
        name: "Ada’s iPhone".to_owned(),
        signing: to_text(&signing_half(&secret(0x17))),
        sealing: to_text(&[9; 32]),
        reach: None,
        signed_in_at_ms: 1,
        seen_at_ms: 1,
        revision: 1,
    }
}

fn introduction(
    signer: u8,
    change: impl FnOnce(&mut PhoneOnListIntroduction),
) -> PhoneOnListIntroduction {
    let mut said = PhoneOnListIntroduction {
        attempt: AttemptId::new([0x55; 16]),
        account: ACCOUNT.to_owned(),
        device: DEVICE.to_owned(),
        sign_in: SIGN_IN.to_owned(),
        device_name: "Ada’s iPhone".to_owned(),
        platform: "ios".to_owned(),
        issued_at_ms: NOW_MS,
        signature: [0; 64],
    };
    change(&mut said);
    said.signature = sign_as_device(&secret(signer), &statement(&said));
    said
}

fn statement(said: &PhoneOnListIntroduction) -> Vec<u8> {
    introduction_statement(IntroductionStatement {
        account: &said.account,
        device: &said.device,
        sign_in: &said.sign_in,
        native_key: &GATEWAY,
        pairing_key: &DEVICE_KEY,
        attempt: said.attempt.bytes(),
        issued_at_ms: said.issued_at_ms,
        name: &said.device_name,
        platform: &said.platform,
    })
}

async fn verify_for(
    devices: &Arc<Devices>,
    said: &PhoneOnListIntroduction,
    gateway: [u8; 32],
    device: [u8; 32],
) -> Result<VerifiedIntroduction, IntroductionRefusal> {
    let seat = Seat::of(ACCOUNT).await;
    CloudIntroductionVerifier::new(seat.signed_in.clone(), devices.clone(), nobody_waits())
        .verify(said, gateway, DeviceKey::new(device))
        .await
}

async fn verify(
    devices: &Arc<Devices>,
    said: &PhoneOnListIntroduction,
) -> Result<VerifiedIntroduction, IntroductionRefusal> {
    verify_for(devices, said, GATEWAY, DEVICE_KEY).await
}

#[tokio::test]
async fn spec_ndev_065_a_phone_on_the_list_is_verified() {
    let devices = Arc::new(Devices::listing(vec![row()]));
    let said = introduction(0x17, |_| {});
    let verified = verify(&devices, &said).await.unwrap();
    assert_eq!(verified.phone_key(), &signing_half(&secret(0x17)));
    assert_eq!(verified.device_name(), "Ada’s iPhone");
    assert_eq!(verified.platform(), "ios");
    assert_eq!(verified.attempt(), AttemptId::new([0x55; 16]));
    assert_eq!(
        verified.digest(),
        &<[u8; 32]>::from(Sha256::digest(statement(&said)))
    );
}

#[tokio::test]
async fn spec_ndev_065_the_list_is_read_for_each_introduction() {
    let devices = Arc::new(Devices::listing(vec![row()]));
    let said = introduction(0x17, |_| {});
    assert!(verify(&devices, &said).await.is_ok());
    devices
        .list
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .devices
        .clear();
    assert_eq!(
        verify(&devices, &said).await,
        Err(IntroductionRefusal::NotThisAccount)
    );
    assert_eq!(*devices.reads.lock().unwrap(), 2);
}

#[tokio::test]
async fn spec_ndev_066_a_phone_that_is_not_on_the_list_is_refused() {
    let devices = Arc::new(Devices::listing(vec![row()]));
    let others: [fn(&mut PhoneOnListIntroduction); 3] = [
        |said| said.account = "account_b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2".to_owned(),
        |said| said.device = "device_e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2".to_owned(),
        |said| said.sign_in = "sign_in_0".to_owned(),
    ];
    for change in others {
        assert_eq!(
            verify(&devices, &introduction(0x17, change)).await,
            Err(IntroductionRefusal::NotThisAccount)
        );
    }
}

#[tokio::test]
async fn spec_ndev_066_a_changed_or_replayed_introduction_is_invalid() {
    let devices = Arc::new(Devices::listing(vec![row()]));
    let said = introduction(0x17, |_| {});
    for (gateway, device) in [([0x4c; 32], DEVICE_KEY), (GATEWAY, [0x45; 32])] {
        assert_eq!(
            verify_for(&devices, &said, gateway, device).await,
            Err(IntroductionRefusal::Invalid)
        );
    }
    let mut renamed = introduction(0x17, |_| {});
    renamed.device_name = "Another".to_owned();
    let mut again = introduction(0x17, |_| {});
    again.attempt = AttemptId::new([0x56; 16]);
    for said in [
        renamed,
        again,
        introduction(0x18, |_| {}),
        introduction(0x17, |said| said.issued_at_ms = NOW_MS - 300_001),
        introduction(0x17, |said| said.issued_at_ms = NOW_MS + 300_001),
        introduction(0x17, |said| said.device_name = String::new()),
        introduction(0x17, |said| said.platform = "android".to_owned()),
    ] {
        assert_eq!(
            verify(&devices, &said).await,
            Err(IntroductionRefusal::Invalid)
        );
    }
    let edge = introduction(0x17, |said| said.issued_at_ms = NOW_MS + 300_000);
    assert!(verify(&devices, &edge).await.is_ok());
    for kind in [DeviceKind::Computer, DeviceKind::Browser] {
        let devices = Arc::new(Devices::listing(vec![Device { kind, ..row() }]));
        assert_eq!(
            verify(&devices, &said).await,
            Err(IntroductionRefusal::Invalid)
        );
    }
}

#[tokio::test]
async fn spec_ndev_066_the_time_is_the_services_and_not_this_computers() {
    let an_hour_on = NOW_MS + 3_600_000;
    let devices = Arc::new(Devices {
        once_read_ms: an_hour_on,
        ..Devices::listing(vec![row()])
    });
    let now = introduction(0x17, |said| said.issued_at_ms = an_hour_on);
    assert!(verify(&devices, &now).await.is_ok());
    assert_eq!(
        verify(&devices, &introduction(0x17, |_| {})).await,
        Err(IntroductionRefusal::Invalid)
    );
}

#[derive(Default)]
struct AheadOfTime {
    timer: TokioTimer,
    ahead_ms: i64,
}
impl Timer for AheadOfTime {
    fn now(&self) -> Moment {
        self.timer.now()
    }
    fn sleep_until(&self, deadline: Moment) -> Sleep {
        self.timer.sleep_until(deadline)
    }
}
impl CloudClock for AheadOfTime {
    fn wall_ms(&self) -> u64 {
        let now = nessa_timer::clock::wall_now();
        let since = now.duration_since(std::time::UNIX_EPOCH).unwrap();
        u64::try_from(since.as_millis())
            .unwrap()
            .saturating_add_signed(self.ahead_ms)
    }
}

#[tokio::test]
async fn spec_ndev_066_a_computer_with_a_wrong_clock_lets_a_phone_in() {
    for ahead_ms in [-3_600_000, 0, 3_600_000] {
        let seat = Seat::of(ACCOUNT).await;
        let _ = seat.service.sign_in(
            ACCOUNT,
            &DeviceCard {
                device: DEVICE.to_owned(),
                kind: DeviceKind::Phone,
                name: "Ada’s iPhone".to_owned(),
                signing: signing_half(&secret(0x17)),
                sealing: [9; 32],
            },
        );
        let listed = seat.service.devices_of(ACCOUNT);
        let phone = listed.iter().find(|row| row.device == DEVICE).unwrap();
        let address = ServiceAddress::read("https://service.example").unwrap();
        let cloud = CloudClient::builder(address, seat.service.clone())
            .clock(AheadOfTime {
                ahead_ms,
                ..AheadOfTime::default()
            })
            .build()
            .unwrap();
        let verifier = CloudIntroductionVerifier::new(
            seat.signed_in.clone(),
            Arc::new(CloudDevices {
                calls: CloudCalls::new(cloud.clone()),
                cloud,
            }),
            nobody_waits(),
        );
        let said = introduction(0x17, |said| {
            said.sign_in = phone.sign_in.clone();
            said.issued_at_ms = seat.cloud.service_now_ms();
        });
        let verified = verifier.verify(&said, GATEWAY, DeviceKey::new(DEVICE_KEY));
        assert!(verified.await.is_ok(), "{ahead_ms}");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_ndev_066_a_list_that_cannot_be_read_is_unavailable() {
    let said = introduction(0x17, |_| {});
    for devices in [
        Devices::unread(CallProblem::Unavailable),
        Devices::unread(CallProblem::SignInEnded),
        Devices::unread(CallProblem::SignInRequired),
        Devices {
            never_answers: true,
            ..Devices::listing(vec![row()])
        },
        Devices::listing(vec![Device {
            signing: "?".to_owned(),
            ..row()
        }]),
    ] {
        assert_eq!(
            verify(&Arc::new(devices), &said).await,
            Err(IntroductionRefusal::Unavailable)
        );
    }
}

#[tokio::test(start_paused = true)]
async fn spec_ndev_065_strangers_cannot_cause_many_reads() {
    let devices = Arc::new(Devices::listing(vec![row()]));
    let seat = Seat::of(ACCOUNT).await;
    let verifier =
        CloudIntroductionVerifier::new(seat.signed_in.clone(), devices.clone(), nobody_waits());
    let asks = |said| {
        let verifier = &verifier;
        async move {
            verifier
                .verify(&said, GATEWAY, DeviceKey::new(DEVICE_KEY))
                .await
        }
    };
    let other = introduction(0x17, |said| said.account = "account_other".to_owned());
    assert_eq!(asks(other).await, Err(IntroductionRefusal::NotThisAccount));
    assert_eq!(*devices.reads.lock().unwrap(), 0);

    let began = nessa_timer::clock::now();
    for _ in 0..4 {
        let known = introduction(0x18, |_| {});
        assert_eq!(asks(known).await, Err(IntroductionRefusal::Invalid));
    }
    assert_eq!(*devices.reads.lock().unwrap(), 4);
    assert!((nessa_timer::clock::now() - began) >= std::time::Duration::from_secs(6));

    let nobody = Seat::new();
    let verifier =
        CloudIntroductionVerifier::new(nobody.signed_in.clone(), devices.clone(), nobody_waits());
    let said = introduction(0x17, |_| {});
    let signed_out = verifier.verify(&said, GATEWAY, DeviceKey::new(DEVICE_KEY));
    assert_eq!(signed_out.await, Err(IntroductionRefusal::NotThisAccount));
    assert_eq!(*devices.reads.lock().unwrap(), 4);
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_014_no_phone_is_introduced_once_signing_out_has_begun() {
    let devices = Arc::new(Devices::listing(vec![row()]));
    let seat = Seat::of(ACCOUNT).await;
    let verifier =
        CloudIntroductionVerifier::new(seat.signed_in.clone(), devices.clone(), nobody_waits());
    let said = introduction(0x17, |_| {});
    let asks = || verifier.verify(&said, GATEWAY, DeviceKey::new(DEVICE_KEY));
    seat.signed_in.ends().await;
    assert_eq!(asks().await, Err(IntroductionRefusal::Unavailable));
    assert_eq!(*devices.reads.lock().unwrap(), 0);
    seat.signed_in.changes();
    assert!(asks().await.is_ok());
    seat.access.locks();
    assert_eq!(asks().await, Err(IntroductionRefusal::Unavailable));
}

#[tokio::test]
async fn spec_ndev_042_introductions_are_audited_with_the_device_as_initiator() {
    let cloud = Seat::of(ACCOUNT).await;
    let audit = CloudIntroductionAudit::new(cloud.audit.clone());
    let device = DeviceKey::new(DEVICE_KEY);
    audit
        .record(&IntroductionAuditRecord {
            device,
            outcome: IntroductionAuditOutcome::Introduced {
                invitation: InvitationId::new([1; 16]),
                phone_key: signing_half(&secret(0x17)),
            },
        })
        .await
        .unwrap();
    audit
        .record(&IntroductionAuditRecord {
            device,
            outcome: IntroductionAuditOutcome::Refused(IntroductionRefusal::Busy),
        })
        .await
        .unwrap();
    let records = cloud.audit.records.lock().unwrap().clone();
    assert_eq!(
        records[0].event,
        CloudAuditEvent::PhoneIntroduced {
            invitation: hex::encode([1u8; 16]),
            short_fingerprint: short_fingerprint_of(&DEVICE_KEY),
        }
    );
    assert_ne!(
        short_fingerprint_of(&DEVICE_KEY),
        short_fingerprint_of(&signing_half(&secret(0x17)))
    );
    assert_eq!(
        records[1].event,
        CloudAuditEvent::PhoneIntroductionRefused { cause: "busy" }
    );
    for record in &records {
        assert_eq!(
            record.caller.principal_id,
            format!("device:{}", hex::encode(DEVICE_KEY))
        );
        assert_eq!(record.caller.credential_id, "native-pairing");
    }
    cloud.audit.fail.store(true, Ordering::SeqCst);
    assert!(audit
        .record(&IntroductionAuditRecord {
            device,
            outcome: IntroductionAuditOutcome::Refused(IntroductionRefusal::Busy),
        })
        .await
        .is_err());
}

#[tokio::test]
async fn spec_ndev_073_every_end_of_a_sign_in_ends_what_waits_after_checks_have_stopped() {
    let seat = Seat::of("maya").await;
    let waiting = Arc::new(EndsCounted {
        signed_in: seat.signed_in.clone(),
        ends: AtomicUsize::new(0),
        checked_meanwhile: AtomicUsize::new(0),
    });
    let _wiring = phone_introductions(
        waiting.clone(),
        &seat.connections,
        seat.signed_in.clone(),
        Arc::new(Devices::listing(vec![])),
        seat.audit.clone(),
    );
    let ended = || waiting.ends.swap(0, Ordering::SeqCst) > 0;
    assert!(!ended());

    seat.signs_in("ravi").await;
    assert!(ended(), "another sign-in in its place");

    seat.connections.disconnect(caller("owner")).await.unwrap();
    assert!(ended(), "signing out");

    seat.signs_in("maya").await;
    waiting.ends.store(0, Ordering::SeqCst);
    let held = seat.held().holds().await.unwrap().unwrap();
    seat.service.remove(seat.token().unwrap().sign_in());
    let me = nessa_cloud_client::Target::of(&["accounts", "me"]).unwrap();
    let asked = seat.calls.of(&held).read::<serde_json::Value>(me).await;
    assert!(asked.is_err());
    drop(held);
    while seat.kept.person().is_some() {
        tokio::task::yield_now().await;
    }
    assert!(ended(), "an end by Nessa Cloud");
    assert_eq!(waiting.checked_meanwhile.load(Ordering::SeqCst), 0);
}
