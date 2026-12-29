mod support;

use std::sync::atomic::Ordering;

use nessa_account_key::application::{Action, KeyDirectory, Outcome, Status, UnsignedCopy, Upkept};
use nessa_account_key::domain::{
    device_of, devices_of, own_secret, with_nessa, AccountKeyProblem, Draft, KeyServiceProblem,
    LONGEST_CHAIN_MS, MOST_VERSIONS_BEHIND,
};
use nessa_account_key::infrastructure::stand_in::{keys_of, Fault, Lie};
use nessa_cloud_contract::{
    AccountKey, AccountKeyHolder, ArtifactKey, KeyHolder, KeyUse, SaveAccountKeyRequest,
    ServerAccess,
};
use nessa_cloud_sealing::{
    lock_account_secret, next_account_key_statement, public_half, to_text, AccountKeys as KeyPairs,
    AccountSecret, AccountSecretFor, AccountSecretLock,
};
use support::{
    halves, key_id, lets_in, next_draft, numbers, order, seeds, Cloud, Device, Dice, OsEntropy,
};

type Said = Result<(), AccountKeyProblem>;

fn now(cloud: &Cloud) -> AccountKey {
    cloud.service.history(&support::account(1)).pop().unwrap()
}

fn version_of(one: &Device) -> u32 {
    one.vault.kept(&one.account).held.unwrap().key.version
}

fn secret_of(one: &Device) -> AccountSecret {
    one.vault.kept(&one.account).held.unwrap().key.secret
}

struct Thief {
    record: AccountKey,
    secret: AccountSecret,
}

impl Thief {
    fn with(cloud: &Cloud, stolen: &Device) -> Self {
        Self {
            record: now(cloud),
            secret: secret_of(stolen),
        }
    }

    fn next(
        &self,
        newest: &AccountKey,
        code: (u8, Option<u8>),
    ) -> (SaveAccountKeyRequest, AccountSecret) {
        let next = AccountSecret::random(&OsEntropy).unwrap();
        let draft = next_draft(&self.record, &self.secret, newest, &next, code);
        let id = nessa_cloud_sealing::random_id(&OsEntropy, "request_").unwrap();
        let request = draft.sign(id, &KeyPairs::of(&next).unwrap()).unwrap();
        (request, next)
    }

    async fn replaces(&mut self, on: &Device, newest: &AccountKey, code: (u8, Option<u8>)) {
        let (request, next) = self.next(newest, code);
        self.record = on.directory.save_account_key(&request).await.unwrap();
        self.secret = next;
    }
}

async fn stolen(cloud: &Cloud) -> (Device, Device, Device) {
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.next_device(&laptop, 3).await;
    for one in [&desktop, &phone] {
        one.keys().keep_up().await.unwrap();
    }
    (laptop, desktop, phone)
}

async fn a_thief_replaces(cloud: &Cloud, phone: &Device) -> Thief {
    let mut thief = Thief::with(cloud, phone);
    let newest = now(cloud);
    thief.replaces(phone, &newest, (66, None)).await;
    thief
}

async fn status(one: &Device) -> Status {
    one.keys().status().await.unwrap().status
}

async fn takes_back(on: &Device, code: &str) -> Said {
    on.keys().recover(order(on.keys()), code).await
}

async fn accepts(on: &Device, version: u32) -> Said {
    on.keys().accept_replaced(order(on.keys()), version).await
}

async fn new_code(on: &Device, number: u8, old: Option<&str>) -> Said {
    on.vault.new_code(number);
    on.keys().replace_code(order(on.keys()), old).await
}

async fn rests(one: &Device) {
    while one.keys().keep_up().await.unwrap() != Upkept::Resting {}
}

async fn opens(one: &Device, owner: &str, key: &str) -> Result<[u8; 32], AccountKeyProblem> {
    let keys = one.keys();
    let opened = keys
        .open_artifact_key(owner, key, KeyUse::Copy, None)
        .await?;
    Ok(*opened.secret.expose())
}

fn did(one: &Device, action: &Action) -> Vec<Outcome> {
    let records = one.audit.records.lock().unwrap();
    let mine = records.iter().filter(|one| one.action == *action);
    mine.map(|one| one.outcome).collect()
}

#[tokio::test]
async fn spec_acctkey_026_a_key_somebody_replaced_without_the_code_is_not_followed() {
    let cloud = Cloud::new();
    let (mut laptop, _, phone) = stolen(&cloud).await;
    let id = key_id();
    laptop.key(&id).await.unwrap();
    let before = laptop.secret();
    a_thief_replaces(&cloud, &phone).await;
    for restarts in [false, true] {
        if restarts {
            laptop.restart();
        }
        assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
        let replaced = AccountKeyProblem::Replaced { version: 2 };
        assert_eq!(laptop.key(&key_id()).await.err(), Some(replaced.clone()));
        assert_eq!(
            opens(&laptop, &laptop.account, &id).await,
            Err(replaced.clone())
        );
        assert_eq!(laptop.keys().keep_up().await, Err(replaced));
        assert_eq!(laptop.secret(), before);
        assert_eq!(laptop.vault.code().unwrap().halves, halves(1));
    }
    assert_eq!(
        did(&laptop, &Action::NoticeReplaced { version: 2 }),
        [Outcome::Requested, Outcome::Done]
    );
}

#[tokio::test]
async fn spec_acctkey_026_every_step_since_the_last_known_key_is_checked() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let before = laptop.secret();
    let mut thief = a_thief_replaces(&cloud, &phone).await;
    let newest = now(&cloud);
    thief.replaces(&phone, &newest, (67, Some(66))).await;
    assert_eq!(status(&laptop).await, Status::Replaced { version: 3 });
    assert_eq!(laptop.secret(), before);
}

#[tokio::test]
async fn spec_acctkey_026_a_replacement_the_code_signed_is_followed_without_asking() {
    let cloud = Cloud::new();
    let (laptop, desktop, _) = stolen(&cloud).await;
    new_code(&laptop, 9, Some("code 1")).await.unwrap();
    assert_eq!(status(&desktop).await, Status::Changing);
    rests(&desktop).await;
    assert_eq!(status(&desktop).await, Status::Ready);
    assert_eq!(desktop.secret(), laptop.secret());
    assert_eq!(desktop.vault.code().unwrap().halves, halves(9));
}

#[tokio::test]
async fn spec_acctkey_026_a_device_the_replacement_leaves_out_keeps_its_key_until_somebody_decides()
{
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let before = laptop.secret();
    let mut thief = Thief::with(&cloud, &phone);
    thief.record.locks.retain(|one| {
        !matches!(&one.holder, AccountKeyHolder::Device { device, .. } if *device == laptop.name)
    });
    let newest = now(&cloud);
    thief.replaces(&phone, &newest, (66, None)).await;
    assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
    assert_eq!(laptop.secret(), before);
    takes_back(&laptop, "code 1").await.unwrap();
    assert_eq!(version_of(&laptop), 3);
}

