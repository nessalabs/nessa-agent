mod support;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_account_key::application::{
    AccountKeeper, AccountKeys, Action, Change, ChangeProblem, DeviceView, Holding, KeptStore,
    Order, Outcome, SignIn, SignIns, SignedIn, Status, StatusView, StoreProblem,
};
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_account_key::infrastructure::stand_in::{sign_in_of, Fault, Pause, SLOWED_SECONDS};
use nessa_cloud_client::DeviceToken;
use support::{by_person, caller, halves, lets_in, numbers, order, Cloud, Device, Vault};

#[derive(Default)]
struct VaultSignIn {
    device: String,
    kept: Arc<Vault>,
    account: Mutex<Option<String>>,
    pause: Mutex<Option<Arc<Pause>>>,
    fails: Mutex<bool>,
    reads: AtomicU64,
}

fn sign_in(account: &str, device: &str) -> SignIn {
    sign_in_of(account, device)
}

#[async_trait]
impl SignIns for VaultSignIn {
    fn generation(&self) -> Option<u64> {
        self.kept.generation()
    }

    async fn read(&self) -> Result<Option<(u64, SignIn)>, StoreProblem> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if *self.fails.lock().unwrap() {
            return Err(StoreProblem::Unavailable);
        }
        let generation = self.generation().ok_or(StoreProblem::Locked)?;
        let read = self.account.lock().unwrap().clone();
        let pause = self.pause.lock().unwrap().take();
        if let Some(pause) = pause {
            pause.reached.notify_one();
            pause.go_on.notified().await;
        }
        Ok(read.map(|account| (generation, sign_in(&account, &self.device))))
    }

    async fn keeps(&self, _: u64, _: &DeviceToken) -> Result<(), StoreProblem> {
        Ok(())
    }

    fn refused(&self, _: u64, _: &DeviceToken) {}
}

struct Gateway {
    vault: Arc<VaultSignIn>,
    signed_in: Arc<SignedIn>,
    keeper: Arc<AccountKeeper>,
}

impl Gateway {
    fn over(device: &Device) -> Self {
        let vault = Arc::new(VaultSignIn {
            device: device.name.clone(),
            kept: device.vault.clone(),
            ..VaultSignIn::default()
        });
        *vault.account.lock().unwrap() = Some(device.account.clone());
        let signed_in = Arc::new(SignedIn::new(vault.clone()));
        let mut world = device.world(device.directory.clone());
        world.signed_in = signed_in.clone();
        let keys = Arc::new(AccountKeys::new(world));
        let keeper = Arc::new(AccountKeeper::new(keys, signed_in.clone()));
        Self {
            vault,
            signed_in,
            keeper,
        }
    }

    fn signs_in(&self, account: Option<&str>) {
        *self.vault.account.lock().unwrap() = account.map(str::to_owned);
        self.signed_in.changes();
    }

    fn locks(&self) {
        self.vault.kept.lock(true);
    }

    fn unlocks(&self) {
        self.vault.kept.lock(false);
    }

    fn present(&self) -> Option<String> {
        self.signed_in
            .present()
            .map(|pass| pass.session().account.clone())
    }

    fn runs(&self) {
        tokio::spawn(AccountKeeper::run(Arc::downgrade(&self.keeper)));
    }

    async fn admits(&self) -> Result<Order, AccountKeyProblem> {
        self.keeper.admits(by_person()).await
    }

    async fn status(&self) -> Result<StatusView, AccountKeyProblem> {
        self.keeper.status(&self.admits().await?).await
    }

    async fn devices(&self) -> Result<Vec<DeviceView>, AccountKeyProblem> {
        self.keeper.devices(&self.admits().await?).await
    }

    async fn asks(&self, request: &str, change: Change) -> Result<Status, ChangeProblem> {
        let Ok(Some(pass)) = self.signed_in.pass().await else {
            return Err(AccountKeyProblem::NotConnected.into());
        };
        self.asks_within(pass.holds().unwrap(), request, change)
            .await
    }

    async fn asks_within(
        &self,
        holding: Arc<Holding>,
        request: &str,
        change: Change,
    ) -> Result<Status, ChangeProblem> {
        let view = self.keeper.change(caller(), holding, request, change).await;
        view.map(|view| view.status)
    }

