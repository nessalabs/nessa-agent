use super::*;
use nessa_cloud_client::{
    contract::{DeviceKind, Refusal},
    stand_in::{refusal, Fault, StandInCloud, StandInSignIn},
    Clock, CloudClient, DeviceCard, SeedKey, ServiceAddress, SystemClock,
};
use nessa_cloud_sealing::{signing_half, SigningSecret};
use zeroize::Zeroizing;

const ADDRESS: &str = "https://cloud.example";
const ACCOUNT: &str = "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";

fn signed_in() -> (StandInCloud, StandInSignIn, SignedInClient) {
    let address = || ServiceAddress::read(ADDRESS).unwrap();
    let service = StandInCloud::new(
        address(),
        || SystemClock::default().wall_ms(),
        |_| {
            let message = "nothing there".to_owned();
            refusal(404, Refusal::NotFound { message })
        },
    );
    let secret = || SigningSecret::from_bytes(Zeroizing::new([1; 32]));
    let token = service.sign_in(
        ACCOUNT,
        &DeviceCard {
            device: "device_c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0".to_owned(),
            kind: DeviceKind::Computer,
            name: "Desk".to_owned(),
            signing: signing_half(&secret()),
            sealing: [9; 32],
        },
    );
    let sign_in = StandInSignIn::new(token, SeedKey::new(secret()));
    let client = CloudClient::builder(address(), service.clone())
        .build()
        .unwrap()
        .signed_in(sign_in.clone());
    (service, sign_in, client)
}

#[tokio::test]
async fn spec_ndev_066_nobody_signed_in_here_has_no_devices() {
    assert_eq!(
        OwnDevices(|| Err(DevicesUnread::SignedOut))
            .read_now()
            .await,
        Err(DevicesUnread::SignedOut)
    );
    let (service, _, client) = signed_in();
    let own = OwnDevices(move || Ok(client.clone()));
    let list = own.read_now().await.unwrap();
    assert_eq!(list.account, ACCOUNT);
    service.remove(&list.devices[0].sign_in);
    assert_eq!(own.read_now().await, Err(DevicesUnread::SignedOut));
}

#[tokio::test(start_paused = true)]
async fn spec_ndev_066_a_service_that_does_not_answer_is_unavailable() {
    let (service, _, client) = signed_in();
    service.next(vec![Fault::NeverLeaves; 20]);
    assert_eq!(
        OwnDevices(move || Ok(client.clone())).read_now().await,
        Err(DevicesUnread::Unavailable)
    );
}

#[tokio::test]
async fn spec_ndev_066_signing_in_again_meanwhile_is_unavailable() {
    let (_, sign_in, client) = signed_in();
    sign_in.end();
    assert_eq!(
        OwnDevices(move || Ok(client.clone())).read_now().await,
        Err(DevicesUnread::Unavailable)
    );
}
