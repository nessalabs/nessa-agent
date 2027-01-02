use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::time::Duration;

use async_trait::async_trait;
use nessa_compute::{
    application::{Action, Cause, Compute, ComputeAudit, ComputeEvent},
    domain::{ComputeCloud, ComputeError, GroupName, GroupRequest, MachineId, Refusal},
    infrastructure::memory::{Fault, MemoryAudit, MemoryProvider, REGION, SHAPE},
};
use zeroize::Zeroizing;

use super::application::{
    AccountAction, AccountAudit, AccountEvent, AccountKey, AccountMaker, ComputeAccount,
    ComputeDesk, DeskError, Initiator, OfferedKey, Prices, SignIn,
};
use super::infrastructure::{DownloadedPrices, DurableComputeAudit};
use nessa_vault::application::{SecretStore, SecretUnavailable};

const CLOUD: ComputeCloud = ComputeCloud::Lambda;
const BY: &str = "owner";

#[derive(Default)]
struct Entry {
    held: Mutex<Option<Vec<u8>>>,
    locked: AtomicBool,
    failing: AtomicBool,
    written_unsaid: AtomicBool,
}

impl Entry {
    fn change(&self, value: Option<Vec<u8>>) -> Result<(), SecretUnavailable> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(SecretUnavailable::Unavailable);
        }
        *self.held.lock().unwrap() = value;
        Ok(())
    }

    fn held(&self) -> Option<Vec<u8>> {
        self.held.lock().unwrap().clone()
    }
}

impl SecretStore for Entry {
    fn read(&self) -> Result<Option<Zeroizing<Vec<u8>>>, SecretUnavailable> {
        if self.locked.load(Ordering::SeqCst) {
            return Err(SecretUnavailable::Locked);
        }
        Ok(self.held().map(Zeroizing::new))
    }

    fn write(&self, bytes: &[u8]) -> Result<(), SecretUnavailable> {
        self.change(Some(bytes.to_vec()))?;
        if self.written_unsaid.load(Ordering::SeqCst) {
            return Err(SecretUnavailable::Unavailable);
        }
        Ok(())
    }

    fn delete(&self) -> Result<(), SecretUnavailable> {
        self.change(None)
    }
}

struct Maker;

#[async_trait]
impl AccountMaker for Maker {
    async fn make(&self, offered: OfferedKey) -> Result<Zeroizing<Vec<u8>>, ComputeError> {
        if offered.key.as_str() == "bad" {
            return Err(Refusal::KeyRefused.into());
        }
        Ok(Zeroizing::new(offered.key.as_bytes().to_vec()))
    }
}

#[derive(Default)]
struct Accounts {
    events: Mutex<Vec<AccountAction>>,
    left: Mutex<Option<usize>>,
}

#[async_trait]
impl AccountAudit for Accounts {
    async fn record(&self, event: AccountEvent) -> Result<(), String> {
        let swept = matches!(
            event.action,
            AccountAction::SweepFailed(_) | AccountAction::SweepWorksAgain
        );
        let asked_by = if swept { Initiator::Nessa } else { by() };
        assert_eq!((event.cloud, event.by), (CLOUD, asked_by));
        if let Some(left) = self.left.lock().unwrap().as_mut() {
            *left = left.checked_sub(1).ok_or("full")?;
        }
        self.events.lock().unwrap().push(event.action);
        Ok(())
    }
}

#[derive(Default)]
struct Machines {
    kept: Arc<MemoryAudit>,
    crashes: AtomicBool,
}

#[async_trait]
impl ComputeAudit for Machines {
    async fn record(&self, event: ComputeEvent) -> Result<(), String> {
        assert!(!self.crashes.load(Ordering::SeqCst), "the record crashed");
        self.kept.record(event).await
    }
}

struct World {
    desk: Arc<ComputeDesk>,
    provider: Arc<MemoryProvider>,
    entry: Arc<Entry>,
    accounts: Arc<Accounts>,
    machines: Arc<MemoryAudit>,
    records: Arc<Machines>,
    _homes: tempfile::TempDir,
}