    async fn account(&self) -> Result<Option<String>, StoreProblem> {
        let pass = self.signed_in.pass().await?;
        Ok(pass.map(|pass| pass.session().account.clone()))
    }
}

async fn seconds(seconds: u64) {
    tokio::time::sleep(Duration::from_secs(seconds)).await;
}

fn asked(device: &Device) -> usize {
    device.directory.calls()
}

#[tokio::test]
async fn spec_keyrun_001_a_sign_in_that_changed_while_the_vault_was_read_is_not_used() {
    let device = Cloud::new().device(1, 1, Some(1));
    let gateway = Gateway::over(&device);
    let pause = Arc::new(Pause::default());
    *gateway.vault.pause.lock().unwrap() = Some(pause.clone());
    let (found, ()) = tokio::join!(gateway.account(), async {
        pause.reached.notified().await;
        gateway.signs_in(Some("user_2"));
        assert_eq!(gateway.present(), None);
        pause.go_on.notify_one();
    });
    assert_eq!(found, Ok(Some("user_2".to_owned())));
    assert_eq!(gateway.present().as_deref(), Some("user_2"));
    let held = gateway.signed_in.present().unwrap().holds().unwrap();
    assert_eq!(held.pass().token().account(), "user_2");
    gateway.signs_in(None);
    assert_eq!(gateway.present(), None);
    assert_eq!(gateway.account().await, Ok(None));
}

