use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_compute::{
    application::Compute,
    domain::{ComputeCloud, ComputeError, PriceList},
    infrastructure::memory::{Fault, MemoryAudit, MemoryProvider, SHAPE},
};
use zeroize::Zeroizing;

use nessa_gateway_machines::compute::application::{
    AccountAudit, AccountEvent, AccountKey, AccountMaker, ComputeAccount, ComputeDesk, OfferedKey, Prices,
};
use nessa_vault::application::{SecretStore, SecretUnavailable};

const KEY: &str = "lambda-route-key";

#[derive(Default)]
struct Entry(Mutex<Option<Vec<u8>>>);

impl SecretStore for Entry {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
        Ok(self.0.lock().unwrap().clone().map(Zeroizing::new))
    }
    fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
        *self.0.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    }
    fn delete(&self) -> Result<(), SecretUnavailable> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

struct Taken;

#[async_trait::async_trait]
impl AccountMaker for Taken {
    async fn make(&self, offered: OfferedKey) -> Result<Zeroizing<Vec<u8>>, ComputeError> {
        Ok(Zeroizing::new(offered.key.as_bytes().to_vec()))
    }
}

#[async_trait::async_trait]
impl AccountAudit for Taken {
    async fn record(&self, _event: AccountEvent) -> Result<(), String> {
        Ok(())
    }
}

struct Rented {
    state: ProductRouteState,
    session: AuthenticatedSession,
    provider: Arc<MemoryProvider>,
    entry: Arc<Entry>,
    _homes: tempfile::TempDir,
}

async fn rented(grants: &[&str]) -> Rented {
    let homes = tempfile::tempdir().unwrap();
    let provider = Arc::new(MemoryProvider::new(homes.path().to_owned()));
    let entry = Arc::new(Entry::default());
    let account = ComputeAccount {
        cloud: ComputeCloud::Lambda,
        ends_machines_itself: false,
        compute: Compute::new(provider.clone(), Arc::new(MemoryAudit::default())),
        key: AccountKey::Saved {
            entry: entry.clone(),
            maker: Arc::new(Taken),
        },
    };
    let desk = Arc::new(ComputeDesk::new(vec![account], Arc::new(Taken)));
    let (state, authority) = fixture(MembershipRole::Admin);
    *authority.snapshot.lock().unwrap() =
        snapshot_with(MembershipRole::Admin, MembershipStatus::Active, grants);
    let state = state.with_compute(desk);
    let session = authenticate(&state).await;
    Rented {
        state,
        session,
        provider,
        entry,
        _homes: homes,
    }
}

#[async_trait::async_trait]
impl Prices for Taken {
    async fn read(&self) -> Option<PriceList> {
        nessa_compute::infrastructure::read_prices(
            br#"{"checkedOn":"2026-12-23","prices":[{"cloud":"boat","shape":"small","gpus":0,"cpus":2,"memoryGib":4,"microsPerHour":18000}]}"#,
        )
    }
}

#[tokio::test]
async fn spec_compute_025_prices_are_answered_before_any_account_is_connected() {
    let mut rented = rented(&["credential.manage"]).await;
    assert_eq!(
        rented.ok("compute.prices", json!({})).await,
        json!({ "prices": [], "complete": true })
    );
    let desk = ComputeDesk::new(Vec::new(), Arc::new(Taken)).with_prices(Arc::new(Taken));
    rented.state = rented.state.clone().with_compute(Arc::new(desk));
    assert_eq!(
        rented.ok("compute.prices", json!({})).await,
        json!({
            "checkedOn": "2026-12-23",
            "prices": [{ "cloud": "boat", "shape": "small", "gpus": 0, "cpus": 2, "memoryGib": 4, "microsPerHour": 18000 }],
            "complete": true,
        })
    );
    assert_eq!(
        rented.code("compute.prices", json!({ "cloud": "boat" })).await,
        "invalid_request"
    );
}

impl Rented {
    async fn ask(&self, method: &str, params: Value) -> OutgoingMessage {
        let mut frame = request("1", method);
        frame.params = params;
        dispatch(&self.state, &self.session, frame).await
    }

    async fn ok(&self, method: &str, params: Value) -> Value {
        let OutgoingMessage::Response(response) = self.ask(method, params).await else {
            panic!("response expected");
        };
        assert!(response.ok, "{method}: {:?}", response.error);
        response.payload.unwrap()
    }

    async fn code(&self, method: &str, params: Value) -> String {
        code_of(self.ask(method, params).await)
    }