fn world(ends_machines_itself: bool) -> World {
    let homes = tempfile::tempdir().unwrap();
    let provider = Arc::new(MemoryProvider::new(homes.path().to_owned()));
    let entry = Arc::new(Entry::default());
    let accounts = Arc::new(Accounts::default());
    let records = Arc::new(Machines::default());
    let machines = records.kept.clone();
    let account = ComputeAccount {
        cloud: CLOUD,
        ends_machines_itself,
        compute: Compute::new(provider.clone(), records.clone()),
        key: AccountKey::Saved {
            entry: entry.clone(),
            maker: Arc::new(Maker),
        },
    };
    World {
        desk: Arc::new(ComputeDesk::new(vec![account], accounts.clone())),
        provider,
        entry,
        accounts,
        machines,
        records,
        _homes: homes,
    }
}

impl World {
    async fn connect(&self, key: &str) -> Result<(), DeskError> {
        let offered = OfferedKey {
            id: None,
            key: Zeroizing::new(key.to_owned()),
        };
        self.desk.connect(CLOUD, offered, BY).await
    }

    fn told(&self) -> Vec<AccountAction> {
        std::mem::take(&mut self.accounts.events.lock().unwrap())
    }

    async fn start(&self) {
        self.desk.start(CLOUD, &ask(), &by()).await.unwrap();
    }

    fn time_is_up(&self) {
        self.provider
            .change(|held| held.iter_mut().for_each(|machine| machine.until = 1));
    }
}

fn by() -> Initiator {
    Initiator::Person(BY.to_owned())
}

fn name() -> GroupName {
    GroupName::parse("g").unwrap()
}

fn ask() -> GroupRequest {
    GroupRequest {
        name: name(),
        size: 2,
        shape: SHAPE.to_owned(),
        region: Some(REGION.to_owned()),
        image: None,
        time: Duration::from_secs(600),
    }
}

#[tokio::test]
async fn spec_compute_017_a_key_is_saved_only_when_the_provider_takes_it() {
    let world = world(false);
    assert_eq!(world.desk.groups(CLOUD).await, Err(DeskError::NotConnected));
    assert_eq!(
        world.connect("bad").await,
        Err(ComputeError::from(Refusal::KeyRefused).into())
    );
    assert_eq!(world.entry.held(), None);
    assert!(matches!(
        world.told()[..],
        [AccountAction::ConnectAsked, AccountAction::ConnectFailed(_)]
    ));
    world.connect("good").await.unwrap();
    assert_eq!(world.entry.held().unwrap(), b"good");
    assert_eq!(
        world.told(),
        [AccountAction::ConnectAsked, AccountAction::Connected]
    );
    assert_eq!(
        world.connect("other").await,
        Err(DeskError::AlreadyConnected)
    );
    assert_eq!(world.entry.held().unwrap(), b"good");
}

#[tokio::test]
async fn spec_compute_017_an_account_that_cannot_be_recorded_or_saved_is_not_kept() {
    let world = world(false);
    for left in [0, 1] {
        *world.accounts.left.lock().unwrap() = Some(left);
        assert!(matches!(
            world.connect("good").await,
            Err(DeskError::Compute(ComputeError::AuditFailed { .. }))
        ));
        assert_eq!(world.entry.held(), None, "{left}");
    }
    *world.accounts.left.lock().unwrap() = None;
    world.entry.failing.store(true, Ordering::SeqCst);
    assert_eq!(
        world.connect("good").await,
        Err(DeskError::StorageUnavailable)
    );
    world.entry.failing.store(false, Ordering::SeqCst);
    world.entry.written_unsaid.store(true, Ordering::SeqCst);
    assert_eq!(
        world.connect("good").await,
        Err(DeskError::StorageUnavailable)
    );
    assert_eq!(world.entry.held(), None);
    world.entry.locked.store(true, Ordering::SeqCst);
    world.told();
    assert_eq!(world.connect("good").await, Err(DeskError::VaultLocked));
    assert_eq!(world.desk.accounts().await, Err(DeskError::VaultLocked));
    assert_eq!(world.told(), []);
}