#[tokio::test]
async fn spec_acctkey_027_the_code_takes_the_key_back() {
    let cloud = Cloud::new();
    let (laptop, desktop, phone) = stolen(&cloud).await;
    let id = key_id();
    let had = *laptop.key(&id).await.unwrap().secret.expose();
    let thief = a_thief_replaces(&cloud, &phone).await;
    assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
    for wrong in ["code 66", "code 5", "words"] {
        assert_eq!(
            takes_back(&laptop, wrong).await,
            Err(AccountKeyProblem::RecoveryCodeWrong)
        );
    }
    takes_back(&laptop, "code 1").await.unwrap();
    let record = now(&cloud);
    let follows = record.public_key.follows.clone().unwrap();
    assert_eq!((record.public_key.version, follows.version), (3, 1));
    assert!(follows.approved.is_some());
    let named = Action::LeaveOutDevices {
        devices: vec![desktop.name.clone(), phone.name.clone()],
    };
    assert_eq!(did(&laptop, &named), [Outcome::Requested, Outcome::Done]);
    rests(&laptop).await;
    assert_eq!(status(&laptop).await, Status::Ready);
    assert_ne!(opens(&laptop, &laptop.account, &id).await.unwrap(), had);
    assert_eq!(status(&desktop).await, Status::Missing);
    assert_eq!(status(&phone).await, Status::Missing);
    lets_in(&laptop, &desktop).await;
    assert_eq!(desktop.secret(), laptop.secret());
    let newest = now(&cloud);
    let (request, _) = thief.next(&newest, (67, Some(66)));
    assert!(phone.directory.save_account_key(&request).await.is_err());
    support::stores_unchecked(&cloud, &laptop.account, request);
    assert_eq!(status(&laptop).await, Status::Replaced { version: 4 });
    assert_eq!(version_of(&laptop), 3);
}

#[tokio::test]
async fn spec_acctkey_035_taking_back_ends_the_help_so_nobody_left_out_returns() {
    for (theirs, thiefs) in [(true, true), (true, false), (false, true), (false, false)] {
        let cloud = Cloud::new();
        cloud.service.helps(Some(support::code(200)));
        let (laptop, _, phone) = stolen(&cloud).await;
        if theirs {
            let on = order(laptop.keys());
            laptop.keys().set_nessa_help(on, true).await.unwrap();
        }
        let thief = a_thief_replaces(&cloud, &phone).await;
        if thiefs {
            let nessa = support::half(200);
            let draft = with_nessa(&OsEntropy, &thief.record, &thief.secret, Some(&nessa));
            let id = nessa_cloud_sealing::random_id(&OsEntropy, "request_").unwrap();
            let request = draft
                .unwrap()
                .sign(id, &KeyPairs::of(&thief.secret).unwrap());
            let saved = phone.directory.save_account_key(&request.unwrap()).await;
            saved.unwrap();
        }
        takes_back(&laptop, "code 1").await.unwrap();
        assert_eq!(cloud.service.nessas_locks(&laptop.account), 0);
        let returns = phone.keys().get_in_with_nessa(order(phone.keys())).await;
        assert!(returns.is_err(), "{theirs} {thiefs}");
    }
}

#[tokio::test]
async fn spec_acctkey_027_the_code_also_takes_the_key_back_after_a_mistaken_yes() {
    let cloud = Cloud::new();
    let (mut laptop, _, phone) = stolen(&cloud).await;
    a_thief_replaces(&cloud, &phone).await;
    assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
    accepts(&laptop, 2).await.unwrap();
    rests(&laptop).await;
    assert_eq!(laptop.vault.code().unwrap().halves, halves(66));
    laptop.restart();
    assert_eq!(
        takes_back(&laptop, "code 66").await,
        Err(AccountKeyProblem::AlreadyExists)
    );
    takes_back(&laptop, "code 1").await.unwrap();
    rests(&laptop).await;
    assert_eq!(version_of(&laptop), 3);
    assert_eq!(now(&cloud).public_key.follows.unwrap().version, 1);
    assert_eq!(laptop.vault.code().unwrap().halves, halves(1));
    assert_eq!(status(&phone).await, Status::Missing);
}

#[tokio::test]
async fn spec_acctkey_027_a_new_computer_with_the_code_goes_on_from_the_approved_key() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    a_thief_replaces(&cloud, &phone).await;
    let new = cloud.device(1, 4, None);
    takes_back(&new, "code 1").await.unwrap();
    assert_eq!(version_of(&new), 3);
    assert_eq!(status(&laptop).await, Status::Missing);
    assert_eq!(status(&phone).await, Status::Missing);
}

#[tokio::test]
async fn spec_acctkey_027_an_approved_key_the_service_made_up_is_not_gone_on_from() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    a_thief_replaces(&cloud, &phone).await;
    assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
    let elsewhere = Cloud::new();
    elsewhere.first_device(1, 1, 1).await;
    let other = Box::new(now(&elsewhere));
    laptop.directory.tell(Lie::ApprovedAccountKey(other));
    assert_eq!(
        takes_back(&laptop, "code 1").await,
        Err(AccountKeyProblem::NotTrusted)
    );
    assert_eq!(now(&cloud).public_key.version, 2);
    laptop.directory.tell(Lie::None);
    takes_back(&laptop, "code 1").await.unwrap();
}

#[tokio::test]
async fn spec_acctkey_028_a_lost_code_is_replaced_and_every_other_device_asks() {
    let cloud = Cloud::new();
    let (laptop, desktop, _) = stolen(&cloud).await;
    let id = key_id();
    laptop.key(&id).await.unwrap();
    new_code(&laptop, 9, None).await.unwrap();
    rests(&laptop).await;
    assert_eq!(status(&laptop).await, Status::Ready);
    assert_eq!(status(&desktop).await, Status::Replaced { version: 2 });
    assert_eq!(
        accepts(&desktop, 1).await,
        Err(AccountKeyProblem::KeyChanging)
    );
    accepts(&desktop, 2).await.unwrap();
    accepts(&desktop, 2).await.unwrap();
    rests(&desktop).await;
    assert_eq!(status(&desktop).await, Status::Ready);
    assert_eq!(desktop.vault.code().unwrap().halves, halves(9));
    assert_eq!(
        opens(&desktop, &desktop.account, &id).await,
        opens(&laptop, &laptop.account, &id).await
    );
    let action = Action::AcceptReplaced { version: 2 };
    assert!(did(&desktop, &action).ends_with(&[Outcome::Requested, Outcome::Done]));
}

#[tokio::test]
async fn spec_acctkey_028_a_yes_on_a_device_that_is_left_out_lets_go_of_the_key() {
    let cloud = Cloud::new();
    let (laptop, desktop, _) = stolen(&cloud).await;
    let mut mine = Thief::with(&cloud, &laptop);
    mine.record.locks.retain(|one| {
        !matches!(&one.holder, AccountKeyHolder::Device { device, .. } if *device == desktop.name)
    });
    let newest = now(&cloud);
    mine.replaces(&laptop, &newest, (9, None)).await;
    assert_eq!(status(&desktop).await, Status::Replaced { version: 2 });
    accepts(&desktop, 2).await.unwrap();
    assert_eq!(status(&desktop).await, Status::Missing);
    assert_eq!(desktop.secret(), None);
}

#[tokio::test]
async fn spec_acctkey_028_a_yes_never_reaches_a_replacement_nobody_saw() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let mut thief = a_thief_replaces(&cloud, &phone).await;
    assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
    let newest = now(&cloud);
    thief.replaces(&phone, &newest, (67, Some(66))).await;
    assert_eq!(
        accepts(&laptop, 2).await,
        Err(AccountKeyProblem::KeyChanging)
    );
    assert_eq!(version_of(&laptop), 1);
}

