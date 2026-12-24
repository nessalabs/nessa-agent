use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use nessa_compute::{
    application::Compute,
    domain::{ComputeCloud, ComputeError, PriceList, Refusal},
    infrastructure::memory::{Fault, MemoryAudit, MemoryProvider, SHAPE},
};
use nessa_contract_machines::methods::{
    ComputeAccountsConnect, ComputeAccountsDisconnect, ComputeAccountsList, ComputeGroupsGet,
    ComputeGroupsList, ComputeGroupsListAddresses, ComputeGroupsRunScript, ComputeGroupsStart,
    ComputeGroupsStop, ComputeJobsGet, ComputeJobsStart, ComputeJobsStop, ComputeOffersList,
    ComputePricesList,
};
use nessa_gateway_frame::testing::{ask, owner, person, Happened, Said};
use nessa_gateway_frame::{Caller, Handle};
use nessa_gateway_machines::compute::application::{
    AccountAudit, AccountEvent, AccountKey, AccountMaker, ComputeAccount, ComputeDesk, OfferedKey,
    Prices,
};
use nessa_gateway_machines::RentedMachinesArea;
use nessa_product_values::Method;
use nessa_vault::application::{SecretStore, SecretUnavailable};
use serde_json::{json, Value};
use zeroize::Zeroizing;

const KEY: &str = "lambda-route-key";

#[derive(Default)]
struct Entry(
    Mutex<Option<Vec<u8>>>,
    Mutex<Option<SecretUnavailable>>,
    Mutex<Option<SecretUnavailable>>,
);

impl Entry {
    fn fails(&self, problem: SecretUnavailable) {
        *self.1.lock().unwrap() = Some(problem);
    }

    fn fails_after_a_change(&self, problem: SecretUnavailable) {
        *self.2.lock().unwrap() = Some(problem);
    }

    fn changed(&self) {
        let next = self.2.lock().unwrap().take();
        *self.1.lock().unwrap() = next;
    }

    fn works(&self) {
        *self.1.lock().unwrap() = None;
    }

    fn answers(&self) -> Result<(), SecretUnavailable> {
        self.1.lock().unwrap().map_or(Ok(()), Err)
    }
}

