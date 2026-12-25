mod support;

use std::sync::atomic::Ordering;
use std::sync::Arc;

use nessa_account_key::application::{KeyDirectory, KeySeen, KeysSeen, SeenKey, TypedCode, Upkept};
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_account_key::infrastructure::stand_in::{Lie, Pause};
use nessa_cloud_contract::{
    AccountPublicKey, ArtifactKey, FollowedKey, KeyHolder, KeyRef, KeyUse, LockedKey,
};
use nessa_cloud_sealing::{
    artifact_key_statement, from_text_32, lock_artifact_key, next_account_key_statement,
    open_artifact_key, to_text, AccountKeys as KeyPairs, AccountSecret, ArtifactKeyLock,
    ArtifactSecret,
};
use support::{
    by_person, meddler::Meddler, next_draft, numbers, order, order_by, Cloud, Device, OsEntropy,
    Typed,
};

fn names(record: &ArtifactKey, person: &str) -> bool {
    record
        .holders
        .iter()
        .any(|one| matches!(&one.holder, KeyHolder::Account { account, .. } if account == person))
}

fn pairs(who: &Device) -> KeyPairs {
    KeyPairs::of(&who.vault.kept(&who.account).held.unwrap().key.secret).unwrap()
}

fn opens(keys: &KeyPairs, person: &str, record: &ArtifactKey) -> bool {
    record.holders.iter().any(|one| match &one.holder {
        KeyHolder::Account {
            account,
            account_key_version,
            ..
        } if account == person => open_artifact_key(
            keys.sealing_secret(),
            ArtifactKeyLock {
                key: &record.key,
                owner: &record.owner,
                account,
                account_key_version: *account_key_version,
            },
            &one.locked,
        )
        .is_ok(),
        _ => false,
    })
}
fn signed(
    thief: &KeyPairs,
    owner: &str,
    (id, version, revision): (&str, u32, u64),
    made_for: KeyUse,
    people: &[&AccountPublicKey],
    secret: &ArtifactSecret,
) -> ArtifactKey {
    let key = KeyRef {
        key: id.to_owned(),
        version,
    };
    let halves = thief.halves();
    let me = AccountPublicKey {
        account: owner.to_owned(),
        version: 1,
        sealing: to_text(&halves.sealing),
        signing: to_text(&halves.signing),
        approver: None,
        follows: None,
    };
    let mut all = vec![&me];
    all.extend(people);
    let holders: Vec<_> = all
        .into_iter()
        .map(|one| LockedKey {
            holder: KeyHolder::Account {
                account: one.account.clone(),
                account_key_version: one.version,
                sealing: one.sealing.clone(),
                signing: one.signing.clone(),
            },
            locked: lock_artifact_key(
                &OsEntropy,
                secret,
                ArtifactKeyLock {
                    key: &key,
                    owner,
                    account: &one.account,
                    account_key_version: one.version,
                },
                &from_text_32(&one.sealing).unwrap(),
            )
            .unwrap(),
        })
        .collect();
    let statement = artifact_key_statement(owner, &key, made_for, revision, &holders).unwrap();
    ArtifactKey {
        owner: owner.to_owned(),
        r#use: made_for,
        key,
        revision,
        holders,
        signature: to_text(&thief.sign(&statement)),
    }
}

fn public(cloud: &Cloud, who: &Device) -> AccountPublicKey {
    cloud
        .service
        .history(&who.account)
        .pop()
        .unwrap()
        .public_key
}