    async fn connect(&self) -> Value {
        self.ok("compute.connect", json!({ "cloud": "lambda", "key": KEY }))
            .await
    }
}

fn start() -> Value {
    json!({ "cloud": "lambda", "group": "g", "size": 1, "shape": SHAPE, "seconds": 600 })
}

fn text(value: &Value) -> String {
    String::from_utf8(STANDARD.decode(value.as_str().unwrap()).unwrap()).unwrap()
}

fn on_first(more: Value) -> Value {
    let mut params = json!({ "cloud": "lambda", "group": "g", "machine": 0 });
    params
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    params
}

#[tokio::test]
async fn spec_compute_020_only_who_manages_the_gateway_rents_machines() {
    let rented = rented(&nessa_types::permissions::work_and(&["server.read", "conversation.read"])).await;
    let methods: Vec<&str> = ProductMethod::ALL
        .iter()
        .map(|method| method.as_str())
        .filter(|method| method.starts_with("compute."))
        .collect();
    assert_eq!(methods.len(), 14);
    for method in methods {
        assert_eq!(rented.code(method, json!({})).await, "forbidden", "{method}");
        let takes_a_key = ["compute.connect", "compute.disconnect"].contains(&method);
        let right = ProductMethod::parse(method).unwrap().right();
        assert_eq!(right.is_none(), takes_a_key, "{method}");
    }
    assert!(rented.provider.calls().is_empty());
    let (state, _) = fixture(MembershipRole::Admin);
    let session = authenticate(&state).await;
    let frame = request("1", "compute.accounts");
    assert_eq!(
        code_of(dispatch(&state, &session, frame).await),
        "compute_not_configured"
    );
}

