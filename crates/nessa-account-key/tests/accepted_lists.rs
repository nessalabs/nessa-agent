mod support;

use std::sync::atomic::Ordering;
use std::sync::Arc;

use nessa_account_key::application::{
    Action, AuditRecord, Initiator, KeyDirectory, KeySeen, KeysSeen, SeenKey,
};
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_account_key::infrastructure::stand_in::{Lie, Pause};
use nessa_cloud_contract::{ArtifactKey, KeyHolder, KeyRef, KeyUse, LockedKey};
use nessa_cloud_sealing::{
    artifact_key_statement, lock_artifact_key, open_artifact_key, to_text, AccountKeys as KeyPairs,
    ArtifactKeyLock, ArtifactSecret,
};
use support::{by_person, meddler::Meddler, numbers, order, order_by, Cloud, Device, OsEntropy};

fn names(holders: &[LockedKey], person: &str) -> bool {
    holders
        .iter()
        .any(|one| matches!(&one.holder, KeyHolder::Account { account, .. } if account == person))
}

fn opens(who: &Device, record: &ArtifactKey) -> bool {
    let keys = KeyPairs::of(&who.vault.kept(&who.account).held.unwrap().key.secret).unwrap();
    record.holders.iter().any(|one| {
        let KeyHolder::Account {
            account,
            account_key_version,
            ..
        } = &one.holder
        else {
            return false;
        };
        *account == who.account
            && open_artifact_key(
                keys.sealing_secret(),
                ArtifactKeyLock {
                    key: &record.key,
                    owner: &record.owner,
                    account,
                    account_key_version: *account_key_version,
                },
                &one.locked,
            )
            .is_ok()
    })
}

fn newest_revision(cloud: &Cloud, who: &Device) -> u64 {
    cloud.service.history(&who.account).last().unwrap().revision
}

#[tokio::test]
async fn spec_acctkey_023_off_is_written_also_after_the_service_said_that_something_changed() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    laptop.new_key().await;
    let (service, keys) = Meddler::over(&laptop);
    cloud.service.hold_back_saves(true);
    assert!(keys.set_server_access(order(&keys), true).await.is_err());
    cloud.service.hold_back_saves(false);
    let on = cloud.service.held_back().pop().unwrap();
    let current = newest_revision(&cloud, &laptop);
    *service.refuses_a_save_for.lock().unwrap() = Some(current);
    let off = keys.set_server_access(order(&keys), false).await;
    assert_eq!(off, Ok(()));
    let mut history = cloud.service.history(&laptop.account);
    history.push(on);
    cloud.service.replace_account(&laptop.account, history);
    let _ = keys.keep_up().await;
    assert_eq!(laptop.directory.server_locks(), 0);
}

#[tokio::test]
async fn spec_acctkey_023_off_is_written_also_when_another_device_changed_something_first() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    laptop.new_key().await;
    let (service, keys) = Meddler::over(&laptop);
    let pause = service.stop("save", 1);
    let (off, ()) = tokio::join!(keys.set_server_access(order(&keys), false), async {
        pause.reached.notified().await;
        desktop.vault.new_code(9);
        desktop.keys().keep_up().await.unwrap();
        cloud.service.hold_back_saves(true);
        assert!(desktop
            .keys()
            .set_server_access(order(desktop.keys()), true)
            .await
            .is_err());
        cloud.service.hold_back_saves(false);
        pause.go_on.notify_one();
    });
    off.unwrap();
    let mut history = cloud.service.history(&laptop.account);
    history.push(cloud.service.held_back().pop().unwrap());
    cloud.service.replace_account(&laptop.account, history);
    let _ = keys.keep_up().await;
    assert_eq!(
        laptop.directory.server_locks(),
        0,
        "keys went to the servers after off"
    );
}

