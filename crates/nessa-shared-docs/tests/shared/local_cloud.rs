use crate::outsider::Outsider;
use crate::world::{ana, lock_of, ports_over, Window};
use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeys, Initiator, KeySecret, KeyServices, Session, SignIn, SignedIn, Status,
};
use nessa_account_key::infrastructure::cloud::CloudCalls;
use nessa_account_key::infrastructure::stand_in::{keys_of, StandInSignIns};
use nessa_cloud_client::{
    CloudClient, CloudRequest, DeviceCard, HttpTransport, Method, SeedKey, ServiceAddress,
    SignedCalls, Target,
};
use nessa_cloud_contract::{DeviceKind, EndReason, KeyRef, MemberPage, Mode, Page, PageRole};
use nessa_docs::application::{AccessAsk, DocMerge, DocPorts, LiveDocs};
use nessa_docs::domain::{DocId, PersonId};
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs::stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions};
use nessa_shared_docs::application::{
    digest_of, Carried, KeyKeeper, KeyProblem, LiveService, PageKeys, SharedDoc, SharedDocs,
};
use nessa_shared_docs::domain::key_for_room;
use nessa_shared_docs::infrastructure::{AccountPageKeys, CloudLive};
use nessa_timer::clock;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;
use support::{caller, Cloud};

#[path = "../../../nessa-account-key/tests/support/mod.rs"]
pub mod support;

const OWNER: &str = "user_local_alice";
const BOB: &str = "user_local_bob";

fn setting(name: &str, otherwise: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| otherwise.to_owned())
}

struct Person {
    account: String,
    calls: CloudCalls,
    signed_in: Arc<SignedIn>,
}

async fn assertion(name: &str, http: &reqwest::Client) -> String {
    let sign_in = setting("NESSA_LOCAL_SIGN_IN", "http://localhost:8788");
    let session = format!("sess_user_local_{name}_{}", support::device(1));
    let address = format!("{sign_in}/_local/session-token?session={session}");
    let answer = http.post(address).send().await.unwrap();
    let answer: Value = serde_json::from_slice(&answer.bytes().await.unwrap()).unwrap();
    answer["token"].as_str().unwrap().to_owned()
}

impl Person {
    async fn people(&self, page: &str) -> MemberPage {
        let path = format!("/live/pages/{page}/people");
        serde_json::from_slice(&self.asks(Method::Get, &path, vec![]).await).unwrap()
    }

    async fn signed_in(name: &str) -> Arc<Self> {
        let service = setting("NESSA_LOCAL_SERVICE", "http://localhost:8791");
        let address = ServiceAddress::read(&service).unwrap();
        let transport = HttpTransport::new("Nessa-Tests").unwrap();
        let client = CloudClient::builder(address, transport).build().unwrap();
        let keys = keys_of(&support::device(1));
        let own = keys.card(&support::device(1)).unwrap();
        let card = DeviceCard {
            device: own.device.clone(),
            kind: DeviceKind::Computer,
            name: format!("{name}'s computer"),
            signing: own.signing,
            sealing: own.sealing,
        };
        let pending = client.begin_sign_in(card).unwrap();
        let page = pending.page(&"https://website.invalid/device".parse().unwrap(), None);
        let mut asks: serde_json::Map<String, Value> = page
            .query_pairs()
            .map(|(name, value)| (name.into_owned(), json!(value)))
            .collect();
        let http = reqwest::Client::new();
        asks.insert("assertion".into(), json!(assertion(name, &http).await));
        let begun = http
            .post(format!("{service}/_api/v1/devices/sign-ins/begin"))
            .body(json!(asks).to_string())
            .send();
        let begun = begun.await.unwrap().bytes().await.unwrap();
        let begun: Value = serde_json::from_slice(&begun).unwrap();
        let locked = begun["locked"]
            .as_str()
            .unwrap_or_else(|| panic!("{begun}"));
        let code = pending.open(pending.state(), locked).unwrap();
        let key = SeedKey::new(keys.signing.clone());
        let new = client.finish_sign_in(&pending, &code, &key).await.unwrap();
        let account = new.token.account().to_owned();
        let sign_in = SignIn {
            session: Session {
                account: account.clone(),
                device: own.device,
            },
            person: "person".to_owned(),
            token: new.token,
            keys,
        };
        Arc::new(Self {
            account,
            calls: CloudCalls::new(client),
            signed_in: Arc::new(SignedIn::new(Arc::new(StandInSignIns::of(Some(sign_in))))),
        })
    }

