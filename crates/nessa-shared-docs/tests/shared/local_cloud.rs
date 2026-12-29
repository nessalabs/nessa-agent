use crate::outsider::Outsider;
use crate::world::{ana, ports_over, Window};
use nessa_account_sign_in::application::{Session, SignIn, SignedIn};
use nessa_account_sign_in::infrastructure::cloud::CloudCalls;
use nessa_account_sign_in::infrastructure::os::OsEntropy;
use nessa_account_sign_in::infrastructure::stand_in::{keys_of, StandInSignIns};
use nessa_cloud_client::{
    CloudClient, CloudRequest, DeviceCard, HttpTransport, Method, SeedKey, ServiceAddress,
    SignedCalls, Target,
};
use nessa_cloud_contract::{
    DeviceKind, EndReason, MemberPage, Mode, PageReach, PageRecord as Page, PageRole,
};
use nessa_cloud_sealing::{public_half, signing_half};
use nessa_docs::application::{AccessAsk, DocMerge, DocPorts, LiveDocs};
use nessa_docs::domain::{DocId, PersonId};
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs::stand_ins::{ManualClock, MemoryAccess, MemoryDocLog, MemoryVersions};
use nessa_shared_docs::application::{digest_of, Carried, LiveService, SharedDoc, SharedDocs};
use nessa_shared_docs::infrastructure::CloudLive;
use nessa_timer::clock;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

const OWNER: &str = "user_local_alice";
const DEVICE: &str = "device_00000000000000000000000000000001";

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
    let session = format!("sess_user_local_{name}_{}", DEVICE);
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
        let keys = keys_of(DEVICE);
        let card = DeviceCard {
            device: DEVICE.to_owned(),
            kind: DeviceKind::Computer,
            name: format!("{name}'s computer"),
            signing: signing_half(&keys.signing),
            sealing: public_half(&keys.sealing).unwrap(),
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
                device: DEVICE.to_owned(),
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

    async fn publishes(&self, page: &Page) -> Page {
        let file = b"what the page holds".to_vec();
        let digest = digest_of(&file);
        let content = json!({
            "files": [{"path": "index.md", "digest": digest, "bytes": file.len(),
                "mediaType": "text/markdown"}],
        });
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

async fn soon<Out>(mut look: impl AsyncFnMut() -> Option<Out>) -> Out {
    for _ in 0..200 {
        if let Some(out) = look().await {
            return out;
        }
        clock::sleep(Duration::from_millis(50)).await;
    }
    panic!("it did not happen in ten seconds");
}

fn mode_of(page: &Page) -> Mode {
    match page.reach {
        PageReach::Public => Mode::Public,
        PageReach::Link | PageReach::Private => Mode::Private,
    }
}

struct Owner {
    person: Arc<Person>,
    docs: Arc<LiveDocs>,
    carrying: SharedDocs,
    shared: SharedDoc,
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
        let ports = ports_over(person.live(), &docs, &Arc::default());
        let shared = SharedDoc {
            page: page.page.clone(),
            doc,
            owner: ana(),
            mode: mode_of(page),
        };
        Self {
            carrying: SharedDocs::new(nessa_shared_docs::application::SharedDocPorts {
                entropy: Arc::new(OsEntropy),
                ..ports
            }),
            person,
            docs,
            shared,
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

    async fn switches(&mut self, page: &Page, to: Value) -> Page {
        let path = format!("/pages/{}/reach", page.page);
        let body = json!({ "revision": page.revision, "to": to });
        let page: Page = serde_json::from_value(self.person.posts(&path, body).await).unwrap();
        self.shared.mode = mode_of(&page);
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
    let page = alice.publishes(&page).await;
    let live = alice.live().page(&page.page).await.unwrap();
    let settings = json!({"revision": live.revision, "together": true, "anyone": null});
    let path = format!("/live/pages/{}/settings", page.page);
    alice.posts(&path, settings).await;
    owner.carrying.follow(owner.shared.clone(), 0);
    owner.in_step().await;

    let bob = Person::signed_in("bob").await;
    let path = format!("/live/pages/{}/people", page.page);
    let invite = json!({"email": "bob@example.com", "role": "edit"});
    let member = alice.posts(&path, invite).await["member"].clone();
    let mut outside = Outsider::on(&page.page, bob.live(), 7);
    assert_eq!(outside.page().await.role, Some(PageRole::Edit));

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
        .switches(&page, json!({"reach": "public", "name": "shared-plan"}))
        .await;
    alice.publishes(&public).await;
    let text = owner
        .all_the_same(&mut outside, &["from bob", "from ana"])
        .await;
    assert_eq!(outside.page().await.mode, Mode::Public);
    let public: Page = serde_json::from_slice(
        &alice
            .asks(Method::Get, &format!("/pages/{}", page.page), vec![])
            .await,
    )
    .unwrap();
    let private = owner.switches(&public, json!({"reach": "private"})).await;
    assert_eq!(outside.page().await.mode, Mode::Private);
    alice.publishes(&private).await;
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
    outside.adds(" too late").await;
    outside.hears().await;
    assert_eq!(outside.ended, Some(EndReason::Removed));
    assert!(!outside.is_here());
    assert!(outside.service.page(&page.page).await.is_err());
    owner.in_step().await;
    let text = owner.docs.text(&owner.shared.doc).await.unwrap();
    assert!(text.contains("last words") && !text.contains("too late"));
}