#[tokio::test]
async fn spec_acctkey_023_a_removal_is_written_also_after_something_changed() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.device(1, 2, None);
    let (approval, here, there) = numbers(&laptop, &phone).await;
    phone
        .keys()
        .confirm_number(order(phone.keys()), &approval, &there)
        .await
        .unwrap();
    let (service, keys) = Meddler::over(&laptop);
    cloud.service.hold_back_saves(true);
    assert!(keys.let_in(order(&keys), &approval, &here).await.is_err());
    cloud.service.hold_back_saves(false);
    let yes = cloud.service.held_back().pop().unwrap();
    let current = newest_revision(&cloud, &laptop);
    *service.refuses_a_save_for.lock().unwrap() = Some(current);
    let out = keys
        .remove_device(order(&keys), &phone.name, Some("code 1"))
        .await;
    assert_eq!(out, Ok(()));
    let mut history = cloud.service.history(&laptop.account);
    history.push(yes);
    cloud.service.replace_account(&laptop.account, history);
    phone.keys().status().await.unwrap();
    let _ = keys.status().await;
    assert_ne!(phone.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_acctkey_017_taking_a_person_off_is_written_also_when_the_list_does_not_name_them() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    *service.holds_changes.lock().unwrap() = true;
    let shared = keys
        .share_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await;
    assert!(shared.is_err());
    *service.holds_changes.lock().unwrap() = false;
    keys.stop_sharing_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .unwrap();
    let (key, late) = service.held.lock().unwrap().pop().unwrap();
    let landed = service.inner.change_artifact_key(&key, &late).await;
    assert!(matches!(landed, Err(KeyServiceProblem::Changed { .. })));
    assert!(keys.people_with_key(&id).await.unwrap().is_empty());
}

#[tokio::test]
async fn spec_acctkey_017_another_list_in_the_place_of_an_accepted_one_is_refused() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .unwrap();
    *service.holds_changes.lock().unwrap() = true;
    assert!(keys
        .share_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .is_err());
    *service.holds_changes.lock().unwrap() = false;
    keys.stop_sharing_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .unwrap();
    let now = cloud.service.versions(&id).pop().unwrap();
    let landed = service.held_change_on(&now);
    assert_eq!(
        (landed.revision, landed.key.version),
        (now.revision, now.key.version)
    );
    laptop.directory.tell(Lie::ArtifactKey(Box::new(landed)));
    let people = keys.people_with_key(&id).await;
    assert!(people.is_err(), "the person taken off is back: {people:?}");
}

#[tokio::test]
async fn spec_acctkey_017_a_run_never_goes_on_from_an_older_list() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .unwrap();
    let old = cloud.service.versions(&id).pop().unwrap();
    keys.stop_sharing_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .unwrap();
    keys.remove_device(order(&keys), &phone.name, Some("code 1"))
        .await
        .unwrap();
    *service.named_version.lock().unwrap() = Some(old);
    *service.takes_any_new_version.lock().unwrap() = true;
    let _ = keys.keep_up().await;
    let sent = service.made.lock().unwrap().clone();
    assert!(!sent.is_empty());
    let new = &sent[0];
    assert!(
        !names(&new.holders, &friend.account) && !opens(&friend, new),
        "version {} is locked for the person who was taken off",
        new.key.version
    );
}

fn forged(
    cloud: &Cloud,
    id: &str,
    version: u32,
    thief: &Device,
    mallory: &Device,
    made_for: KeyUse,
) -> (ArtifactKey, ArtifactSecret) {
    let theirs = KeyPairs::of(&thief.vault.kept(&thief.account).held.unwrap().key.secret).unwrap();
    let malls = cloud
        .service
        .history(&mallory.account)
        .pop()
        .unwrap()
        .public_key;
    let key = KeyRef {
        key: id.to_owned(),
        version,
    };
    let secret = ArtifactSecret::random(&OsEntropy).unwrap();
    let mall_half = nessa_cloud_sealing::from_text_32(&malls.sealing).unwrap();
    let lock = |account: &str, half: &[u8; 32]| {
        lock_artifact_key(
            &OsEntropy,
            &secret,
            ArtifactKeyLock {
                key: &key,
                owner: &thief.account,
                account,
                account_key_version: 1,
            },
            half,
        )
        .unwrap()
    };
    let halves = theirs.halves();
    let holders = vec![
        LockedKey {
            holder: KeyHolder::Account {
                account: thief.account.clone(),
                account_key_version: 1,
                sealing: to_text(&halves.sealing),
                signing: to_text(&halves.signing),
            },
            locked: lock(&thief.account, &halves.sealing),
        },
        LockedKey {
            holder: KeyHolder::Account {
                account: mallory.account.clone(),
                account_key_version: 1,
                sealing: malls.sealing.clone(),
                signing: malls.signing.clone(),
            },
            locked: lock(&mallory.account, &mall_half),
        },
    ];
    let statement = artifact_key_statement(&thief.account, &key, made_for, 1, &holders).unwrap();
    let signature = to_text(&theirs.sign(&statement));
    let record = ArtifactKey {
        owner: thief.account.clone(),
        r#use: made_for,
        key,
        revision: 1,
        holders,
        signature,
    };
    (record, secret)
}