    async fn asks(&self, method: Method, path: &str, body: Vec<u8>) -> Vec<u8> {
        let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        let target = Target::of(&parts).unwrap();
        let request = match method {
            Method::Get => CloudRequest::get(target),
            Method::Put => CloudRequest::put_bytes(target, body),
            _ => {
                let body: Value = serde_json::from_slice(&body).unwrap();
                CloudRequest::json(method, target, &body).unwrap()
            }
        };
        let pass = self.signed_in.pass().await.unwrap().unwrap();
        let sent = self.calls.with(pass).send(&request).await;
        sent.unwrap_or_else(|error| panic!("{path}: {error:?}"))
    }

    async fn posts(&self, path: &str, mut body: Value) -> Value {
        let mut id = [0; 16];
        getrandom::fill(&mut id).unwrap();
        body["requestId"] = json!(format!("request_{:032x}", u128::from_be_bytes(id)));
        let answer = self
            .asks(Method::Post, path, body.to_string().into_bytes())
            .await;
        serde_json::from_slice(&answer).unwrap()
    }

    fn live(self: &Arc<Self>) -> Arc<CloudLive> {
        Arc::new(CloudLive::new(self.calls.clone(), self.signed_in.clone()))
    }

    async fn account_keys(self: &Arc<Self>) -> Arc<AccountKeys> {
        let cloud = Cloud::new();
        let mut device = cloud.device(1, 1, Some(1));
        device.account.clone_from(&self.account);
        device.sign_in();
        let pass = self.signed_in.pass().await.unwrap().unwrap();
        let services: &dyn KeyServices = &self.calls;
        let keys = device.keys_over(services.of(&pass.holds().unwrap()));
        if keys.status().await.unwrap().status == Status::NoneYet {
            keys.create(support::order(&keys), false).await.unwrap();
            keys.keep_up().await.unwrap();
        }
        Arc::new(keys)
    }

    async fn publishes(&self, page: &Page, key: Option<&KeyRef>) -> Page {
        let file = b"what the page holds".to_vec();
        let digest = digest_of(&file);
        let content = match key {
            Some(key) => json!({
                "mode": "private", "key": key, "index": digest,
                "files": [{"digest": digest, "bytes": file.len()}],
            }),
            None => json!({
                "mode": "public",
                "files": [{"path": "index.md", "digest": digest, "bytes": file.len(),
                    "mediaType": "text/markdown"}],
            }),
        };
        let releases = format!("/pages/{}/releases", page.page);
        let started = self.posts(&releases, json!({ "content": content })).await;
        let release = started["release"].as_str().unwrap();
        if started["missing"]
            .as_array()
            .is_some_and(|missing| !missing.is_empty())
        {
            let path = format!("{releases}/{release}/files/{digest}");
            self.asks(Method::Put, &path, file).await;
        }
        let switch = format!("/pages/{}/switch", page.page);
        let body = json!({ "revision": page.revision, "release": release });
        serde_json::from_value(self.posts(&switch, body).await).unwrap()
    }
}

struct BobsKeys(Arc<AccountKeys>);

#[async_trait]
impl PageKeys for BobsKeys {
    async fn key_for(&self, _key: &str) -> Result<KeySecret, KeyProblem> {
        Err(KeyProblem::Refused)
    }

    async fn open(&self, key: &KeyRef) -> Result<KeySecret, KeyProblem> {
        self.open_of(OWNER, key).await
    }

    async fn open_of(&self, owner: &str, key: &KeyRef) -> Result<KeySecret, KeyProblem> {
        AccountPageKeys::new(self.0.clone())
            .open_of(owner, key)
            .await
    }