#[tokio::test]
async fn spec_acctkey_029_removing_a_device_takes_the_code() {
    let cloud = Cloud::new();
    let (laptop, desktop, phone) = stolen(&cloud).await;
    let removes = async |code| {
        let keys = laptop.keys();
        keys.remove_device(order(keys), &phone.name, code).await
    };
    let before = now(&cloud);
    assert_eq!(
        removes(None).await,
        Err(AccountKeyProblem::RecoveryCodeNeeded)
    );
    for wrong in ["code 2", "words"] {
        assert_eq!(
            removes(Some(wrong)).await,
            Err(AccountKeyProblem::RecoveryCodeWrong)
        );
    }
    assert_eq!(now(&cloud), before);
    removes(Some("code 1")).await.unwrap();
    rests(&desktop).await;
    assert_eq!(desktop.secret(), laptop.secret());
    assert_eq!(status(&phone).await, Status::Missing);
}

#[tokio::test]
async fn spec_acctkey_029_the_old_code_ends_with_a_new_one() {
    let cloud = Cloud::new();
    let (laptop, desktop, phone) = stolen(&cloud).await;
    laptop.vault.new_code(9);
    let waiting = laptop.keys().status().await.unwrap();
    assert!(waiting.new_code_waits);
    let keys = laptop.keys();
    assert_eq!(
        keys.replace_code(order(keys), Some("code 9")).await,
        Err(AccountKeyProblem::RecoveryCodeWrong)
    );
    keys.replace_code(order(keys), Some("code 1"))
        .await
        .unwrap();
    rests(&laptop).await;
    assert!(!keys.status().await.unwrap().new_code_waits);
    let keys = desktop.keys();
    let removes = async |code| {
        keys.remove_device(order(keys), &phone.name, Some(code))
            .await
    };
    assert_eq!(
        removes("code 1").await,
        Err(AccountKeyProblem::RecoveryCodeWrong)
    );
    removes("code 9").await.unwrap();
}

#[tokio::test]
async fn spec_acctkey_029_a_code_is_not_replaced_without_a_new_one() {
    let cloud = Cloud::new();
    let (laptop, _, _) = stolen(&cloud).await;
    let keys = laptop.keys();
    keys.replace_code(order(keys), Some("code 1"))
        .await
        .unwrap();
    assert_eq!(now(&cloud).public_key.version, 1);
}

async fn keys_after_a_thief(cloud: &Cloud) -> (Device, Device, String, ArtifactKey) {
    let (laptop, _, phone) = stolen(cloud).await;
    let id = key_id();
    laptop.key(&id).await.unwrap();
    a_thief_replaces(cloud, &phone).await;
    accepts_on(&phone).await;
    rests(&phone).await;
    let theirs = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(locked_for(&theirs), Some(2));
    (laptop, phone, id, theirs)
}

fn locked_for(record: &ArtifactKey) -> Option<u32> {
    record.holders.iter().find_map(|one| match &one.holder {
        KeyHolder::Account {
            account,
            account_key_version,
            ..
        } if *account == record.owner => Some(*account_key_version),
        _ => None,
    })
}

async fn accepts_on(phone: &Device) {
    assert_eq!(status(phone).await, Status::Replaced { version: 2 });
    accepts(phone, 2).await.unwrap();
}

#[tokio::test]
async fn spec_acctkey_030_what_a_skipped_key_signed_counts_for_nothing() {
    let cloud = Cloud::new();
    let (laptop, phone, id, theirs) = keys_after_a_thief(&cloud).await;
    let made_by_thief = key_id();
    phone.key(&made_by_thief).await.unwrap();
    takes_back(&laptop, "code 1").await.unwrap();
    let keys = laptop.keys();
    let opened = keys
        .open_artifact_key(&laptop.account, &id, KeyUse::Copy, Some(theirs.key.version))
        .await;
    assert!(opened.is_err());
    assert!(opens(&laptop, &laptop.account, &made_by_thief)
        .await
        .is_err());
    rests(&laptop).await;
    let record = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(locked_for(&record), Some(3));
    opens(&laptop, &laptop.account, &id).await.unwrap();
    assert!(opens(&phone, &laptop.account, &id).await.is_err());
}

#[tokio::test]
async fn spec_acctkey_030_a_copy_only_a_skipped_key_opens_is_uploaded_again_where_it_is_kept() {
    let cloud = Cloud::new();
    let (laptop, phone, id, _) = keys_after_a_thief(&cloud).await;
    let theirs = phone.key(&id).await.unwrap();
    cloud.copies.put("report", &theirs, 2);
    takes_back(&laptop, "code 1").await.unwrap();
    rests(&laptop).await;
    let version = |cloud: &Cloud| cloud.copies.stored.lock().unwrap()["report"].1.key_version;
    assert_eq!(version(&cloud), theirs.key.version);
    assert_eq!(status(&laptop).await, Status::Ready);
    let desktop = cloud.next_device(&laptop, 5).await;
    desktop
        .copies
        .keeps
        .lock()
        .unwrap()
        .push("report".to_owned());
    rests(&desktop).await;
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(version(&cloud), newest.key.version);
}

#[tokio::test]
async fn spec_acctkey_030_people_named_before_the_thief_keep_access() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let friend = cloud.first_device(2, 7, 2).await;
    let id = key_id();
    let key = laptop.key(&id).await.unwrap();
    cloud.copies.put("report", &key, 1);
    let keys = laptop.keys();
    keys.share_artifact_key(order(keys), &id, &friend.account)
        .await
        .unwrap();
    a_thief_replaces(&cloud, &phone).await;
    accepts_on(&phone).await;
    cloud.copies.fail.store(true, Ordering::SeqCst);
    assert!(phone.keys().keep_up().await.is_err());
    cloud.copies.fail.store(false, Ordering::SeqCst);
    let theirs = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(locked_for(&theirs), Some(2));
    takes_back(&laptop, "code 1").await.unwrap();
    rests(&laptop).await;
    assert_eq!(
        opens(&friend, &laptop.account, &id).await.unwrap(),
        opens(&laptop, &laptop.account, &id).await.unwrap()
    );
}

#[tokio::test]
async fn spec_acctkey_031_a_friend_does_not_follow_a_thief_either() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let friend = cloud.first_device(2, 7, 2).await;
    let id = key_id();
    laptop.key(&id).await.unwrap();
    let keys = laptop.keys();
    keys.share_artifact_key(order(keys), &id, &friend.account)
        .await
        .unwrap();
    let had = opens(&friend, &laptop.account, &id).await.unwrap();
    a_thief_replaces(&cloud, &phone).await;
    let refused = friend.keys().check_code(&laptop.account).await;
    assert!(matches!(
        refused,
        Err(AccountKeyProblem::PersonChanged { .. })
    ));
    let theirs = friend.key(&key_id()).await.unwrap();
    let keys = friend.keys();
    let shared = keys
        .share_artifact_key(order(keys), &theirs.key.key, &laptop.account)
        .await;
    assert!(matches!(
        shared,
        Err(AccountKeyProblem::PersonChanged { .. })
    ));
    takes_back(&laptop, "code 1").await.unwrap();
    rests(&laptop).await;
    assert_ne!(opens(&friend, &laptop.account, &id).await.unwrap(), had);
    keys.share_artifact_key(order(keys), &theirs.key.key, &laptop.account)
        .await
        .unwrap();
    assert_eq!(
        opens(&laptop, &friend.account, &theirs.key.key)
            .await
            .unwrap(),
        *theirs.secret.expose()
    );
}