#[tokio::test]
async fn spec_acctkey_021_a_removed_device_can_not_add_a_person_to_a_key() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let thief = cloud.next_device(&laptop, 2).await;
    let mallory = cloud.first_device(7, 7, 7).await;
    let id = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    keys.remove_device(order(&keys), &thief.name, Some("code 1"))
        .await
        .unwrap();
    keys.keep_up().await.unwrap();
    assert_eq!(
        laptop.vault.kept(&laptop.account).settled.unwrap().version,
        2
    );
    service.made.lock().unwrap().clear();
    laptop.vault.has_seen_no_lists();
    let (list, _) = forged(&cloud, &id, 3, &thief, &mallory, KeyUse::Copy);
    laptop.directory.tell(Lie::ArtifactKey(Box::new(list)));
    *service.takes_any_new_version.lock().unwrap() = true;
    let asked = keys
        .open_artifact_key(&laptop.account, &id, KeyUse::Copy, None)
        .await;
    assert!(asked.is_err());
    let people = keys.people_with_key(&id).await;
    assert_eq!(people, Err(AccountKeyProblem::KeyChanging));
    let _ = keys.keep_up().await;
    let sent = service.made.lock().unwrap().clone();
    assert!(
        sent.iter().all(|one| !opens(&mallory, one)),
        "the owner's device locked version {} of the key for a person the removed device named",
        sent[0].key.version
    );
}

#[tokio::test]
async fn spec_acctkey_021_a_list_of_a_removed_device_does_not_block_the_real_key() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let thief = cloud.next_device(&laptop, 2).await;
    let mallory = cloud.first_device(7, 7, 7).await;
    let id = laptop.new_key().await.key.key;
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &thief.name, Some("code 1"))
        .await
        .unwrap();
    laptop.keys().keep_up().await.unwrap();
    laptop.key(&id).await.unwrap();
    let (list, _) = forged(&cloud, &id, u32::MAX, &thief, &mallory, KeyUse::Copy);
    laptop.vault.has_seen_no_lists();
    laptop.directory.tell(Lie::ArtifactKey(Box::new(list)));
    let _ = laptop.key(&id).await;
    laptop.directory.tell(Lie::None);
    let after = laptop.key(&id).await;
    assert!(
        after.is_ok(),
        "one forged answer, and the honest one is refused: {:?}",
        after.err()
    );
}

#[tokio::test]
async fn spec_acctkey_021_a_named_version_of_a_removed_device_does_not_open() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let thief = cloud.next_device(&laptop, 2).await;
    let mallory = cloud.first_device(7, 7, 7).await;
    let id = laptop.new_key().await.key.key;
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &thief.name, Some("code 1"))
        .await
        .unwrap();
    laptop.keys().keep_up().await.unwrap();
    let (list, secret) = forged(&cloud, &id, 3, &thief, &mallory, KeyUse::Copy);
    laptop.directory.tell(Lie::ArtifactKey(Box::new(list)));
    let opened = laptop
        .keys()
        .open_artifact_key(&laptop.account, &id, KeyUse::Copy, Some(3))
        .await;
    assert!(
        opened
            .as_ref()
            .map_or(true, |one| one.secret.expose() != secret.expose()),
        "the owner's device hands out the removed device's key"
    );
}