#[tokio::test]
async fn spec_compute_018_an_account_with_machines_is_not_disconnected() {
    let world = world(false);
    world.connect("good").await.unwrap();
    world.start().await;
    world.told();
    assert_eq!(
        world.desk.disconnect(CLOUD, false, BY).await,
        Err(DeskError::InUse)
    );
    let calls = world.provider.calls().len();
    world.provider.fail(
        calls,
        Fault::Before(ComputeError::Unavailable("off".into())),
    );
    assert!(world.desk.disconnect(CLOUD, false, BY).await.is_err());
    assert!(world.entry.held().is_some());
    assert_eq!(world.told(), []);
    assert_eq!(world.desk.stop(CLOUD, &name(), &by()).await, Ok(2));
    world.desk.disconnect(CLOUD, false, BY).await.unwrap();
    assert_eq!(world.entry.held(), None);
    assert_eq!(
        world.told(),
        [
            AccountAction::DisconnectAsked {
                machines_known: true
            },
            AccountAction::Disconnected
        ]
    );
    assert_eq!(world.desk.disconnect(CLOUD, false, BY).await, Ok(()));
    assert_eq!(world.told(), []);
}

#[tokio::test]
async fn spec_compute_018_a_key_the_provider_refuses_can_be_replaced() {
    let world = world(false);
    world.connect("good").await.unwrap();
    world.start().await;
    world.told();
    for refusal in [Refusal::KeyRefused, Refusal::Account("inactive".into())] {
        let calls = world.provider.calls().len();
        world
            .provider
            .fail(calls, Fault::Before(refusal.clone().into()));
        assert_eq!(
            world.desk.disconnect(CLOUD, false, BY).await,
            Err(ComputeError::from(refusal).into())
        );
    }
    assert_eq!(
        world.desk.disconnect(CLOUD, true, BY).await,
        Err(DeskError::InUse)
    );
    assert_eq!(world.told(), []);
    let calls = world.provider.calls().len();
    world
        .provider
        .fail(calls, Fault::Before(Refusal::KeyRefused.into()));
    world.desk.disconnect(CLOUD, true, BY).await.unwrap();
    assert_eq!(
        world.told()[0],
        AccountAction::DisconnectAsked {
            machines_known: false
        }
    );
    world.connect("new").await.unwrap();
    let found = world.desk.group(CLOUD, &name()).await.unwrap();
    assert_eq!(found.machines.len(), 2);
}

struct Held {
    inner: Arc<MemoryAudit>,
    asked: tokio::sync::Notify,
    goes_on: tokio::sync::Notify,
}

#[async_trait]
impl ComputeAudit for Held {
    async fn record(&self, event: ComputeEvent) -> Result<(), String> {
        if matches!(event.action, Action::StartAsked { .. }) {
            self.asked.notify_one();
            self.goes_on.notified().await;
        }
        self.inner.record(event).await
    }
}

#[tokio::test]
async fn spec_compute_018_an_account_is_not_taken_from_a_start() {
    let provider = Arc::new(MemoryProvider::new(std::env::temp_dir()));
    let held = Arc::new(Held {
        inner: Arc::default(),
        asked: tokio::sync::Notify::new(),
        goes_on: tokio::sync::Notify::new(),
    });
    let entry = Arc::new(Entry::default());
    entry.write(b"good").unwrap();
    let desk = Arc::new(ComputeDesk::new(
        vec![ComputeAccount {
            cloud: CLOUD,
            ends_machines_itself: false,
            compute: Compute::new(provider, held.clone()),
            key: AccountKey::Saved {
                entry: entry.clone(),
                maker: Arc::new(Maker),
            },
        }],
        Arc::new(Accounts::default()),
    ));
    let starting = tokio::spawn({
        let desk = desk.clone();
        async move { desk.start(CLOUD, &ask(), &by()).await }
    });
    held.asked.notified().await;
    assert_eq!(
        desk.disconnect(CLOUD, false, BY).await,
        Err(DeskError::InUse)
    );
    held.goes_on.notify_one();
    assert_eq!(starting.await.unwrap().unwrap().machines.len(), 2);
    assert!(entry.held().is_some());
}

