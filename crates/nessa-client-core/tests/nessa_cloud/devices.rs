use super::*;
use crate::nessa_cloud::CloudDevice;
use nessa_cloud_client::{
    contract::{Device, DeviceList, DeviceReach},
    stand_in::{success, StandInSignIn},
    ReachClaim, RequestId,
};
use nessa_protocol::nessa_cloud::devices::{DeviceIntroductionMessage, PHONE_PLATFORM};
use nessa_protocol::relay::RelayAddress;

const NATIVE: [u8; 32] = [0x4b; 32];

fn relay() -> RelayAddress {
    RelayAddress::try_from("relay.example:443".to_owned()).unwrap()
}

struct Computer {
    client: nessa_cloud_client::SignedInClient,
    token: DeviceToken,
}

impl Computer {
    fn signs_in(world: &World, account: &str, byte: u8) -> Self {
        let token = world
            .service
            .sign_in(account, &card(byte, DeviceKind::Computer, "Ann’s laptop"));
        let client = CloudClient::builder(
            ServiceAddress::read("https://cloud.example").unwrap(),
            world.service.clone(),
        )
        .clock(Time::default())
        .build()
        .unwrap()
        .signed_in(StandInSignIn::new(token.clone(), SeedKey::new(seed(byte))));
        Self { client, token }
    }

    async fn reach(&self, sequence: u64) -> DeviceReach {
        self.client
            .signed_reach(ReachClaim {
                relay: &relay().url(),
                native_key: &NATIVE,
                sequence,
            })
            .await
            .unwrap()
    }

    async fn says(&self, reach: DeviceReach) {
        let list = self.client.devices().await.unwrap();
        let row = list
            .devices
            .iter()
            .find(|row| row.sign_in == self.token.sign_in())
            .unwrap();
        let request_id: RequestId = self.client.cloud().request_id().unwrap();
        self.client
            .describe_device(request_id, row.revision, "Ann’s laptop", Some(reach))
            .await
            .unwrap();
    }
}

async fn computer_of(world: &World) -> CloudDevice {
    world
        .phone
        .devices()
        .await
        .unwrap()
        .into_iter()
        .find(|device| device.kind == DeviceKind::Computer)
        .unwrap()
}