#[tokio::test]
async fn spec_acctkey_017_a_persons_entry_never_goes_back_to_a_key_they_left() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let lost = cloud.next_device(&friend, 5).await;
    let id = laptop.new_key().await.key.key;
    desktop.keys().check_code(&friend.account).await.unwrap();
    let first = cloud
        .service
        .history(&friend.account)
        .pop()
        .unwrap()
        .public_key;
    friend
        .keys()
        .remove_device(order(friend.keys()), &lost.name, Some("code 2"))
        .await
        .unwrap();
    laptop
        .keys()
        .share_artifact_key(order_by(laptop.keys(), by_person()), &id, &friend.account)
        .await
        .unwrap();
    assert!(!opens(&lost, &cloud.service.versions(&id).pop().unwrap()));
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
        .await
        .unwrap();
    desktop.directory.tell(Lie::NewestPerson(Box::new(first)));
    let _ = desktop.keys().keep_up().await;
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert!(
        !opens(&lost, &newest),
        "version {} opens on the friend's removed device",
        newest.key.version
    );
}

#[tokio::test]
async fn spec_acctkey_018_late_work_of_the_person_before_does_not_take_back_that_the_key_is_ready()
{
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 2, 2).await;
    let id = laptop.new_key().await.key.key;
    laptop
        .vault
        .put_back(&friend.account, friend.vault.kept(&friend.account));
    let theirs = cloud.service.history(&friend.account).pop().unwrap();
    let (meddler, keys) = Meddler::over(&laptop);
    let ready = keys.ready();
    let pause = meddler.stop("artifact_key", 1);
    let (_, ()) = tokio::join!(
        keys.open_artifact_key(&laptop.account, &id, KeyUse::Copy, None),
        async {
            pause.reached.notified().await;
            laptop.becomes_at_next_read(&friend);
            let _ = laptop
                .directory
                .account_public_key(&friend.account, None)
                .await;
            laptop.directory.tell(Lie::AccountKey(Box::new(theirs)));
            keys.status().await.unwrap();
            assert_eq!(*ready.borrow(), Some(1));
            pause.go_on.notify_one();
        }
    );
    assert_eq!(
        *ready.borrow(),
        Some(1),
        "the friend's key is ready, waiting work is told it is gone"
    );
}

#[tokio::test]
async fn spec_acctkey_018_a_key_is_not_given_when_the_person_signs_out_while_the_list_is_noted() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 2, 2).await;
    let id = laptop.new_key().await.key.key;
    let pause = Arc::new(Pause::default());
    *laptop.vault.pause_seen.lock().unwrap() = Some(pause.clone());
    let keys = laptop.keys();
    let (given, ()) = tokio::join!(
        keys.artifact_key_for(order_by(keys, Initiator::Upkeep), &id, KeyUse::Copy),
        async {
            pause.reached.notified().await;
            laptop.becomes_at_next_read(&friend);
            let _ = laptop
                .directory
                .account_public_key(&friend.account, None)
                .await;
            pause.go_on.notify_one();
        }
    );
    assert_eq!(given.err(), Some(AccountKeyProblem::NotConnected));
}

#[tokio::test]
async fn spec_acctkey_017_a_person_stays_when_this_device_can_not_say_whether_they_still_read() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    laptop
        .keys()
        .share_artifact_key(
            order_by(laptop.keys(), Initiator::Upkeep),
            &id,
            &friend.account,
        )
        .await
        .unwrap();
    let shares = |one: &AuditRecord| matches!(one.action, Action::ShareArtifactKey { .. });
    let records = laptop.audit.records.lock().unwrap().clone();
    let share = records.iter().find(|one| shares(one)).unwrap();
    assert_eq!(share.initiator, Initiator::Upkeep);
    laptop.readers.not_known.store(true, Ordering::SeqCst);
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
        .await
        .unwrap();
    laptop.keys().keep_up().await.unwrap();
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(newest.key.version, 2);
    assert!(opens(&friend, &newest));
}

#[tokio::test]
async fn spec_acctkey_021_an_earlier_version_a_page_still_uses_keeps_opening() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let keys = laptop.keys();
    let id = format!("key_{:032x}", 77);
    let first = keys
        .artifact_key_for(order_by(keys, by_person()), &id, KeyUse::Page)
        .await
        .unwrap();
    cloud.service.use_versions(vec![first.key.clone()]);
    keys.remove_device(order(keys), &phone.name, Some("code 1"))
        .await
        .unwrap();
    keys.keep_up().await.unwrap();
    assert_eq!(cloud.service.versions(&id).len(), 2);
    let opened = keys
        .open_artifact_key(&laptop.account, &id, KeyUse::Page, Some(1))
        .await
        .unwrap();
    assert_eq!(opened.secret.expose(), first.secret.expose());
}

