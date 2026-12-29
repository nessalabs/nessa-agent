mod support;

use std::sync::atomic::Ordering;
use std::time::Duration;

use nessa_account_key::application::{AccountKeys, Initiator, KeyDirectory, UnsignedCopy, Upkept};
use nessa_account_key::domain::{AccountKeyProblem, Kept, KeyServiceProblem, SentYes};
use nessa_account_key::infrastructure::stand_in::Lie;
use nessa_cloud_contract::*;
use nessa_cloud_sealing::{open_artifact_key, AccountKeys as KeyPairs, ArtifactKeyLock};
use support::{by_person, meddler::Meddler, numbers, order, order_by, Cloud, Device};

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

fn public(cloud: &Cloud, who: &Device) -> AccountPublicKey {
    cloud
        .service
        .history(&who.account)
        .pop()
        .unwrap()
        .public_key
}

#[tokio::test]
async fn spec_acctkey_017_another_device_never_locks_a_shared_key_for_a_key_the_service_made() {
    let cloud = Cloud::new();
    let elsewhere = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let service_made = elsewhere.first_device(2, 5, 3).await;
    let id = laptop.new_key().await.key.key;
    assert_eq!(
        laptop.keys().check_code(&friend.account).await,
        friend.keys().check_code(&friend.account).await
    );
    laptop
        .keys()
        .share_artifact_key(order_by(laptop.keys(), by_person()), &id, &friend.account)
        .await
        .unwrap();
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
        .await
        .unwrap();
    desktop.directory.tell(Lie::NewestPerson(Box::new(public(
        &elsewhere,
        &service_made,
    ))));
    let _ = desktop.keys().keep_up().await;
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert!(
        !opens(&service_made, &newest),
        "the service opens version {}",
        newest.key.version
    );
}

#[tokio::test]
async fn spec_acctkey_017_a_late_answer_never_replaces_a_person_trusted_meanwhile() {
    let cloud = Cloud::new();
    let elsewhere = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let service_made = elsewhere.first_device(2, 5, 3).await;
    let evil = public(&elsewhere, &service_made);
    let id = laptop.new_key().await.key.key;
    let (meddler, keys) = Meddler::over(&laptop);
    *meddler.late_person.lock().unwrap() = Some(evil.clone());
    let pause = meddler.stop("account_public_key", 1);
    let (_, ()) = tokio::join!(keys.check_code(&friend.account), async {
        pause.reached.notified().await;
        let compared = keys.check_code(&friend.account).await.unwrap();
        assert_eq!(
            Ok(compared),
            friend.keys().check_code(&friend.account).await
        );
        pause.go_on.notify_one();
    });
    laptop.directory.tell(Lie::NewestPerson(Box::new(evil)));
    let shared = keys
        .share_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await;
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert!(
        !opens(&service_made, &newest),
        "shared with the service: {shared:?}"
    );
}

#[tokio::test]
async fn spec_acctkey_017_a_code_that_does_not_fit_is_refused_for_a_person_already_known() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    laptop.keys().check_code(&friend.account).await.unwrap();
    let agreed = laptop
        .keys()
        .trust_person_again(order(laptop.keys()), &friend.account, "00000 wrong")
        .await;
    assert!(agreed.is_err(), "{agreed:?}");
}

#[tokio::test]
async fn spec_acctkey_017_sharing_after_trusting_the_right_key_locks_for_the_right_key() {
    let cloud = Cloud::new();
    let elsewhere = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let service_made = elsewhere.first_device(2, 5, 3).await;
    let id = laptop.new_key().await.key.key;
    laptop.directory.tell(Lie::NewestPerson(Box::new(public(
        &elsewhere,
        &service_made,
    ))));
    laptop
        .keys()
        .share_artifact_key(order_by(laptop.keys(), by_person()), &id, &friend.account)
        .await
        .unwrap();
    laptop.directory.tell(Lie::None);
    let code = friend.keys().check_code(&friend.account).await.unwrap();
    laptop
        .keys()
        .trust_person_again(order(laptop.keys()), &friend.account, &code)
        .await
        .unwrap();
    laptop
        .keys()
        .share_artifact_key(order_by(laptop.keys(), by_person()), &id, &friend.account)
        .await
        .unwrap();
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(
        (opens(&friend, &newest), opens(&service_made, &newest)),
        (true, false)
    );
}

