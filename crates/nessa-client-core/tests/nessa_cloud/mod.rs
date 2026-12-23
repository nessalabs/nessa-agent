use super::{
    CloudBrowser, CloudEntropy, CloudFailure, CloudKeychain, DirectoryAnswer, DirectoryHttp,
    DirectoryMethod, DirectoryRequest, NessaCloud, PhoneKey,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use nessa_auth::adapters::pairing::NativeIdentity;
use nessa_auth::application::pairing::PrivateKeyMaterial;
use nessa_auth::application::ports::Clock as WallClock;
use nessa_protocol::nessa_cloud::{
    defaults::NessaCloudDefaults,
    devices::{DeviceKind, DeviceRecord, ListedDevice},
    encode_hex,
    tokens::{sign_token, SignedAdmissionClaimsWire, ADMISSION_CONTEXT, PHONE_CONTEXT},
};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use zeroize::Zeroizing;

mod directory;
mod gateways;
mod sign_in;

const VECTORS: &str =
    include_str!("../../../../protocol/fixtures/nessa-cloud-devices-vectors.json");
const WEB: &str = "https://cloud.test/";
const DEVICES: &str = "https://devices.test/";
const CALLBACK: &str = "nessa://cloud/callback";

fn vectors() -> Value {
    serde_json::from_str(VECTORS).unwrap()
}
fn vector(path: &[&str]) -> Value {
    path.iter()
        .fold(vectors(), |value, key| value[*key].clone())
}
fn text(path: &[&str]) -> String {
    vector(path).as_str().unwrap().to_owned()
}
fn number(path: &[&str]) -> u64 {
    vector(path).as_u64().unwrap()
}
fn key(seed: u8) -> PhoneKey {
    PhoneKey::from_seed(Zeroizing::new([seed; 32])).unwrap()
}
fn defaults() -> NessaCloudDefaults {
    NessaCloudDefaults::parse(
        json!({
            "webUrl": WEB,
            "hooksUrl": "https://hooks.test/",
            "devicesUrl": DEVICES,
            "pagesUrl": "https://nessa.page",
            "serviceUrl": "https://api.test",
            "issuerPublicKey": text(&["publicKeys", "issuerPublic"]),
        })
        .to_string()
        .as_bytes(),
    )
    .unwrap()
}

#[derive(Default)]
struct Keychain {
    item: Mutex<Option<Vec<u8>>>,
    fail_load: AtomicBool,
    fail_save: AtomicBool,
    fail_remove: AtomicBool,
    removed: AtomicUsize,
}
impl Keychain {
    fn item(&self) -> Option<Vec<u8>> {
        self.item.lock().unwrap().clone()
    }
    fn put(&self, bytes: &[u8]) {
        *self.item.lock().unwrap() = Some(bytes.to_vec());
    }
}
impl CloudKeychain for Keychain {
    fn load(&self) -> Result<Option<Zeroizing<Vec<u8>>>, CloudFailure> {
        if self.fail_load.load(Ordering::SeqCst) {
            return Err(CloudFailure::Store);
        }
        Ok(self.item().map(Zeroizing::new))
    }
    fn save(&self, bytes: &[u8]) -> Result<(), CloudFailure> {
        if self.fail_save.load(Ordering::SeqCst) {
            return Err(CloudFailure::Store);
        }
        self.put(bytes);
        Ok(())
    }
    fn remove(&self) -> Result<(), CloudFailure> {
        if self.fail_remove.load(Ordering::SeqCst) {
            return Err(CloudFailure::Store);
        }
        self.removed.fetch_add(1, Ordering::SeqCst);
        *self.item.lock().unwrap() = None;
        Ok(())
    }
}

struct Sent {
    method: DirectoryMethod,
    url: String,
    headers: Vec<(&'static str, String)>,
    body: Vec<u8>,
}
impl Sent {
    fn header(&self, name: &str) -> &str {
        &self
            .headers
            .iter()
            .find(|(each, _)| *each == name)
            .unwrap()
            .1
    }
}

#[derive(Default)]
struct Directory {
    answers: Mutex<VecDeque<Result<(u16, Value), CloudFailure>>>,
    sent: Mutex<Vec<Sent>>,
    offline: AtomicBool,
}
impl Directory {
    fn answer(&self, status: u16, body: Value) {
        self.answers.lock().unwrap().push_back(Ok((status, body)));
    }
    fn refuse(&self, status: u16, code: &str) {
        self.answer(
            status,
            json!({"ok": false, "code": code, "error": "refused"}),
        );
    }
    fn count(&self) -> usize {
        self.sent.lock().unwrap().len()
    }
    fn methods(&self) -> Vec<DirectoryMethod> {
        self.sent
            .lock()
            .unwrap()
            .iter()
            .map(|sent| sent.method)
            .collect()
    }
}
impl DirectoryHttp for Directory {
    fn send(&self, request: &DirectoryRequest) -> Result<DirectoryAnswer, CloudFailure> {
        self.sent.lock().unwrap().push(Sent {
            method: request.method,
            url: request.url.to_string(),
            headers: request.headers.clone(),
            body: request.body.clone(),
        });
        if self.offline.load(Ordering::SeqCst) {
            return Err(CloudFailure::Unreachable);
        }
        let (status, body) = self
            .answers
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Ok((500, Value::Null)))?;
        let body = match body {
            Value::Null => Vec::new(),
            body => serde_json::to_vec(&body).unwrap(),
        };
        Ok(DirectoryAnswer { status, body })
    }
}

#[derive(Default)]
struct Entropy {
    fills: Mutex<VecDeque<u8>>,
}
impl Entropy {
    fn with(bytes: &[u8]) -> Self {
        Self {
            fills: Mutex::new(bytes.iter().copied().collect()),
        }
    }
}
impl CloudEntropy for Entropy {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), CloudFailure> {
        let value = self.fills.lock().unwrap().pop_front().unwrap_or(0x77);
        bytes.fill(value);
        Ok(())
    }
}

