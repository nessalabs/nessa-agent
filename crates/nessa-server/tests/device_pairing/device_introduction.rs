use super::account_introduction::{audited, bind, ACCOUNT};
use super::support::{pending, sockets, Fixture, GatewayTime, WAIT};
use async_trait::async_trait;
use nessa_account_key::application::Holding;
use nessa_auth::application::ports::Clock;
use nessa_auth_pairing::{
    adapters::pairing::OsEntropy, application::pairing::ClientPendingStore,
    application::pairing::PairingStore, domain::pairing::DeviceKey,
    domain::pairing::IntroductionRefusal, domain::pairing::PairingPhase,
};
use nessa_client_core::{
    nessa_cloud::{
        sign_in_page, CloudAccount, CloudBrowser, CloudFailure, CloudKeychain, CloudSetup,
        DeviceKind, NessaCloud,
    },
    pairing::{NativeClientError, NativeEnrollmentClient, PhoneIntroduction},
};
use nessa_cloud_client::{
    contract::{Device, DeviceList, Refusal},
    stand_in::{refusal, StandInCloud, StandInSignIn},
    Applied, CallError, CallProblem, Clock as CloudClock, CloudClient, DeviceCard, ReachClaim,
    SeedKey, ServiceAddress, SignedInClient, SystemEntropy,
};
use nessa_cloud_sealing::{signing_half, SigningSecret};
use nessa_device_pairing::infrastructure::NativeEnrollmentConnections;
use nessa_gateway_cloud::nessa_cloud::directory::application::{AccountDevices, NewDescription};
use nessa_protocol::{
    clock::Clock as ElapsedClock, pairing::wire::NativePairingStatus, relay::RelayAddress,
};
use nessa_server::app::dependencies::RuntimeDependencies;
use nessa_timer::{Moment, Sleep, Timer, TokioTimer};
use std::sync::{Arc, Mutex};
use url::Url;
use zeroize::Zeroizing;

const ADDRESS: &str = "https://cloud.example";
const CALLBACK: &str = "nessa://cloud/callback";

struct StoppedClock;
impl ElapsedClock for StoppedClock {
    fn elapsed_ms(&self) -> u64 {
        0
    }
}

#[derive(Default)]
struct Keychain(Mutex<Option<Vec<u8>>>);
impl CloudKeychain for Keychain {
    fn load(&self) -> Result<Option<Zeroizing<Vec<u8>>>, CloudFailure> {
        Ok(self.0.lock().unwrap().clone().map(Zeroizing::new))
    }
    fn save(&self, bytes: &[u8]) -> Result<(), CloudFailure> {
        *self.0.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }
}

struct Sheet(StandInCloud);
impl CloudBrowser for Sheet {
    fn return_to(&self) -> Url {
        Url::parse(CALLBACK).unwrap()
    }
    fn open(&self, page: &Url) -> Option<Zeroizing<String>> {
        let (state, answer) = self.0.answer_page(ACCOUNT, page, &SystemEntropy);
        let said = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs([("state", state), ("answer", answer)])
            .finish();
        Some(Zeroizing::new(format!("{CALLBACK}#{said}")))
    }
}

#[derive(Clone)]
struct Time {
    timer: TokioTimer,
    wall: Arc<GatewayTime>,
}
impl Timer for Time {
    fn now(&self) -> Moment {
        self.timer.now()
    }
    fn sleep_until(&self, deadline: Moment) -> Sleep {
        self.timer.sleep_until(deadline)
    }
}
impl CloudClock for Time {
    fn wall_ms(&self) -> u64 {
        self.wall.unix_milliseconds()
    }
}

struct Devices(SignedInClient);
#[async_trait]
impl AccountDevices for Devices {
    fn service_now_ms(&self) -> u64 {
        self.0.cloud().service_now_ms()
    }

    async fn list(&self, _: &Arc<Holding>) -> Result<DeviceList, CallError> {
        self.0.devices().await
    }

    async fn describe(&self, _: &Arc<Holding>, _: NewDescription<'_>) -> Result<Device, CallError> {
        Err(CallError::new(CallProblem::Unavailable, Applied::No))
    }

    async fn remove(&self, _: &Arc<Holding>, _: &str) -> Result<(), CallError> {
        Err(CallError::new(CallProblem::Unavailable, Applied::No))
    }
}

fn service(fixture: &Fixture) -> StandInCloud {
    let time = fixture.time.clone();
    StandInCloud::new(
        ServiceAddress::read(ADDRESS).unwrap(),
        move || time.unix_milliseconds(),
        |_| {
            let message = "nothing there".to_owned();
            refusal(404, Refusal::NotFound { message })
        },
    )
}

fn cloud(service: &StandInCloud, time: &Arc<GatewayTime>) -> CloudClient {
    CloudClient::builder(ServiceAddress::read(ADDRESS).unwrap(), service.clone())
        .clock(Time {
            timer: TokioTimer::default(),
            wall: time.clone(),
        })
        .build()
        .unwrap()
}