#[tokio::test]
async fn spec_acctkey_019_a_run_sends_no_key_to_the_servers_after_off_was_done() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    laptop.new_key().await;
    let (meddler, keys) = Meddler::over(&laptop);
    keys.set_server_access(order(&keys), true).await.unwrap();
    let pause = meddler.stop("artifact_key", 2);
    let (_, ()) = tokio::join!(keys.keep_up(), async {
        pause.reached.notified().await;
        keys.set_server_access(order(&keys), false).await.unwrap();
        assert_eq!(laptop.directory.server_locks(), 0);
        pause.go_on.notify_one();
    });
    assert_eq!(laptop.directory.server_locks(), 0);
}

#[tokio::test]
async fn spec_acctkey_019_making_a_key_sends_nothing_to_the_servers_after_off_was_done() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let (meddler, keys) = Meddler::over(&laptop);
    keys.set_server_access(order(&keys), true).await.unwrap();
    keys.keep_up().await.unwrap();
    let pause = meddler.stop("artifact_key", 1);
    let id = support::key_id();
    let (_, ()) = tokio::join!(
        keys.artifact_key_for(order_by(&keys, Initiator::Upkeep), &id, KeyUse::Copy),
        async {
            pause.reached.notified().await;
            keys.set_server_access(order(&keys), false).await.unwrap();
            pause.go_on.notify_one();
        }
    );
    assert_eq!(laptop.directory.server_locks(), 0);
}

async fn a_failed_yes(cloud: &Cloud, laptop: &Device, phone: &Device) -> (String, AccountKey) {
    let (approval, here, there) = numbers(laptop, phone).await;
    phone
        .keys()
        .confirm_number(order(phone.keys()), &approval, &there)
        .await
        .unwrap();
    cloud.service.hold_back_saves(true);
    assert!(laptop
        .keys()
        .let_in(order(laptop.keys()), &approval, &here)
        .await
        .is_err());
    cloud.service.hold_back_saves(false);
    (approval, cloud.service.held_back().pop().unwrap())
}