#[tokio::test]
async fn spec_acctkey_020_a_key_for_copies_never_opens_as_a_page_through_an_earlier_version() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let thief = cloud.next_device(&laptop, 2).await;
    let theirs = pairs(&thief);
    let id = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    keys.remove_device(order(&keys), &thief.name, Some("code 1"))
        .await
        .unwrap();
    assert_eq!(keys.keep_up().await, Ok(Upkept::Resting));
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert_eq!((newest.r#use, newest.key.version), (KeyUse::Copy, 2));
    let secret = ArtifactSecret::random(&OsEntropy).unwrap();
    let forged = signed(
        &theirs,
        &laptop.account,
        (&id, 1, 1),
        KeyUse::Page,
        &[],
        &secret,
    );
    *service.named_version.lock().unwrap() = Some(forged);
    let opened = keys
        .open_artifact_key(&laptop.account, &id, KeyUse::Page, Some(1))
        .await;
    assert!(
        opened.is_err(),
        "a removed device's page key opens under a key for copies: attacker's secret {}",
        opened.unwrap().secret.expose() == secret.expose()
    );
}

#[tokio::test]
async fn spec_acctkey_017_a_removed_device_never_puts_back_a_person_taken_off_with_the_new_key() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let thief = cloud.next_device(&laptop, 2).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let theirs = pairs(&thief);
    let id = laptop.new_key().await.key.key;
    let slow = laptop.new_key().await;
    cloud.copies.put("slow", &slow, 1);
    cloud.copies.bad.lock().unwrap().push("slow".to_owned());
    let (service, keys) = Meddler::over(&laptop);
    keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .unwrap();
    keys.remove_device(order(&keys), &thief.name, Some("code 1"))
        .await
        .unwrap();
    assert!(keys.keep_up().await.is_err());
    let list = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(list.key.version, 2);
    keys.stop_sharing_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .unwrap();
    assert_eq!(keys.people_with_key(&id).await, Ok(vec![]));
    let secret = ArtifactSecret::random(&OsEntropy).unwrap();
    let person = public(&cloud, &friend);
    let forged = signed(
        &theirs,
        &laptop.account,
        (&id, 2, 3),
        KeyUse::Copy,
        &[&person],
        &secret,
    );
    laptop.directory.tell(Lie::ArtifactKey(Box::new(forged)));
    *service.takes_any_new_version.lock().unwrap() = true;
    service.made.lock().unwrap().clear();
    laptop.readers.not_known.store(true, Ordering::SeqCst);
    let told = keys.people_with_key(&id).await;
    let _ = keys.keep_up().await;
    let made = service.made.lock().unwrap().clone();
    let back = made
        .iter()
        .any(|one| one.key.key == id && opens(&pairs(&friend), &friend.account, one));
    assert!(
        !back,
        "the owner's device locked a new version for the person it took off; people told: {told:?}"
    );
}

#[tokio::test]
async fn spec_acctkey_017_a_run_never_signs_back_a_person_taken_off_while_it_waited() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .unwrap();
    *service.takes_any_change.lock().unwrap() = true;
    laptop.readers.not_known.store(true, Ordering::SeqCst);
    let change = service.stop("change", 1);
    let (stopped, ()) = tokio::join!(
        keys.stop_sharing_artifact_key(order_by(&keys, by_person()), &id, &friend.account),
        async {
            change.reached.notified().await;
            keys.remove_device(order(&keys), &phone.name, Some("code 1"))
                .await
                .unwrap();
            let _ = tokio::join!(keys.keep_up(), async {
                for _ in 0..1_000 {
                    tokio::task::yield_now().await;
                }
                change.go_on.notify_one();
            });
        }
    );
    assert_eq!(stopped, Ok(()));
    let made = service.made.lock().unwrap().clone();
    assert!(made.iter().all(|one| !names(one, &friend.account)));
}

