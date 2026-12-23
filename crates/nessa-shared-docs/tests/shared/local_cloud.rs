use crate::outsider::Outsider;
use crate::world::{ana, ports_over, Window};
use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeys, Initiator, KeySecret, KeyServices, Session, SignIn, SignedIn, Status,
};
use nessa_account_key::infrastructure::{http::HttpKeyServices, stand_in::StandInSignIns};
use nessa_cloud_contract::{EndReason, KeyRef, MemberPage, Mode, Page, PageRole};
use nessa_docs::application::{AccessAsk, DocMerge, DocPorts, LiveDocs};
use nessa_docs::domain::{DocId, PersonId};
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs::stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions};
use nessa_shared_docs::application::{
    digest_of, Carried, KeyKeeper, KeyProblem, LiveService, PageKeys, SharedDoc, SharedDocs,
};
use nessa_shared_docs::domain::key_for_room;
use nessa_shared_docs::infrastructure::{AccountPageKeys, HttpLive};
use nessa_timer::clock;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;
use support::{caller, Cloud};
use url::Url;
use zeroize::Zeroizing;

#[path = "../../../nessa-account-key/tests/support/mod.rs"]
pub mod support;

const OWNER: &str = "user_local_alice";
const BOB: &str = "user_local_bob";

fn setting(name: &str, otherwise: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| otherwise.to_owned())
}

struct Person {
    account: String,
    token: String,
    base: Url,
    http: reqwest::Client,
}

impl Person {
    fn current(&self) -> Option<Session> {
        Some(Session {
            account: self.account.clone(),
            device: support::device(1),
        })
    }

    async fn people(&self, page: &str) -> MemberPage {
        let path = format!("/live/pages/{page}/people");
        serde_json::from_slice(&self.asks("GET", &path, vec![]).await).unwrap()
    }

    async fn signed_in(name: &str) -> Arc<Self> {
        let base = setting("NESSA_LOCAL_PAGES", "http://localhost:8787");
        let sign_in = setting("NESSA_LOCAL_SIGN_IN", "http://localhost:8788");
        let _installed = rustls::crypto::ring::default_provider().install_default();
        let http = reqwest::Client::new();
        let address = format!(
            "{sign_in}/_local/account-token?account={name}&device={}",
            support::device(1)
        );
        let answer: Value = http
            .get(address)
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        Arc::new(Self {
            account: answer["userId"].as_str().unwrap().to_owned(),
            token: answer["token"].as_str().unwrap().to_owned(),
            base: Url::parse(&base).unwrap(),
            http,
        })
    }

    async fn asks(&self, method: &str, path: &str, body: Vec<u8>) -> Vec<u8> {
        let address = self.base.join(&format!("/_api/v1{path}")).unwrap();
        let method = method.parse().unwrap();
        let request = self.http.request(method, address).bearer_auth(&self.token);
        let answer = request
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await
            .unwrap();
        let status = answer.status();
        let bytes = answer.bytes().await.unwrap().to_vec();
        let said = String::from_utf8_lossy(&bytes);
        assert!(status.is_success(), "{path}: {status} {said}");
        bytes
    }

    async fn posts(&self, path: &str, mut body: Value) -> Value {
        let mut id = [0; 16];
        getrandom::fill(&mut id).unwrap();
        body["requestId"] = json!(format!("request_{:032x}", u128::from_be_bytes(id)));
        let answer = self.asks("POST", path, body.to_string().into_bytes()).await;
        serde_json::from_slice(&answer).unwrap()
    }

    fn live(self: &Arc<Self>) -> Arc<HttpLive> {
        let sign_in = SignIn {
            token: Zeroizing::new(self.token.clone()),
            ..support::sign_in(self.current().unwrap())
        };
        let sign_ins = StandInSignIns::of(Some(sign_in));
        let signed_in = Arc::new(SignedIn::new(Arc::new(sign_ins)));
        Arc::new(HttpLive::new(self.base.clone(), signed_in).unwrap())
    }

    async fn account_keys(self: &Arc<Self>) -> Arc<AccountKeys> {
        let cloud = Cloud::new();
        let mut device = cloud.device(1, 1, Some(1));
        device.account.clone_from(&self.account);
        device.sign_in();
        let session = self.current().unwrap();
        let services = HttpKeyServices::new(self.base.clone()).unwrap();
        let keys = device.keys_over(services.of(&support::holding(session, &self.token)));
        if keys.status().await.unwrap().status == Status::NoneYet {
            keys.create(support::order(&keys)).await.unwrap();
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
            self.asks("PUT", &path, file).await;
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
            mode: page.mode,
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
        self.shared.mode = page.mode;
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
            .asks("GET", &format!("/pages/{}", page.page), vec![])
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
