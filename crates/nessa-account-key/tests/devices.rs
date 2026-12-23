mod support;

use nessa_account_key::application::{Action, Outcome, Status};
use nessa_account_key::domain::{
    device_lock, with_device, AccountKeyProblem, DeviceCard, Draft, Introducer,
};
use nessa_account_key::infrastructure::stand_in::keys_of;
use nessa_cloud_contract::{AccountKey, AccountKeyHolder, AccountKeyLock, DeviceIntroduction};
use nessa_cloud_sealing::{from_text_32, signing_half, to_text, AccountKeys as KeyPairs};
use support::{
    account, device, half, lets_in, meddler::Meddler, numbers, order, Cloud, Device, OsEntropy,
};

fn now(cloud: &Cloud) -> AccountKey {
    cloud.service.history(&account(1)).pop().unwrap()
}

fn names(record: &AccountKey) -> Vec<String> {
    let mut names: Vec<_> = record
        .locks
        .iter()
        .filter_map(|lock| match &lock.holder {
            AccountKeyHolder::Device { device, .. } => Some(device.clone()),
            _ => None,
        })
        .collect();
    names.sort();
    names
}

fn lock_of<'a>(record: &'a mut AccountKey, name: &str) -> &'a mut AccountKeyLock {
    record
        .locks
        .iter_mut()
        .find(|lock| {
            matches!(&lock.holder, AccountKeyHolder::Device { device, .. } if device == name)
        })
        .unwrap()
}

fn introducers(record: &mut AccountKey, name: &str) -> Vec<[u8; 32]> {
    match &lock_of(record, name).holder {
        AccountKeyHolder::Device { introductions, .. } => introductions
            .iter()
            .map(|one| from_text_32(&one.by).unwrap())
            .collect(),
        _ => unreachable!(),
    }
}

fn signs_as(one: &Device) -> [u8; 32] {
    signing_half(&keys_of(&one.name).signing)
}

fn introduced_by(one: &Device, card: &DeviceCard) -> DeviceIntroduction {
    let kept = one.vault.kept(&one.account);
    Introducer {
        account: &one.account,
        device: &one.name,
        signing: &keys_of(&one.name).signing,
        compared: &kept.compared,
    }
    .introduces(card)
}

fn writes(cloud: &Cloud, thief: &Device, draft: Draft) {
    let secret = thief.vault.kept(&thief.account).held.unwrap().key.secret;
    let request = draft
        .sign(
            "request_00000000000000000000000000000009".to_owned(),
            &KeyPairs::of(&secret).unwrap(),
        )
        .unwrap();
    support::stores_unchecked(cloud, &thief.account, request);
}

async fn removes(on: &Device, name: &str) {
    on.keys()
        .remove_device(order(on.keys()), name, Some("code 1"))
        .await
        .unwrap();
}

fn left_out(on: &Device) -> Vec<(Vec<String>, Outcome)> {
    on.audit
        .records
        .lock()
        .unwrap()
        .iter()
        .filter_map(|record| match &record.action {
            Action::LeaveOutDevices { devices } => Some((devices.clone(), record.outcome)),
            _ => None,
        })
        .collect()
}

async fn recovers(cloud: &Cloud, number: u8) -> Device {
    let one = cloud.device(1, number, None);
    one.keys()
        .recover(order(one.keys()), "code 1")
        .await
        .unwrap();
    one.keys().keep_up().await.unwrap();
    one
}

#[tokio::test]
async fn spec_acctkey_024_devices_learn_of_each_other_through_the_one_that_let_them_in() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let tablet = cloud.next_device(&laptop, 3).await;
    let phone = cloud.next_device(&laptop, 4).await;
    removes(&desktop, &phone.name).await;
    assert_eq!(
        names(&now(&cloud)),
        [&laptop.name, &desktop.name, &tablet.name].map(Clone::clone)
    );
    assert_eq!(left_out(&desktop), []);
    tablet.keys().keep_up().await.unwrap();
    assert_eq!(tablet.keys().status().await.unwrap().status, Status::Ready);
    assert_eq!(tablet.secret(), desktop.secret());
}

