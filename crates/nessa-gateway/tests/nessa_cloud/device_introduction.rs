use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use nessa_auth::{
    application::pairing::VerifiedIntroduction,
    domain::pairing::{AttemptId, DeviceKey, IntroductionRefusal},
};
use nessa_cloud_contract::{Device, DeviceKind, DeviceList};
use nessa_cloud_sealing::{
    introduction_statement, sign_as_device, signing_half, to_text, IntroductionStatement,
    SigningSecret,
};
use nessa_device_pairing::application::{Introducing, IntroductionVerifier};
use nessa_protocol::pairing::wire::PhoneOnListIntroduction;
use nessa_timer::clock::sleep;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::directory_support::{cloud, issuer, NOW_MS};
use crate::nessa_cloud::{
    application::{AccountDevices, DevicesUnread},
    infrastructure::CloudIntroductionVerifier,
};

const GATEWAY: [u8; 32] = [0x4b; 32];
const DEVICE_KEY: [u8; 32] = [0x44; 32];
const ACCOUNT: &str = "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const DEVICE: &str = "device_d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1d1";
const SIGN_IN: &str = "sign_in_1";

pub(super) struct Devices {
    pub(super) list: Mutex<Result<DeviceList, DevicesUnread>>,
    pub(super) reads: Mutex<usize>,
    pub(super) never_answers: bool,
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
        }
    }

    pub(super) fn unread(why: DevicesUnread) -> Self {
        Self {
            list: Mutex::new(Err(why)),
            ..Self::listing(vec![])
        }
    }
}

#[async_trait]
impl AccountDevices for Devices {
    async fn read_now(&self) -> Result<DeviceList, DevicesUnread> {
        *self.reads.lock().unwrap() += 1;
        if self.never_answers {
            sleep(std::time::Duration::from_secs(3_600)).await;
        }
        self.list.lock().unwrap().clone()
    }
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
    CloudIntroductionVerifier::new(issuer().1, cloud(None).signed_in.clone(), devices.clone())
        .verify(
            Introducing::Device(said),
            gateway,
            DeviceKey::new(device),
            NOW_MS,
        )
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
    let signed_out = Arc::new(Devices::unread(DevicesUnread::SignedOut));
    assert_eq!(
        verify(&signed_out, &introduction(0x17, |_| {})).await,
        Err(IntroductionRefusal::NotThisAccount)
    );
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

#[tokio::test(start_paused = true)]
async fn spec_ndev_066_a_list_that_cannot_be_read_is_unavailable() {
    let said = introduction(0x17, |_| {});
    for devices in [
        Devices::unread(DevicesUnread::Unavailable),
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