#[tokio::test]
async fn spec_acctkey_031_a_friend_who_was_told_the_new_number_still_goes_back() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let friend = cloud.first_device(2, 7, 2).await;
    friend.keys().check_code(&laptop.account).await.unwrap();
    a_thief_replaces(&cloud, &phone).await;
    let Err(AccountKeyProblem::PersonChanged { code }) =
        friend.keys().check_code(&laptop.account).await
    else {
        panic!("a thief's key was followed");
    };
    let keys = friend.keys();
    keys.trust_person_again(order(keys), &laptop.account, &code)
        .await
        .unwrap();
    takes_back(&laptop, "code 1").await.unwrap();
    assert_eq!(
        friend.keys().check_code(&laptop.account).await,
        laptop.keys().check_code(&laptop.account).await
    );
}

#[tokio::test]
async fn spec_acctkey_026_nobody_is_let_in_while_the_key_is_somebody_elses() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let new = cloud.device(1, 5, None);
    let (approval, here, _) = numbers(&laptop, &new).await;
    a_thief_replaces(&cloud, &phone).await;
    assert_eq!(
        laptop
            .keys()
            .let_in(order(laptop.keys()), &approval, &here)
            .await,
        Err(AccountKeyProblem::Replaced { version: 2 })
    );
}

#[tokio::test]
async fn spec_acctkey_027_taking_back_survives_lost_answers_and_crashes() {
    for writes in 0..4 {
        for fault in [Fault::Offline, Fault::AnswerLost] {
            for at in 0..6 {
                let cloud = Cloud::new();
                let (mut laptop, _, phone) = stolen(&cloud).await;
                a_thief_replaces(&cloud, &phone).await;
                assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
                laptop.vault.fail_after(Some(writes));
                let faults = std::iter::repeat_n(Fault::NotYet, at).chain([fault]);
                laptop.directory.fail_next(faults);
                let _ = takes_back(&laptop, "code 1").await;
                laptop.vault.fail_after(None);
                laptop.directory.no_more_faults();
                laptop.restart();
                match takes_back(&laptop, "code 1").await {
                    Ok(()) | Err(AccountKeyProblem::AlreadyExists) => {}
                    other => panic!("{writes} {fault:?} {at}: {other:?}"),
                }
                rests(&laptop).await;
                assert_eq!(status(&laptop).await, Status::Ready);
                assert_eq!(status(&phone).await, Status::Missing);
            }
        }
    }
}

fn spoils_the_lock_of(record: &mut AccountKey, device: &str, changes_the_half: bool) {
    let other = record.locks.last().unwrap().locked.clone();
    for lock in &mut record.locks {
        if let AccountKeyHolder::Device {
            device: one,
            sealing,
            ..
        } = &mut lock.holder
        {
            if one == device {
                lock.locked = other.clone();
                if changes_the_half {
                    *sealing = to_text(&support::half(50));
                }
            }
        }
    }
}

#[tokio::test]
async fn spec_acctkey_027_a_lock_the_thief_spoiled_does_not_stop_the_code() {
    for changes_the_half in [false, true] {
        let cloud = Cloud::new();
        let (laptop, _, phone) = stolen(&cloud).await;
        let before = laptop.secret();
        let thief = Thief::with(&cloud, &phone);
        let newest = now(&cloud);
        let next = AccountSecret::random(&OsEntropy).unwrap();
        let mut draft = next_draft(&thief.record, &thief.secret, &newest, &next, (66, None));
        let mut record = AccountKey {
            locks: draft.locks,
            ..newest
        };
        spoils_the_lock_of(&mut record, &laptop.name, changes_the_half);
        draft.locks = record.locks;
        let id = nessa_cloud_sealing::random_id(&OsEntropy, "request_").unwrap();
        let request = draft.sign(id, &KeyPairs::of(&next).unwrap()).unwrap();
        phone.directory.save_account_key(&request).await.unwrap();
        assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
        assert_eq!(laptop.secret(), before);
        takes_back(&laptop, "code 1").await.unwrap();
        assert_eq!(version_of(&laptop), 3);
        assert_eq!(status(&phone).await, Status::Missing);
    }
}

#[tokio::test]
async fn spec_acctkey_026_a_thief_can_not_shut_a_device_out_of_the_key_it_has() {
    for changes_the_half in [false, true] {
        let cloud = Cloud::new();
        let (laptop, desktop, phone) = stolen(&cloud).await;
        let before = laptop.secret();
        let thief = Thief::with(&cloud, &phone);
        let mut record = now(&cloud);
        spoils_the_lock_of(&mut record, &laptop.name, changes_the_half);
        let id = nessa_cloud_sealing::random_id(&OsEntropy, "request_").unwrap();
        let request = Draft::of(&record)
            .sign(id, &KeyPairs::of(&thief.secret).unwrap())
            .unwrap();
        phone.directory.save_account_key(&request).await.unwrap();
        rests(&laptop).await;
        assert_eq!(status(&laptop).await, Status::Ready);
        assert_eq!(laptop.secret(), before);
        let keys = laptop.keys();
        keys.remove_device(order(keys), &phone.name, Some("code 1"))
            .await
            .unwrap();
        assert_eq!(version_of(&laptop), 2);
        assert_eq!(status(&phone).await, Status::Missing);
        rests(&desktop).await;
        assert_eq!(desktop.secret(), laptop.secret());
        let restarted = cloud.device(1, 1, None);
        assert_eq!(restarted.name, laptop.name);
        assert!(
            own_secret(&now(&cloud), &laptop.name, &keys_of(&laptop.name).sealing)
                .unwrap()
                .is_some()
        );
    }
}

#[tokio::test]
async fn spec_acctkey_027_the_code_goes_on_from_a_newer_approved_key() {
    let cloud = Cloud::new();
    let (laptop, desktop, phone) = stolen(&cloud).await;
    let id = key_id();
    let had = *laptop.key(&id).await.unwrap().secret.expose();
    new_code(&laptop, 9, Some("code 1")).await.unwrap();
    phone.keys().status().await.unwrap();
    a_thief_replaces(&cloud, &phone).await;
    assert_eq!(status(&desktop).await, Status::Replaced { version: 3 });
    assert_eq!(
        takes_back(&desktop, "code 1").await,
        Err(AccountKeyProblem::RecoveryCodeWrong)
    );
    takes_back(&desktop, "code 9").await.unwrap();
    assert_eq!(now(&cloud).public_key.follows.unwrap().version, 2);
    assert_eq!(opens(&desktop, &desktop.account, &id).await.unwrap(), had);
    rests(&desktop).await;
    assert_eq!(status(&desktop).await, Status::Ready);
}