#[tokio::test]
async fn spec_acctkey_023_a_failed_yes_can_be_taken_back_after_the_service_calls_the_approval_closed(
) {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.device(1, 2, None);
    let (approval, held) = a_failed_yes(&cloud, &laptop, &phone).await;
    laptop.directory.tell(Lie::Approvals(vec![Approval::Closed {
        approval: approval.clone(),
        device: phone.name.clone(),
        revision: 4,
        expires_at_ms: support::START_MS + 600_000,
    }]));
    laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    laptop.directory.tell(Lie::None);
    let away = laptop
        .keys()
        .turn_away(order(laptop.keys()), &approval)
        .await;
    let removed = laptop
        .keys()
        .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
        .await;
    assert_eq!(away, Err(AccountKeyProblem::RecoveryCodeNeeded));
    assert_eq!(removed, Ok(()));
    cloud.service.replace_account(&laptop.account, vec![held]);
    phone.keys().status().await.unwrap();
    let _ = laptop.keys().status().await;
    assert_ne!(phone.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_acctkey_023_a_failed_yes_can_be_taken_back_after_ten_minutes() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.device(1, 2, None);
    let (approval, held) = a_failed_yes(&cloud, &laptop, &phone).await;
    cloud.clock.pass_ms(600_000);
    laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    let away = laptop
        .keys()
        .turn_away(order(laptop.keys()), &approval)
        .await;
    let removed = laptop
        .keys()
        .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
        .await;
    assert_eq!(away, Err(AccountKeyProblem::RecoveryCodeNeeded));
    assert_eq!(removed, Ok(()));
    cloud.service.replace_account(&laptop.account, vec![held]);
    phone.keys().status().await.unwrap();
    let _ = laptop.keys().status().await;
    assert_ne!(phone.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_acctkey_023_off_on_another_device_also_stops_an_on_that_failed_here() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    laptop.keys().status().await.unwrap();
    cloud.service.hold_back_saves(true);
    assert!(laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .is_err());
    cloud.service.hold_back_saves(false);
    let on = cloud.service.held_back().pop().unwrap();
    desktop
        .keys()
        .set_server_access(order(desktop.keys()), false)
        .await
        .unwrap();
    laptop.keys().status().await.unwrap();
    let mut history = cloud.service.history(&laptop.account);
    assert_eq!(history.last().unwrap().revision, on.revision);
    history.push(on);
    cloud.service.replace_account(&laptop.account, history);
    for device in [&desktop, &laptop] {
        let status = device.keys().status().await;
        assert!(status.is_err(), "{status:?}");
        assert!(
            !device
                .vault
                .kept(&laptop.account)
                .held
                .unwrap()
                .server_access
        );
    }
}

#[tokio::test]
async fn spec_acctkey_021_a_run_for_an_older_account_key_never_brings_old_signatures_back() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let thief = cloud.next_device(&laptop, 2).await;
    laptop.new_key().await;
    let (meddler, keys) = Meddler::over(&laptop);
    let mut kept = laptop.vault.kept(&laptop.account);
    kept.doubts += 1;
    laptop.vault.put_back(&laptop.account, kept);
    let key = KeyRef {
        key: support::key_id(),
        version: 1,
    };
    let contents = format!("sha256:{}", "cd".repeat(32));
    let copy = UnsignedCopy {
        gateway: "gateway",
        artifact: "report",
        revision: 9,
        key: &key,
        details: "AAAA",
        contents: &contents,
    };
    let forged = thief.keys().sign_copy(copy).await.unwrap();
    let pause = meddler.stop("artifact_keys", 1);
    let pause_read = meddler.stop("artifact_key", 1);
    let (_, ()) = tokio::join!(keys.keep_up(), async {
        pause.reached.notified().await;
        pause.go_on.notify_one();
        pause_read.reached.notified().await;
        let old = cloud
            .service
            .versions(&laptop_key(&cloud, &meddler).await)
            .pop()
            .unwrap();
        keys.remove_device(order(&keys), &thief.name, Some("code 1"))
            .await
            .unwrap();
        keys.keep_up().await.unwrap();
        assert_eq!(
            laptop.vault.kept(&laptop.account).settled.unwrap().version,
            2
        );
        assert!(keys
            .copy_is_signed(&laptop.account, copy, &forged)
            .await
            .is_err());
        laptop.directory.tell(Lie::ArtifactKey(Box::new(old)));
        meddler.stop("account_key", 2);
        pause_read.go_on.notify_one();
        tokio::task::yield_now().await;
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        laptop.directory.tell(Lie::None);
        let accepted = keys_over_plain(&laptop)
            .copy_is_signed(&laptop.account, copy, &forged)
            .await;
        assert!(
            accepted.is_err(),
            "a removed device's signature: {accepted:?}"
        );
        let stops: Vec<_> = meddler.stops.lock().unwrap().drain(..).collect();
        for (_, _, pause) in stops {
            pause.go_on.notify_one();
        }
    });
}

fn keys_over_plain(device: &Device) -> AccountKeys {
    device.keys_over(device.directory.clone())
}

async fn laptop_key(_: &Cloud, meddler: &Meddler) -> String {
    let page = meddler.inner.artifact_keys(None).await.unwrap();
    page.items[0].key.key.clone()
}

#[tokio::test]
async fn spec_acctkey_018_approvals_are_not_told_after_signing_out() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.device(1, 2, None);
    numbers(&laptop, &phone).await;
    let (meddler, keys) = Meddler::over(&laptop);
    let pause = meddler.stop("approvals", 1);
    let asked = order(&keys);
    let (told, ()) = tokio::join!(keys.approvals(&asked), async {
        pause.reached.notified().await;
        laptop.sign_out();
        pause.go_on.notify_one();
    });
    assert_eq!(told, Err(AccountKeyProblem::NotConnected));
}

