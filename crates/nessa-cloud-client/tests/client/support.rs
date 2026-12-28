use std::{
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc,
    },
    time::Duration,
};

use nessa_cloud_client::{
    contract::DeviceKind,
    stand_in::{refusal, success, Asked, StandInCloud, StandInSignIn},
    Arrival, Clock, CloudClient, DeviceCard, SeedKey, ServiceAddress, SignedInClient,
    SystemEntropy,
};
use nessa_cloud_contract::Refusal;
use nessa_cloud_sealing::{signing_half, SigningSecret};
use nessa_timer::{Moment, Sleep, Timer, TokioTimer};
use serde::Serialize;
use zeroize::Zeroizing;

pub const START_MS: u64 = 1_798_016_400_000;
pub const DAY: Duration = Duration::from_secs(24 * 60 * 60);
pub const ANN: &str = "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
pub const BEN: &str = "account_b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";

#[derive(Clone)]
pub struct TestClock {
    timer: TokioTimer,
    ahead_ms: Arc<AtomicI64>,
}

impl TestClock {
    pub fn new() -> Self {
        Self {
            timer: TokioTimer::new(),
            ahead_ms: Arc::default(),
        }
    }

    pub fn true_ms(&self) -> u64 {
        START_MS + self.timer.now().since_origin().as_millis() as u64
    }

    pub fn run_ahead_by(&self, ms: i64) {
        self.ahead_ms.store(ms, Ordering::SeqCst);
    }
}

impl Timer for TestClock {
    fn now(&self) -> Moment {
        self.timer.now()
    }

    fn sleep_until(&self, deadline: Moment) -> Sleep {
        self.timer.sleep_until(deadline)
    }
}

impl Clock for TestClock {
    fn wall_ms(&self) -> u64 {
        self.true_ms()
            .saturating_add_signed(self.ahead_ms.load(Ordering::SeqCst))
    }
}

pub fn seed(byte: u8) -> SigningSecret {
    SigningSecret::from_bytes(Zeroizing::new([byte; 32]))
}

pub fn key(byte: u8) -> SeedKey {
    SeedKey::new(seed(byte))
}

pub fn card(byte: u8) -> DeviceCard {
    DeviceCard {
        device: format!("device_{}", hex::encode([byte; 16])),
        kind: DeviceKind::Computer,
        name: "Ann’s laptop".to_owned(),
        signing: signing_half(&seed(byte)),
        sealing: [9; 32],
    }
}

pub struct World {
    pub clock: TestClock,
    pub cloud: StandInCloud,
    pub client: CloudClient,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub request_id: String,
    pub says: String,
}

pub fn serves(asked: &Asked) -> Arrival {
    if asked.target.starts_with("/_api/v1/notes") {
        success(&"kept")
    } else {
        refusal(
            404,
            Refusal::NotFound {
                message: "nothing there".to_owned(),
            },
        )
    }
}

impl World {
    pub fn new() -> Self {
        let clock = TestClock::new();
        let address = ServiceAddress::read("https://cloud.example").unwrap();
        let service_clock = clock.clone();
        let cloud = StandInCloud::new(address.clone(), move || service_clock.true_ms(), serves);
        let client = CloudClient::builder(address, cloud.clone())
            .clock(clock.clone())
            .entropy(SystemEntropy)
            .build()
            .unwrap();
        Self {
            clock,
            cloud,
            client,
        }
    }

    pub fn ann(&self) -> (StandInSignIn, SignedInClient) {
        let sign_in = StandInSignIn::new(self.cloud.sign_in(ANN, &card(2)), key(2));
        let client = self.client.signed_in(sign_in.clone());
        (sign_in, client)
    }

    pub fn note(&self) -> Note {
        Note {
            request_id: self.client.request_id().unwrap().into(),
            says: "hello".to_owned(),
        }
    }
}