#[tokio::test]
async fn spec_acctkey_028_a_code_is_replaced_only_by_one_that_waits_here() {
    let cloud = Cloud::new();
    let (laptop, desktop, _) = stolen(&cloud).await;
    new_code(&laptop, 9, Some("code 1")).await.unwrap();
    desktop.keys().status().await.unwrap();
    let before = now(&cloud);
    let keys = desktop.keys();
    assert_eq!(
        keys.replace_code(order(keys), None).await,
        Err(AccountKeyProblem::RecoveryCodeMissing)
    );
    assert_eq!(now(&cloud), before);
}

#[tokio::test]
async fn spec_acctkey_027_more_replacements_than_a_device_reads_do_not_stop_the_code() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let mut thief = a_thief_replaces(&cloud, &phone).await;
    for _ in 0..MOST_VERSIONS_BEHIND {
        let newest = now(&cloud);
        thief.replaces(&phone, &newest, (66, None)).await;
    }
    let version = now(&cloud).public_key.version;
    assert_eq!(status(&laptop).await, Status::Replaced { version });
    assert_eq!(status(&laptop).await, Status::Replaced { version });
    assert_eq!(
        did(&laptop, &Action::NoticeReplaced { version }),
        [Outcome::Requested, Outcome::Done]
    );
    takes_back(&laptop, "code 1").await.unwrap();
    assert_eq!(version_of(&laptop), version + 1);
}

async fn sets_servers(on: &Device, access: bool) {
    let keys = on.keys();
    keys.set_server_access(order(keys), access).await.unwrap();
}

#[tokio::test]
async fn spec_acctkey_023_taking_the_key_back_never_turns_the_servers_on_again() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    sets_servers(&laptop, true).await;
    let old = now(&cloud);
    sets_servers(&laptop, false).await;
    a_thief_replaces(&cloud, &phone).await;
    assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
    laptop
        .directory
        .tell(Lie::ApprovedAccountKey(Box::new(old)));
    takes_back(&laptop, "code 1").await.unwrap();
    assert_eq!(now(&cloud).server_access, ServerAccess::Off);

    let cloud = Cloud::new();
    let (laptop, _, _) = stolen(&cloud).await;
    sets_servers(&laptop, true).await;
    new_code(&laptop, 9, None).await.unwrap();
    sets_servers(&laptop, false).await;
    takes_back(&laptop, "code 1").await.unwrap();
    assert_eq!(now(&cloud).server_access, ServerAccess::Off);

    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    sets_servers(&laptop, true).await;
    a_thief_replaces(&cloud, &phone).await;
    takes_back(&laptop, "code 1").await.unwrap();
    assert_eq!(now(&cloud).server_access, ServerAccess::On);
}

#[tokio::test]
async fn spec_acctkey_027_a_device_let_in_under_the_key_that_was_taken_back_gets_in_again() {
    let cloud = Cloud::new();
    let (laptop, _, _) = stolen(&cloud).await;
    new_code(&laptop, 9, None).await.unwrap();
    let tablet = cloud.next_device(&laptop, 5).await;
    assert_eq!(version_of(&tablet), 2);
    takes_back(&laptop, "code 1").await.unwrap();
    assert_eq!(status(&tablet).await, Status::Replaced { version: 3 });
    accepts(&tablet, 3).await.unwrap();
    assert_eq!(status(&tablet).await, Status::Missing);
    lets_in(&laptop, &tablet).await;
    assert_eq!(tablet.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_acctkey_030_people_keep_a_page_after_a_mistaken_yes() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let friend = cloud.first_device(2, 7, 2).await;
    let id = key_id();
    let keys = laptop.keys();
    let page = keys
        .artifact_key_for(order(keys), &id, KeyUse::Page)
        .await
        .unwrap();
    keys.share_artifact_key(order(keys), &id, &friend.account)
        .await
        .unwrap();
    cloud.service.use_versions(vec![page.key.clone()]);
    a_thief_replaces(&cloud, &phone).await;
    accepts_on(&laptop).await;
    rests(&laptop).await;
    takes_back(&laptop, "code 1").await.unwrap();
    rests(&laptop).await;
    let opened = async |one: &Device| {
        let opened = one
            .keys()
            .open_artifact_key(&laptop.account, &id, KeyUse::Page, None)
            .await;
        *opened.unwrap().secret.expose()
    };
    assert_eq!(opened(&friend).await, opened(&laptop).await);
}

#[tokio::test]
async fn spec_acctkey_026_a_key_that_hides_an_earlier_one_is_refused() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let thief = Thief::with(&cloud, &phone);
    let newest = now(&cloud);
    let next = AccountSecret::random(&OsEntropy).unwrap();
    let mut draft = next_draft(&thief.record, &thief.secret, &newest, &next, (1, Some(1)));
    draft.earlier.clear();
    let id = nessa_cloud_sealing::random_id(&OsEntropy, "request_").unwrap();
    let request = draft.sign(id, &KeyPairs::of(&next).unwrap()).unwrap();
    assert!(phone.directory.save_account_key(&request).await.is_err());
    support::stores_unchecked(&cloud, &laptop.account, request);
    assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
    assert_eq!(
        takes_back(&laptop, "code 1").await,
        Err(AccountKeyProblem::NotTrusted)
    );
    assert_eq!(version_of(&laptop), 1);
}

async fn writes_again(thief: &Device, cloud: &Cloud, change: impl FnOnce(&mut Draft)) {
    let mut draft = Draft::of(&now(cloud));
    change(&mut draft);
    let id = nessa_cloud_sealing::random_id(&OsEntropy, "request_").unwrap();
    let keys = KeyPairs::of(&secret_of(thief)).unwrap();
    let request = draft.sign(id, &keys).unwrap();
    thief.directory.save_account_key(&request).await.unwrap();
}