#[tokio::test]
async fn spec_keyrun_001_an_opened_vault_is_read_again() {
    let device = Cloud::new().device(1, 1, Some(1));
    let gateway = Gateway::over(&device);
    gateway.account().await.unwrap();
    gateway.account().await.unwrap();
    assert_eq!(gateway.vault.reads.load(Ordering::SeqCst), 1);
    gateway.locks();
    assert_eq!(gateway.present(), None);
    assert_eq!(gateway.account().await, Err(StoreProblem::Locked));
    *gateway.vault.account.lock().unwrap() = Some("user_2".into());
    gateway.unlocks();
    assert_eq!(gateway.present(), None);
    gateway.account().await.unwrap();
    assert_eq!(gateway.present().as_deref(), Some("user_2"));
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_002_work_left_by_a_change_is_done_without_being_asked() {
    let cloud = Cloud::new();
    let laptop = cloud.device(1, 1, Some(1));
    let gateway = Gateway::over(&laptop);
    gateway.runs();
    seconds(1).await;
    assert_eq!(
        gateway
            .asks("one", Change::Create { nessa_helps: false })
            .await,
        Ok(Status::Ready)
    );
    seconds(1).await;
    assert!(!laptop.vault.code().unwrap().needs_locking);
    let rested = asked(&laptop);
    seconds(290).await;
    assert_eq!(asked(&laptop), rested);
    laptop.vault.new_code(7);
    seconds(400).await;
    assert!(laptop.vault.code().unwrap().needs_locking);
    let replace = |code: Option<&str>| Change::ReplaceCode {
        code: code.map(|code| code.to_owned().into()),
    };
    let wrong = gateway.asks("wrong", replace(Some("code 7"))).await;
    assert_eq!(wrong, Err(AccountKeyProblem::RecoveryCodeWrong.into()));
    gateway.asks("new", replace(Some("code 1"))).await.unwrap();
    seconds(20).await;
    let code = laptop.vault.code().unwrap();
    assert_eq!((code.halves, code.needs_locking), (halves(7), false));
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_002_a_failed_run_waits_and_a_change_cuts_it_short() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    laptop.directory.fail_next(vec![Fault::Offline; 100]);
    let before = asked(&laptop);
    gateway.runs();
    let mut tries = Vec::new();
    for _ in 0..80 {
        seconds(1).await;
        tries.push(asked(&laptop) - before);
    }
    let starts: Vec<_> = (1..80).filter(|at| tries[*at] != tries[at - 1]).collect();
    assert_eq!(starts, [5, 15, 35, 75]);
    gateway.keeper.looks_soon();
    seconds(1).await;
    assert_eq!(asked(&laptop) - before, tries[79] + tries[0]);
    *gateway.vault.fails.lock().unwrap() = true;
    gateway.signs_in(Some(&laptop.account));
    seconds(1).await;
    *gateway.vault.fails.lock().unwrap() = false;
    let unread = asked(&laptop);
    seconds(60).await;
    assert_eq!(asked(&laptop), unread + tries[59]);
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_002_a_pause_the_service_asked_for_is_kept() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    laptop.directory.fail_next([Fault::SlowDown]);
    gateway.runs();
    seconds(1).await;
    let refused = asked(&laptop);
    gateway.keeper.looks_soon();
    seconds(3).await;
    assert_eq!(asked(&laptop), refused);
    seconds(2).await;
    assert!(asked(&laptop) > refused);
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_003_a_run_ends_where_the_service_asked_for_a_pause() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    for _ in 0..8 {
        laptop.new_key().await;
    }
    laptop.vault.new_code(7);
    let new_code = laptop
        .keys()
        .replace_code(order(laptop.keys()), Some("code 1"));
    new_code.await.unwrap();
    let gateway = Gateway::over(&laptop);
    let directory = laptop.directory.clone();
    let before = asked(&laptop);
    laptop
        .directory
        .at_next_read(move || directory.fail_next([Fault::SlowDown]));
    gateway.runs();
    seconds(4).await;
    let calls = asked(&laptop) - before;
    assert!((4..12).contains(&calls), "{calls}");
    seconds(10).await;
    assert_eq!(gateway.status().await.unwrap().status, Status::Ready);
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_003_a_named_pause_outlives_whatever_happens_here() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    gateway.runs();
    seconds(20).await;
    laptop.directory.fail_next([Fault::SlowDown]);
    let slowed = gateway
        .asks("one", Change::Create { nessa_helps: false })
        .await;
    let slow_down = KeyServiceProblem::SlowDown {
        seconds: SLOWED_SECONDS,
    };
    assert_eq!(slowed, Err(AccountKeyProblem::Service(slow_down).into()));
    let refused = asked(&laptop);
    tokio::time::sleep(Duration::from_millis(500)).await;
    gateway.locks();
    gateway.unlocks();
    gateway.signs_in(Some(&laptop.account));
    tokio::time::sleep(Duration::from_millis(500)).await;
    *gateway.vault.fails.lock().unwrap() = true;
    gateway.signs_in(Some(&laptop.account));
    tokio::time::sleep(Duration::from_millis(500)).await;
    *gateway.vault.fails.lock().unwrap() = false;
    gateway.signs_in(Some(&laptop.account));
    seconds(2).await;
    assert_eq!(asked(&laptop), refused);
    seconds(7).await;
    assert!(asked(&laptop) > refused);
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_002_the_next_person_does_not_wait_for_the_one_before() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    laptop.directory.fail_next(vec![Fault::Offline; 7]);
    gateway.runs();
    seconds(40).await;
    let before = asked(&laptop);
    gateway.signs_in(Some(&support::account(2)));
    seconds(1).await;
    assert!(asked(&laptop) > before);
    gateway.locks();
    seconds(30).await;
    let locked = asked(&laptop);
    seconds(600).await;
    assert_eq!(asked(&laptop), locked);
    gateway.unlocks();
    seconds(6).await;
    assert!(asked(&laptop) > locked);
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_002_a_device_that_asked_gets_in_without_being_asked_again() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let new = cloud.device(1, 2, None);
    let gateway = Gateway::over(&new);
    gateway.runs();
    let asks = gateway.asks("ask", Change::Ask).await;
    assert_eq!(asks, Ok(Status::Waiting));
    laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    let mine = gateway.status().await.unwrap().joining.unwrap();
    let number = mine.number.unwrap();
    let there = laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(there.number.as_ref(), Some(&number));
    let confirm = Change::ConfirmNumber {
        approval: mine.approval,
        number: number.clone(),
    };
    gateway.asks("confirm", confirm).await.unwrap();
    laptop
        .keys()
        .let_in(order(laptop.keys()), &there.approval, &number)
        .await
        .unwrap();
    seconds(5).await;
    assert_eq!(new.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_keyrun_001_a_change_is_not_answered_with_the_next_persons_state() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    let sets = || Change::SetServerAccess {
        on: true,
        confirmed: true,
    };
    gateway.asks("on", sets()).await.unwrap();
    let pause = laptop.directory.pause_at_account_key();
    let (_, repeated, listed, ()) = tokio::join!(
        gateway.status(),
        gateway.asks("on", sets()),
        gateway.devices(),
        async {
            pause.reached.notified().await;
            gateway.signs_in(Some("user_2"));
            gateway.account().await.unwrap();
            pause.go_on.notify_one();
        }
    );
    assert_eq!(
        repeated,
        Err(AccountKeyProblem::Service(KeyServiceProblem::Unavailable).into())
    );
    assert_eq!(listed, Err(AccountKeyProblem::NotConnected));
}

#[tokio::test]
async fn spec_keyrun_001_a_change_never_lands_on_the_next_person() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    gateway.status().await.unwrap();
    let lets_servers_in = || Change::SetServerAccess {
        on: true,
        confirmed: true,
    };
    let saves = laptop.directory.saves_sent();
    let pause = laptop.directory.pause_at_account_key();
    let (first, second, third, ()) = tokio::join!(
        gateway.status(),
        gateway.asks("one", lets_servers_in()),
        gateway.asks("two", lets_servers_in()),
        async {
            pause.reached.notified().await;
            gateway.signs_in(Some("user_2"));
            gateway.account().await.unwrap();
            pause.go_on.notify_one();
        }
    );
    let nobody = AccountKeyProblem::NotConnected;
    assert_eq!(first, Err(nobody.clone()));
    assert_eq!(second, Err(nobody.clone().into()));
    assert_eq!(third, Err(nobody.into()));
    assert_eq!(laptop.directory.saves_sent(), saves);
}

#[tokio::test]
async fn spec_keyrun_006_a_request_whose_end_was_not_heard_can_be_sent_again() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let gateway = Gateway::over(&laptop);
    let remove = || Change::RemoveDevice {
        device: phone.name.clone(),
        code: Some("code 1".to_owned().into()),
    };
    let sets = |on| Change::SetServerAccess {
        on,
        confirmed: true,
    };
    let version = || {
        laptop
            .vault
            .kept(&laptop.account)
            .held
            .unwrap()
            .accepted
            .seen
            .version
    };
    laptop.audit.loses_next_end.store(true, Ordering::SeqCst);
    let unheard = Err(AccountKeyProblem::AuditUnavailable.into());
    assert_eq!(gateway.asks("remove", remove()).await, unheard);
    let removed = version();
    assert!(gateway.asks("remove", remove()).await.is_ok());
    assert_eq!(version(), removed);
    let gone = Err(AccountKeyProblem::DeviceNotFound.into());
    assert_eq!(gateway.asks("remove again", remove()).await, gone);
    assert_eq!(gateway.asks("remove again", remove()).await, gone);
    gateway.asks("on", sets(true)).await.unwrap();
    laptop.audit.loses_next_end.store(true, Ordering::SeqCst);
    assert_eq!(gateway.asks("off", sets(false)).await, unheard);
    assert_eq!(
        gateway.asks("off", sets(true)).await,
        Err(ChangeProblem::RequestReused)
    );
    gateway.asks("off", sets(false)).await.unwrap();
    let off = version();
    gateway.asks("off", sets(false)).await.unwrap();
    assert_eq!(version(), off);
    let restarted = Gateway::over(&laptop);
    restarted.asks("off", sets(false)).await.unwrap();
    let access = restarted.status().await.unwrap().server_access;
    assert_eq!(access, Some(false));
}