impl SecretStore for Entry {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
        self.answers()?;
        Ok(self.0.lock().unwrap().clone().map(Zeroizing::new))
    }
    fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
        self.answers()?;
        *self.0.lock().unwrap() = Some(bytes.to_vec());
        self.changed();
        Ok(())
    }
    fn delete(&self) -> Result<(), SecretUnavailable> {
        self.answers()?;
        *self.0.lock().unwrap() = None;
        self.changed();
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

type Answer = Result<Value, Said>;

struct Rented {
    area: RentedMachinesArea,
    provider: Arc<MemoryProvider>,
    audit: Arc<MemoryAudit>,
    entry: Arc<Entry>,
    _homes: tempfile::TempDir,
}

fn rented() -> Rented {
    let homes = tempfile::tempdir().unwrap();
    let provider = Arc::new(MemoryProvider::new(homes.path().to_owned()));
    let audit = Arc::new(MemoryAudit::default());
    let entry = Arc::new(Entry::default());
    let account = ComputeAccount {
        cloud: ComputeCloud::Lambda,
        ends_machines_itself: false,
        compute: Compute::new(provider.clone(), audit.clone()),
        key: AccountKey::Saved {
            entry: entry.clone(),
            maker: Arc::new(Taken),
        },
    };
    Rented {
        area: RentedMachinesArea {
            desk: Arc::new(ComputeDesk::new(vec![account], Arc::new(Taken))),
        },
        provider,
        audit,
        entry,
        _homes: homes,
    }
}

fn caller() -> Caller {
    owner(person("ada", "o1"))
}

fn nothing(code: &'static str) -> Answer {
    Err((Happened::Nothing, code, None))
}

fn unknown(code: &'static str) -> Answer {
    Err((Happened::Unknown, code, None))
}

fn because(reason: &str) -> Option<Value> {
    Some(json!({ "reason": reason }))
}

impl Rented {
    async fn ask<M: Method>(&self, params: Value) -> Answer
    where
        RentedMachinesArea: Handle<M>,
    {
        ask::<M>(&self.area, &caller(), params).await
    }

    async fn ok<M: Method>(&self, params: Value) -> Value
    where
        RentedMachinesArea: Handle<M>,
    {
        self.ask::<M>(params).await.unwrap()
    }

    async fn connect(&self) -> Value {
        self.ok::<ComputeAccountsConnect>(json!({ "cloud": "lambda", "key": KEY }))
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
    let mut rented = rented();
    assert_eq!(
        rented.ok::<ComputePricesList>(json!({})).await,
        json!({ "prices": [], "complete": true })
    );
    let desk = ComputeDesk::new(Vec::new(), Arc::new(Taken)).with_prices(Arc::new(Taken));
    rented.area.desk = Arc::new(desk);
    assert_eq!(
        rented.ok::<ComputePricesList>(json!({})).await,
        json!({
            "checkedOn": "2026-12-23",
            "prices": [{ "cloud": "boat", "shape": "small", "gpus": 0, "cpus": 2, "memoryGib": 4, "microsPerHour": 18000 }],
            "complete": true,
        })
    );
}

#[tokio::test]
async fn spec_compute_020_a_key_is_never_answered_and_odd_params_change_nothing() {
    let rented = rented();
    let before = rented.ok::<ComputeAccountsList>(json!({})).await;
    assert_eq!(before["accounts"][0]["connected"], false);
    assert_eq!(before["accounts"][0]["endsMachinesItself"], false);
    for params in [
        json!({ "cloud": "lambda", "key": "has a space" }),
        json!({ "cloud": "lambda", "key": "" }),
        json!({ "cloud": "lambda", "key": "k".repeat(257) }),
        json!({ "cloud": "lambda", "key": KEY, "keyId": "ak" }),
        json!({ "cloud": "modal", "key": KEY }),
    ] {
        assert_eq!(
            rented.ask::<ComputeAccountsConnect>(params).await,
            nothing("invalid_request")
        );
    }
    assert!(rented.entry.0.lock().unwrap().is_none());
    assert_eq!(
        rented.ask::<ComputeGroupsStart>(start()).await,
        nothing("compute_not_connected")
    );
    let connected = rented.connect().await;
    assert_eq!(connected["accounts"][0]["connected"], true);
    assert!(!connected.to_string().contains(KEY));
    let odd = nothing("invalid_request");
    for params in [
        json!({ "cloud": "lambda", "group": "Not Plain", "size": 1, "shape": SHAPE, "seconds": 600 }),
        json!({ "cloud": "lambda", "group": "g", "size": 65536, "shape": SHAPE, "seconds": 600 }),
        json!({ "cloud": "lambda", "group": "g", "size": 1, "shape": "s".repeat(129), "seconds": 600 }),
        json!({ "cloud": "lambda", "group": "g", "size": 1, "shape": SHAPE, "region": "", "seconds": 600 }),
        json!({ "cloud": "lambda", "group": "g", "size": 1, "shape": SHAPE, "image": "i".repeat(257), "seconds": 600 }),
    ] {
        assert_eq!(rented.ask::<ComputeGroupsStart>(params).await, odd);
    }
    for params in [
        on_first(json!({ "script": "true", "input": "?", "seconds": 5 })),
        on_first(json!({ "script": "s".repeat(16 * 1024 + 1), "seconds": 5 })),
        on_first(
            json!({ "script": "true", "input": STANDARD.encode("i".repeat(24 * 1024 + 1)), "seconds": 5 }),
        ),
    ] {
        assert_eq!(rented.ask::<ComputeGroupsRunScript>(params).await, odd);
    }
    for params in [
        on_first(json!({ "job": "a/b", "from": 0 })),
        json!({ "cloud": "lambda", "group": "g", "machine": 64, "job": "a", "from": 0 }),
    ] {
        assert_eq!(rented.ask::<ComputeJobsGet>(params).await, odd);
    }
    for params in [on_first(
        json!({ "job": "a", "script": "s".repeat(32 * 1024 + 1) }),
    )] {
        assert_eq!(rented.ask::<ComputeJobsStart>(params).await, odd);
    }
    assert!(rented.provider.calls().is_empty());
}

#[cfg_attr(
    not(target_os = "linux"),
    ignore = "a machine of the stand-in runs Linux commands"
)]
#[tokio::test]
async fn spec_compute_020_a_group_is_rented_used_and_given_back() {
    let rented = rented();
    rented.connect().await;
    let lambda = json!({ "cloud": "lambda" });
    let group = json!({ "cloud": "lambda", "group": "g" });
    let offers = rented.ok::<ComputeOffersList>(lambda.clone()).await;
    assert_eq!(offers["offers"][0]["shape"], SHAPE);
    let started = rented.ok::<ComputeGroupsStart>(start()).await;
    assert_eq!(started["ready"], true);
    assert_eq!(rented.ok::<ComputeGroupsStart>(start()).await, started);
    let groups = rented.ok::<ComputeGroupsList>(lambda.clone()).await;
    assert_eq!(groups["groups"][0]["machines"], 1);
    let addresses = rented.ok::<ComputeGroupsListAddresses>(group.clone()).await;
    assert_eq!(addresses["addresses"][0]["address"], "10.0.0.0");
    assert_eq!(
        rented
            .ask::<ComputeAccountsDisconnect>(lambda.clone())
            .await,
        nothing("compute_in_use")
    );

    rented.provider.change(|held| {
        let mut unreadable = held[0].clone();
        unreadable.index = u16::MAX;
        held.push(unreadable);
    });
    let addresses = rented.ok::<ComputeGroupsListAddresses>(group.clone()).await;
    assert_eq!(addresses["addresses"].as_array().unwrap().len(), 1);
    rented.provider.change(|held| held.truncate(1));

    let script = json!({ "script": "cat; echo no >&2; exit 3", "input": STANDARD.encode("hi"), "seconds": 20 });
    let ran = rented.ok::<ComputeGroupsRunScript>(on_first(script)).await;
    assert_eq!((&ran["code"], &ran["cut"]), (&json!(3), &json!(false)));
    assert_eq!(
        (text(&ran["stdout"]), text(&ran["stderr"])),
        ("hi".into(), "no\n".into())
    );
    let long = json!({ "script": "head -c 200000 /dev/zero; head -c 200000 /dev/zero >&2", "seconds": 20 });
    let long = rented.ok::<ComputeGroupsRunScript>(on_first(long)).await;
    assert_eq!(long["cut"], true);
    assert_eq!(text(&long["stdout"]).len(), 24 * 1024);

    let job = json!({ "job": "train", "script": "head -c 30000 /dev/zero | tr '\\0' x; exit 4" });
    rented.ok::<ComputeJobsStart>(on_first(job)).await;
    let mut output = String::new();
    let ended = loop {
        let from = json!({ "job": "train", "from": output.len() });
        let read = rented.ok::<ComputeJobsGet>(on_first(from)).await;
        output += &text(&read["output"]);
        if read["state"] == "ended" && read["outputBytes"] == output.len() {
            break read;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert_eq!((output.len(), &ended["code"]), (30_000, &json!(4)));
    rented
        .ok::<ComputeJobsStop>(on_first(json!({ "job": "train" })))
        .await;
    let nobody =
        json!({ "cloud": "lambda", "group": "g", "machine": 5, "script": "true", "seconds": 5 });
    assert_eq!(
        rented.ask::<ComputeGroupsRunScript>(nobody).await,
        unknown("compute_not_found")
    );

    let stopped = rented.ok::<ComputeGroupsStop>(group.clone()).await;
    assert_eq!(stopped["stopped"], 1);
    assert_eq!(
        rented.ask::<ComputeGroupsGet>(group).await,
        nothing("compute_not_found")
    );
    let gone = rented.ok::<ComputeAccountsDisconnect>(lambda).await;
    assert_eq!(gone["accounts"][0]["connected"], false);
}

#[tokio::test]
async fn spec_compute_020_a_refusal_says_why_and_whether_it_may_have_happened() {
    let rented = rented();
    rented.connect().await;
    let lambda = json!({ "cloud": "lambda" });
    let detail = || "no route".to_owned();
    let nothing_done =
        |code, reason: Option<&str>| (Happened::Nothing, code, reason.and_then(because));
    let perhaps_done =
        |code, reason: Option<&str>| (Happened::Unknown, code, reason.and_then(because));
    let left = ComputeError::LeftRunning {
        cause: Box::new(ComputeError::NotFound),
        cleanup: Box::new(ComputeError::NotFound),
    };
    for (error, refusal) in [
        (
            ComputeError::Unavailable(detail()),
            nothing_done("compute_unavailable", Some("no route")),
        ),
        (
            ComputeError::Uncertain(detail()),
            perhaps_done("compute_uncertain", Some("no route")),
        ),
        (
            Refusal::Account(detail()).into(),
            nothing_done("compute_account_refused", Some("no route")),
        ),
        (
            Refusal::Rejected(detail()).into(),
            nothing_done("compute_rejected", Some("no route")),
        ),
        (
            Refusal::KeyRefused.into(),
            nothing_done("compute_key_refused", None),
        ),
        (Refusal::Quota.into(), nothing_done("compute_quota", None)),
        (
            Refusal::NoRoom.into(),
            nothing_done("compute_no_room", None),
        ),
        (
            ComputeError::NotFound,
            nothing_done("compute_not_found", None),
        ),
        (left, perhaps_done("busy", None)),
    ] {
        let call = rented.provider.calls().len();
        rented.provider.fail(call, Fault::Before(error));
        let refused = rented.ask::<ComputeOffersList>(lambda.clone()).await;
        assert_eq!(refused, Err(refusal));
    }
}

#[tokio::test]
async fn spec_compute_020_an_unrecorded_change_may_have_happened() {
    let rented = rented();
    rented.connect().await;
    rented.audit.fail(true);
    let unrecorded = rented.ask::<ComputeGroupsStart>(start()).await;
    assert_eq!(unrecorded, unknown("compute_unrecorded"));
    rented.audit.fail(false);
    rented.ok::<ComputeGroupsStart>(start()).await;
    rented.audit.fail(true);
    let group = json!({ "cloud": "lambda", "group": "g" });
    let unrecorded = rented.ask::<ComputeGroupsStop>(group).await;
    assert_eq!(unrecorded, unknown("compute_unrecorded"));
    assert!(rented.provider.machines().is_empty());
}

#[tokio::test]
async fn spec_compute_020_an_account_whose_vault_fails_may_have_changed() {
    let rented = rented();
    let key = || json!({ "cloud": "lambda", "key": KEY });
    let lambda = || json!({ "cloud": "lambda" });
    rented.entry.fails(SecretUnavailable::Locked);
    let locked = rented.ask::<ComputeAccountsList>(json!({})).await;
    assert_eq!(locked, nothing("vault_locked"));
    let locked = rented.ask::<ComputeGroupsStart>(start()).await;
    assert_eq!(locked, nothing("vault_locked"));
    let locked = rented.ask::<ComputeAccountsConnect>(key()).await;
    assert_eq!(locked, nothing("vault_locked"));
    rented.entry.fails(SecretUnavailable::Unavailable);
    let lost = rented.ask::<ComputeAccountsDisconnect>(lambda()).await;
    assert_eq!(lost, unknown("compute_storage_unavailable"));
    rented.entry.works();
    rented.connect().await;
    let again = rented.ask::<ComputeAccountsConnect>(key()).await;
    assert_eq!(again, nothing("compute_already_connected"));
    let modal = rented
        .ask::<ComputeOffersList>(json!({ "cloud": "modal" }))
        .await;
    assert_eq!(modal, nothing("compute_not_configured"));
}

#[tokio::test]
async fn spec_compute_020_an_account_that_changed_but_cannot_be_read_may_have_changed() {
    let rented = rented();
    rented.entry.fails_after_a_change(SecretUnavailable::Locked);
    let key = json!({ "cloud": "lambda", "key": KEY });
    let unread = rented.ask::<ComputeAccountsConnect>(key).await;
    assert_eq!(unread, unknown("vault_locked"));
    rented.entry.works();
    rented.entry.fails_after_a_change(SecretUnavailable::Locked);
    let lambda = json!({ "cloud": "lambda" });
    let unread = rented.ask::<ComputeAccountsDisconnect>(lambda).await;
    assert_eq!(unread, unknown("vault_locked"));
}

#[tokio::test]
async fn spec_compute_020_what_a_provider_was_asked_to_do_may_have_happened() {
    let rented = rented();
    rented.connect().await;
    let group = || json!({ "cloud": "lambda", "group": "g" });
    let script = || on_first(json!({ "script": "true", "seconds": 5 }));
    let job = || on_first(json!({ "job": "a", "script": "true" }));
    let fails = |more: usize, error: ComputeError| {
        let call = rented.provider.calls().len() + more;
        rented.provider.fail(call, Fault::Before(error));
    };
    fails(2, Refusal::Quota.into());
    let refused = rented.ask::<ComputeGroupsStart>(start()).await;
    assert_eq!(refused, unknown("compute_quota"));
    rented.ok::<ComputeGroupsStart>(start()).await;
    let mut other = start();
    other["image"] = json!("other");
    let differs = rented.ask::<ComputeGroupsStart>(other).await;
    assert_eq!(differs, nothing("compute_group_differs"));
    let short = json!({ "cloud": "lambda", "group": "h", "size": 1, "shape": SHAPE, "seconds": 1 });
    let short = rented.ask::<ComputeGroupsStart>(short).await;
    assert_eq!(short, nothing("compute_out_of_bounds"));
    let other = json!({ "cloud": "lambda", "group": "h", "size": 1, "shape": "x", "seconds": 600 });
    let other = rented.ask::<ComputeGroupsStart>(other).await;
    assert_eq!(other, nothing("compute_shape_not_offered"));
    fails(0, ComputeError::NotFound);
    let refused = rented.ask::<ComputeGroupsRunScript>(script()).await;
    assert_eq!(refused, unknown("compute_not_found"));
    fails(0, Refusal::Quota.into());
    let refused = rented.ask::<ComputeJobsStart>(job()).await;
    assert_eq!(refused, unknown("compute_quota"));
    fails(1, Refusal::KeyRefused.into());
    let refused = rented.ask::<ComputeGroupsStop>(group()).await;
    assert_eq!(refused, unknown("compute_key_refused"));
}