#[tokio::test]
async fn spec_acctkey_024_a_lock_somebody_changed_is_not_trusted() {
    for changed in 0..3 {
        let cloud = Cloud::new();
        let laptop = cloud.first_device(1, 1, 1).await;
        let desktop = cloud.next_device(&laptop, 2).await;
        let thief = cloud.next_device(&laptop, 3).await;
        let mut record = now(&cloud);
        let lock = lock_of(&mut record, &desktop.name);
        let AccountKeyHolder::Device {
            device: name,
            sealing,
            signing,
            ..
        } = &mut lock.holder
        else {
            unreachable!()
        };
        let mut expected = vec![laptop.name.clone()];
        match changed {
            0 => *sealing = to_text(&half(9)),
            1 => *signing = to_text(&signs_as(&thief)),
            _ => *name = device(9),
        }
        writes(&cloud, &thief, Draft::of(&record));
        removes(&laptop, &thief.name).await;
        assert_eq!(names(&now(&cloud)), expected, "{changed}");
        let mut gone = vec![desktop.name.clone()];
        if changed == 2 {
            gone.insert(0, device(9));
        }
        assert_eq!(
            left_out(&laptop),
            [(gone.clone(), Outcome::Requested), (gone, Outcome::Done)]
        );
        lets_in(&laptop, &desktop).await;
        expected.push(desktop.name.clone());
        assert_eq!(names(&now(&cloud)), expected);
    }
}

#[tokio::test]
async fn spec_acctkey_025_a_stolen_devices_own_devices_leave_with_it() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let thief = cloud.next_device(&laptop, 3).await;
    let theirs = DeviceCard {
        device: device(9),
        sealing: half(9),
        signing: signs_as(&thief),
    };
    let secret = thief.vault.kept(&thief.account).held.unwrap().key.secret;
    let introductions = vec![introduced_by(&thief, &theirs)];
    let draft = with_device(&OsEntropy, &now(&cloud), &secret, &theirs, introductions).unwrap();
    writes(&cloud, &thief, draft);
    let tablet = cloud.next_device(&desktop, 4).await;
    let phone = cloud.next_device(&laptop, 5).await;
    assert!(names(&now(&cloud)).contains(&theirs.device));
    removes(&laptop, &thief.name).await;
    assert_eq!(
        names(&now(&cloud)),
        [&laptop.name, &desktop.name, &tablet.name, &phone.name].map(Clone::clone)
    );
}

#[tokio::test]
async fn spec_acctkey_025_a_comparison_ends_when_the_device_is_removed_anywhere() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let lost = cloud.next_device(&laptop, 3).await;
    let thief = cloud.next_device(&laptop, 4).await;
    let card = keys_of(&lost.name).card(&lost.name).unwrap();
    let before = introduced_by(&laptop, &card);
    removes(&desktop, &lost.name).await;
    laptop.keys().keep_up().await.unwrap();
    thief.keys().keep_up().await.unwrap();
    let secret = thief.vault.kept(&thief.account).held.unwrap().key.secret;
    let introductions = vec![before, introduced_by(&lost, &card)];
    let draft = with_device(&OsEntropy, &now(&cloud), &secret, &card, introductions).unwrap();
    writes(&cloud, &thief, draft);
    assert!(names(&now(&cloud)).contains(&lost.name));
    removes(&laptop, &thief.name).await;
    assert_eq!(names(&now(&cloud)), [laptop.name, desktop.name]);
}

#[tokio::test]
async fn spec_acctkey_024_a_comparison_stays_when_another_device_writes_first() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 2).await;
    let desktop = cloud.device(1, 3, None);
    let (approval, here, there) = numbers(&laptop, &desktop).await;
    desktop
        .keys()
        .confirm_number(order(desktop.keys()), &approval, &there)
        .await
        .unwrap();
    let (service, keys) = Meddler::over(&laptop);
    let pause = service.stop("save", 1);
    let (yes, ()) = tokio::join!(keys.let_in(order(&keys), &approval, &here), async {
        pause.reached.notified().await;
        recovers(&cloud, 4).await;
        pause.go_on.notify_one();
    });
    yes.unwrap();
    assert!(introducers(&mut now(&cloud), &desktop.name).contains(&signs_as(&laptop)));
    removes(&laptop, &phone.name).await;
    assert_eq!(names(&now(&cloud)), [laptop.name, desktop.name]);
}

#[tokio::test]
async fn spec_acctkey_025_nobody_passes_on_a_device_they_only_heard_of() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let tablet = cloud.next_device(&desktop, 3).await;
    let _phone = cloud.next_device(&laptop, 4).await;
    let mut record = now(&cloud);
    let mut by = introducers(&mut record, &tablet.name);
    by.sort_unstable();
    assert!(by.contains(&signs_as(&desktop)));
    assert!(!by.contains(&signs_as(&laptop)));
    removes(&laptop, &desktop.name).await;
    assert!(!names(&now(&cloud)).contains(&tablet.name));
    assert_eq!(left_out(&laptop)[0].0, [tablet.name]);
}