fn operations_without_an_end(device: &Device) -> Vec<String> {
    let records = device.audit.records.lock().unwrap();
    let ended = |id: &str| {
        let mut others = records.iter().filter(|one| one.operation_id == id);
        others.any(|one| one.outcome != Outcome::Requested)
    };
    let mut open: Vec<_> = records.iter().map(|one| one.operation_id.clone()).collect();
    open.retain(|id| !ended(id));
    open
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_008_an_end_the_history_could_not_take_is_written_later() {
    let laptop = Cloud::new().first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    let on = || Change::SetServerAccess {
        on: true,
        confirmed: true,
    };
    let unwritten = Err(AccountKeyProblem::AuditUnavailable.into());
    laptop.audit.loses_next_end.store(true, Ordering::SeqCst);
    assert_eq!(gateway.asks("on", on()).await, unwritten);
    let saves = laptop.directory.saves_sent();
    assert_eq!(operations_without_an_end(&laptop).len(), 1);
    laptop.audit.full.store(true, Ordering::SeqCst);
    assert_eq!(gateway.asks("on", on()).await, unwritten);
    laptop.audit.full.store(false, Ordering::SeqCst);
    assert!(gateway.asks("on", on()).await.is_ok());
    assert_eq!(laptop.directory.saves_sent(), saves);
    assert!(operations_without_an_end(&laptop).is_empty());
    let written = laptop.audit.outcomes().len();
    assert!(gateway.asks("on", on()).await.is_ok());
    assert_eq!(laptop.audit.outcomes().len(), written);
    laptop.audit.loses_next_end.store(true, Ordering::SeqCst);
    assert_eq!(gateway.asks("on again", on()).await, unwritten);
    assert_eq!(operations_without_an_end(&laptop).len(), 1);
    gateway.runs();
    seconds(20).await;
    assert!(operations_without_an_end(&laptop).is_empty());
}

#[tokio::test]
async fn spec_keyrun_006_an_approval_that_was_carried_out_is_not_called_missing() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    let new = cloud.device(1, 2, None);
    let theirs = Gateway::over(&new);
    let unheard = Err(AccountKeyProblem::AuditUnavailable.into());
    let (approval, here, there) = numbers(&laptop, &new).await;
    let confirms = || Change::ConfirmNumber {
        approval: approval.clone(),
        number: there.clone(),
    };
    let lets_in = || Change::LetIn {
        approval: approval.clone(),
        number: here.clone(),
    };
    new.audit.loses_next_end.store(true, Ordering::SeqCst);
    assert_eq!(theirs.asks("confirm", confirms()).await, unheard);
    laptop.audit.loses_next_end.store(true, Ordering::SeqCst);
    assert_eq!(gateway.asks("yes", lets_in()).await, unheard);
    theirs.status().await.unwrap();
    assert_eq!(new.secret(), laptop.secret());
    assert!(gateway.asks("yes", lets_in()).await.is_ok());
    assert!(theirs.asks("confirm", confirms()).await.is_ok());
    let gone = Err(AccountKeyProblem::ApprovalNotFound.into());
    assert_eq!(gateway.asks("another yes", lets_in()).await, gone);
    let third = cloud.device(1, 3, None);
    let (approval, ..) = numbers(&laptop, &third).await;
    let turns_away = || Change::TurnAway {
        approval: approval.clone(),
    };
    laptop.audit.loses_next_end.store(true, Ordering::SeqCst);
    assert_eq!(gateway.asks("no", turns_away()).await, unheard);
    assert!(gateway.asks("no", turns_away()).await.is_ok());
}