#[tokio::test]
async fn spec_acctkey_018_nothing_is_removed_after_the_vault_was_locked() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let id = laptop.new_key().await.key.key;
    let (meddler, keys) = Meddler::over(&laptop);
    let pause = meddler.stop("artifact_keys", 1);
    let (_, ()) = tokio::join!(
        keys.remove_artifact_key(order_by(&keys, Initiator::Upkeep), &id),
        async {
            pause.reached.notified().await;
            laptop.vault.lock(true);
            pause.go_on.notify_one();
        }
    );
    assert_eq!(*meddler.removals.lock().unwrap(), 0);
}

#[tokio::test]
async fn spec_acctkey_018_no_approval_is_answered_or_kept_while_the_audit_is_full() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.device(1, 2, None);
    phone
        .keys()
        .ask_to_be_let_in(order(phone.keys()))
        .await
        .unwrap();
    laptop.audit.full.store(true, Ordering::SeqCst);
    let _ = laptop.keys().approvals(&order(laptop.keys())).await;
    let kept = laptop.vault.kept(&laptop.account).letting_in.len();
    assert_eq!((laptop.directory.answers_given(), kept), (0, 0));
}

#[tokio::test]
async fn spec_acctkey_017_sharing_never_signs_a_person_back_who_was_taken_off() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let other = cloud.first_device(3, 5, 3).await;
    let id = laptop.new_key().await.key.key;
    let (meddler, keys) = Meddler::over(&laptop);
    keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .unwrap();
    let old = cloud.service.versions(&id).pop().unwrap();
    keys.stop_sharing_artifact_key(order_by(&keys, by_person()), &id, &friend.account)
        .await
        .unwrap();
    meddler.changes.lock().unwrap().clear();
    laptop.directory.tell(Lie::ArtifactKey(Box::new(old)));
    let _ = keys
        .share_artifact_key(order_by(&keys, by_person()), &id, &other.account)
        .await;
    let sent = meddler.changes.lock().unwrap().clone();
    assert!(sent.iter().all(|one| !names(&one.holders, &friend.account)));
}

#[tokio::test]
async fn spec_acctkey_019_a_key_made_while_access_went_on_reaches_the_servers_when_the_audit_fails()
{
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let (meddler, keys) = Meddler::over(&laptop);
    let id = support::key_id();
    let pause = meddler.stop("make", 1);
    let (_, ()) = tokio::join!(
        keys.artifact_key_for(order_by(&keys, Initiator::Upkeep), &id, KeyUse::Copy),
        async {
            pause.reached.notified().await;
            keys.set_server_access(order(&keys), true).await.unwrap();
            keys.keep_up().await.unwrap();
            laptop.audit.full.store(true, Ordering::SeqCst);
            pause.go_on.notify_one();
        }
    );
    laptop.audit.full.store(false, Ordering::SeqCst);
    keys.artifact_key_for(order_by(&keys, Initiator::Upkeep), &id, KeyUse::Copy)
        .await
        .unwrap();
    keys.keep_up().await.unwrap();
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert!(newest
        .holders
        .iter()
        .any(|one| matches!(one.holder, KeyHolder::Server { .. })));
}

#[tokio::test]
async fn spec_acctkey_019_a_key_the_service_hid_from_a_run_is_not_forgotten() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let id = laptop.new_key().await.key.key;
    for device in [&laptop, &desktop] {
        device.directory.tell(Lie::NoArtifactKeyOnce);
        assert!(device.keys().keep_up().await.is_err() || device.name == laptop.name);
        assert_eq!(device.keys().keep_up().await, Ok(Upkept::Resting));
        device.directory.tell(Lie::None);
        assert_eq!(device.key(&id).await.unwrap().key.version, 1);
    }
}

#[tokio::test]
async fn spec_acctkey_018_nothing_is_sent_when_the_vault_locks_after_the_audit() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let id = laptop.new_key().await.key.key;
    let (meddler, keys) = Meddler::over(&laptop);
    let vault = laptop.vault.clone();
    *laptop.audit.at_next.lock().unwrap() = Some(Box::new(move || vault.lock(true)));
    let pause = meddler.stop("artifact_keys", 1);
    let removed = keys
        .remove_artifact_key(order_by(&keys, Initiator::Upkeep), &id)
        .await;
    assert_eq!(removed, Err(AccountKeyProblem::VaultLocked));
    let reached = tokio::time::timeout(Duration::ZERO, pause.reached.notified()).await;
    assert!(reached.is_err());
}

