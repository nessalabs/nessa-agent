use super::*;
use nessa_cloud_client::{
    contract::Refusal,
    stand_in::{refusal, StandInCloud},
    Clock, SystemClock,
};
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, Instant};

const ACCOUNT: &str = "account_a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1a1";
const BEN: &str = "account_b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2";

#[derive(Default)]
struct Item(Mutex<Option<Vec<u8>>>);
impl NativeCloudKeychain for Item {
    fn load(&self) -> Result<Option<Vec<u8>>, NativeCloudError> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn save(&self, bytes: Vec<u8>) -> Result<(), NativeCloudError> {
        *self.0.lock().unwrap() = Some(bytes);
        Ok(())
    }
}

struct SaysYes(StandInCloud, &'static str);
impl NativeHostedBrowser for SaysYes {
    fn redirect_uri(&self) -> Result<String, crate::native_hosted::NativeHostedError> {
        Ok(CLOUD_CALLBACK.to_owned())
    }
    fn authenticate(
        &self,
        page: String,
    ) -> Result<Option<String>, crate::native_hosted::NativeHostedError> {
        let page = Url::parse(&page).unwrap();
        let (state, answer) = self.0.answer_page(self.1, &page, &SystemEntropy);
        let said = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs([("state", state), ("answer", answer)])
            .finish();
        Ok(Some(format!("{CLOUD_CALLBACK}#{said}")))
    }
}

struct Phone {
    service: StandInCloud,
    item: Arc<Item>,
}

impl Phone {
    fn new() -> Self {
        let service = StandInCloud::new(
            ServiceAddress::read("https://cloud.example").unwrap(),
            || SystemClock::default().wall_ms(),
            |_| {
                let message = "nothing there".to_owned();
                refusal(404, Refusal::NotFound { message })
            },
        );
        Self {
            service,
            item: Arc::default(),
        }
    }

    fn opens(&self) -> Arc<NativeNessaCloud> {
        let address = ServiceAddress::read("https://cloud.example").unwrap();
        let cloud = CloudClient::builder(address, self.service.clone())
            .build()
            .unwrap();
        let page = sign_in_page(&Url::parse("https://web.example").unwrap()).unwrap();
        NativeNessaCloud::over(cloud, page, self.item.clone()).unwrap()
    }

    fn signs_in(&self, cloud: &NativeNessaCloud, account: &'static str) {
        let page = Arc::new(SaysYes(self.service.clone(), account));
        cloud.sign_in(page, "Ann’s iPhone".to_owned()).unwrap();
    }

    fn ends_with(&self, account: &str, rows: usize) {
        let began = Instant::now();
        while self.service.devices_of(account).len() != rows {
            assert!(began.elapsed() < Duration::from_secs(20));
            sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn spec_phonecloud_004_the_app_ends_it_without_being_asked() {
    let phone = Phone::new();
    let cloud = phone.opens();
    phone.signs_in(&cloud, ACCOUNT);
    phone.signs_in(&cloud, BEN);
    phone.ends_with(ACCOUNT, 0);
    let devices = cloud.devices().unwrap();
    assert_eq!(devices.len(), 1);
    assert!(devices[0].is_this_phone);
    cloud.remove_device(devices[0].sign_in.clone()).unwrap();
    phone.ends_with(BEN, 0);
    phone.signs_in(&cloud, ACCOUNT);
    cloud.sign_out().unwrap();
    phone.ends_with(ACCOUNT, 0);
    assert_eq!(cloud.account().unwrap(), NativeCloudAccount::SignedOut);
}

#[test]
fn spec_phonecloud_004_opening_the_app_ends_what_was_left() {
    let phone = Phone::new();
    let cloud = phone.opens();
    phone.signs_in(&cloud, ACCOUNT);
    let last = cloud.value.clone();
    drop(cloud);
    last.sign_out().unwrap();
    assert_eq!(phone.service.devices_of(ACCOUNT).len(), 1);
    let cloud = phone.opens();
    phone.ends_with(ACCOUNT, 0);
    assert_eq!(cloud.account().unwrap(), NativeCloudAccount::SignedOut);
}

#[test]
fn spec_phonecloud_002_the_phone_asks_the_service_and_not_the_pages() {
    let released = NessaCloudDefaults::released();
    let local = NessaCloudDefaults::parse(
        br#"{"webUrl":"http://localhost:1","pagesUrl":"http://localhost:4","serviceUrl":"http://localhost:5","issuerPublicKey":"8a88e3dd7409f195fd52db2d3cba5d72ca6709bf1d94121bf3748801b40f6f5c"}"#,
    )
    .unwrap();
    for (defaults, service) in [
        (released, "https://api.nessalabs.ai"),
        (local, "http://localhost:5"),
    ] {
        assert_eq!(service_address(&defaults).unwrap().as_str(), service);
    }
}