fn a_list(world: &World, change: impl FnOnce(&mut Device)) -> Fault {
    let mut devices = world.service.devices_of(ANN);
    change(
        devices
            .iter_mut()
            .find(|row| row.kind == DeviceKind::Computer)
            .unwrap(),
    );
    Fault::Says(success(&DeviceList {
        account: ANN.to_owned(),
        devices,
    }))
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_006_the_list_marks_this_phone() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    Computer::signs_in(&world, ANN, 1);
    Computer::signs_in(&world, BEN, 2);
    world
        .service
        .sign_in(ANN, &card(3, DeviceKind::Phone, "Old iPhone"));
    let devices = world.phone.devices().await.unwrap();
    let shown: Vec<_> = devices
        .iter()
        .map(|device| (device.name.as_str(), device.kind, device.is_this_phone))
        .collect();
    assert_eq!(
        shown,
        [
            ("Ann’s iPhone", DeviceKind::Phone, true),
            ("Ann’s laptop", DeviceKind::Computer, false),
            ("Old iPhone", DeviceKind::Phone, false),
        ]
    );
    assert!(devices.iter().all(|device| device.computer.is_none()));
    assert!(devices[0].signed_in_at_ms >= START_MS);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_006_a_computer_is_reached_only_where_it_signed() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    let computer = Computer::signs_in(&world, ANN, 1);
    computer.says(computer.reach(7).await).await;
    let reached = computer_of(&world).await.computer.unwrap();
    assert_eq!((reached.native_key, reached.relay), (NATIVE, relay()));
    let lies: [fn(&mut DeviceReach); 4] = [
        |reach| reach.relay = "tcp://thief.example:443".to_owned(),
        |reach| reach.native_key = nessa_cloud_sealing::to_text(&[1; 32]),
        |reach| reach.sequence += 1,
        |reach| reach.signature = nessa_cloud_sealing::to_text(&[1; 64]),
    ];
    for lie in lies {
        world.service.next([a_list(&world, |row| {
            lie(row.reach.as_mut().unwrap());
        })]);
        assert_eq!(computer_of(&world).await.computer, None);
    }
    assert!(computer_of(&world).await.computer.is_some());
    let elsewhere = computer
        .client
        .signed_reach(ReachClaim {
            relay: "https://relay.example",
            native_key: &NATIVE,
            sequence: 8,
        })
        .await
        .unwrap();
    computer.says(elsewhere).await;
    assert_eq!(computer_of(&world).await.computer, None);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_006_a_computer_never_changes_its_key() {
    let mut world = World::new();
    world.sign_in(ANN).await.unwrap();
    let computer = Computer::signs_in(&world, ANN, 1);
    computer.says(computer.reach(7).await).await;
    assert!(computer_of(&world).await.computer.is_some());
    world.restart();
    let mut thief = card(2, DeviceKind::Computer, "Ann’s laptop");
    thief.device = computer.token.device().to_owned();
    let token = world.service.sign_in(ANN, &thief);
    let client = CloudClient::builder(
        ServiceAddress::read("https://cloud.example").unwrap(),
        world.service.clone(),
    )
    .clock(Time::default())
    .build()
    .unwrap()
    .signed_in(StandInSignIn::new(token.clone(), SeedKey::new(seed(2))));
    let thief = Computer { client, token };
    thief.says(thief.reach(8).await).await;
    let shown = computer_of(&world).await;
    assert_eq!(shown.name, "Ann’s laptop");
    assert_eq!(shown.computer, None);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_006_an_older_place_is_not_used() {
    let mut world = World::new();
    world.sign_in(ANN).await.unwrap();
    let computer = Computer::signs_in(&world, ANN, 1);
    let old = computer.reach(6).await;
    computer.says(computer.reach(7).await).await;
    assert!(computer_of(&world).await.computer.is_some());
    world.restart();
    computer.says(old).await;
    assert_eq!(computer_of(&world).await.computer, None);
    computer.says(computer.reach(8).await).await;
    assert!(computer_of(&world).await.computer.is_some());
    let saves = world.keychain.saves.load(Ordering::SeqCst);
    computer_of(&world).await;
    assert_eq!(world.keychain.saves.load(Ordering::SeqCst), saves);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_006_a_list_of_another_account_is_refused() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.service.next([Fault::Says(success(&DeviceList {
        account: BEN.to_owned(),
        devices: vec![],
    }))]);
    assert_eq!(
        world.phone.devices().await,
        Err(CloudFailure::InvalidAnswer)
    );
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_007_another_device_is_removed() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    let computer = Computer::signs_in(&world, ANN, 1);
    world
        .phone
        .remove_device(computer.token.sign_in())
        .await
        .unwrap();
    assert_eq!(world.phone.devices().await.unwrap().len(), 1);
    let done = world.service.done();
    let asked = done
        .iter()
        .find(|asked| asked.target.ends_with("/end"))
        .unwrap();
    assert_eq!(asked.body.as_ref(), br#"{"forGood":true}"#);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_007_a_device_that_is_gone_counts_as_removed() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.service.next([Fault::Says(refusal(404, not_found()))]);
    world.phone.remove_device("sign_in_gone").await.unwrap();
    world.service.next(vec![Fault::NeverLeaves; 20]);
    assert_eq!(
        world.phone.remove_device("sign_in_other").await,
        Err(CloudFailure::Unreachable)
    );
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_007_removing_this_phone_signs_it_out() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    let own = world.rows(ANN)[0].clone();
    world.phone.remove_device(&own).await.unwrap();
    assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
    world.phone.finish_signing_out().await.unwrap();
    assert_eq!(world.rows(ANN), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_008_a_signed_in_phone_introduces_itself() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    let row = world.service.devices_of(ANN)[0].clone();
    let introduction = world.phone.introduction("Ann’s iPhone").unwrap();
    assert_eq!(introduction.account, ANN);
    assert_eq!(introduction.device, row.device);
    assert_eq!(introduction.sign_in, row.sign_in);
    assert_eq!(introduction.issued_at_ms, START_MS);
    let message = DeviceIntroductionMessage {
        native_key: NATIVE,
        device_key: [2; 32],
        attempt: [3; 16],
        issued_at_ms: introduction.issued_at_ms,
        account: &introduction.account,
        device: &introduction.device,
        sign_in: &introduction.sign_in,
        device_name: &introduction.device_name,
        platform: PHONE_PLATFORM,
    };
    let signature = introduction.key.sign(&message.bytes().unwrap());
    let signing = nessa_cloud_sealing::from_text_32(&row.signing).unwrap();
    assert!(message.verify(&signing, &signature));
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_008_signed_out_there_is_no_introduction() {
    let world = World::new();
    let refused = |world: &World| world.phone.introduction("iPhone").err();
    assert_eq!(refused(&world), Some(CloudFailure::SignedOut));
    world.sign_in(ANN).await.unwrap();
    world.service.remove(&world.rows(ANN)[0]);
    let _ = world.phone.devices().await;
    assert_eq!(refused(&world), Some(CloudFailure::EndedElsewhere));
}