#[tokio::test]
async fn spec_acctkey_025_a_thief_who_changed_another_devices_lock_is_still_removed() {
    let cloud = Cloud::new();
    let (laptop, desktop, phone) = stolen(&cloud).await;
    let theirs = keys_of(&phone.name).sealing;
    writes_again(&phone, &cloud, |draft| {
        for lock in &mut draft.locks {
            if let AccountKeyHolder::Device {
                device, sealing, ..
            } = &mut lock.holder
            {
                if *device == desktop.name {
                    *sealing = to_text(&public_half(&theirs).unwrap());
                    lock.locked = lock_account_secret(
                        &OsEntropy,
                        &secret_of(&phone),
                        AccountSecretLock {
                            account: &phone.account,
                            version: 1,
                            holder: AccountSecretFor::Device(device),
                        },
                        &public_half(&theirs).unwrap(),
                    )
                    .unwrap();
                }
            }
        }
    })
    .await;
    sets_servers(&desktop, true).await;
    let keys = laptop.keys();
    keys.remove_device(order(keys), &phone.name, Some("code 1"))
        .await
        .unwrap();
    let record = now(&cloud);
    assert!(own_secret(&record, &desktop.name, &theirs)
        .unwrap()
        .is_none());
    rests(&desktop).await;
    assert_eq!(desktop.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_acctkey_027_a_replacement_without_any_code_does_not_stop_the_code() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let thief = Thief::with(&cloud, &phone);
    let newest = now(&cloud);
    let next = AccountSecret::random(&OsEntropy).unwrap();
    let mut draft = next_draft(&thief.record, &thief.secret, &newest, &next, (66, None));
    draft.public_key.approver = None;
    draft
        .locks
        .retain(|one| !matches!(one.holder, AccountKeyHolder::Recovery { .. }));
    let statement = next_account_key_statement(&draft.public_key).unwrap();
    let continues = KeyPairs::of(&thief.secret).unwrap().sign(&statement);
    draft.public_key.follows.as_mut().unwrap().continues = to_text(&continues);
    let id = nessa_cloud_sealing::random_id(&OsEntropy, "request_").unwrap();
    let request = draft.sign(id, &KeyPairs::of(&next).unwrap()).unwrap();
    phone.directory.save_account_key(&request).await.unwrap();
    assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
    takes_back(&laptop, "code 1").await.unwrap();
    assert_eq!(status(&laptop).await, Status::Changing);
    assert_eq!(version_of(&laptop), 3);
}

#[tokio::test]
async fn spec_acctkey_027_an_earlier_key_the_thief_spoiled_is_put_back() {
    for replaces in [false, true] {
        let cloud = Cloud::new();
        let (laptop, desktop, phone) = stolen(&cloud).await;
        let id = key_id();
        laptop.key(&id).await.unwrap();
        new_code(&laptop, 9, Some("code 1")).await.unwrap();
        for one in [&desktop, &phone] {
            one.keys().status().await.unwrap();
        }
        writes_again(&phone, &cloud, |draft| {
            draft.earlier[0].locked = draft.locks[0].locked.clone();
        })
        .await;
        opens(&laptop, &laptop.account, &id).await.unwrap();
        if replaces {
            a_thief_replaces(&cloud, &phone).await;
            takes_back(&laptop, "code 9").await.unwrap();
        } else {
            let keys = laptop.keys();
            keys.remove_device(order(keys), &phone.name, Some("code 9"))
                .await
                .unwrap();
        }
        assert_eq!(status(&phone).await, Status::Missing);
        let tablet = cloud.next_device(&laptop, 6).await;
        rests(&tablet).await;
        opens(&tablet, &laptop.account, &id).await.unwrap();
    }
}

#[tokio::test]
async fn spec_acctkey_014_the_code_works_with_an_earlier_key_or_every_place_spoiled() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    new_code(&laptop, 9, Some("code 1")).await.unwrap();
    phone.keys().status().await.unwrap();
    writes_again(&phone, &cloud, |draft| {
        draft.earlier[0].locked = draft.locks[0].locked.clone();
        fills_every_place(draft);
    })
    .await;
    let new = cloud.device(1, 254, None);
    let named = devices_of(&now(&cloud)).any(|one| one == new.name);
    assert!(!named);
    takes_back(&new, "code 9").await.unwrap();
    assert_eq!(version_of(&new), 3);
    rests(&new).await;
    assert_eq!(status(&new).await, Status::Ready);
    new.new_key().await;
    assert_eq!(status(&phone).await, Status::Missing);
}

#[tokio::test]
async fn spec_acctkey_031_a_friend_stays_when_reading_their_keys_took_too_long() {
    let cloud = Cloud::new();
    let (laptop, _, _) = stolen(&cloud).await;
    let friend = cloud.first_device(2, 7, 2).await;
    friend.keys().check_code(&laptop.account).await.unwrap();
    for (new, old) in [(9, "code 1"), (10, "code 9"), (11, "code 10")] {
        new_code(&laptop, new, Some(old)).await.unwrap();
    }
    let (meddler, keys) = support::meddler::Meddler::over(&friend);
    let pause = meddler.stop("account_public_key", 2);
    let checks = keys.check_code(&laptop.account);
    let wakes = async {
        pause.reached.notified().await;
        cloud.clock.pass_ms(LONGEST_CHAIN_MS + 1);
        pause.go_on.notify_one();
    };
    let (checked, ()) = tokio::join!(checks, wakes);
    let unavailable = KeyServiceProblem::Unavailable;
    assert_eq!(checked, Err(AccountKeyProblem::Service(unavailable)));
    keys.check_code(&laptop.account).await.unwrap();
}

#[tokio::test]
async fn spec_acctkey_028_a_yes_does_not_reach_a_replacement_that_came_meanwhile() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let mut thief = a_thief_replaces(&cloud, &phone).await;
    let (meddler, keys) = support::meddler::Meddler::over(&laptop);
    let pause = meddler.stop("account_key", 2);
    let accepts = keys.accept_replaced(order(&keys), 2);
    let replaces = async {
        pause.reached.notified().await;
        let newest = now(&cloud);
        thief.replaces(&phone, &newest, (67, Some(66))).await;
        pause.go_on.notify_one();
    };
    let (accepted, ()) = tokio::join!(accepts, replaces);
    assert_eq!(accepted, Err(AccountKeyProblem::KeyChanging));
    assert_eq!(version_of(&laptop), 1);
}

#[tokio::test]
async fn spec_acctkey_027_the_history_names_the_devices_a_thief_added() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 3).await;
    a_thief_replaces(&cloud, &phone).await;
    accepts_on(&phone).await;
    let theirs = cloud.next_device(&phone, 8).await;
    takes_back(&laptop, "code 1").await.unwrap();
    let devices = vec![phone.name.clone(), theirs.name.clone()];
    assert_eq!(
        did(&laptop, &Action::LeaveOutDevices { devices }),
        [Outcome::Requested, Outcome::Done]
    );
}

fn earlier_lock(thief: &Device, secret: &AccountSecret) -> String {
    let newest = secret_of(thief);
    let lock = AccountSecretLock {
        account: &thief.account,
        version: 1,
        holder: AccountSecretFor::Newest(2),
    };
    let half = KeyPairs::of(&newest).unwrap().halves().sealing;
    lock_account_secret(&OsEntropy, secret, lock, &half).unwrap()
}

#[tokio::test]
async fn spec_acctkey_027_a_spoiled_earlier_key_never_drops_people_or_sticks() {
    for is_well_formed in [false, true] {
        let cloud = Cloud::new();
        let (laptop, desktop, phone) = stolen(&cloud).await;
        let friend = cloud.first_device(2, 7, 2).await;
        let id = laptop.new_key().await.key.key;
        let keys = laptop.keys();
        keys.share_artifact_key(order(keys), &id, &friend.account)
            .await
            .unwrap();
        new_code(&laptop, 9, Some("code 1")).await.unwrap();
        phone.keys().status().await.unwrap();
        writes_again(&phone, &cloud, |draft| {
            draft.earlier[0].locked = if is_well_formed {
                earlier_lock(&phone, &AccountSecret::random(&OsEntropy).unwrap())
            } else {
                draft.locks[0].locked.clone()
            };
        })
        .await;
        let tablet = cloud.device(1, 6, None);
        takes_back(&tablet, "code 9").await.unwrap();
        assert!(tablet.keys().keep_up().await.is_err());
        assert_eq!(cloud.service.versions(&id).len(), 1);
        sets_servers(&tablet, true).await;
        assert!(tablet.keys().keep_up().await.is_err());
        sets_servers(&laptop, false).await;
        assert_eq!(status(&tablet).await, Status::Changing);
        rests(&tablet).await;
        assert_eq!(
            tablet.keys().people_with_key(&id).await.unwrap(),
            std::slice::from_ref(&friend.account)
        );
        opens(&friend, &laptop.account, &id).await.unwrap();
        rests(&desktop).await;
        opens(&desktop, &laptop.account, &id).await.unwrap();
    }
}