    async fn check_code(&self, _account: &str) -> Result<String, KeyProblem> {
        Err(KeyProblem::Refused)
    }

    async fn readers(&self, _key: &str) -> Result<BTreeSet<String>, KeyProblem> {
        Err(KeyProblem::Refused)
    }

    async fn share(&self, _key: &str, _account: &str) -> Result<(), KeyProblem> {
        Err(KeyProblem::Refused)
    }

    async fn stop_sharing(
        &self,
        _by: Initiator,
        _key: &str,
        _account: &str,
    ) -> Result<(), KeyProblem> {
        Err(KeyProblem::Refused)
    }
}

async fn soon<Out>(mut look: impl AsyncFnMut() -> Option<Out>) -> Out {
    for _ in 0..200 {
        if let Some(out) = look().await {
            return out;
        }
        clock::sleep(Duration::from_millis(50)).await;
    }
    panic!("it did not happen in ten seconds");
}

struct Owner {
    person: Arc<Person>,
    docs: Arc<LiveDocs>,
    carrying: SharedDocs,
    shared: SharedDoc,
    keys: Arc<AccountPageKeys>,
}

impl Owner {
    async fn new(person: Arc<Person>, page: &Page, text: &str) -> Self {
        let doc = DocId::new("doc-1");
        let versions = MemoryVersions::new(64);
        versions.publish(&doc, text);
        let access = MemoryAccess::default();
        access.allow(&doc, &PersonId::new("ana"), Some(AccessAsk::Write));
        let docs = Arc::new(LiveDocs::new(DocPorts {
            merge: Arc::new(YrsMerge),
            log: Arc::new(MemoryDocLog::default()),
            versions: Arc::new(versions),
            access: Arc::new(access),
            clock: Arc::new(ManualClock::default()),
            document_bytes: 1 << 20,
        }));
        let account_keys = person.account_keys().await;
        let keys = Arc::new(AccountPageKeys::new(account_keys));
        let ports = ports_over(person.live(), keys.clone(), &docs, &Arc::default());
        let shared = SharedDoc {
            page: page.page.clone(),
            doc,
            owner: ana(),
            lock: lock_of(page.mode),
            was_public: page.mode == Mode::Public,
        };
        Self {
            carrying: SharedDocs::new(nessa_shared_docs::application::SharedDocPorts {
                entropy: Arc::new(support::OsEntropy),
                ..ports
            }),
            person,
            docs,
            shared,
            keys,
        }
    }

    async fn window(&self) -> Window {
        let joined = self.docs.join(&self.shared.doc, ana(), None).await.unwrap();
        let mut copy = YrsMerge.open(joined.live.writer).unwrap();
        copy.merge(&joined.change).unwrap();
        Window { copy, joined }
    }

    async fn all_the_same(&self, bob: &mut Outsider, words: &[&str]) -> String {
        soon(async || {
            bob.stays().await;
            let text = self.docs.text(&self.shared.doc).await.unwrap();
            let has_all = words.iter().all(|word| text.contains(word));
            (has_all && bob.copy.text() == text).then_some(text)
        })
        .await
    }

    async fn in_step(&self) {
        let mut status = self.carrying.status(&self.shared.page).unwrap();
        let in_step = status.wait_for(|now| *now == Carried::InStep);
        let settled = clock::timeout(Duration::from_secs(10), in_step)
            .await
            .is_ok();
        assert!(settled, "{:?}", *status.borrow());
    }

    async fn switches(&mut self, page: &Page, access: Value) -> Page {
        let path = format!("/pages/{}/mode", page.page);
        let body = json!({ "revision": page.revision, "access": access });
        let page: Page = serde_json::from_value(self.person.posts(&path, body).await).unwrap();
        self.shared.lock = lock_of(page.mode);
        self.shared.was_public |= page.mode == Mode::Public;
        self.carrying.settle(self.shared.clone()).await.unwrap();
        page
    }
}