#[tokio::test]
async fn spec_compute_020_a_key_is_never_answered_and_odd_params_change_nothing() {
    let rented = rented(&["credential.manage"]).await;
    let before = rented.ok("compute.accounts", json!({})).await;
    assert_eq!(before["accounts"][0]["connected"], false);
    assert_eq!(before["accounts"][0]["endsMachinesItself"], false);
    for params in [
        json!({ "cloud": "lambda", "key": "has a space" }),
        json!({ "cloud": "lambda", "key": "" }),
        json!({ "cloud": "lambda", "key": "k".repeat(257) }),
        json!({ "cloud": "lambda", "key": KEY, "keyId": "ak" }),
        json!({ "cloud": "modal", "key": KEY }),
        json!({ "cloud": "aws", "key": KEY }),
        json!({ "cloud": "lambda", "key": KEY, "extra": 1 }),
    ] {
        assert_eq!(rented.code("compute.connect", params).await, "invalid_request");
    }
    assert!(rented.entry.0.lock().unwrap().is_none());
    assert_eq!(
        rented.code("compute.start", start()).await,
        "compute_not_connected"
    );
    let connected = rented.connect().await;
    assert_eq!(connected["accounts"][0]["connected"], true);
    assert!(!connected.to_string().contains(KEY));
    for (method, params) in [
        ("compute.start", json!({ "cloud": "lambda", "group": "Not Plain", "size": 1, "shape": SHAPE, "seconds": 600 })),
        ("compute.start", json!({ "cloud": "lambda", "group": "g", "size": 65536, "shape": SHAPE, "seconds": 600 })),
        ("compute.run", on_first(json!({ "script": "true", "input": "?", "seconds": 5 }))),
        ("compute.readJob", on_first(json!({ "job": "a/b", "from": 0 }))),
        ("compute.readJob", json!({ "cloud": "lambda", "group": "g", "machine": 64, "job": "a", "from": 0 })),
        ("compute.start", json!({ "cloud": "lambda", "group": "g", "size": 1, "shape": "s".repeat(129), "seconds": 600 })),
        ("compute.start", json!({ "cloud": "lambda", "group": "g", "size": 1, "shape": SHAPE, "region": "", "seconds": 600 })),
        ("compute.start", json!({ "cloud": "lambda", "group": "g", "size": 1, "shape": SHAPE, "image": "i".repeat(257), "seconds": 600 })),
        ("compute.run", on_first(json!({ "script": "s".repeat(16 * 1024 + 1), "seconds": 5 }))),
        ("compute.run", on_first(json!({ "script": "true", "input": STANDARD.encode("i".repeat(24 * 1024 + 1)), "seconds": 5 }))),
        ("compute.startJob", on_first(json!({ "job": "a", "script": "s".repeat(32 * 1024 + 1) }))),
    ] {
        assert_eq!(rented.code(method, params).await, "invalid_request");
    }
    assert!(rented.provider.calls().is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn spec_compute_020_a_group_is_rented_used_and_given_back() {
    let rented = rented(&["credential.manage"]).await;
    rented.connect().await;
    let lambda = json!({ "cloud": "lambda" });
    let group = json!({ "cloud": "lambda", "group": "g" });
    let offers = rented.ok("compute.offers", lambda.clone()).await;
    assert_eq!(offers["offers"][0]["shape"], SHAPE);
    let started = rented.ok("compute.start", start()).await;
    assert_eq!(started["ready"], true);
    assert_eq!(rented.ok("compute.start", start()).await, started);
    let groups = rented.ok("compute.groups", lambda.clone()).await;
    assert_eq!(groups["groups"][0]["machines"], 1);
    let addresses = rented.ok("compute.addresses", group.clone()).await;
    assert_eq!(addresses["addresses"][0]["address"], "10.0.0.0");
    assert_eq!(
        rented.code("compute.disconnect", lambda.clone()).await,
        "compute_in_use"
    );

    rented.provider.change(|held| {
        let mut unreadable = held[0].clone();
        unreadable.index = u16::MAX;
        held.push(unreadable);
    });
    let addresses = rented.ok("compute.addresses", group.clone()).await;
    assert_eq!(addresses["addresses"].as_array().unwrap().len(), 1);
    rented.provider.change(|held| held.truncate(1));

    let script = json!({ "script": "cat; echo no >&2; exit 3", "input": STANDARD.encode("hi"), "seconds": 20 });
    let ran = rented.ok("compute.run", on_first(script)).await;
    assert_eq!((&ran["code"], &ran["cut"]), (&json!(3), &json!(false)));
    assert_eq!((text(&ran["stdout"]), text(&ran["stderr"])), ("hi".into(), "no\n".into()));
    let long = json!({ "script": "head -c 200000 /dev/zero; head -c 200000 /dev/zero >&2", "seconds": 20 });
    let long = rented.ok("compute.run", on_first(long)).await;
    assert_eq!(long["cut"], true);
    assert_eq!(text(&long["stdout"]).len(), 24 * 1024);

    let nobody = json!({ "cloud": "lambda", "group": "g", "machine": 5, "script": "true", "seconds": 5 });
    assert_eq!(rented.code("compute.run", nobody).await, "compute_not_found");

    let stopped = rented.ok("compute.stop", group.clone()).await;
    assert_eq!(stopped["stopped"], 1);
    assert_eq!(rented.code("compute.group", group).await, "compute_not_found");
    let gone = rented.ok("compute.disconnect", lambda).await;
    assert_eq!(gone["accounts"][0]["connected"], false);
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn spec_compute_020_a_job_is_started_read_and_stopped() {
    let rented = rented(&["credential.manage"]).await;
    rented.connect().await;
    rented.ok("compute.start", start()).await;
    let job = json!({ "job": "train", "script": "head -c 30000 /dev/zero | tr '\\0' x; exit 4" });
    rented.ok("compute.startJob", on_first(job)).await;
    let mut output = String::new();
    let ended = loop {
        let from = json!({ "job": "train", "from": output.len() });
        let read = rented.ok("compute.readJob", on_first(from)).await;
        output += &text(&read["output"]);
        if read["state"] == "ended" && read["outputBytes"] == output.len() {
            break read;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert_eq!((output.len(), &ended["code"]), (30_000, &json!(4)));
    rented
        .ok("compute.stopJob", on_first(json!({ "job": "train" })))
        .await;
}

#[tokio::test]
async fn spec_compute_020_a_refusal_says_why_and_a_start_outlives_its_caller() {
    let rented = rented(&["credential.manage"]).await;
    rented.connect().await;
    let calls = rented.provider.calls().len();
    let off = Fault::Before(ComputeError::Unavailable("no route".into()));
    rented.provider.fail(calls, off);
    let OutgoingMessage::Response(refused) = rented.ask("compute.start", start()).await else {
        panic!("response expected");
    };
    let error = refused.error.unwrap();
    assert_eq!(error.code, "compute_unavailable");
    assert!(error.message.contains("no route"));
    {
        let mut asked = Box::pin(rented.ask("compute.start", start()));
        let polled = futures_util::poll!(asked.as_mut());
        assert!(polled.is_pending());
        for _ in 0..50 {
            if futures_util::poll!(asked.as_mut()).is_ready() || !rented.provider.calls().is_empty() {
                break;
            }
            tokio::task::yield_now().await;
        }
    }
    for _ in 0..500 {
        if rented.provider.machines().len() == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!("the start went with its caller");
}