#[tokio::test]
async fn spec_acctkey_025_a_device_the_remover_does_not_know_is_let_in_again() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 2).await;
    let desktop = recovers(&cloud, 3).await;
    removes(&laptop, &phone.name).await;
    assert_eq!(names(&now(&cloud)), std::slice::from_ref(&laptop.name));
    assert_eq!(
        left_out(&laptop),
        [
            (vec![desktop.name.clone()], Outcome::Requested),
            (vec![desktop.name.clone()], Outcome::Done)
        ]
    );
    lets_in(&laptop, &desktop).await;
    desktop.keys().keep_up().await.unwrap();
    assert_eq!(desktop.secret(), laptop.secret());
    let tablet = cloud.next_device(&laptop, 4).await;
    removes(&laptop, &tablet.name).await;
    assert_eq!(names(&now(&cloud)), [laptop.name, desktop.name]);
}

#[tokio::test]
async fn spec_acctkey_025_turning_servers_off_keeps_every_device() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = recovers(&cloud, 2).await;
    for on in [true, false] {
        laptop
            .keys()
            .set_server_access(order(laptop.keys()), on)
            .await
            .unwrap();
        laptop.keys().keep_up().await.unwrap();
    }
    assert_eq!(now(&cloud).public_key.version, 1);
    assert_eq!(names(&now(&cloud)), [laptop.name, desktop.name]);
}

#[tokio::test]
async fn spec_acctkey_025_a_device_that_hides_itself_can_still_be_removed() {
    for restarts in [false, true] {
        let cloud = Cloud::new();
        let mut laptop = cloud.first_device(1, 1, 1).await;
        let desktop = cloud.next_device(&laptop, 2).await;
        let thief = cloud.next_device(&laptop, 3).await;
        let mut draft = Draft::of(&now(&cloud));
        draft.locks.retain(|lock| {
            !matches!(&lock.holder, AccountKeyHolder::Device { device, .. } if *device != laptop.name)
        });
        writes(&cloud, &thief, draft);
        assert_eq!(names(&now(&cloud)), std::slice::from_ref(&laptop.name));
        laptop.keys().keep_up().await.unwrap();
        if restarts {
            laptop.restart();
            laptop.keys().keep_up().await.unwrap();
        }
        let listed = laptop.keys().devices(&order(laptop.keys())).await.unwrap();
        assert!(listed.iter().any(|one| one.device == thief.name));
        removes(&laptop, &thief.name).await;
        assert_eq!(now(&cloud).public_key.version, 2);
        assert_ne!(laptop.secret(), thief.secret());
        assert_eq!(left_out(&laptop)[0].0, std::slice::from_ref(&desktop.name));
        let listed = laptop.keys().devices(&order(laptop.keys())).await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(
            laptop
                .keys()
                .remove_device(order(laptop.keys()), &thief.name, Some("code 1"))
                .await,
            Err(AccountKeyProblem::DeviceNotFound)
        );
    }
}

#[tokio::test]
async fn spec_acctkey_025_a_second_lock_for_one_device_is_refused() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let thief = cloud.next_device(&laptop, 2).await;
    let mut record = now(&cloud);
    let theirs = DeviceCard {
        device: laptop.name.clone(),
        sealing: half(9),
        signing: signs_as(&thief),
    };
    let secret = thief.vault.kept(&thief.account).held.unwrap().key.secret;
    let second = device_lock(&OsEntropy, &account(1), 1, &secret, &theirs, Vec::new()).unwrap();
    record.locks.push(second);
    let request = Draft::of(&record)
        .sign(
            "request_00000000000000000000000000000009".to_owned(),
            &KeyPairs::of(&secret).unwrap(),
        )
        .unwrap();
    record.revision += 1;
    record.locks = request.locks;
    record.signature = request.signature;
    cloud.service.replace_account(&account(1), vec![record]);
    assert_eq!(
        laptop
            .keys()
            .remove_device(order(laptop.keys()), &thief.name, Some("code 1"))
            .await,
        Err(AccountKeyProblem::NotTrusted)
    );
    assert_eq!(cloud.service.history(&account(1)).len(), 1);
}

#[tokio::test]
async fn spec_acctkey_025_a_device_that_removes_itself_says_who_else_was_left_out() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let stranger = recovers(&cloud, 3).await;
    removes(&laptop, &laptop.name).await;
    assert_eq!(names(&now(&cloud)), [desktop.name]);
    assert_eq!(
        left_out(&laptop),
        [
            (vec![stranger.name.clone()], Outcome::Requested),
            (vec![stranger.name], Outcome::Done)
        ]
    );
}

#[tokio::test]
async fn spec_acctkey_025_a_device_that_knows_no_other_cannot_remove_itself() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let stranger = recovers(&cloud, 2).await;
    let before = now(&cloud);
    for one in [&laptop, &stranger] {
        assert_eq!(
            one.keys()
                .remove_device(order(one.keys()), &one.name, None)
                .await,
            Err(AccountKeyProblem::LastDevice)
        );
    }
    assert_eq!(now(&cloud), before);
}