#[tokio::test]
async fn spec_compute_019_the_sweep_ends_machines_whose_time_is_up() {
    let world = world(false);
    world.desk.sweep().await;
    assert!(world.provider.calls().is_empty());
    world.connect("good").await.unwrap();
    world.start().await;
    world.desk.sweep().await;
    assert_eq!(world.provider.machines().len(), 2);
    world.time_is_up();
    world.told();
    world.entry.locked.store(true, Ordering::SeqCst);
    world.desk.sweep().await;
    assert_eq!(world.provider.machines().len(), 2);
    assert_eq!(world.told(), []);
    world.entry.locked.store(false, Ordering::SeqCst);
    world.desk.sweep().await;
    assert!(world.provider.machines().is_empty());
    let last = world.machines.events().pop().unwrap();
    assert_eq!(
        (last.cause, last.by, last.action),
        (Cause::TimeUp, Initiator::Nessa, Action::Stopped)
    );
}

fn problem(desk: &ComputeDesk) -> bool {
    desk.last_sweep_problem(CLOUD).is_some()
}

async fn until(reached: impl Fn() -> bool) {
    for _ in 0..2000 {
        if reached() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("not reached");
}

#[tokio::test(start_paused = true)]
async fn spec_compute_019_the_sweep_goes_on_after_a_failure() {
    let world = world(false);
    world.connect("good").await.unwrap();
    world.start().await;
    world.time_is_up();
    let calls = world.provider.calls().len();
    for call in [calls, calls + 1] {
        let off = Fault::Before(ComputeError::Unavailable("off".into()));
        world.provider.fail(call, off);
    }
    let desk = world.desk.clone();
    let sweeping = tokio::spawn(async move { desk.run_sweep().await });
    until(|| problem(&world.desk)).await;
    assert_eq!(world.provider.machines().len(), 2);
    until(|| world.provider.machines().is_empty()).await;
    until(|| !problem(&world.desk)).await;
    let told = world.told();
    assert!(matches!(
        &told[told.len() - 2..],
        [AccountAction::SweepFailed(why), AccountAction::SweepWorksAgain] if why.contains("off")
    ));
    sweeping.abort();
}

#[tokio::test(start_paused = true)]
async fn spec_keptjob_005_a_sweep_that_crashed_on_one_cloud_goes_on() {
    let world = world(false);
    world.connect("good").await.unwrap();
    world.start().await;
    world.time_is_up();
    world.records.crashes.store(true, Ordering::SeqCst);
    world.desk.sweep().await;
    assert!(problem(&world.desk));
    world.records.crashes.store(false, Ordering::SeqCst);
    world.desk.sweep().await;
    assert!(world.provider.machines().is_empty());
    assert!(!problem(&world.desk));
}

#[tokio::test(start_paused = true)]
async fn spec_compute_019_a_connected_account_is_swept_at_once() {
    let world = world(false);
    world.connect("good").await.unwrap();
    world.start().await;
    world.time_is_up();
    let calls = world.provider.calls().len();
    let refused = Fault::Before(Refusal::KeyRefused.into());
    world.provider.fail(calls, refused);
    world.desk.disconnect(CLOUD, true, BY).await.unwrap();
    let desk = world.desk.clone();
    let sweeping = tokio::spawn(async move { desk.run_sweep().await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    let began = tokio::time::Instant::now();
    world.connect("new").await.unwrap();
    until(|| world.provider.machines().is_empty()).await;
    assert!(began.elapsed() < Duration::from_secs(5));
    sweeping.abort();
}

#[tokio::test]
async fn spec_compute_019_a_provider_that_ends_machines_itself_is_not_swept() {
    let world = world(true);
    world.connect("good").await.unwrap();
    world.desk.sweep().await;
    assert!(world.provider.calls().is_empty());
}

struct Signed(AtomicBool);

#[async_trait]
impl SignIn for Signed {
    async fn held(&self) -> Result<bool, SecretUnavailable> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}

#[tokio::test]
async fn spec_compute_024_a_sign_in_nessa_has_already_rents_without_a_key() {
    let homes = tempfile::tempdir().unwrap();
    let signed = Arc::new(Signed(AtomicBool::new(false)));
    let account = ComputeAccount {
        cloud: CLOUD,
        ends_machines_itself: true,
        compute: Compute::new(
            Arc::new(MemoryProvider::new(homes.path().to_owned())),
            Arc::new(MemoryAudit::default()),
        ),
        key: AccountKey::SignedIn(signed.clone()),
    };
    let accounts = Arc::new(Accounts::default());
    let desk = ComputeDesk::new(vec![account], accounts.clone());
    assert_eq!(
        desk.start(CLOUD, &ask(), &by()).await,
        Err(DeskError::NotConnected)
    );
    signed.0.store(true, Ordering::SeqCst);
    assert!(desk.accounts().await.unwrap()[0].connected);
    desk.start(CLOUD, &ask(), &by()).await.unwrap();
    let offered = OfferedKey {
        id: None,
        key: Zeroizing::new("k".to_owned()),
    };
    for refused in [
        desk.connect(CLOUD, offered, BY).await,
        desk.disconnect(CLOUD, true, BY).await,
    ] {
        assert!(matches!(
            refused,
            Err(DeskError::Compute(ComputeError::Refused(
                Refusal::Rejected(_)
            )))
        ));
    }
    assert!(accounts.events.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_compute_025_prices_are_downloaded_kept_and_never_built_in() {
    let answers: Arc<Mutex<(usize, axum::http::StatusCode, String)>> = Arc::new(Mutex::new((
        0,
        axum::http::StatusCode::NOT_FOUND,
        String::new(),
    )));
    let held = answers.clone();
    let routes = axum::Router::new().route(
        "/prices.json",
        axum::routing::get(move || {
            let mut held = held.lock().unwrap();
            held.0 += 1;
            let answer = (held.1, held.2.clone());
            async move { answer }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/prices.json", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, routes).await.unwrap() });
    let folder = tempfile::tempdir().unwrap();
    let prices = || DownloadedPrices::new(url.clone(), folder.path().join("compute/prices.json"));
    let answer = |status, body: &str| {
        let mut held = answers.lock().unwrap();
        (held.1, held.2) = (status, body.to_owned());
    };
    let ok = axum::http::StatusCode::OK;
    assert_eq!(prices().read().await, None);
    answer(ok, "<html>");
    assert_eq!(prices().read().await, None);
    answer(
        ok,
        r#"{"checkedOn":"2026-12-23","prices":[{"cloud":"boat","shape":"small","gpus":0,"microsPerHour":18000}]}"#,
    );
    let running = prices();
    let list = running.read().await.unwrap();
    assert_eq!(list.prices()[0].micros_per_hour, 18_000);
    let asked = answers.lock().unwrap().0;
    assert_eq!(running.read().await, Some(list.clone()));
    assert_eq!(answers.lock().unwrap().0, asked);
    answer(axum::http::StatusCode::BAD_GATEWAY, "");
    assert_eq!(prices().read().await, Some(list));
}

struct Fixed;

impl nessa_auth_ports::application::ports::Clock for Fixed {
    fn unix_milliseconds(&self) -> u64 {
        7
    }
}

#[tokio::test]
async fn spec_compute_006_each_record_is_a_file_with_target_cause_and_initiator() {
    let folder = tempfile::tempdir().unwrap();
    let audit = DurableComputeAudit::new(folder.path().join("compute"), Arc::new(Fixed));
    let event = |action, cause, by| ComputeEvent {
        cloud: CLOUD,
        group: name(),
        action,
        cause,
        by,
        machines: vec![MachineId::parse("i1").unwrap()],
    };
    let asked = Action::StartAsked {
        size: 2,
        shape: SHAPE.to_owned(),
        until: 9,
    };
    ComputeAudit::record(&audit, event(asked, Cause::Asked, by()))
        .await
        .unwrap();
    ComputeAudit::record(
        &audit,
        event(Action::Stopped, Cause::TimeUp, Initiator::Nessa),
    )
    .await
    .unwrap();
    let account = AccountEvent {
        cloud: CLOUD,
        action: AccountAction::Connected,
        by: by(),
    };
    AccountAudit::record(&audit, account).await.unwrap();
    let read = |action: &str| -> serde_json::Value {
        std::fs::read_dir(folder.path().join("compute"))
            .unwrap()
            .map(|file| std::fs::read(file.unwrap().path()).unwrap())
            .map(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).unwrap())
            .find(|record| record["action"] == action)
            .unwrap()
    };
    let started = read("start_asked");
    assert_eq!(started["kind"], "compute_group");
    assert_eq!(started["cloud"], "lambda");
    assert_eq!(started["group"], "g");
    assert_eq!(started["machines"][0], "i1");
    assert_eq!(started["details"]["endsAt"], 9);
    assert_eq!(started["cause"], "caller_requested");
    assert_eq!(started["initiator"]["principalId"], BY);
    assert_eq!(started["observedAtMs"], 7);
    let ended = read("stopped");
    assert_eq!(ended["cause"], "time_up");
    assert_eq!(ended["initiator"]["component"], "compute_sweep");
    let connected = read("connected");
    assert_eq!(connected["kind"], "compute_account");
    assert_eq!(connected["initiator"]["principalId"], BY);
}

#[tokio::test]
async fn spec_devrun_010_what_happens_to_rented_machines_is_told_once_it_is_kept() {
    let folder = tempfile::tempdir().unwrap();
    let audit = DurableComputeAudit::new(folder.path().join("compute"), Arc::new(Fixed));
    let event = |action| ComputeEvent {
        cloud: CLOUD,
        group: name(),
        action,
        cause: Cause::Asked,
        by: by(),
        machines: vec![MachineId::parse("i1").unwrap()],
    };
    let asked = Action::StartAsked {
        size: 2,
        shape: SHAPE.to_owned(),
        until: 9,
    };
    let refused = Action::StartFailed(ComputeError::Refused(Refusal::Quota));
    let account = AccountEvent {
        cloud: CLOUD,
        action: AccountAction::Connected,
        by: by(),
    };
    let told = nessa_telemetry::testing::told_lines_in(async {
        ComputeAudit::record(&audit, event(asked)).await.unwrap();
        ComputeAudit::record(&audit, event(refused)).await.unwrap();
        ComputeAudit::record(&audit, event(Action::CommandEnded(1)))
            .await
            .unwrap();
        AccountAudit::record(&audit, account).await.unwrap();
    })
    .await;
    let of = "cloud=lambda cause=caller_requested machines=1";
    assert_eq!(
        told,
        [
            format!("machines.start_requested size=2 {of}"),
            format!("machines.start_failed failure=quota {of}"),
            format!("machines.command_ended_with_an_error {of}"),
            "machines.account_connected cloud=lambda".to_owned(),
        ]
    );

    let in_the_way = folder.path().join("a-file");
    std::fs::write(&in_the_way, b"a file").unwrap();
    let audit = DurableComputeAudit::new(in_the_way, Arc::new(Fixed));
    let told = nessa_telemetry::testing::told_lines_in(async {
        let stopped = ComputeAudit::record(&audit, event(Action::Stopped)).await;
        stopped.unwrap_err();
    })
    .await;
    assert!(told.is_empty());
}