#[tokio::test]
async fn spec_acctkey_021_an_earlier_version_a_removed_device_signed_opens_only_for_a_page_in_use()
{
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let thief = cloud.next_device(&laptop, 2).await;
    let mallory = cloud.first_device(7, 7, 7).await;
    let copy = laptop.new_key().await.key.key;
    let page = format!("key_{:032x}", 78);
    let (service, keys) = Meddler::over(&laptop);
    keys.artifact_key_for(order_by(&keys, by_person()), &page, KeyUse::Page)
        .await
        .unwrap();
    keys.remove_device(order(&keys), &thief.name, Some("code 1"))
        .await
        .unwrap();
    keys.keep_up().await.unwrap();
    laptop.vault.has_seen_no_lists();
    let tells = |list| *service.named_version.lock().unwrap() = Some(list);
    tells(forged(&cloud, &copy, 1, &thief, &mallory, KeyUse::Copy).0);
    let opened = keys
        .open_artifact_key(&laptop.account, &copy, KeyUse::Copy, Some(1))
        .await;
    assert_eq!(opened.err(), Some(AccountKeyProblem::KeyChanging));
    laptop.vault.has_seen_no_lists();
    let (newest, _) = forged(&cloud, &page, 9, &thief, &mallory, KeyUse::Page);
    laptop.directory.tell(Lie::ArtifactKey(Box::new(newest)));
    tells(forged(&cloud, &page, 8, &thief, &mallory, KeyUse::Page).0);
    let opened = keys
        .open_artifact_key(&laptop.account, &page, KeyUse::Page, Some(8))
        .await;
    assert_eq!(opened.err(), Some(AccountKeyProblem::KeyChanging));
}

#[tokio::test]
async fn spec_acctkey_017_a_named_version_is_not_another_list_than_the_one_seen() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    *service.holds_changes.lock().unwrap() = true;
    let failed = keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account);
    assert!(failed.await.is_err());
    *service.holds_changes.lock().unwrap() = false;
    let shared = keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account);
    shared.await.unwrap();
    let theirs = friend.keys();
    let opens = async |version| {
        theirs
            .open_artifact_key(&laptop.account, &id, KeyUse::Copy, version)
            .await
    };
    opens(None).await.unwrap();
    opens(Some(1)).await.unwrap();
    let now = cloud.service.versions(&id).pop().unwrap();
    let another = service.held_change_on(&now);
    friend.directory.tell(Lie::ArtifactKey(Box::new(another)));
    assert_eq!(
        opens(Some(1)).await.err(),
        Some(KeyServiceProblem::Unavailable.into())
    );
}

#[tokio::test]
async fn spec_acctkey_017_a_change_is_not_done_when_another_list_was_seen_in_its_place() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    let pause = service.stop("change", 1);
    let (shared, ()) = tokio::join!(
        keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account),
        async {
            pause.reached.notified().await;
            let key = SeenKey {
                account: &laptop.account,
                owner: &laptop.account,
                key: &id,
            };
            let another = KeySeen {
                account_key_version: 1,
                version: 1,
                revision: 2,
                signature: "another".to_owned(),
            };
            laptop.vault.keep_the_newer(1, key, another).await.unwrap();
            pause.go_on.notify_one();
        }
    );
    assert_eq!(shared, Err(KeyServiceProblem::Unavailable.into()));
}

#[tokio::test]
async fn spec_acctkey_017_nobody_is_added_to_a_key_that_still_has_to_be_replaced() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    keys.remove_device(order(&keys), &phone.name, Some("code 1"))
        .await
        .unwrap();
    let shared = keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account);
    assert_eq!(shared.await, Err(AccountKeyProblem::KeyChanging));
    assert!(service.changes.lock().unwrap().is_empty());
}