#[tokio::test]
async fn spec_acctkey_017_a_person_with_an_unusable_key_is_left_out_and_stops_nothing() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .unwrap();
    laptop.keys().keep_up().await.unwrap();
    laptop
        .keys()
        .share_artifact_key(order_by(laptop.keys(), by_person()), &id, &friend.account)
        .await
        .unwrap();
    let now = cloud.service.history(&friend.account).pop().unwrap();
    let old = friend.vault.kept(&friend.account).held.unwrap().key.secret;
    let next = AccountSecret::random(&OsEntropy).unwrap();
    let mut draft = next_draft(&now, &old, &now, &next, (2, Some(2)));
    draft.public_key.sealing = to_text(&[0; 32]);
    let statement = next_account_key_statement(&draft.public_key).unwrap();
    draft.public_key.follows = Some(FollowedKey {
        version: 1,
        continues: to_text(&KeyPairs::of(&old).unwrap().sign(&statement)),
        approved: Some(to_text(&Typed::new(2).approve(&statement).unwrap())),
    });
    let request = draft
        .sign(
            "request_00000000000000000000000000000001".to_owned(),
            &KeyPairs::of(&next).unwrap(),
        )
        .unwrap();
    friend.directory.save_account_key(&request).await.unwrap();
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), false)
        .await
        .unwrap();
    let mut said = Vec::new();
    for _ in 0..5 {
        said.push(laptop.keys().keep_up().await);
    }
    let stop = laptop
        .keys()
        .stop_sharing_artifact_key(order_by(laptop.keys(), by_person()), &id, &friend.account)
        .await;
    let newest = cloud.service.versions(&id).pop().unwrap();
    let servers = newest
        .holders
        .iter()
        .any(|one| matches!(one.holder, KeyHolder::Server { .. }));
    assert!(
        !servers,
        "access is off, the servers still hold the newest version; runs: {said:?}; stop: {stop:?}"
    );
}

#[tokio::test]
async fn spec_acctkey_017_an_answer_with_another_signature_is_never_taken() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    *service.spoils_a_signature.lock().unwrap() = true;
    let shared = keys
        .share_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await;
    assert_eq!(shared, Err(KeyServiceProblem::Malformed.into()));
    let after = laptop.key(&id).await;
    assert!(
        after.is_ok(),
        "share said {shared:?}; the honest service's real list is refused: {:?}",
        after.err()
    );
}

#[tokio::test]
async fn spec_acctkey_023_a_yes_is_written_also_when_the_device_is_named_already() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.device(1, 3, None);
    let (_, here, _there) = numbers(&laptop, &phone).await;
    let first = laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap()[0]
        .approval
        .clone();
    laptop
        .keys()
        .let_in(order(laptop.keys()), &first, &here)
        .await
        .unwrap();
    cloud.service.hold_back_saves(true);
    assert!(desktop
        .keys()
        .remove_device(order(desktop.keys()), &phone.name, Some("code 1"))
        .await
        .is_err());
    cloud.service.hold_back_saves(false);
    let removal = cloud.service.held_back().pop().unwrap();
    phone.keys().stop_asking(order(phone.keys())).await.unwrap();
    cloud.clock.pass_ms(1);
    let asked = phone.keys().ask_to_be_let_in(order(phone.keys())).await;
    let asked = asked.unwrap();
    laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    let number = phone
        .keys()
        .status()
        .await
        .unwrap()
        .joining
        .unwrap()
        .number
        .unwrap();
    laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    phone
        .keys()
        .confirm_number(order(phone.keys()), &asked.approval, &number)
        .await
        .unwrap();
    let before = cloud
        .service
        .history(&laptop.account)
        .pop()
        .unwrap()
        .revision;
    let yes = laptop
        .keys()
        .let_in(order(laptop.keys()), &asked.approval, &number)
        .await;
    let mut history = cloud.service.history(&laptop.account);
    let after = history.last().unwrap().revision;
    let lands = removal.revision > after;
    if lands {
        history.push(removal);
        cloud.service.replace_account(&laptop.account, history);
    }
    let out = laptop.keys().devices(&order(laptop.keys())).await.unwrap();
    assert!(
        yes.is_err() || out.iter().any(|one| one.device == phone.name),
        "yes said {yes:?} at revision {before} -> {after}, then the older removal undid it"
    );
}