#[tokio::test]
async fn spec_keyrun_006_a_refused_request_does_not_succeed_through_another_device() {
    let cloud = Cloud::new();
    let laptop = cloud.device(1, 1, None);
    let gateway = Gateway::over(&laptop);
    let no_code = Err(AccountKeyProblem::RecoveryCodeMissing.into());
    assert_eq!(
        gateway
            .asks("make", Change::Create { nessa_helps: false })
            .await,
        no_code
    );
    laptop.vault.new_code(1);
    let offline = [Fault::NotYet, Fault::NotYet, Fault::Offline, Fault::Offline];
    laptop.directory.fail_next(offline);
    let unavailable = Err(AccountKeyProblem::Service(KeyServiceProblem::Unavailable).into());
    assert_eq!(
        gateway
            .asks("again", Change::Create { nessa_helps: false })
            .await,
        unavailable
    );
    cloud.first_device(1, 2, 1).await;
    let exists = Err(AccountKeyProblem::AlreadyExists.into());
    assert_eq!(
        gateway
            .asks("make", Change::Create { nessa_helps: false })
            .await,
        exists
    );
    assert_eq!(
        gateway
            .asks("again", Change::Create { nessa_helps: false })
            .await,
        exists
    );
}

#[tokio::test]
async fn spec_keyrun_006_a_key_with_the_other_answer_about_nessa_is_not_the_one_asked_for() {
    let cloud = Cloud::new();
    cloud.service.helps(Some(support::code(200)));
    let laptop = cloud.device(1, 1, Some(1));
    let gateway = Gateway::over(&laptop);
    let make = |nessa_helps| Change::Create { nessa_helps };
    let offline = [Fault::NotYet, Fault::NotYet, Fault::Offline, Fault::Offline];
    laptop.directory.fail_next(offline);
    assert!(gateway.asks("only me", make(false)).await.is_err());
    laptop.directory.no_more_faults();
    assert_eq!(
        gateway.asks("with nessa", make(true)).await,
        Ok(Status::Ready)
    );
    let exists = Err(AccountKeyProblem::AlreadyExists.into());
    assert_eq!(gateway.asks("only me", make(false)).await, exists);
}