#[tokio::test]
async fn spec_acctkey_019_a_choice_made_on_another_device_stops_a_run_here() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    laptop.new_key().await;
    laptop.new_key().await;
    let (meddler, keys) = Meddler::over(&laptop);
    keys.set_server_access(order(&keys), true).await.unwrap();
    let pause = meddler.stop("artifact_key", 3);
    let (_, ()) = tokio::join!(keys.keep_up(), async {
        pause.reached.notified().await;
        assert_eq!(laptop.directory.server_locks(), 1);
        desktop
            .keys()
            .set_server_access(order(desktop.keys()), false)
            .await
            .unwrap();
        pause.go_on.notify_one();
    });
    assert_eq!(laptop.directory.server_locks(), 1);
}

#[tokio::test]
async fn spec_acctkey_020_a_key_the_service_hides_is_not_made_again() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let key = laptop.new_key().await;
    laptop.directory.tell(Lie::NoArtifactKeyOnce);
    assert_eq!(
        laptop.key(&key.key.key).await.err(),
        Some(AccountKeyProblem::KeyNotFound)
    );
    let again = laptop.key(&key.key.key).await.unwrap();
    assert_eq!(again.secret.expose(), key.secret.expose());
}

#[tokio::test]
async fn spec_acctkey_017_an_older_key_of_a_person_changes_nothing() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let tablet = cloud.next_device(&friend, 5).await;
    let before = public(&cloud, &friend);
    friend
        .keys()
        .remove_device(order(friend.keys()), &tablet.name, Some("code 2"))
        .await
        .unwrap();
    laptop.keys().check_code(&friend.account).await.unwrap();
    laptop
        .directory
        .tell(Lie::NewestPerson(Box::new(before.clone())));
    assert_eq!(
        laptop.keys().check_code(&friend.account).await,
        Err(AccountKeyProblem::Service(KeyServiceProblem::Unavailable))
    );
}

#[tokio::test]
async fn spec_acctkey_017_a_person_two_devices_know_by_different_keys_is_left_out() {
    let cloud = Cloud::new();
    let elsewhere = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let service_made = elsewhere.first_device(2, 5, 3).await;
    let id = laptop.new_key().await.key.key;
    laptop
        .keys()
        .share_artifact_key(order_by(laptop.keys(), by_person()), &id, &friend.account)
        .await
        .unwrap();
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
        .await
        .unwrap();
    let evil = public(&elsewhere, &service_made);
    desktop.directory.tell(Lie::NewestPerson(Box::new(evil)));
    desktop.keys().check_code(&friend.account).await.unwrap();
    desktop.keys().keep_up().await.unwrap();
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(newest.key.version, 2);
    assert!(!names(&newest.holders, &friend.account));
}

#[tokio::test]
async fn spec_acctkey_017_a_friends_next_key_is_followed_from_the_list() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let tablet = cloud.next_device(&friend, 5).await;
    let id = laptop.new_key().await.key.key;
    laptop
        .keys()
        .share_artifact_key(order_by(laptop.keys(), by_person()), &id, &friend.account)
        .await
        .unwrap();
    friend
        .keys()
        .remove_device(order(friend.keys()), &tablet.name, Some("code 2"))
        .await
        .unwrap();
    desktop.keys().check_code(&friend.account).await.unwrap();
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
        .await
        .unwrap();
    desktop.keys().keep_up().await.unwrap();
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(newest.key.version, 2);
    assert!(opens(&friend, &newest));
}

#[tokio::test]
async fn spec_acctkey_021_a_removed_device_can_not_make_a_key_for_the_owner() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let thief = cloud.next_device(&laptop, 2).await;
    let made = thief.new_key().await;
    let forged = cloud.service.versions(&made.key.key).pop().unwrap();
    thief
        .keys()
        .remove_artifact_key(order_by(thief.keys(), Initiator::Upkeep), &made.key.key)
        .await
        .unwrap();
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &thief.name, Some("code 1"))
        .await
        .unwrap();
    laptop.keys().keep_up().await.unwrap();
    laptop.directory.tell(Lie::ArtifactKey(Box::new(forged)));
    let opened = laptop
        .keys()
        .open_artifact_key(&laptop.account, &made.key.key, KeyUse::Copy, None)
        .await;
    assert_eq!(opened.err(), Some(AccountKeyProblem::KeyChanging));
}