#[tokio::test]
async fn spec_acctkey_017_sharing_again_never_goes_back_to_a_key_the_person_left() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let lost = cloud.next_device(&friend, 5).await;
    let theirs = pairs(&lost);
    let id = laptop.new_key().await.key.key;
    let first = public(&cloud, &friend);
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
    let before = cloud.service.versions(&id).pop().unwrap();
    assert!(!opens(&theirs, &friend.account, &before));
    desktop.directory.tell(Lie::NewestPerson(Box::new(first)));
    let shared = desktop
        .keys()
        .share_artifact_key(order_by(desktop.keys(), by_person()), &id, &friend.account)
        .await;
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert!(
        !opens(&theirs, &friend.account, &newest),
        "share said {shared:?}; revision {} opens on the friend's removed device",
        newest.revision
    );
}

#[tokio::test]
async fn spec_acctkey_017_a_full_store_of_people_stops_no_key_from_being_replaced() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let keys = laptop.keys();
    let shared = keys.share_artifact_key(order_by(keys, by_person()), &id, &friend.account);
    shared.await.unwrap();
    keys.remove_device(order(keys), &phone.name, Some("code 1"))
        .await
        .unwrap();
    desktop.vault.full_of_people.store(true, Ordering::SeqCst);
    assert_eq!(desktop.keys().keep_up().await, Ok(Upkept::Resting));
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(newest.key.version, 2);
    assert!(opens(&pairs(&friend), &friend.account, &newest));
    let desktops = desktop.keys();
    let more = desktops.check_code(&friend.account);
    assert_eq!(more.await.err(), Some(AccountKeyProblem::TooManyPeople));
}

#[tokio::test]
async fn spec_acctkey_017_a_named_version_is_the_one_that_was_asked_for() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let id = laptop.new_key().await.key.key;
    let other = laptop.new_key().await.key.key;
    let (service, keys) = Meddler::over(&laptop);
    let wrong = cloud.service.versions(&other).pop().unwrap();
    *service.named_version.lock().unwrap() = Some(wrong);
    let opened = keys.open_artifact_key(&laptop.account, &id, KeyUse::Copy, Some(7));
    assert_eq!(opened.await.err(), Some(AccountKeyProblem::NotTrusted));
}

#[tokio::test]
async fn spec_acctkey_017_a_list_is_read_again_when_a_newer_one_was_noted_meanwhile() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let keys = laptop.keys();
    let share = keys.share_artifact_key(order_by(keys, by_person()), &id, &friend.account);
    share.await.unwrap();
    let pause = Arc::new(Pause::default());
    *laptop.vault.pause_seen.lock().unwrap() = Some(pause.clone());
    let (people, ()) = tokio::join!(keys.people_with_key(&id), async {
        pause.reached.notified().await;
        let stop =
            keys.stop_sharing_artifact_key(order_by(keys, by_person()), &id, &friend.account);
        stop.await.unwrap();
        pause.go_on.notify_one();
    });
    assert_eq!(people, Ok(vec![]));
}

#[tokio::test]
async fn spec_acctkey_017_a_shared_list_is_read_again_when_a_newer_one_was_noted_meanwhile() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let keys = laptop.keys();
    let share = keys.share_artifact_key(order_by(keys, by_person()), &id, &friend.account);
    share.await.unwrap();
    let pause = Arc::new(Pause::default());
    *friend.vault.pause_seen.lock().unwrap() = Some(pause.clone());
    let theirs = friend.keys();
    let (opened, ()) = tokio::join!(
        theirs.open_artifact_key(&laptop.account, &id, KeyUse::Copy, None),
        async {
            pause.reached.notified().await;
            let stop =
                keys.stop_sharing_artifact_key(order_by(keys, by_person()), &id, &friend.account);
            stop.await.unwrap();
            let now = cloud.service.versions(&id).pop().unwrap();
            let key = SeenKey {
                account: &friend.account,
                owner: &laptop.account,
                key: &id,
            };
            let seen = KeySeen {
                account_key_version: 1,
                version: now.key.version,
                revision: now.revision,
                signature: now.signature,
            };
            friend.vault.keep_the_newer(1, key, seen).await.unwrap();
            pause.go_on.notify_one();
        }
    );
    assert!(opened.is_err());
}