#[tokio::test]
async fn spec_keyrun_006_the_same_request_makes_one_change() {
    let cloud = Cloud::new();
    let laptop = cloud.device(1, 1, Some(1));
    let gateway = Gateway::over(&laptop);
    assert_eq!(
        gateway
            .asks("one", Change::Create { nessa_helps: false })
            .await,
        Ok(Status::Ready)
    );
    let saves = laptop.directory.saves_sent();
    assert_eq!(
        gateway
            .asks("one", Change::Create { nessa_helps: false })
            .await,
        Ok(Status::Ready)
    );
    assert_eq!(laptop.directory.saves_sent(), saves);
    assert_eq!(
        gateway.asks("one", Change::Ask).await,
        Err(ChangeProblem::RequestReused)
    );
    assert_eq!(
        gateway
            .asks("two", Change::Create { nessa_helps: false })
            .await,
        Err(AccountKeyProblem::AlreadyExists.into())
    );
    let phone = cloud.next_device(&laptop, 3).await;
    let remove = || Change::RemoveDevice {
        device: phone.name.clone(),
        code: Some("code 1".to_owned().into()),
    };
    laptop.directory.fail_next([Fault::Offline]);
    let failed = gateway.asks("remove", remove()).await;
    let offline = AccountKeyProblem::Service(KeyServiceProblem::Unavailable);
    assert_eq!(failed, Err(offline.into()));
    let again = gateway.asks("remove", remove()).await;
    assert_eq!(again, Ok(Status::Changing));
}

#[tokio::test]
async fn spec_keyrun_007_servers_are_let_in_only_when_the_person_said_yes() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    let sets = |on, confirmed| Change::SetServerAccess { on, confirmed };
    assert_eq!(
        gateway.asks("one", sets(true, false)).await,
        Err(ChangeProblem::NotConfirmed)
    );
    let access = async || gateway.status().await.unwrap().server_access;
    assert_eq!(access().await, Some(false));
    gateway.asks("two", sets(true, true)).await.unwrap();
    assert_eq!(access().await, Some(true));
    gateway.asks("three", sets(false, false)).await.unwrap();
    assert_eq!(access().await, Some(false));
}