fn fills_every_place(draft: &mut Draft) {
    let one = draft.locks[0].clone();
    for number in 0..=255 {
        let mut more = one.clone();
        if let AccountKeyHolder::Device { device, .. } = &mut more.holder {
            *device = support::device(number);
        }
        let mut locks = draft.locks.iter();
        if draft.locks.len() < 100 && locks.all(|one| device_of(one) != device_of(&more)) {
            draft.locks.push(more);
        }
    }
    assert_eq!(draft.locks.len(), 100);
}

#[tokio::test]
async fn spec_acctkey_014_a_code_made_without_the_old_one_works_with_every_place_taken() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    new_code(&laptop, 9, None).await.unwrap();
    accepts(&phone, 2).await.unwrap();
    writes_again(&phone, &cloud, fills_every_place).await;
    let new = cloud.device(1, 254, None);
    assert_eq!(
        takes_back(&new, "code 8").await,
        Err(AccountKeyProblem::RecoveryCodeWrong)
    );
    takes_back(&new, "code 9").await.unwrap();
    assert_eq!(version_of(&new), 3);
    assert_eq!(now(&cloud).public_key.follows.unwrap().version, 2);
    rests(&new).await;
    assert_eq!(status(&phone).await, Status::Missing);
}

#[tokio::test]
async fn spec_acctkey_028_a_yes_reaches_a_key_that_took_too_long_to_follow() {
    let cloud = Cloud::new();
    let (laptop, _, _) = stolen(&cloud).await;
    let away = cloud.next_device(&laptop, 6).await;
    for (new, old) in [(9, "code 1"), (10, "code 9"), (11, "code 10")] {
        new_code(&laptop, new, Some(old)).await.unwrap();
    }
    let (meddler, keys) = support::meddler::Meddler::over(&away);
    let first = meddler.stop("account_public_key", 1);
    let second = meddler.stop("account_public_key", 2);
    let accepts = keys.accept_replaced(order(&keys), 4);
    let slow = async {
        for pause in [first, second] {
            pause.reached.notified().await;
            cloud.clock.pass_ms(LONGEST_CHAIN_MS + 1);
            pause.go_on.notify_one();
        }
    };
    let (accepted, ()) = tokio::join!(accepts, slow);
    accepted.unwrap();
    assert_eq!(status(&away).await, Status::Missing);
}

#[tokio::test]
async fn spec_acctkey_027_a_record_nobody_here_can_read_does_not_stop_the_code() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let mut history = cloud.service.history(&laptop.account);
    history.last_mut().unwrap().revision += 1;
    cloud.service.replace_account(&laptop.account, history);
    let refused = laptop.keys().status().await;
    assert_eq!(refused.err(), Some(AccountKeyProblem::NotTrusted));
    let held = version_of(&laptop);
    assert_eq!(held, 1);
    takes_back(&laptop, "code 1").await.unwrap();
    assert_eq!(version_of(&laptop), 2);
    rests(&laptop).await;
    assert_eq!(status(&phone).await, Status::Missing);
}

#[tokio::test]
async fn spec_acctkey_027_a_replacement_the_service_calls_approved_is_not_gone_on_from() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let mut thief = Thief::with(&cloud, &phone);
    let newest = now(&cloud);
    thief.replaces(&phone, &newest, (1, None)).await;
    let theirs = Box::new(thief.record.clone());
    laptop.directory.tell(Lie::ApprovedAccountKey(theirs));
    assert_eq!(
        takes_back(&laptop, "code 1").await,
        Err(AccountKeyProblem::NotTrusted)
    );
    laptop.directory.tell(Lie::None);
    takes_back(&laptop, "code 1").await.unwrap();
    assert_eq!(now(&cloud).public_key.follows.unwrap().version, 1);
}

#[tokio::test]
async fn spec_acctkey_026_a_place_that_does_not_open_makes_a_device_ask() {
    for changes_the_half in [false, true] {
        let cloud = Cloud::new();
        let (laptop, desktop, phone) = stolen(&cloud).await;
        new_code(&laptop, 9, Some("code 1")).await.unwrap();
        phone.keys().status().await.unwrap();
        writes_again(&phone, &cloud, |draft| {
            let mut record = AccountKey {
                locks: std::mem::take(&mut draft.locks),
                ..now(&cloud)
            };
            spoils_the_lock_of(&mut record, &desktop.name, changes_the_half);
            draft.locks = record.locks;
        })
        .await;
        assert_eq!(status(&desktop).await, Status::Replaced { version: 2 });
        assert_eq!(version_of(&desktop), 1);
        accepts(&desktop, 2).await.unwrap();
        assert_eq!(status(&desktop).await, Status::Missing);
        lets_in(&laptop, &desktop).await;
        assert_eq!(desktop.secret(), laptop.secret());
    }
}

#[tokio::test]
async fn spec_acctkey_026_only_the_codes_own_signature_counts() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let thief = Thief::with(&cloud, &phone);
    let (request, _) = thief.next(&now(&cloud), (1, Some(66)));
    assert!(phone.directory.save_account_key(&request).await.is_err());
    support::stores_unchecked(&cloud, &laptop.account, request);
    assert_eq!(status(&laptop).await, Status::Replaced { version: 2 });
    assert_eq!(version_of(&laptop), 1);
}

#[tokio::test]
async fn spec_acctkey_025_the_code_never_changes_within_a_version() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let mut draft = Draft::of(&now(&cloud));
    for lock in &mut draft.locks {
        if let AccountKeyHolder::Recovery { sealing } = &mut lock.holder {
            *sealing = to_text(&support::half(66));
        }
    }
    let id = nessa_cloud_sealing::random_id(&OsEntropy, "request_").unwrap();
    let request = draft.sign(id, &KeyPairs::of(&secret_of(&phone)).unwrap());
    let request = request.unwrap();
    assert!(phone.directory.save_account_key(&request).await.is_err());
    support::stores_unchecked(&cloud, &laptop.account, request);
    let refused = laptop.keys().status().await;
    assert_eq!(refused.err(), Some(AccountKeyProblem::NotTrusted));
}

#[tokio::test]
async fn spec_acctkey_027_servers_turned_on_by_a_thief_do_not_come_back_with_the_key() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    writes_again(&phone, &cloud, |draft| {
        draft.server_access = ServerAccess::On;
    })
    .await;
    a_thief_replaces(&cloud, &phone).await;
    assert_eq!(now(&cloud).server_access, ServerAccess::On);
    takes_back(&laptop, "code 1").await.unwrap();
    assert_eq!(now(&cloud).server_access, ServerAccess::Off);
}

async fn alone_without_the_first_key(cloud: &Cloud, id: &str) -> (Device, Device, Device) {
    let (laptop, desktop, phone) = stolen(cloud).await;
    let key = laptop.key(id).await.unwrap();
    cloud.copies.put("report", &key, 1);
    new_code(&laptop, 9, Some("code 1")).await.unwrap();
    phone.keys().status().await.unwrap();
    writes_again(&phone, cloud, |draft| {
        draft.earlier[0].locked = draft.locks[0].locked.clone();
    })
    .await;
    let new = cloud.device(1, 6, None);
    takes_back(&new, "code 9").await.unwrap();
    assert!(new.keys().keep_up().await.is_err());
    (new, desktop, phone)
}

