use super::{
    domain::phone_name, sign_in_page, CloudAccount, CloudBrowser, CloudFailure, CloudKeychain,
    CloudSetup, NessaCloud,
};
use nessa_cloud_client::{
    contract::{DeviceKind, Refusal},
    stand_in::{refusal, Fault, StandInCloud},
    Clock, CloudClient, DeviceCard, DeviceToken, SeedKey, ServiceAddress, SystemEntropy,
};
use nessa_cloud_sealing::{signing_half, SigningSecret};
use nessa_timer::{Moment, Sleep, Timer, TokioTimer};
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};
use url::Url;
use zeroize::Zeroizing;

mod devices;
mod kept;
mod orders;
mod person;
mod sign_in;
mod sign_out;

const START_MS: u64 = 1_798_016_400_000;
const ANN: &str = "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const BEN: &str = "account_b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";
const CALLBACK: &str = "nessa://cloud/callback";

#[derive(Clone, Default)]
struct Time {
    timer: TokioTimer,
    ahead_ms: i64,
}

impl Timer for Time {
    fn now(&self) -> Moment {
        self.timer.now()
    }

    fn sleep_until(&self, deadline: Moment) -> Sleep {
        self.timer.sleep_until(deadline)
    }
}

impl Clock for Time {
    fn wall_ms(&self) -> u64 {
        let since = u64::try_from(self.timer.now().since_origin().as_millis()).unwrap();
        (START_MS + since)
            .checked_add_signed(self.ahead_ms)
            .unwrap()
    }
}

#[derive(Default)]
struct Keychain {
    item: Mutex<Option<Vec<u8>>>,
    is_locked: AtomicBool,
    is_full: AtomicBool,
    fails_on: AtomicUsize,
    saves: AtomicUsize,
}

impl Keychain {
    fn item(&self) -> Option<Vec<u8>> {
        self.item.lock().unwrap().clone()
    }

    fn put(&self, item: &[u8]) {
        *self.item.lock().unwrap() = Some(item.to_vec());
    }
}

impl CloudKeychain for Keychain {
    fn load(&self) -> Result<Option<Zeroizing<Vec<u8>>>, CloudFailure> {
        if self.is_locked.load(Ordering::SeqCst) {
            return Err(CloudFailure::Store);
        }
        Ok(self.item().map(Zeroizing::new))
    }

    fn save(&self, bytes: &[u8]) -> Result<(), CloudFailure> {
        if self.is_full.load(Ordering::SeqCst) {
            return Err(CloudFailure::Store);
        }
        if self.saves.fetch_add(1, Ordering::SeqCst) + 1 == self.fails_on.load(Ordering::SeqCst) {
            return Err(CloudFailure::Store);
        }
        self.put(bytes);
        Ok(())
    }
}

struct Sheet<Answers>(Answers);

impl<Answers> CloudBrowser for Sheet<Answers>
where
    Answers: Fn(&Url) -> Option<String> + Send + Sync,
{
    fn return_to(&self) -> Url {
        Url::parse(CALLBACK).unwrap()
    }

    fn open(&self, page: &Url) -> Option<Zeroizing<String>> {
        (self.0)(page).map(Zeroizing::new)
    }
}

struct World {
    ahead_ms: i64,
    service: StandInCloud,
    keychain: Arc<Keychain>,
    phone: Arc<NessaCloud>,
}

impl World {
    fn new() -> Self {
        Self::with_clock_ahead(0)
    }

    fn with_clock_ahead(ahead_ms: i64) -> Self {
        let service_time = Time::default();
        let service = StandInCloud::new(
            ServiceAddress::read("https://cloud.example").unwrap(),
            move || service_time.wall_ms(),
            |_| refusal(404, not_found()),
        );
        let keychain = Arc::new(Keychain::default());
        let phone = phone(&service, &keychain, ahead_ms);
        Self {
            ahead_ms,
            service,
            keychain,
            phone,
        }
    }

    fn restart(&mut self) {
        self.phone = phone(&self.service, &self.keychain, self.ahead_ms);
    }

    fn says_yes(&self, account: &'static str) -> Sheet<impl Fn(&Url) -> Option<String>> {
        let service = self.service.clone();
        Sheet(move |page: &Url| Some(approved(&service, account, page)))
    }

    async fn sign_in(&self, account: &'static str) -> Result<CloudAccount, CloudFailure> {
        self.phone
            .sign_in(&self.says_yes(account), "Ann’s iPhone")
            .await
    }

    fn rows(&self, account: &str) -> Vec<String> {
        self.service
            .devices_of(account)
            .into_iter()
            .map(|row| row.sign_in)
            .collect()
    }

    fn sent(&self) -> usize {
        self.service.sent().len()
    }
}

fn phone(service: &StandInCloud, keychain: &Arc<Keychain>, ahead_ms: i64) -> Arc<NessaCloud> {
    let address = ServiceAddress::read("https://cloud.example").unwrap();
    let cloud = CloudClient::builder(address, service.clone())
        .clock(Time {
            ahead_ms,
            ..Time::default()
        })
        .build()
        .unwrap();
    Arc::new(NessaCloud::new(CloudSetup {
        cloud,
        sign_in_page: sign_in_page(&Url::parse("https://web.example").unwrap()).unwrap(),
        keychain: keychain.clone(),
        entropy: Arc::new(SystemEntropy),
    }))
}

fn approved(service: &StandInCloud, account: &str, page: &Url) -> String {
    let (state, answer) = service.answer_page(account, page, &SystemEntropy);
    back(&[("state", &state), ("answer", &answer)])
}

fn back(said: &[(&str, &str)]) -> String {
    let said = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(said)
        .finish();
    format!("{CALLBACK}#{said}")
}

fn asked(page: &Url, name: &str) -> String {
    page.query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}

fn not_found() -> Refusal {
    Refusal::NotFound {
        message: "nothing there".to_owned(),
    }
}

fn signed_in(account: &str) -> CloudAccount {
    CloudAccount::SignedIn {
        account: account.to_owned(),
    }
}

fn ended(account: &str) -> CloudAccount {
    CloudAccount::EndedElsewhere {
        account: account.to_owned(),
    }
}

fn seed(byte: u8) -> SigningSecret {
    SigningSecret::from_bytes(Zeroizing::new([byte; 32]))
}

fn card(byte: u8, kind: DeviceKind, name: &str) -> DeviceCard {
    DeviceCard {
        device: format!("device_{}", hex::encode([byte; 16])),
        kind,
        name: name.to_owned(),
        signing: signing_half(&seed(byte)),
        sealing: [9; 32],
    }
}