#[tokio::test]
async fn spec_keyrun_005_nobody_signed_in_or_a_locked_vault_is_said_as_it_is() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let new = cloud.device(1, 2, None);
    lets_in(&laptop, &new).await;
    let gateway = Gateway::over(&laptop);
    assert_eq!(gateway.status().await.unwrap().status, Status::Ready);
    assert_eq!(gateway.devices().await.unwrap().len(), 2);
    gateway.signs_in(None);
    let nobody = Err(AccountKeyProblem::NotConnected);
    assert_eq!(gateway.devices().await, nobody);
    *gateway.vault.fails.lock().unwrap() = true;
    gateway.signs_in(Some(&laptop.account));
    let unreadable = Err(AccountKeyProblem::StorageUnavailable);
    assert_eq!(gateway.devices().await, unreadable);
    gateway.locks();
    let locked = Err(AccountKeyProblem::VaultLocked);
    assert_eq!(gateway.devices().await, locked);
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_002_who_waits_for_the_key_hears_of_a_locked_and_an_opened_vault() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    gateway.runs();
    let mut ready = gateway.keeper.keys().ready();
    seconds(10).await;
    assert_eq!(*ready.borrow_and_update(), Some(1));
    gateway.locks();
    seconds(10).await;
    assert!(ready.has_changed().unwrap());
    assert_eq!(*ready.borrow_and_update(), None);
    gateway.unlocks();
    seconds(10).await;
    assert_eq!(*ready.borrow_and_update(), Some(1));
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_002_a_vault_opened_and_locked_between_two_looks_leaves_nobody_ready() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    let ready = gateway.keeper.keys().ready();
    gateway.locks();
    gateway.runs();
    seconds(1).await;
    gateway.unlocks();
    gateway.status().await.unwrap();
    assert_eq!(*ready.borrow(), Some(1));
    gateway.locks();
    seconds(10).await;
    assert_eq!(*ready.borrow(), None);
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_003_a_window_that_reads_during_a_pause_asks_the_service_nothing() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    let before = gateway.status().await.unwrap();
    laptop.directory.fail_next([Fault::SlowDown]);
    let slow_down = |seconds| Some(KeyServiceProblem::SlowDown { seconds }.into());
    assert_eq!(gateway.status().await.err(), slow_down(SLOWED_SECONDS));
    let refused = asked(&laptop);
    seconds(1).await;
    assert_eq!(gateway.status().await, Ok(before.clone()));
    let left = SLOWED_SECONDS - 1;
    assert_eq!(gateway.devices().await.err(), slow_down(left));
    let order = gateway.admits().await.unwrap();
    assert_eq!(
        gateway.keeper.approvals(&order).await.err(),
        slow_down(left)
    );
    assert_eq!(asked(&laptop), refused);
    gateway.signs_in(Some(&support::account(2)));
    assert_ne!(gateway.status().await, Ok(before));
    let refused = asked(&laptop);
    gateway.signs_in(Some(&laptop.account));
    seconds(u64::from(SLOWED_SECONDS)).await;
    gateway.status().await.unwrap();
    assert!(asked(&laptop) > refused);
}

#[tokio::test]
async fn spec_keyrun_006_a_change_that_was_sent_is_never_called_not_made() {
    for signs_out in [false, true] {
        let cloud = Cloud::new();
        let laptop = cloud.first_device(1, 1, 1).await;
        let phone = cloud.next_device(&laptop, 3).await;
        let gateway = Gateway::over(&laptop);
        let (vault, store) = (gateway.vault.clone(), laptop.vault.clone());
        let signed_in = gateway.signed_in.clone();
        laptop.directory.after_next_save(move || {
            if signs_out {
                *vault.account.lock().unwrap() = None;
                signed_in.changes();
            } else {
                store.lock(true);
            }
        });
        let removed = gateway
            .asks(
                "one",
                Change::RemoveDevice {
                    device: phone.name.clone(),
                    code: Some("code 1".to_owned().into()),
                },
            )
            .await;
        let may_be_made = AccountKeyProblem::Service(KeyServiceProblem::Unavailable);
        assert_eq!(removed, Err(may_be_made.into()));
        let record = cloud.service.history(&laptop.account).pop().unwrap();
        assert_eq!(record.public_key.version, 2);
    }
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_003_a_window_in_a_pause_is_told_what_the_run_found() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    assert_eq!(gateway.status().await.unwrap().status, Status::Ready);
    let phone = cloud.next_device(&laptop, 3).await;
    phone.keys().keep_up().await.unwrap();
    phone.vault.new_code(9);
    let keys = phone.keys();
    keys.replace_code(order(keys), None).await.unwrap();
    gateway.runs();
    seconds(1).await;
    laptop.directory.fail_next([Fault::SlowDown]);
    let order = gateway.admits().await.unwrap();
    assert!(gateway.keeper.devices(&order).await.is_err());
    let told = gateway.status().await.unwrap().status;
    assert_eq!(told, Status::Replaced { version: 2 });
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_003_what_was_known_before_the_vault_locked_is_not_told() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    assert_eq!(gateway.status().await.unwrap().status, Status::Ready);
    laptop.directory.fail_next([Fault::SlowDown]);
    let order = gateway.admits().await.unwrap();
    assert!(gateway.keeper.devices(&order).await.is_err());
    assert_eq!(gateway.status().await.unwrap().status, Status::Ready);
    laptop.vault.lock(true);
    laptop.vault.lock(false);
    assert!(gateway.status().await.is_err());
}