#[tokio::test]
async fn spec_acctkey_030_what_is_gone_for_good_stops_no_device_let_in_later() {
    let cloud = Cloud::new();
    let id = key_id();
    let (new, desktop, phone) = alone_without_the_first_key(&cloud, &id).await;
    let keys = new.keys();
    keys.remove_device(order(keys), &phone.name, Some("code 9"))
        .await
        .unwrap();
    rests(&new).await;
    assert_eq!(status(&desktop).await, Status::Missing);
    lets_in(&new, &desktop).await;
    let keeps = &desktop.copies.keeps;
    keeps.lock().unwrap().push("report".to_owned());
    rests(&desktop).await;
    assert_eq!(status(&desktop).await, Status::Ready);
    let newest = cloud.service.versions(&id).pop().unwrap();
    let copy = cloud.copies.stored.lock().unwrap()["report"].1.clone();
    assert_eq!(copy.key_version, newest.key.version);
}

#[tokio::test]
async fn spec_acctkey_030_what_is_gone_for_good_is_known_after_a_lost_answer() {
    for removes in [false, true] {
        let cloud = Cloud::new();
        let id = key_id();
        let (mut new, _, phone) = alone_without_the_first_key(&cloud, &id).await;
        if !removes {
            a_thief_replaces(&cloud, &phone).await;
            assert_eq!(status(&new).await, Status::Replaced { version: 3 });
        }
        let (meddler, keys) = support::meddler::Meddler::over(&new);
        let pause = meddler.stop("save", 1);
        let changes = async {
            if removes {
                let device = &phone.name;
                keys.remove_device(order(&keys), device, Some("code 9"))
                    .await
            } else {
                keys.recover(order(&keys), "code 9").await
            }
        };
        let loses = async {
            pause.reached.notified().await;
            new.directory
                .fail_next([Fault::AnswerLost, Fault::AnswerLost]);
            pause.go_on.notify_one();
        };
        let (changed, ()) = tokio::join!(changes, loses);
        assert!(changed.is_err());
        new.restart();
        rests(&new).await;
        assert_eq!(status(&new).await, Status::Ready);
        assert_eq!(status(&phone).await, Status::Missing);
    }
}

#[tokio::test]
async fn spec_acctkey_030_a_key_that_was_put_back_still_counts_for_what_it_signed() {
    let cloud = Cloud::new();
    let (laptop, _, phone) = stolen(&cloud).await;
    let id = key_id();
    let key = laptop.key(&id).await.unwrap();
    cloud.copies.put("report", &key, 1);
    let contents = format!("sha256:{}", "cd".repeat(32));
    let copy = UnsignedCopy {
        gateway: "gateway",
        artifact: "report",
        revision: 1,
        key: &key.key,
        details: "AAAA",
        contents: &contents,
    };
    let signed = laptop.keys().sign_copy(copy).await.unwrap();
    new_code(&laptop, 9, Some("code 1")).await.unwrap();
    cloud.copies.fail.store(true, Ordering::SeqCst);
    assert!(laptop.keys().keep_up().await.is_err());
    phone.keys().status().await.unwrap();
    writes_again(&phone, &cloud, |draft| {
        draft.earlier[0].locked = draft.locks[0].locked.clone();
    })
    .await;
    let tablet = cloud.device(1, 6, None);
    takes_back(&tablet, "code 9").await.unwrap();
    rests(&tablet).await;
    sets_servers(&laptop, true).await;
    assert_eq!(status(&tablet).await, Status::Changing);
    let is_signed = tablet.keys().copy_is_signed(&laptop.account, copy, &signed);
    assert_eq!(is_signed.await, Ok(true));
    cloud.copies.fail.store(false, Ordering::SeqCst);
    rests(&tablet).await;
    assert_eq!(status(&tablet).await, Status::Ready);
    let stored = cloud.copies.stored.lock().unwrap()["report"].1.clone();
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(stored.key_version, newest.key.version);
    let is_signed = tablet.keys().copy_is_signed(&laptop.account, copy, &signed);
    assert_eq!(is_signed.await, Err(AccountKeyProblem::KeyChanging));
}

async fn a_thief_at_random(seed: u64) -> usize {
    let dice = Dice::new(seed);
    let cloud = Cloud::new();
    let (laptop, desktop, phone) = stolen(&cloud).await;
    let mut mine = [laptop, desktop];
    let mut thief = Thief::with(&cloud, &phone);
    let (mut their_code, mut replaced) = (1, 0);
    let mut made = Vec::new();
    let mut said = format!("seed {seed}");
    for _ in 0..14 {
        let one = &mut mine[dice.below(2)];
        let what = dice.below(10);
        said += &format!(" {}{what}", one.name.chars().last().unwrap());
        match what {
            0..=2 => {
                let id = key_id();
                if one.key(&id).await.is_ok() {
                    made.push(id);
                }
            }
            3 => {
                let _ = one.keys().keep_up().await;
            }
            4 => one.restart(),
            5 | 6 => {
                let newest = now(&cloud);
                let code = 60 + replaced;
                let old = (their_code >= 60).then_some(their_code);
                let (request, next) = thief.next(&newest, (code, old));
                if let Ok(record) = phone.directory.save_account_key(&request).await {
                    (thief.record, thief.secret, their_code) = (record, next, code);
                    replaced += 1;
                }
            }
            7 => {
                if let Ok(Status::Replaced { version }) =
                    one.keys().status().await.map(|view| view.status)
                {
                    let _ = accepts(one, version).await;
                }
            }
            _ => {
                let _ = takes_back(one, "code 1").await;
            }
        }
    }
    let [laptop, desktop] = &mine;
    let back = takes_back(laptop, "code 1").await;
    assert!(
        matches!(back, Ok(()) | Err(AccountKeyProblem::AlreadyExists)),
        "{said}: {back:?}"
    );
    rests(laptop).await;
    assert_eq!(status(laptop).await, Status::Ready, "{said}");
    if matches!(
        status(desktop).await,
        Status::Missing | Status::Replaced { .. }
    ) {
        said += &format!(" {:?}", status(desktop).await);
        lets_in(laptop, desktop).await;
    }
    rests(desktop).await;
    assert_eq!(status(desktop).await, Status::Ready, "{said}");
    assert_eq!(laptop.vault.code().unwrap().halves, halves(1), "{said}");
    for id in &made {
        let here = opens(laptop, &laptop.account, id).await;
        assert!(here.is_ok(), "{said}: {id} {here:?}");
        assert_eq!(opens(desktop, &desktop.account, id).await, here, "{said}");
    }
    if replaced > 0 {
        let (request, _) = thief.next(&now(&cloud), (99, Some(their_code)));
        let again = phone.directory.save_account_key(&request).await;
        assert!(again.is_err(), "{said}: the thief is still in");
        assert_ne!(
            secret_of(laptop).expose(),
            thief.secret.expose(),
            "{said}: the thief has the key"
        );
    }
    usize::from(replaced)
}

#[tokio::test]
async fn spec_acctkey_027_at_random_the_code_always_gets_the_key_back() {
    let mut replaced = 0;
    for seed in seeds(40) {
        replaced += a_thief_at_random(seed).await;
    }
    assert!(replaced > 0);
}