#[tokio::test]
#[ignore = "needs `pnpm local --fresh` running in nessa-pages"]
async fn spec_shareddoc_012_removed_while_typing() {
    let alice = Person::signed_in("alice").await;
    assert_eq!(alice.account, OWNER);
    let made = alice.posts(
        "/pages",
        json!({"kind": "doc", "access": {"mode": "private"}}),
    );
    let page: Page = serde_json::from_value(made.await).unwrap();
    let mut owner = Owner::new(alice.clone(), &page, "a plan").await;
    let key = owner
        .keys
        .key_for(&key_for_room(&page.room))
        .await
        .unwrap()
        .key;
    let page = alice.publishes(&page, Some(&key)).await;
    let live = alice.live().page(&page.page).await.unwrap();
    let settings = json!({"revision": live.revision, "together": true, "anyone": null});
    let path = format!("/live/pages/{}/settings", page.page);
    alice.posts(&path, settings).await;
    owner.carrying.follow(owner.shared.clone(), 0);
    owner.in_step().await;

    let bob = Person::signed_in("bob").await;
    let bobs_keys = Arc::new(BobsKeys(bob.account_keys().await));
    let path = format!("/live/pages/{}/people", page.page);
    let invite = json!({"email": "bob@example.com", "role": "edit"});
    let member = alice.posts(&path, invite).await["member"].clone();
    let mut outside = Outsider::on(&page.page, bob.live(), bobs_keys, 7);
    assert_eq!(outside.page().await.role, Some(PageRole::Edit));
    let keeper = KeyKeeper::new(alice.live(), owner.keys.clone(), alice.live());
    let turn = keeper.turn(&page.page).await;
    assert!(keeper
        .follow(&turn, &BTreeMap::new())
        .await
        .unwrap()
        .failed
        .is_empty());
    assert_eq!(keeper.has_key(&page.page).await, Ok(Some(vec![BOB.into()])));

    outside.comes().await;
    let mut window = owner.window().await;
    soon(async || {
        outside.stays().await;
        (outside.copy.text() == "a plan").then_some(())
    })
    .await;
    outside.adds(" from bob").await;
    window.adds_to(&owner.docs, " from ana").await;
    owner
        .all_the_same(&mut outside, &["a plan", "from bob", "from ana"])
        .await;

    let public = owner
        .switches(&page, json!({"mode": "public", "name": "shared-plan"}))
        .await;
    alice.publishes(&public, None).await;
    let text = owner
        .all_the_same(&mut outside, &["from bob", "from ana"])
        .await;
    assert_eq!(outside.page().await.key, None);
    let public: Page = serde_json::from_slice(
        &alice
            .asks(Method::Get, &format!("/pages/{}", page.page), vec![])
            .await,
    )
    .unwrap();
    let private = owner.switches(&public, json!({"mode": "private"})).await;
    let newest = outside.page().await.key.unwrap();
    assert_ne!(newest.key, key.key);
    assert_eq!(newest.key, key_for_room(&private.room));
    alice.publishes(&private, Some(&newest)).await;
    assert!(keeper
        .follow(&turn, &BTreeMap::new())
        .await
        .unwrap()
        .failed
        .is_empty());
    assert_eq!(owner.all_the_same(&mut outside, &["from bob"]).await, text);

    outside.adds(" last words").await;
    owner.all_the_same(&mut outside, &["last words"]).await;
    let revision = alice
        .people(&page.page)
        .await
        .items
        .iter()
        .find(|one| Some(one.member.as_str()) == member.as_str())
        .unwrap()
        .revision;
    let remove = format!("{path}/{}/remove", member.as_str().unwrap());
    alice.posts(&remove, json!({ "revision": revision })).await;
    keeper.take_back(&turn, caller(), BOB).await.unwrap();
    outside.adds(" too late").await;
    outside.hears().await;
    assert_eq!(outside.ended, Some(EndReason::Removed));
    assert!(!outside.is_here());
    assert!(outside.service.page(&page.page).await.is_err());
    assert_eq!(keeper.has_key(&page.page).await, Ok(Some(vec![])));
    owner.in_step().await;
    let text = owner.docs.text(&owner.shared.doc).await.unwrap();
    assert!(text.contains("last words") && !text.contains("too late"));
}