#[tokio::test]
async fn spec_acctkey_023_on_also_stops_an_off_that_failed_on_another_device() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .unwrap();
    cloud.service.hold_back_saves(true);
    let off = laptop
        .keys()
        .set_server_access(order(laptop.keys()), false)
        .await;
    assert!(off.is_err());
    cloud.service.hold_back_saves(false);
    let off = cloud.service.held_back().pop().unwrap();
    desktop
        .keys()
        .set_server_access(order(desktop.keys()), true)
        .await
        .unwrap();
    let newest = cloud.service.history(&laptop.account).pop().unwrap();
    assert_eq!(
        (newest.revision, newest.server_access),
        (off.revision, ServerAccess::On)
    );
}

#[tokio::test]
async fn spec_acctkey_023_a_failed_yes_is_over_once_the_account_key_changed() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.device(1, 3, None);
    a_failed_yes(&cloud, &laptop, &phone).await;
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    assert_eq!(
        laptop
            .keys()
            .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
            .await,
        Err(AccountKeyProblem::DeviceNotFound)
    );
}

#[tokio::test]
async fn spec_acctkey_023_a_yes_is_not_sent_for_a_key_it_was_not_noted_for() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.device(1, 3, None);
    let (approval, here, _) = numbers(&laptop, &phone).await;
    let (meddler, keys) = Meddler::over(&laptop);
    let pause = meddler.stop("account_key", 2);
    let (let_in, ()) = tokio::join!(keys.let_in(order(&keys), &approval, &here), async {
        pause.reached.notified().await;
        desktop.vault.new_code(9);
        desktop
            .keys()
            .replace_code(order(desktop.keys()), Some("code 1"))
            .await
            .unwrap();
        pause.go_on.notify_one();
    });
    assert_eq!(let_in, Err(AccountKeyProblem::KeyChanging));
    keys.let_in(order(&keys), &approval, &here).await.unwrap();
}

#[tokio::test]
async fn spec_acctkey_023_no_more_yeses_are_sent_than_can_be_noted() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.device(1, 3, None);
    let (approval, here, _) = numbers(&laptop, &phone).await;
    let mut kept = laptop.vault.kept(&laptop.account);
    kept.sent_yes = (0..Kept::MOST_LETTING_IN)
        .map(|one| SentYes {
            approval: format!("approval_{one}"),
            device: support::device(40),
            version: 1,
        })
        .collect();
    laptop.vault.put_back(&laptop.account, kept);
    let before = laptop.directory.saves_sent();
    let sent = laptop
        .keys()
        .let_in(order(laptop.keys()), &approval, &here)
        .await;
    assert!(sent.is_err());
    assert_eq!(laptop.directory.saves_sent(), before);
}

#[tokio::test]
async fn spec_acctkey_011_both_sides_end_an_approval_on_their_own_clock() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.device(1, 2, None);
    let (meddler, there) = Meddler::over(&phone);
    *meddler.longer_by_ms.lock().unwrap() = 3_600_000;
    let asked = there.ask_to_be_let_in(order(&there)).await.unwrap();
    let mut listed = laptop.directory.approvals().await.unwrap();
    for one in &mut listed {
        if let Approval::Asked { expires_at_ms, .. } = one {
            *expires_at_ms += 3_600_000;
        }
    }
    laptop.directory.tell(Lie::Approvals(listed));
    let seen = laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    let ends = support::START_MS + 600_000;
    assert_eq!((asked.expires_at_ms, seen[0].expires_at_ms), (ends, ends));
}