async fn computer(service: &StandInCloud, fixture: &Fixture) -> SignedInClient {
    let secret = || SigningSecret::from_bytes(Zeroizing::new([0x24; 32]));
    let token = service.sign_in(
        ACCOUNT,
        &DeviceCard {
            device: "device_c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0c0".to_owned(),
            kind: DeviceKind::Computer,
            name: "Ada’s laptop".to_owned(),
            signing: signing_half(&secret()),
            sealing: [9; 32],
        },
    );
    let client = cloud(service, &fixture.time)
        .signed_in(StandInSignIn::new(token.clone(), SeedKey::new(secret())));
    let relay = RelayAddress::try_from("relay.example:443".to_owned()).unwrap();
    let reach = client
        .signed_reach(ReachClaim {
            relay: &relay.url(),
            native_key: &fixture.gateway.identity().public_key(),
            sequence: 1,
        })
        .await
        .unwrap();
    client
        .describe_device(
            client.cloud().request_id().unwrap(),
            client.devices().await.unwrap().devices[0].revision,
            "Ada’s laptop",
            Some(reach),
        )
        .await
        .unwrap();
    client
}

fn phone(service: &StandInCloud, time: &Arc<GatewayTime>) -> NessaCloud {
    NessaCloud::new(CloudSetup {
        cloud: cloud(service, time),
        sign_in_page: sign_in_page(&Url::parse("https://web.example").unwrap()).unwrap(),
        keychain: Arc::new(Keychain::default()),
        entropy: Arc::new(SystemEntropy),
    })
}

async fn introduce(
    fixture: &Fixture,
    store: Arc<dyn ClientPendingStore>,
    native_key: [u8; 32],
    introduction: PhoneIntroduction,
) -> Result<NativePairingStatus, NativeClientError> {
    let (server, stream) = sockets();
    let connections = Arc::new(NativeEnrollmentConnections::new(
        fixture.gateway.clone(),
        RuntimeDependencies::default().clock,
    ));
    let serving = connections.clone();
    let served = tokio::spawn(async move { serving.serve(server, OsEntropy).await });
    let answered = NativeEnrollmentClient::new(store, Arc::new(StoppedClock))
        .introduce(stream, native_key, introduction, OsEntropy)
        .await;
    tokio::time::timeout(WAIT, served)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    connections.shutdown().await;
    answered
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_067_a_listed_phone_is_approved_by_the_owner() {
    let fixture = Fixture::phone_owner().await;
    let service = service(&fixture);
    let computer = computer(&service, &fixture).await;
    bind(&fixture, Arc::new(Devices(computer.clone())));
    let phone = phone(&service, &fixture.time);
    phone
        .sign_in(&Sheet(service.clone()), "Ada’s iPhone")
        .await
        .unwrap();
    let listed = phone.devices().await.unwrap();
    let place = listed
        .iter()
        .find_map(|device| device.computer.clone())
        .unwrap();
    assert_eq!(place.native_key, fixture.gateway.identity().public_key());
    assert_eq!(place.relay.as_str(), "relay.example:443");

    let (_, state) = pending(fixture.directory.path(), "phone");
    let said = phone.introduction("Ada’s iPhone").unwrap();
    let NativePairingStatus::Claimed(consent) =
        introduce(&fixture, state.clone(), place.native_key, said)
            .await
            .unwrap()
    else {
        panic!("the phone is answered Claimed");
    };
    let invitation = consent.public().invitation();
    let claimed = fixture.devices.read_pairing(invitation).unwrap();
    assert_eq!(claimed.phase(), PairingPhase::Claimed);
    let device: DeviceKey = claimed.claim_binding().unwrap().1;
    fixture
        .gateway
        .approve(&fixture.session, invitation, device, OsEntropy)
        .await
        .unwrap();
    let record = fixture.devices.read_pairing(invitation).unwrap();
    assert_eq!(record.phase(), PairingPhase::Active);
    assert_eq!(record.owner_approved_key(), Some(device));
    assert_eq!(audited(&fixture)[0]["event"], "phone-introduced");
    fixture.gateway.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn spec_ndev_067_a_removed_phone_is_refused() {
    let fixture = Fixture::phone_owner().await;
    let service = service(&fixture);
    let computer = computer(&service, &fixture).await;
    bind(&fixture, Arc::new(Devices(computer.clone())));
    let phone = phone(&service, &fixture.time);
    phone
        .sign_in(&Sheet(service.clone()), "Ada’s iPhone")
        .await
        .unwrap();
    let said = phone.introduction("Ada’s iPhone").unwrap();
    computer.end_sign_in(&said.sign_in, true).await.unwrap();
    let (_, state) = pending(fixture.directory.path(), "phone");
    let native_key = fixture.gateway.identity().public_key();
    assert_eq!(
        introduce(&fixture, state.clone(), native_key, said).await,
        Err(NativeClientError::IntroductionRefused(
            IntroductionRefusal::NotThisAccount
        ))
    );
    assert!(state.load_pending().unwrap().is_none());
    assert!(fixture.devices.pending_pairings().unwrap().is_empty());
    assert_eq!(audited(&fixture)[0]["event"], "phone-introduction-refused");
    assert_eq!(phone.devices().await, Err(CloudFailure::EndedElsewhere));
    assert!(matches!(
        phone.account().unwrap(),
        CloudAccount::EndedElsewhere { .. }
    ));
    fixture.gateway.shutdown().await;
}