#[tokio::test]
async fn spec_acctkey_021_a_run_that_ends_late_settles_nothing_for_a_newer_account_key() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let mut kept = laptop.vault.kept(&laptop.account);
    kept.doubts += 1;
    laptop.vault.put_back(&laptop.account, kept);
    let (service, keys) = Meddler::over(&laptop);
    let pause = service.stop("artifact_keys", 1);
    let (_, ()) = tokio::join!(keys.keep_up(), async {
        pause.reached.notified().await;
        let removing = laptop.keys();
        removing
            .remove_device(order(removing), &phone.name, Some("code 1"))
            .await
            .unwrap();
        let mut kept = laptop.vault.kept(&laptop.account);
        kept.settled = None;
        laptop.vault.put_back(&laptop.account, kept);
        let next = service.stop("artifact_keys", 1);
        pause.go_on.notify_one();
        next.reached.notified().await;
        assert_eq!(laptop.vault.kept(&laptop.account).settled, None);
        next.go_on.notify_one();
    });
    let settled = laptop.vault.kept(&laptop.account).settled;
    assert_eq!(settled.map(|one| one.version), Some(2));
}

#[tokio::test]
async fn spec_acctkey_020_a_new_key_with_another_signature_is_never_taken() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let id = support::key_id();
    let (service, keys) = Meddler::over(&laptop);
    *service.spoils_a_signature.lock().unwrap() = true;
    let made = keys
        .artifact_key_for(order_by(&keys, by_person()), &id, KeyUse::Copy)
        .await;
    assert_eq!(made.err(), Some(KeyServiceProblem::Malformed.into()));
    let again = keys.artifact_key_for(order_by(&keys, by_person()), &id, KeyUse::Copy);
    assert_eq!(again.await.unwrap().key.version, 1);
}

#[tokio::test]
async fn spec_acctkey_017_sharing_never_puts_an_older_key_in_the_place_of_one_it_can_not_check() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let lost = cloud.next_device(&friend, 5).await;
    let id = laptop.new_key().await.key.key;
    let first = public(&cloud, &friend);
    desktop.keys().check_code(&friend.account).await.unwrap();
    let theirs = friend.keys();
    theirs
        .remove_device(order(theirs), &lost.name, Some("code 2"))
        .await
        .unwrap();
    let keys = laptop.keys();
    let shared = keys.share_artifact_key(order_by(keys, by_person()), &id, &friend.account);
    shared.await.unwrap();
    let before = cloud.service.versions(&id);
    let (service, keys) = Meddler::over(&desktop);
    let another = AccountPublicKey {
        version: 2,
        ..first.clone()
    };
    desktop.directory.tell(Lie::NewestPerson(Box::new(first)));
    *service.late_person.lock().unwrap() = Some(another);
    let pause = service.stop("account_public_key", 2);
    pause.go_on.notify_one();
    let shared = keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account);
    let shared = shared.await;
    assert!(matches!(
        shared,
        Err(AccountKeyProblem::PersonChanged { .. })
    ));
    assert_eq!(cloud.service.versions(&id), before);
}

#[tokio::test]
async fn spec_acctkey_017_a_person_is_not_trusted_again_while_a_list_with_them_is_sent() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let id = laptop.new_key().await.key.key;
    let code = friend.keys().check_code(&friend.account).await.unwrap();
    let (service, keys) = Meddler::over(&laptop);
    let sending = service.stop("change", 1);
    let trusted = std::cell::Cell::new(false);
    let (shared, (), ()) = tokio::join!(
        keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account),
        async {
            sending.reached.notified().await;
            for _ in 0..1_000 {
                tokio::task::yield_now().await;
            }
            assert!(!trusted.get());
            sending.go_on.notify_one();
        },
        async {
            for _ in 0..100 {
                tokio::task::yield_now().await;
            }
            keys.trust_person_again(order(&keys), &friend.account, &code)
                .await
                .unwrap();
            trusted.set(true);
        }
    );
    assert_eq!(shared, Ok(()));
    assert!(trusted.get());
}