struct Wall(AtomicU64);
impl Wall {
    fn at(ms: u64) -> Self {
        Self(AtomicU64::new(ms))
    }
    fn set(&self, ms: u64) {
        self.0.store(ms, Ordering::SeqCst);
    }
}
impl WallClock for Wall {
    fn unix_milliseconds(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct Browser<F: Fn(&str) -> Option<String>> {
    answer: F,
    shown: Mutex<Vec<String>>,
}
impl<F: Fn(&str) -> Option<String>> Browser<F> {
    fn new(answer: F) -> Self {
        Self {
            answer,
            shown: Mutex::new(Vec::new()),
        }
    }
}
impl<F: Fn(&str) -> Option<String>> CloudBrowser for Browser<F> {
    fn redirect_uri(&self) -> String {
        CALLBACK.to_owned()
    }
    fn authenticate(&self, url: &str) -> Option<String> {
        self.shown.lock().unwrap().push(url.to_owned());
        (self.answer)(url)
    }
}

struct Fixture {
    cloud: Arc<NessaCloud>,
    keychain: Arc<Keychain>,
    directory: Arc<Directory>,
    wall: Arc<Wall>,
}
fn fixture(seeds: &[u8], now_ms: u64) -> Fixture {
    let keychain = Arc::new(Keychain::default());
    let directory = Arc::new(Directory::default());
    let wall = Arc::new(Wall::at(now_ms));
    let cloud = Arc::new(NessaCloud::new(
        defaults(),
        keychain.clone(),
        directory.clone(),
        Arc::new(Entropy::with(seeds)),
        wall.clone(),
    ));
    Fixture {
        cloud,
        keychain,
        directory,
        wall,
    }
}

fn query(url: &str, name: &str) -> Option<String> {
    url::Url::parse(url)
        .unwrap()
        .query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}
fn bundle(user_id: &str, tier: &str, expires_at: u64, token: &str) -> String {
    URL_SAFE_NO_PAD.encode(
        json!({
            "userId": user_id,
            "username": null,
            "email": "saurav@example.test",
            "tier": tier,
            "expiresAt": expires_at,
            "devicesUrl": DEVICES,
            "phoneToken": token,
        })
        .to_string(),
    )
}
fn answering_with(bundle: String) -> impl Fn(&str) -> Option<String> {
    move |url| {
        let state = query(url, "state").unwrap();
        Some(format!("{CALLBACK}?state={state}&bundle={bundle}"))
    }
}
fn vector_bundle() -> String {
    bundle(
        "user_2abc",
        "free",
        number(&["phoneToken", "exp"]),
        &text(&["phoneToken", "token"]),
    )
}
fn phone_token(issuer: u8, user_id: &str, phone_key: &PhoneKey, iat: u64, exp: u64) -> String {
    let payload = json!({
        "user_id": user_id,
        "phone_key": phone_key.public_hex(),
        "tier": "free",
        "iat": iat,
        "exp": exp,
    })
    .to_string();
    sign_token(payload.as_bytes(), PHONE_CONTEXT, |message| {
        key(issuer).sign(message)
    })
}

fn admission_token(issuer: u8, user_id: &str, gateway_key: &[u8; 32], exp: u64) -> String {
    let opened = text(&["hooksAdmissionToken", "token"]);
    let payload = URL_SAFE_NO_PAD
        .decode(opened.split_once('.').unwrap().0)
        .unwrap();
    let mut claims: SignedAdmissionClaimsWire = serde_json::from_slice(&payload).unwrap();
    claims.user_id = user_id.to_owned();
    claims.gateway_key = encode_hex(gateway_key);
    claims.exp = exp;
    sign_token(
        &serde_json::to_vec(&claims).unwrap(),
        ADMISSION_CONTEXT,
        |message| key(issuer).sign(message),
    )
}

struct GatewayListing {
    user_id: String,
    account_seed: u8,
    native_seed: u8,
    attested_user: String,
    attested_key_seed: u8,
    issuer: u8,
    attestation_exp: u64,
    seq: u64,
    kind: DeviceKind,
}
impl Default for GatewayListing {
    fn default() -> Self {
        Self {
            user_id: "user_2abc".to_owned(),
            account_seed: 0x11,
            native_seed: 0x22,
            attested_user: "user_2abc".to_owned(),
            attested_key_seed: 0x11,
            issuer: 0x01,
            attestation_exp: number(&["hooksAdmissionToken", "exp"]),
            seq: number(&["gatewayRecord", "seq"]),
            kind: DeviceKind::Gateway,
        }
    }
}
impl GatewayListing {
    fn listed(&self) -> ListedDevice {
        let native = NativeIdentity::restore(PrivateKeyMaterial::new(Zeroizing::new(
            [self.native_seed; 32],
        )))
        .unwrap();
        let record = DeviceRecord {
            kind: DeviceKind::Gateway,
            user_id: self.user_id.clone(),
            account_key: key(self.account_seed).public_key(),
            native_key: Some(native.public_key()),
            seq: self.seq,
            issued_at_ms: number(&["gatewayRecord", "issuedAtMs"]),
            name: text(&["gatewayRecord", "name"]),
            platform: text(&["gatewayRecord", "platform"]),
            relay: Some(text(&["gatewayRecord", "relay"])),
        };
        let account_signature = key(self.account_seed).sign(&record.message().unwrap());
        let native_signature = native
            .sign_device_record(&record.digest().unwrap())
            .unwrap();
        ListedDevice {
            kind: self.kind,
            account_key: encode_hex(&record.account_key),
            native_key: record.native_key.map(|key| encode_hex(&key)),
            seq: record.seq,
            issued_at_ms: record.issued_at_ms,
            name: record.name,
            platform: record.platform,
            relay: record.relay,
            account_signature: encode_hex(&account_signature),
            native_signature: Some(encode_hex(&native_signature)),
            attestation: admission_token(
                self.issuer,
                &self.attested_user,
                &key(self.attested_key_seed).public_key(),
                self.attestation_exp,
            ),
            updated_at: 1_765_400_000,
        }
    }
}
fn listing(devices: &[ListedDevice]) -> Value {
    json!({"ok": true, "devices": devices})
}

fn phone_now_ms() -> u64 {
    number(&["phoneRecord", "issuedAtMs"])
}
fn signed_in() -> Fixture {
    let fixture = fixture(&[0x33, 0x44], phone_now_ms());
    fixture.directory.answer(
        200,
        json!({"ok": true, "seq": phone_now_ms(), "expiresAt": number(&["phoneToken", "exp"])}),
    );
    fixture
        .cloud
        .sign_in(
            &Browser::new(answering_with(vector_bundle())),
            &text(&["phoneRecord", "name"]),
            None,
        )
        .unwrap();
    fixture
}