#[tokio::test]
async fn spec_acctkey_011_an_approval_another_device_answered_is_not_shown() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.device(1, 2, None);
    phone
        .keys()
        .ask_to_be_let_in(order(phone.keys()))
        .await
        .unwrap();
    assert_eq!(
        laptop
            .keys()
            .approvals(&order(laptop.keys()))
            .await
            .unwrap()
            .len(),
        1
    );
    let mut listed = laptop.directory.approvals().await.unwrap();
    let Approval::Answered { answer, .. } = &mut listed[0] else {
        panic!("not answered");
    };
    answer.by = support::device(40);
    laptop.directory.tell(Lie::Approvals(listed));
    assert!(laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn spec_acctkey_011_a_device_that_was_shut_out_forgets_its_approvals() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.device(1, 3, None);
    numbers(&desktop, &phone).await;
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    desktop
        .keys()
        .recover(order(desktop.keys()), "code 1")
        .await
        .unwrap();
    assert!(desktop
        .keys()
        .approvals(&order(desktop.keys()))
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn spec_acctkey_016_an_answer_with_another_change_is_not_taken() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    cloud.service.hold_back_saves(true);
    let on = laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await;
    assert!(on.is_err());
    cloud.service.hold_back_saves(false);
    let on = cloud.service.held_back().pop().unwrap();
    laptop.vault.new_code(9);
    let (meddler, keys) = Meddler::over(&laptop);
    *meddler.saved.lock().unwrap() = Some(on);
    assert!(keys
        .replace_code(order(&keys), Some("code 1"))
        .await
        .is_err());
    let kept = laptop.vault.kept(&laptop.account);
    assert!(!kept.held.unwrap().server_access);
}

#[tokio::test]
async fn every_call_can_run_on_any_thread() {
    fn may_move(_: &impl Send) {}
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let (keys, id) = (laptop.keys(), support::key_id());
    may_move(&keys.keep_up());
    may_move(&keys.status());
    may_move(&keys.create(order(keys), false));
    may_move(&keys.recover(order(keys), "code 1"));
    may_move(&keys.ask_to_be_let_in(order(keys)));
    may_move(&keys.confirm_number(order(keys), &id, &id));
    may_move(&keys.stop_asking(order(keys)));
    may_move(&keys.approvals(&order(keys)));
    may_move(&keys.let_in(order(keys), &id, &id));
    may_move(&keys.turn_away(order(keys), &id));
    may_move(&keys.devices(&order(keys)));
    may_move(&keys.remove_device(order(keys), &id, Some("code 1")));
    may_move(&keys.set_server_access(order(keys), true));
    may_move(&keys.artifact_key_for(order_by(keys, Initiator::Upkeep), &id, KeyUse::Page));
    may_move(&keys.open_artifact_key(&id, &id, KeyUse::Page, None));
    may_move(&keys.share_artifact_key(order_by(keys, by_person()), &id, &id));
    may_move(&keys.stop_sharing_artifact_key(order_by(keys, by_person()), &id, &id));
    may_move(&keys.remove_artifact_key(order_by(keys, Initiator::Upkeep), &id));
    may_move(&keys.trust_person_again(order(keys), &id, &id));
}

#[tokio::test]
async fn spec_acctkey_017_a_key_the_person_replaced_while_sharing_waited_is_not_locked_for() {
    let cloud = Cloud::new();
    let elsewhere = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 4, 2).await;
    let service_made = elsewhere.first_device(2, 5, 3).await;
    let id = laptop.new_key().await.key.key;
    let another = public(&elsewhere, &service_made);
    laptop
        .directory
        .tell(Lie::NewestPerson(Box::new(another.clone())));
    laptop.keys().check_code(&friend.account).await.unwrap();
    laptop.directory.tell(Lie::None);
    let code = friend.keys().check_code(&friend.account).await.unwrap();
    let (service, keys) = Meddler::over(&laptop);
    let pause = service.stop("account_public_key", 1);
    *service.late_person.lock().unwrap() = Some(another);
    let (shared, ()) = tokio::join!(
        keys.share_artifact_key(order_by(&keys, by_person()), &id, &friend.account),
        async {
            pause.reached.notified().await;
            laptop
                .keys()
                .trust_person_again(order(laptop.keys()), &friend.account, &code)
                .await
                .unwrap();
            pause.go_on.notify_one();
        }
    );
    assert_eq!(shared, Ok(()));
    let newest = cloud.service.versions(&id).pop().unwrap();
    assert_eq!(
        (opens(&friend, &newest), opens(&service_made, &newest)),
        (true, false)
    );
}