#[tokio::test]
async fn spec_acctkey_017_a_newer_key_this_device_kept_is_not_given_up_for_the_one_on_the_list() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let lost = cloud.next_device(&friend, 5).await;
    let id = laptop.new_key().await.key.key;
    let shared = laptop.keys();
    let shared = shared.share_artifact_key(order_by(shared, by_person()), &id, &friend.account);
    shared.await.unwrap();
    let first = cloud.service.history(&friend.account).pop().unwrap();
    let theirs = friend.keys();
    theirs
        .remove_device(order(theirs), &lost.name, Some("code 2"))
        .await
        .unwrap();
    desktop.keys().check_code(&friend.account).await.unwrap();
    let mine = laptop.keys();
    mine.remove_device(order(mine), &phone.name, Some("code 1"))
        .await
        .unwrap();
    let old = Lie::NewestPerson(Box::new(first.public_key));
    desktop.directory.tell(old);
    let _ = desktop.keys().keep_up().await;
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert!(newest.key.version == 1 || !opens(&lost, &newest));
}

#[tokio::test]
async fn spec_acctkey_018_a_person_is_not_kept_after_signing_out_while_the_audit_was_written() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let vault = laptop.vault.clone();
    let sign_out = laptop.signs_out();
    *laptop.audit.at_next.lock().unwrap() = Some(Box::new(sign_out));
    let told = laptop.keys().check_code(&friend.account).await;
    assert_eq!(told.err(), Some(AccountKeyProblem::NotConnected));
    assert!(!vault.knows(&laptop.account, &friend.account));
}

#[tokio::test]
async fn spec_acctkey_009_a_key_another_device_replaced_meanwhile_is_not_replaced_again() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let id = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    keys.remove_device(order(&keys), &phone.name, Some("code 1"))
        .await
        .unwrap();
    let pause = service.stop("artifact_key", 2);
    let (_, ()) = tokio::join!(keys.keep_up(), async {
        pause.reached.notified().await;
        desktop.keys().keep_up().await.unwrap();
        pause.go_on.notify_one();
    });
    let _ = keys.keep_up().await;
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(newest.key.version, 2);
}

#[tokio::test]
async fn spec_acctkey_018_no_key_is_given_after_signing_out_or_locking_while_the_outcome_is_written(
) {
    for locks in [false, true] {
        let cloud = Cloud::new();
        let laptop = cloud.first_device(1, 1, 1).await;
        let friend = cloud.first_device(2, 4, 2).await;
        let id = laptop.new_key().await.key.key;
        laptop
            .keys()
            .share_artifact_key(order_by(laptop.keys(), by_person()), &id, &friend.account)
            .await
            .unwrap();
        let vault = friend.vault.clone();
        let sign_out = friend.signs_out();
        *friend.audit.at_end.lock().unwrap() = Some(Box::new(move || {
            if locks {
                vault.lock(true);
            } else {
                sign_out();
            }
        }));
        let opened = friend
            .keys()
            .open_artifact_key(&laptop.account, &id, KeyUse::Copy, Some(1))
            .await;
        let expected = if locks {
            AccountKeyProblem::VaultLocked
        } else {
            AccountKeyProblem::NotConnected
        };
        assert_eq!(opened.err(), Some(expected));
        assert!(friend.audit.at_end.lock().unwrap().is_none());
    }
}

#[tokio::test]
async fn spec_acctkey_017_a_list_opened_only_by_its_version_is_noted_too() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let another = cloud.first_device(3, 5, 3).await;
    let id = laptop.new_key().await.key.key;
    let keys = laptop.keys();
    let shares = async |with: &Device| {
        keys.share_artifact_key(order_by(keys, by_person()), &id, &with.account)
            .await
            .unwrap();
        cloud.service.versions(&id).pop().unwrap()
    };
    let older = shares(&friend).await;
    shares(&another).await;
    let opens = async || {
        friend
            .keys()
            .open_artifact_key(&laptop.account, &id, KeyUse::Copy, Some(1))
            .await
    };
    opens().await.unwrap();
    friend
        .directory
        .tell(Lie::ArtifactKey(Box::new(older.clone())));
    let expected = Some(KeyServiceProblem::Unavailable.into());
    assert_eq!(opens().await.err(), expected);
    friend.directory.tell(Lie::None);
    laptop.vault.has_seen_no_lists();
    let mine = async || {
        keys.open_artifact_key(&laptop.account, &id, KeyUse::Copy, Some(1))
            .await
    };
    mine().await.unwrap();
    laptop.directory.tell(Lie::ArtifactKey(Box::new(older)));
    assert_eq!(mine().await.err(), expected);
}