#[tokio::test(start_paused = true)]
async fn spec_keyrun_001_a_sign_in_is_told_once_it_can_be_read() {
    let device = Cloud::new().device(1, 1, Some(1));
    let gateway = Gateway::over(&device);
    let account = device.account.as_str();
    let mut known = gateway.signed_in.known_again();
    gateway.signs_in(Some(account));
    assert!(!known.has_changed().unwrap());
    gateway.runs();
    known.changed().await.unwrap();
    assert_eq!(gateway.present().as_deref(), Some(account));

    gateway.locks();
    assert_eq!(gateway.present(), None);
    gateway.unlocks();
    known.changed().await.unwrap();
    assert_eq!(gateway.present().as_deref(), Some(account));
}

#[tokio::test]
async fn spec_copy_025_a_change_admitted_before_a_new_sign_in_is_never_made_in_it() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    let on = || Change::SetServerAccess {
        on: true,
        confirmed: true,
    };
    gateway.account().await.unwrap();
    let earlier = gateway.signed_in.present().unwrap().holds().unwrap();
    let account = laptop.account.clone();
    gateway.signs_in(Some(&laptop.account));
    let saves = laptop.directory.saves_sent();
    let nobody = Err(AccountKeyProblem::NotConnected.into());
    assert_eq!(gateway.asks_within(earlier, "on", on()).await, nobody);
    assert_eq!(laptop.directory.saves_sent(), saves);
    let last = laptop.audit.records.lock().unwrap().last().cloned();
    let last = last.unwrap();
    assert_eq!((last.initiator, last.account), (by_person(), account));
    let cause = "not_connected";
    assert_eq!(last.outcome, Outcome::Failed { cause });
    let earlier = gateway.signed_in.pass().await.unwrap().unwrap();
    let earlier = earlier.holds().unwrap();
    gateway.locks();
    gateway.unlocks();
    let locked = Err(AccountKeyProblem::VaultLocked.into());
    assert_eq!(gateway.asks_within(earlier, "on", on()).await, locked);
    assert_eq!(laptop.directory.saves_sent(), saves);
    gateway.asks("on", on()).await.unwrap();
    assert!(laptop.directory.saves_sent() > saves);
}

#[tokio::test]
async fn spec_copy_025_a_refused_change_is_kept_in_the_history() {
    let laptop = Cloud::new().first_device(1, 1, 1).await;
    let gateway = Gateway::over(&laptop);
    gateway.account().await.unwrap();
    let session = gateway.signed_in.present().unwrap().session().clone();
    let refuses = |change| {
        let keeper = gateway.keeper.clone();
        let of = session.clone();
        async move {
            keeper
                .records_refusal(caller(), of, change, "forbidden")
                .await
        }
    };
    refuses(Change::TurnAway {
        approval: "one".into(),
    })
    .await
    .unwrap();
    let last = laptop
        .audit
        .records
        .lock()
        .unwrap()
        .last()
        .cloned()
        .unwrap();
    assert_eq!(last.initiator, by_person());
    assert_eq!(
        (last.account, last.device),
        (session.account.clone(), session.device.clone())
    );
    assert_eq!(
        last.action,
        Action::TurnAway {
            approval: "one".into()
        }
    );
    assert_eq!(last.outcome, Outcome::Failed { cause: "forbidden" });
    laptop.audit.full.store(true, Ordering::SeqCst);
    let unwritten = Err(AccountKeyProblem::AuditUnavailable);
    assert_eq!(
        refuses(Change::Create { nessa_helps: false }).await,
        unwritten
    );
}
