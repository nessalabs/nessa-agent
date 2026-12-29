mod support;

use std::sync::{atomic::Ordering, Arc};

use nessa_account_key::application::{
    Action, CopySignature, Initiator, Outcome, Status, UnsignedCopy, Upkept,
};
use nessa_account_key::domain::{
    code_of, devices_of, AccountKeyProblem, KeyServiceProblem, LINK_KEY_START,
};
use nessa_account_key::infrastructure::stand_in::{Fault, Lie};
use nessa_cloud_contract::{ArtifactKey, ContentsDigest, KeyHolder, KeyRef, KeyUse};
use support::{account, by_person, halves, order, order_by, Cloud};
use tokio::sync::Notify;

#[tokio::test]
async fn spec_acctkey_013_the_first_key_needs_a_recovery_code() {
    let cloud = Cloud::new();
    let laptop = cloud.device(1, 1, None);
    assert_eq!(
        laptop.keys().status().await.unwrap().status,
        Status::NoneYet
    );
    assert_eq!(
        laptop.keys().create(order(laptop.keys()), false).await,
        Err(AccountKeyProblem::RecoveryCodeMissing)
    );
    laptop.vault.new_code(1);
    laptop
        .keys()
        .create(order(laptop.keys()), false)
        .await
        .unwrap();
    assert!(laptop.vault.code().unwrap().needs_locking);
    assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
    assert!(!laptop.vault.code().unwrap().needs_locking);
    assert_eq!(
        laptop.keys().create(order(laptop.keys()), false).await,
        Err(AccountKeyProblem::AlreadyExists)
    );
}

#[tokio::test]
async fn spec_acctkey_013_two_devices_making_the_first_key_end_with_one() {
    let cloud = Cloud::new();
    let (one, other) = (cloud.device(1, 1, Some(1)), cloud.device(1, 2, Some(2)));
    let (first, second) = tokio::join!(
        one.keys().create(order(one.keys()), false),
        other.keys().create(order(other.keys()), false)
    );
    assert_ne!(first.is_ok(), second.is_ok());
    assert_eq!(cloud.service.history(&account(1)).len(), 1);
}

#[tokio::test]
async fn spec_acctkey_013_a_crash_at_any_write_or_answer_leaves_a_key_to_go_on_from() {
    for writes in 0..5 {
        for lost in 0..6 {
            let cloud = Cloud::new();
            let mut laptop = cloud.device(1, 1, Some(1));
            laptop.vault.fail_after(Some(writes));
            laptop
                .directory
                .fail_next(std::iter::repeat_n(Fault::AnswerLost, lost));
            let _ = laptop.keys().create(order(laptop.keys()), false).await;
            laptop.vault.fail_after(None);
            laptop.restart();
            while laptop.keys().status().await.is_err() {}
            if laptop.secret().is_none() {
                laptop
                    .keys()
                    .create(order(laptop.keys()), false)
                    .await
                    .unwrap();
            }
            assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
            assert_eq!(laptop.keys().status().await.unwrap().status, Status::Ready);
            assert_eq!(cloud.service.history(&account(1)).len(), 1);
        }
    }
}

#[tokio::test]
async fn spec_acctkey_013_a_code_made_after_a_failed_try_is_the_one_that_works() {
    let cloud = Cloud::new();
    let mut laptop = cloud.device(1, 1, Some(1));
    cloud.service.hold_back_saves(true);
    assert!(laptop
        .keys()
        .create(order(laptop.keys()), false)
        .await
        .is_err());
    cloud.service.hold_back_saves(false);
    laptop.vault.new_code(2);
    laptop.restart();
    laptop
        .keys()
        .create(order(laptop.keys()), false)
        .await
        .unwrap();
    let stored = cloud.service.history(&account(1)).pop().unwrap();
    assert_eq!(code_of(&stored).unwrap(), Some(halves(2)));
    let new = cloud.device(1, 2, None);
    assert_eq!(
        new.keys().recover(order(new.keys()), "code 1").await,
        Err(AccountKeyProblem::RecoveryCodeWrong)
    );
    new.keys()
        .recover(order(new.keys()), "code 2")
        .await
        .unwrap();
    assert_eq!(new.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_acctkey_013_a_failed_try_that_arrives_late_is_still_this_devices_key() {
    let cloud = Cloud::new();
    let mut laptop = cloud.device(1, 1, Some(1));
    cloud.service.hold_back_saves(true);
    assert!(laptop
        .keys()
        .create(order(laptop.keys()), false)
        .await
        .is_err());
    laptop.vault.new_code(2);
    assert!(laptop
        .keys()
        .create(order(laptop.keys()), false)
        .await
        .is_err());
    cloud.service.hold_back_saves(false);
    let first = cloud.service.held_back().remove(0);
    assert_eq!(code_of(&first).unwrap(), Some(halves(1)));
    cloud.service.replace_account(&account(1), vec![first]);
    laptop.restart();
    while laptop.keys().keep_up().await != Ok(Upkept::Resting) {}
    assert_eq!(laptop.keys().status().await.unwrap().status, Status::Ready);
    assert!(laptop.vault.code().unwrap().needs_locking);
    laptop
        .keys()
        .replace_code(order(laptop.keys()), Some("code 1"))
        .await
        .unwrap();
    let stored = cloud.service.history(&account(1)).pop().unwrap();
    assert_eq!(code_of(&stored).unwrap(), Some(halves(2)));
}

#[tokio::test]
async fn spec_acctkey_014_losing_every_device_takes_the_recovery_code() {
    let cloud = Cloud::new();
    let lost = cloud.first_device(1, 1, 1).await;
    let key = lost.new_key().await;
    let new = cloud.device(1, 2, None);
    assert_eq!(
        new.keys().recover(order(new.keys()), "nonsense").await,
        Err(AccountKeyProblem::RecoveryCodeWrong)
    );
    assert_eq!(
        new.keys().recover(order(new.keys()), "code 2").await,
        Err(AccountKeyProblem::RecoveryCodeWrong)
    );
    assert_eq!(new.secret(), None);
    new.keys()
        .recover(order(new.keys()), "code 1")
        .await
        .unwrap();
    assert_eq!(new.keys().keep_up().await, Ok(Upkept::Resting));
    assert_eq!(new.keys().status().await.unwrap().status, Status::Ready);
    let opened = new
        .keys()
        .open_artifact_key(&new.account, &key.key.key, KeyUse::Copy, None)
        .await
        .unwrap();
    assert_eq!(opened.secret.expose(), key.secret.expose());
}

#[tokio::test]
async fn spec_acctkey_014_a_second_computer_takes_the_persons_one_code() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    assert_eq!(desktop.vault.code(), None);
    assert_eq!(desktop.keys().keep_up().await, Ok(Upkept::Resting));
    assert_eq!(desktop.vault.code().unwrap().halves, halves(1));
    let own = cloud.device(1, 3, None);
    support::lets_in(&laptop, &own).await;
    own.vault.may_take(false);
    assert_eq!(own.keys().keep_up().await, Ok(Upkept::NeedsUnlock));
    own.vault.may_take(true);
    assert_eq!(own.keys().keep_up().await, Ok(Upkept::Resting));
}

#[tokio::test]
async fn spec_acctkey_014_a_new_code_replaces_the_old_one_through_crashes_and_offline_times() {
    for writes in 0..4 {
        for fault in [Fault::Offline, Fault::AnswerLost, Fault::Malformed] {
            for at in 0..5 {
                let cloud = Cloud::new();
                let mut laptop = cloud.first_device(1, 1, 1).await;
                laptop.vault.new_code(2);
                laptop.vault.fail_after(Some(writes));
                laptop.directory.fail_next(std::iter::repeat_n(fault, at));
                let keys = laptop.keys();
                let _ = keys.replace_code(order(keys), Some("code 1")).await;
                let _ = keys.keep_up().await;
                let stored = cloud.service.history(&account(1)).pop().unwrap();
                if !laptop.vault.code().unwrap().needs_locking {
                    assert_eq!(code_of(&stored).unwrap(), Some(halves(2)));
                }
                laptop.vault.fail_after(None);
                laptop.restart();
                let keys = laptop.keys();
                while keys.keep_up().await != Ok(Upkept::Resting) {}
                if laptop.vault.code().unwrap().needs_locking {
                    keys.replace_code(order(keys), Some("code 1"))
                        .await
                        .unwrap();
                    while keys.keep_up().await != Ok(Upkept::Resting) {}
                }
                assert!(!laptop.vault.code().unwrap().needs_locking);
                assert_eq!(laptop.vault.code().unwrap().halves, halves(2));
                let new = cloud.device(1, 2, None);
                assert_eq!(
                    new.keys().recover(order(new.keys()), "code 1").await,
                    Err(AccountKeyProblem::RecoveryCodeWrong)
                );
                new.keys()
                    .recover(order(new.keys()), "code 2")
                    .await
                    .unwrap();
            }
        }
    }
}

#[tokio::test]
async fn spec_acctkey_015_a_removed_device_is_out_and_things_made_later_stay_closed_to_it() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let old = laptop.new_key().await;
    cloud.copies.put("report", &old, 1);
    let kept_by_thief = desktop.vault.kept(&desktop.account);
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    let record = cloud.service.history(&account(1)).pop().unwrap();
    assert_eq!(record.public_key.version, 2);
    assert_eq!(
        devices_of(&record).collect::<Vec<_>>(),
        [laptop.name.as_str()]
    );
    assert_eq!(code_of(&record).unwrap(), Some(halves(1)));
    assert_eq!(
        laptop.keys().status().await.unwrap().status,
        Status::Changing
    );
    assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
    assert_eq!(laptop.keys().status().await.unwrap().status, Status::Ready);
    let versions = cloud.service.versions(&old.key.key);
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].key.version, 2);
    let copy = cloud.copies.stored.lock().unwrap()["report"].1.clone();
    assert_eq!((copy.key_version, copy.account_key_version), (2, 2));
    desktop.vault.put_back(&desktop.account, kept_by_thief);
    assert!(desktop
        .keys()
        .open_artifact_key(&desktop.account, &old.key.key, KeyUse::Copy, None)
        .await
        .is_err());
    assert_eq!(desktop.secret(), None);
    let new = cloud.device(1, 3, None);
    new.keys()
        .recover(order(new.keys()), "code 1")
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_acctkey_015_a_crash_while_removing_a_device_finishes_with_one_new_key() {
    for writes in 0..4 {
        for lost in 0..5 {
            let cloud = Cloud::new();
            let mut laptop = cloud.first_device(1, 1, 1).await;
            let desktop = cloud.next_device(&laptop, 2).await;
            laptop.vault.fail_after(Some(writes));
            laptop
                .directory
                .fail_next(std::iter::repeat_n(Fault::AnswerLost, lost));
            let _ = laptop
                .keys()
                .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
                .await;
            laptop.vault.fail_after(None);
            laptop.restart();
            while laptop.keys().status().await.is_err() {}
            let again = laptop
                .keys()
                .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
                .await;
            assert!(matches!(
                again,
                Ok(()) | Err(AccountKeyProblem::DeviceNotFound)
            ));
            let record = cloud.service.history(&account(1)).pop().unwrap();
            assert_eq!(record.public_key.version, 2);
            assert_eq!(devices_of(&record).count(), 1);
            assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
        }
    }
}

#[tokio::test]
async fn spec_acctkey_015_the_last_or_an_unknown_device_is_not_removed() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    assert_eq!(
        laptop
            .keys()
            .remove_device(order(laptop.keys()), &laptop.name, Some("code 1"))
            .await,
        Err(AccountKeyProblem::LastDevice)
    );
    assert_eq!(
        laptop
            .keys()
            .remove_device(order(laptop.keys()), &support::device(9), Some("code 1"))
            .await,
        Err(AccountKeyProblem::DeviceNotFound)
    );
}

#[tokio::test]
async fn spec_acctkey_016_an_old_or_strange_record_is_refused() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    laptop.keys().status().await.unwrap();
    let unavailable = Err(AccountKeyProblem::Service(KeyServiceProblem::Unavailable));
    laptop.directory.tell(Lie::OldAccountKey(1));
    assert_eq!(laptop.keys().status().await, unavailable);
    laptop.directory.tell(Lie::NoAccountKey);
    assert_eq!(laptop.keys().status().await, unavailable);
    let elsewhere = Cloud::new();
    let stranger = elsewhere.first_device(1, 1, 1).await;
    for next in 2..4 {
        let other = elsewhere.next_device(&stranger, next).await;
        stranger
            .keys()
            .remove_device(order(stranger.keys()), &other.name, Some("code 1"))
            .await
            .unwrap();
        let theirs = elsewhere.service.history(&account(1)).pop().unwrap();
        laptop.directory.tell(Lie::AccountKey(Box::new(theirs)));
        let told = laptop.keys().status().await.map(|view| view.status);
        assert!(!matches!(told, Ok(Status::Ready | Status::Changing)));
        assert_eq!(laptop.secret(), desktop.secret());
    }
    let mut unsigned = cloud.service.history(&account(1)).pop().unwrap();
    unsigned.revision += 1;
    laptop.directory.tell(Lie::AccountKey(Box::new(unsigned)));
    assert_eq!(
        laptop.keys().status().await,
        Err(AccountKeyProblem::NotTrusted)
    );
    laptop.directory.tell(Lie::None);
    assert_eq!(laptop.keys().status().await.unwrap().status, Status::Ready);
    assert_eq!(laptop.secret(), desktop.secret());
}

#[tokio::test]
async fn spec_acctkey_017_a_shared_key_opens_for_the_person_and_nobody_else() {
    let cloud = Cloud::new();
    let mine = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 2, 2).await;
    let other = cloud.first_device(3, 3, 3).await;
    let key = mine.new_key().await;
    let id = key.key.key.as_str();
    mine.keys()
        .share_artifact_key(order_by(mine.keys(), by_person()), id, &friend.account)
        .await
        .unwrap();
    let opened = friend
        .keys()
        .open_artifact_key(&mine.account, id, KeyUse::Copy, None)
        .await
        .unwrap();
    assert_eq!(opened.secret.expose(), key.secret.expose());
    assert!(other
        .keys()
        .open_artifact_key(&mine.account, id, KeyUse::Copy, None)
        .await
        .is_err());
    assert_eq!(
        friend
            .keys()
            .open_artifact_key(&other.account, id, KeyUse::Copy, None)
            .await
            .err(),
        Some(AccountKeyProblem::NotTrusted)
    );
    let old = cloud.service.versions(id).pop().unwrap();
    mine.keys()
        .share_artifact_key(order_by(mine.keys(), by_person()), id, &other.account)
        .await
        .unwrap();
    friend
        .keys()
        .open_artifact_key(&mine.account, id, KeyUse::Copy, None)
        .await
        .unwrap();
    friend.directory.tell(Lie::ArtifactKey(Box::new(old)));
    assert_eq!(
        friend
            .keys()
            .open_artifact_key(&mine.account, id, KeyUse::Copy, None)
            .await
            .err(),
        Some(AccountKeyProblem::Service(KeyServiceProblem::Unavailable))
    );
    friend.directory.tell(Lie::None);
    mine.keys()
        .stop_sharing_artifact_key(order_by(mine.keys(), by_person()), id, &friend.account)
        .await
        .unwrap();
    assert!(friend
        .keys()
        .open_artifact_key(&mine.account, id, KeyUse::Copy, None)
        .await
        .is_err());
}

#[tokio::test]
async fn spec_acctkey_017_people_keep_access_when_keys_are_replaced_and_leave_when_removed() {
    let cloud = Cloud::new();
    let mine = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&mine, 4).await;
    let friend = cloud.first_device(2, 2, 2).await;
    let left = cloud.first_device(3, 3, 3).await;
    let key = mine.new_key().await;
    let id = key.key.key.as_str();
    for person in [&friend, &left] {
        mine.keys()
            .share_artifact_key(order_by(mine.keys(), by_person()), id, &person.account)
            .await
            .unwrap();
    }
    cloud
        .readers
        .gone
        .lock()
        .unwrap()
        .push(left.account.clone());
    mine.keys()
        .remove_device(order(mine.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    assert_eq!(mine.keys().keep_up().await, Ok(Upkept::Resting));
    let opened = friend
        .keys()
        .open_artifact_key(&mine.account, id, KeyUse::Copy, None)
        .await
        .unwrap();
    assert_eq!(opened.key.version, 2);
    assert_ne!(opened.secret.expose(), key.secret.expose());
    assert!(left
        .keys()
        .open_artifact_key(&mine.account, id, KeyUse::Copy, None)
        .await
        .is_err());
}

#[tokio::test]
async fn spec_acctkey_017_a_person_whose_key_was_swapped_is_not_shared_with_until_trusted_again() {
    let cloud = Cloud::new();
    let mine = cloud.first_device(1, 1, 1).await;
    let elsewhere = Cloud::new();
    let friend = cloud.first_device(2, 2, 2).await;
    let imposter = elsewhere.first_device(2, 2, 3).await;
    let key = mine.new_key().await;
    let id = key.key.key.as_str();
    mine.keys()
        .share_artifact_key(order_by(mine.keys(), by_person()), id, &friend.account)
        .await
        .unwrap();
    let theirs = elsewhere.service.history(&imposter.account).pop().unwrap();
    cloud.service.replace_account(&friend.account, vec![theirs]);
    let changed = mine.keys().check_code(&friend.account).await.unwrap_err();
    assert_eq!(
        mine.keys()
            .share_artifact_key(order_by(mine.keys(), by_person()), id, &friend.account)
            .await,
        Err(changed.clone())
    );
    let AccountKeyProblem::PersonChanged { code } = &changed else {
        panic!("the new code is told");
    };
    assert_eq!(
        mine.keys()
            .trust_person_again(order(mine.keys()), &friend.account, "00000")
            .await,
        Err(changed.clone())
    );
    mine.keys()
        .trust_person_again(order(mine.keys()), &friend.account, code)
        .await
        .unwrap();
    assert_eq!(
        mine.keys().check_code(&friend.account).await.as_ref(),
        Ok(code)
    );
    mine.keys()
        .share_artifact_key(order_by(mine.keys(), by_person()), id, &friend.account)
        .await
        .unwrap();
}

fn has_servers(cloud: &Cloud, key: &str) -> bool {
    cloud.service.versions(key).iter().any(|one| {
        one.holders
            .iter()
            .any(|held| matches!(held.holder, KeyHolder::Server { .. }))
    })
}

#[tokio::test]
async fn spec_acctkey_019_server_access_reaches_every_key_and_leaves_with_a_new_one() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let mut keys = Vec::new();
    for number in 0..5 {
        let key = laptop.new_key().await;
        cloud.copies.put(&format!("doc {number}"), &key, 1);
        keys.push(key);
    }
    assert!(!has_servers(&cloud, &keys[0].key.key));
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .unwrap();
    assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
    assert!(keys.iter().all(|key| has_servers(&cloud, &key.key.key)));
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), false)
        .await
        .unwrap();
    cloud.copies.fail.store(true, Ordering::SeqCst);
    assert!(laptop.keys().keep_up().await.is_err());
    assert_eq!(
        laptop.keys().status().await.unwrap().status,
        Status::Changing
    );
    cloud.copies.fail.store(false, Ordering::SeqCst);
    assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
    for key in &keys {
        let versions = cloud.service.versions(&key.key.key);
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].key.version, 2);
        assert!(!has_servers(&cloud, &key.key.key));
    }
}

#[tokio::test]
async fn spec_acctkey_019_a_version_a_copy_still_uses_is_never_lost() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let key = laptop.new_key().await;
    cloud.service.use_versions(vec![KeyRef {
        key: key.key.key.clone(),
        version: 1,
    }]);
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    assert_eq!(
        laptop.keys().keep_up().await,
        Err(AccountKeyProblem::Service(KeyServiceProblem::KeyInUse))
    );
    assert_eq!(cloud.service.versions(&key.key.key).len(), 2);
    cloud.service.use_versions(Vec::new());
    assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
    assert_eq!(cloud.service.versions(&key.key.key).len(), 1);
}

#[tokio::test]
async fn spec_acctkey_020_one_key_id_gives_one_key_through_crashes_and_races() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let id = support::key_id();
    laptop
        .directory
        .fail_next([Fault::Offline, Fault::Offline, Fault::Offline]);
    for _ in 0..3 {
        let offline = laptop.key(&id).await;
        assert!(offline.is_err());
    }
    let (here, there) = tokio::join!(laptop.key(&id), desktop.key(&id));
    let again = laptop.key(&id);
    let again = again.await.unwrap();
    assert_eq!(here.unwrap().secret.expose(), again.secret.expose());
    assert_eq!(there.unwrap().secret.expose(), again.secret.expose());
    assert_eq!(cloud.service.versions(&id).len(), 1);
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    assert_eq!(
        laptop.key(&id).await.err(),
        Some(AccountKeyProblem::KeyChanging)
    );
    laptop.keys().keep_up().await.unwrap();
    let new = laptop.key(&id).await;
    assert_eq!(new.unwrap().key.version, 2);
    for _ in 0..2 {
        laptop
            .keys()
            .remove_artifact_key(order_by(laptop.keys(), Initiator::Upkeep), &id)
            .await
            .unwrap();
        assert!(cloud.service.versions(&id).is_empty());
    }
}

#[tokio::test]
async fn spec_acctkey_020_a_race_for_the_first_version_ends_with_the_stored_key() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let id = support::key_id();
    laptop.keys().status().await.unwrap();
    laptop.directory.tell(Lie::NoArtifactKeyOnce);
    let theirs = desktop.key(&id);
    let theirs = theirs.await.unwrap();
    let mine = laptop.key(&id).await;
    assert_eq!(mine.unwrap().secret.expose(), theirs.secret.expose());
}

#[tokio::test]
async fn spec_acctkey_021_a_copy_is_the_owners_only_when_the_owner_signed_those_words() {
    let cloud = Cloud::new();
    let mine = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&mine, 4).await;
    let friend = cloud.first_device(2, 2, 2).await;
    let key = KeyRef {
        key: support::key_id(),
        version: 1,
    };
    let contents: ContentsDigest = format!("sha256:{}", "ab".repeat(32));
    let details = nessa_cloud_sealing::to_text(&[1; 40]);
    let copy = UnsignedCopy {
        gateway: "gateway",
        artifact: "artifact",
        revision: 1,
        key: &key,
        details: &details,
        contents: &contents,
    };
    let signed = mine.keys().sign_copy(copy).await.unwrap();
    assert_eq!(signed.account_key_version, 1);
    for reader in [&mine, &desktop, &friend] {
        let keys = reader.keys();
        let is_signed = keys.copy_is_signed(&mine.account, copy, &signed).await;
        assert_eq!(is_signed, Ok(true));
        let other = UnsignedCopy {
            revision: 2,
            ..copy
        };
        let is_signed = keys.copy_is_signed(&mine.account, other, &signed).await;
        assert_eq!(is_signed, Ok(false));
        let ahead = CopySignature {
            account_key_version: 2,
            ..signed.clone()
        };
        let is_signed = keys.copy_is_signed(&mine.account, copy, &ahead).await;
        assert_eq!(is_signed, Ok(false));
    }
    let theirs = friend.keys().sign_copy(copy).await.unwrap();
    let keys = mine.keys();
    let is_signed = keys.copy_is_signed(&mine.account, copy, &theirs).await;
    assert_eq!(is_signed, Ok(false));
    keys.remove_device(order(keys), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    let is_signed = keys.copy_is_signed(&mine.account, copy, &signed).await;
    assert_eq!(is_signed, Ok(true));
    assert_eq!(
        friend
            .keys()
            .copy_is_signed(&mine.account, copy, &signed)
            .await,
        Err(AccountKeyProblem::Service(KeyServiceProblem::Unavailable))
    );
    let removed = cloud.next_device(&mine, 5).await;
    keys.remove_device(order(keys), &removed.name, Some("code 1"))
        .await
        .unwrap();
    let is_signed = keys.copy_is_signed(&mine.account, copy, &signed).await;
    assert_eq!(is_signed, Ok(true));
    keys.keep_up().await.unwrap();
    assert_eq!(
        keys.copy_is_signed(&mine.account, copy, &signed).await,
        Err(AccountKeyProblem::KeyChanging)
    );
    let signed = keys.sign_copy(copy).await.unwrap();
    assert_eq!(signed.account_key_version, 3);
    let is_signed = friend
        .keys()
        .copy_is_signed(&mine.account, copy, &signed)
        .await;
    assert_eq!(is_signed, Ok(true));
}

#[tokio::test]
async fn spec_acctkey_017_sharing_twice_leaves_one_entry_and_both_see_the_same_code() {
    let cloud = Cloud::new();
    let mine = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 2, 2).await;
    let id = support::key_id();
    mine.key(&id).await.unwrap();
    for lost in 0..6 {
        mine.directory
            .fail_next(std::iter::repeat_n(Fault::AnswerLost, lost));
        while mine
            .keys()
            .share_artifact_key(order_by(mine.keys(), by_person()), &id, &friend.account)
            .await
            .is_err()
        {}
    }
    assert_eq!(
        mine.keys().people_with_key(&id).await,
        Ok(vec![friend.account.clone()])
    );
    let told = mine.keys().check_code(&friend.account).await.unwrap();
    assert_eq!(
        told,
        friend.keys().check_code(&friend.account).await.unwrap()
    );
    assert_ne!(told, mine.keys().check_code(&mine.account).await.unwrap());
    assert_eq!(told.split(' ').map(str::len).collect::<Vec<_>>(), [5; 6]);
}

#[tokio::test]
async fn spec_acctkey_011_waiting_work_is_told_when_the_key_is_ready_and_when_it_is_gone() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    assert_eq!(*laptop.keys().ready().borrow(), Some(1));
    let desktop = cloud.device(1, 2, None);
    let mut ready = desktop.keys().ready();
    assert_eq!(*ready.borrow_and_update(), None);
    support::lets_in(&laptop, &desktop).await;
    assert!(ready.has_changed().unwrap());
    assert_eq!(*ready.borrow_and_update(), Some(1));
    desktop.vault.lock(true);
    assert!(desktop.keys().status().await.is_err());
    assert_eq!(*ready.borrow_and_update(), None);
    desktop.vault.lock(false);
    desktop.keys().status().await.unwrap();
    assert_eq!(*ready.borrow_and_update(), Some(1));
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    desktop.keys().status().await.unwrap();
    assert_eq!(*ready.borrow_and_update(), None);
}

#[tokio::test]
async fn spec_acctkey_017_a_key_the_service_made_or_changed_is_never_used() {
    let cloud = Cloud::new();
    let mine = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 2, 2).await;
    let id = support::key_id();
    let key = mine.key(&id).await;
    let key = key.unwrap();
    mine.keys()
        .share_artifact_key(order_by(mine.keys(), by_person()), &id, &friend.account)
        .await
        .unwrap();
    let real = cloud.service.versions(&id).pop().unwrap();
    let planted: Vec<_> = real
        .holders
        .iter()
        .map(|one| {
            let KeyHolder::Account { account, .. } = &one.holder else {
                panic!("only people hold it");
            };
            let to = if *account == mine.account {
                &mine
            } else {
                &friend
            };
            let to = nessa_cloud_sealing::AccountKeys::of(
                &to.vault.kept(account).held.unwrap().key.secret,
            );
            let locked = nessa_cloud_sealing::lock_artifact_key(
                &support::OsEntropy,
                &nessa_cloud_sealing::ArtifactSecret::random(&support::OsEntropy).unwrap(),
                nessa_cloud_sealing::ArtifactKeyLock {
                    key: &key.key,
                    owner: &mine.account,
                    account,
                    account_key_version: 1,
                },
                &to.unwrap().halves().sealing,
            );
            nessa_cloud_contract::LockedKey {
                holder: one.holder.clone(),
                locked: locked.unwrap(),
            }
        })
        .collect();
    let forged = ArtifactKey {
        holders: planted,
        ..real
    };
    for reader in [&mine, &friend] {
        let lie = Lie::ArtifactKey(Box::new(forged.clone()));
        reader.directory.tell(lie);
        assert_eq!(
            reader
                .keys()
                .open_artifact_key(&mine.account, &id, KeyUse::Copy, None)
                .await
                .err(),
            Some(AccountKeyProblem::NotTrusted)
        );
    }
    assert_eq!(
        mine.key(&id).await.err(),
        Some(AccountKeyProblem::NotTrusted)
    );
}

#[tokio::test]
async fn spec_acctkey_017_a_persons_next_key_counts_only_when_the_old_one_signed_it() {
    let cloud = Cloud::new();
    let mine = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 2, 2).await;
    let spare = cloud.next_device(&friend, 3).await;
    mine.keys().check_code(&friend.account).await.unwrap();
    friend
        .keys()
        .remove_device(order(friend.keys()), &spare.name, Some("code 2"))
        .await
        .unwrap();
    mine.keys().check_code(&friend.account).await.unwrap();
    let elsewhere = Cloud::new();
    let imposter = elsewhere.first_device(2, 2, 2).await;
    for number in 4..6 {
        let spare = elsewhere.next_device(&imposter, number).await;
        imposter
            .keys()
            .remove_device(order(imposter.keys()), &spare.name, Some("code 2"))
            .await
            .unwrap();
    }
    let theirs = elsewhere.service.history(&friend.account);
    assert_eq!(theirs.last().unwrap().public_key.version, 3);
    cloud.service.replace_account(&friend.account, theirs);
    assert_eq!(
        mine.keys().check_code(&friend.account).await.err(),
        Some(AccountKeyProblem::PersonChanged {
            code: imposter.keys().check_code(&friend.account).await.unwrap()
        })
    );
}

#[tokio::test]
async fn spec_acctkey_019_a_choice_made_while_keys_are_locked_again_is_not_lost() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let id = support::key_id();
    let key = laptop.key(&id).await;
    cloud.copies.put("report", &key.unwrap(), 1);
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    let (reached, go_on) = (std::sync::Arc::default(), std::sync::Arc::default());
    *cloud.copies.pause.lock().unwrap() = Some((
        std::sync::Arc::clone(&reached),
        std::sync::Arc::clone(&go_on),
    ));
    let (kept, ()) = tokio::join!(laptop.keys().keep_up(), async {
        tokio::sync::Notify::notified(&reached).await;
        laptop
            .keys()
            .set_server_access(order(laptop.keys()), true)
            .await
            .unwrap();
        go_on.notify_one();
    });
    assert_eq!(kept, Ok(Upkept::Resting));
    assert!(has_servers(&cloud, &id));
}

#[tokio::test]
async fn spec_acctkey_015_a_removal_the_service_held_back_helps_no_device_removed_later() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 2).await;
    let tablet = cloud.next_device(&laptop, 3).await;
    laptop.keys().status().await.unwrap();
    cloud.service.hold_back_saves(true);
    assert!(laptop
        .keys()
        .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
        .await
        .is_err());
    cloud.service.hold_back_saves(false);
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &tablet.name, Some("code 1"))
        .await
        .unwrap();
    let held_back = cloud.service.held_back().pop().unwrap();
    tablet.directory.tell(Lie::AccountKey(Box::new(held_back)));
    tablet.keys().status().await.unwrap();
    assert!(tablet.secret().is_some());
    assert_ne!(tablet.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_acctkey_019_a_key_the_servers_can_open_is_not_given_out_once_access_is_off() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .unwrap();
    laptop.keys().keep_up().await.unwrap();
    let id = support::key_id();
    laptop.key(&id).await.unwrap();
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), false)
        .await
        .unwrap();
    for device in [&laptop, &desktop] {
        assert_eq!(
            device.key(&id).await.err(),
            Some(AccountKeyProblem::KeyChanging)
        );
        assert_eq!(
            device.keys().status().await.unwrap().status,
            Status::Changing
        );
    }
    desktop.directory.tell(Lie::NoServersListed);
    assert_eq!(desktop.keys().keep_up().await, Ok(Upkept::Resting));
    assert!(!has_servers(&cloud, &id));
    assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
    assert_eq!(laptop.key(&id).await.unwrap().key.version, 2);
}

#[tokio::test]
async fn spec_acctkey_020_a_key_made_while_access_was_turned_off_is_made_again() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .unwrap();
    laptop.keys().keep_up().await.unwrap();
    let id = support::key_id();
    let gate = laptop.directory.pause_at_make();
    let (made, ()) = tokio::join!(laptop.key(&id), async {
        gate.reached.notified().await;
        laptop
            .keys()
            .set_server_access(order(laptop.keys()), false)
            .await
            .unwrap();
        laptop.keys().keep_up().await.unwrap();
        gate.go_on.notify_one();
    });
    assert_eq!(made.err(), Some(AccountKeyProblem::KeyChanging));
    assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
    assert!(!has_servers(&cloud, &id));
    laptop.key(&id).await.unwrap();
}

#[tokio::test]
async fn spec_acctkey_019_a_device_that_gets_in_finishes_what_a_lost_one_started() {
    let cloud = Cloud::new();
    let lost = cloud.first_device(1, 1, 1).await;
    let old = cloud.next_device(&lost, 2).await;
    let id = support::key_id();
    lost.key(&id).await.unwrap();
    lost.keys()
        .remove_device(order(lost.keys()), &old.name, Some("code 1"))
        .await
        .unwrap();
    let new = cloud.device(1, 3, None);
    new.keys()
        .recover(order(new.keys()), "code 1")
        .await
        .unwrap();
    assert_eq!(new.keys().status().await.unwrap().status, Status::Changing);
    assert_eq!(new.keys().keep_up().await, Ok(Upkept::Resting));
    assert_eq!(new.keys().status().await.unwrap().status, Status::Ready);
    assert_eq!(new.key(&id).await.unwrap().key.version, 2);
}

#[tokio::test]
async fn spec_acctkey_019_one_key_that_fails_does_not_stop_the_others() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let mut ids = Vec::new();
    for number in 0..4 {
        let key = laptop.new_key().await;
        cloud.copies.put(&format!("doc {number}"), &key, 1);
        ids.push(key.key.key);
    }
    ids.sort();
    let stored = cloud.copies.stored.lock().unwrap().clone();
    let bad = stored.iter().find(|(_, (key, _))| *key == ids[0]);
    cloud
        .copies
        .bad
        .lock()
        .unwrap()
        .push(bad.unwrap().0.clone());
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    assert!(laptop.keys().keep_up().await.is_err());
    let versions = |id: &str| {
        let of_key = cloud.service.versions(id);
        of_key.iter().map(|one| one.key.version).collect::<Vec<_>>()
    };
    for id in &ids[1..] {
        assert_eq!(versions(id), [2]);
    }
    assert_eq!(versions(&ids[0]), [1, 2]);
    assert_eq!(
        laptop.keys().status().await.unwrap().status,
        Status::Changing
    );
    cloud.copies.bad.lock().unwrap().clear();
    assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
}

#[tokio::test]
async fn spec_acctkey_016_a_device_that_was_shut_out_does_not_start_from_an_older_record() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    desktop.keys().status().await.unwrap();
    assert_eq!(desktop.secret(), None);
    desktop.directory.tell(Lie::OldAccountKey(1));
    assert_eq!(
        desktop
            .keys()
            .recover(order(desktop.keys()), "code 1")
            .await,
        Err(AccountKeyProblem::Service(KeyServiceProblem::Unavailable))
    );
    assert_eq!(desktop.directory.saves_sent(), 0);
    desktop.directory.tell(Lie::None);
    desktop
        .keys()
        .recover(order(desktop.keys()), "code 1")
        .await
        .unwrap();
    assert_eq!(desktop.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_acctkey_018_an_answer_after_signing_out_gives_no_key_and_keeps_nobody() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 2, 2).await;
    let id = support::key_id();
    laptop.key(&id).await.unwrap();
    let held = laptop.directory.hold_answers().await;
    let ((), key) = tokio::join!(
        async {
            laptop.directory.somebody_waits().await;
            laptop.sign_out();
            drop(held);
        },
        laptop.key(&id)
    );
    assert_eq!(key.err(), Some(AccountKeyProblem::NotConnected));
    laptop.sign_in();
    laptop.sign_out_at_next_read();
    assert_eq!(
        laptop.key(&id).await.err(),
        Some(AccountKeyProblem::NotConnected)
    );
    laptop.sign_in();
    laptop.sign_out_at_next_read();
    assert_eq!(
        laptop.keys().check_code(&friend.account).await,
        Err(AccountKeyProblem::NotConnected)
    );
    assert!(!laptop.vault.knows(&laptop.account, &friend.account));
}

#[tokio::test]
async fn spec_acctkey_018_what_a_device_does_by_itself_is_on_record_with_its_outcome() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    desktop.vault.may_take(false);
    assert_eq!(desktop.keys().keep_up().await, Ok(Upkept::NeedsUnlock));
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    desktop.keys().status().await.unwrap();
    let records = desktop.audit.records.lock().unwrap();
    let ended = |action: &Action| {
        records
            .iter()
            .filter(|one| one.action == *action)
            .map(|one| one.outcome)
            .collect::<Vec<_>>()
    };
    let done = [Outcome::Requested, Outcome::Done];
    assert_eq!(ended(&Action::GetIn), done);
    assert_eq!(ended(&Action::DropAccountKey), done);
    assert_eq!(
        ended(&Action::TakeRecoveryCode),
        [
            Outcome::Requested,
            Outcome::Failed {
                cause: "needs_unlock"
            }
        ]
    );
}

#[tokio::test]
async fn spec_acctkey_018_work_that_ends_after_signing_out_settles_nothing() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 2).await;
    let friend = cloud.first_device(2, 3, 2).await;
    let mut theirs = friend.vault.kept(&friend.account);
    theirs.settled = None;
    laptop.vault.put_back(&friend.account, theirs);
    let key = laptop.new_key().await;
    cloud.copies.put("report", &key, 1);
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
        .await
        .unwrap();
    let before = laptop.vault.kept(&laptop.account).settled;
    laptop.becomes_at_next_read(&friend);
    assert_eq!(
        laptop.keys().keep_up().await,
        Err(AccountKeyProblem::NotConnected)
    );
    assert_eq!(cloud.service.versions(&key.key.key)[0].key.version, 1);
    laptop.sign_in();
    laptop.keys().keep_up().await.unwrap();
    let mut mine = laptop.vault.kept(&laptop.account);
    mine.settled = before;
    laptop.vault.put_back(&laptop.account, mine);
    laptop.becomes_at_next_read(&friend);
    assert_eq!(
        laptop.keys().keep_up().await,
        Err(AccountKeyProblem::NotConnected)
    );
    assert_eq!(laptop.vault.kept(&laptop.account).settled, before);
    assert_eq!(laptop.vault.kept(&friend.account).settled, None);
}

#[tokio::test]
async fn spec_acctkey_019_a_key_made_while_access_is_turned_on_reaches_the_servers() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let id = support::key_id();
    let gate = laptop.directory.pause_at_make();
    let (made, ()) = tokio::join!(laptop.key(&id), async {
        gate.reached.notified().await;
        laptop
            .keys()
            .set_server_access(order(laptop.keys()), true)
            .await
            .unwrap();
        laptop.keys().keep_up().await.unwrap();
        gate.go_on.notify_one();
    });
    made.unwrap();
    assert!(!has_servers(&cloud, &id));
    assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
    assert!(has_servers(&cloud, &id));
}

#[tokio::test]
async fn spec_acctkey_017_a_key_that_only_pretends_to_follow_is_not_shared_with() {
    let cloud = Cloud::new();
    let mine = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 2, 2).await;
    let spare = cloud.next_device(&friend, 3).await;
    let key = mine.new_key().await;
    mine.keys().check_code(&friend.account).await.unwrap();
    friend
        .keys()
        .remove_device(order(friend.keys()), &spare.name, Some("code 2"))
        .await
        .unwrap();
    let elsewhere = Cloud::new();
    elsewhere.first_device(2, 2, 2).await;
    let mut forged = elsewhere.service.history(&friend.account)[0]
        .public_key
        .clone();
    forged.version = 2;
    mine.directory.tell(Lie::NewestPerson(Box::new(forged)));
    let shared = mine
        .keys()
        .share_artifact_key(
            order_by(mine.keys(), by_person()),
            &key.key.key,
            &friend.account,
        )
        .await;
    assert!(matches!(
        shared,
        Err(AccountKeyProblem::PersonChanged { .. })
    ));
    mine.directory.tell(Lie::None);
    mine.keys()
        .share_artifact_key(
            order_by(mine.keys(), by_person()),
            &key.key.key,
            &friend.account,
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn spec_acctkey_019_an_old_list_does_not_bring_back_a_key_the_servers_had() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let id = support::key_id();
    let key = laptop.key(&id).await.unwrap();
    let old = cloud.service.versions(&id).pop().unwrap();
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .unwrap();
    laptop.keys().keep_up().await.unwrap();
    assert!(has_servers(&cloud, &id));
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), false)
        .await
        .unwrap();
    laptop.directory.tell(Lie::ArtifactKey(Box::new(old)));
    let _ = laptop.keys().keep_up().await;
    assert_eq!(
        laptop.key(&id).await.err(),
        Some(AccountKeyProblem::Service(KeyServiceProblem::Unavailable))
    );
    laptop.directory.tell(Lie::None);
    assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
    assert_ne!(
        laptop.key(&id).await.unwrap().secret.expose(),
        key.secret.expose()
    );
}

#[tokio::test]
async fn spec_acctkey_019_nothing_more_goes_to_the_servers_once_access_is_off() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    for number in 0..6 {
        let key = laptop.new_key().await;
        cloud.copies.put(&format!("doc {number}"), &key, 1);
    }
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .unwrap();
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    let (reached, go_on) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    *cloud.copies.pause.lock().unwrap() = Some((reached.clone(), go_on.clone()));
    let (kept, at_off) = tokio::join!(laptop.keys().keep_up(), async {
        reached.notified().await;
        laptop
            .keys()
            .set_server_access(order(laptop.keys()), false)
            .await
            .unwrap();
        go_on.notify_one();
        laptop.directory.server_locks()
    });
    assert_eq!(kept, Ok(Upkept::Resting));
    assert_eq!((at_off, laptop.directory.server_locks()), (1, 1));
}

#[tokio::test]
async fn spec_acctkey_019_a_run_that_missed_a_key_does_not_count_as_finished() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    laptop.new_key().await;
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .unwrap();
    laptop.keys().keep_up().await.unwrap();
    let id = support::key_id();
    let make = laptop.directory.pause_at_make();
    let (up, told) = (Notify::new(), Notify::new());
    let (made, kept, ()) = tokio::join!(
        async {
            let made = laptop.key(&id).await;
            told.notify_one();
            made
        },
        async {
            up.notified().await;
            laptop.keys().keep_up().await
        },
        async {
            make.reached.notified().await;
            laptop
                .keys()
                .set_server_access(order(laptop.keys()), false)
                .await
                .unwrap();
            let read = laptop.directory.pause_at_read();
            up.notify_one();
            read.reached.notified().await;
            make.go_on.notify_one();
            told.notified().await;
            read.go_on.notify_one();
        }
    );
    assert!(made.is_err());
    kept.unwrap();
    assert_eq!(laptop.keys().keep_up().await, Ok(Upkept::Resting));
    assert!(!has_servers(&cloud, &id));
}

#[tokio::test]
async fn spec_acctkey_023_a_choice_that_failed_can_not_come_back_after_the_opposite_one() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    cloud.service.hold_back_saves(true);
    assert!(laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .is_err());
    cloud.service.hold_back_saves(false);
    let on = cloud.service.held_back().pop().unwrap();
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), false)
        .await
        .unwrap();
    laptop.directory.tell(Lie::AccountKey(Box::new(on)));
    assert!(laptop.keys().status().await.is_err());
    laptop.directory.tell(Lie::None);
    let status = laptop.keys().status().await.unwrap();
    assert_eq!(status.server_access, Some(false));
}

#[tokio::test]
async fn spec_acctkey_016_another_record_in_the_place_of_an_accepted_one_is_refused() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    cloud.service.hold_back_saves(true);
    assert!(laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .is_err());
    cloud.service.hold_back_saves(false);
    let on = cloud.service.held_back().pop().unwrap();
    let phone = cloud.next_device(&laptop, 2).await;
    laptop.keys().keep_up().await.unwrap();
    laptop.directory.tell(Lie::AccountKey(Box::new(on)));
    assert!(laptop.keys().status().await.is_err());
    assert!(laptop.key(&support::key_id()).await.is_err());
    assert_eq!(laptop.directory.server_locks(), 0);
    laptop.directory.tell(Lie::None);
    assert_eq!(
        laptop
            .keys()
            .devices(&order(laptop.keys()))
            .await
            .unwrap()
            .len(),
        2
    );
    assert_eq!(phone.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_acctkey_019_keys_that_always_fail_do_not_keep_the_others_waiting() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let mut made = Vec::new();
    for number in 0..6 {
        let key = laptop.new_key().await;
        let copy = format!("doc {number}");
        cloud.copies.put(&copy, &key, 1);
        made.push((key.key.key, copy));
    }
    made.sort();
    let bad = made[..3].iter().map(|(_, copy)| copy.clone());
    cloud.copies.bad.lock().unwrap().extend(bad);
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    for _ in 0..2 {
        assert!(laptop.keys().keep_up().await.is_err());
    }
    for (id, _) in &made[3..] {
        let versions = cloud.service.versions(id);
        assert_eq!(versions.last().unwrap().key.version, 2);
    }
}

fn a_copy<'a>(key: &'a KeyRef, contents: &'a ContentsDigest) -> UnsignedCopy<'a> {
    UnsignedCopy {
        gateway: "gateway",
        artifact: "report",
        revision: 9,
        key,
        details: "AAAA",
        contents,
    }
}

#[tokio::test]
async fn spec_acctkey_021_a_removed_device_signs_nothing_once_its_removal_is_finished() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let thief = cloud.next_device(&laptop, 2).await;
    let before = thief.vault.kept(&thief.account);
    let revision = before.held.as_ref().unwrap().accepted.seen.revision;
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &thief.name, Some("code 1"))
        .await
        .unwrap();
    laptop.keys().keep_up().await.unwrap();
    thief.vault.put_back(&thief.account, before);
    thief.directory.tell(Lie::OldAccountKey(revision));
    let key = KeyRef {
        key: support::key_id(),
        version: 1,
    };
    let contents = format!("sha256:{}", "cd".repeat(32));
    let copy = a_copy(&key, &contents);
    let forged = thief.keys().sign_copy(copy).await.unwrap();
    assert_eq!(
        laptop
            .keys()
            .copy_is_signed(&laptop.account, copy, &forged)
            .await,
        Err(AccountKeyProblem::KeyChanging)
    );
}

#[tokio::test]
async fn spec_acctkey_015_a_removed_device_drops_the_key_when_the_audit_is_full() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    desktop.audit.full.store(true, Ordering::SeqCst);
    assert_eq!(
        desktop.keys().status().await.err(),
        Some(AccountKeyProblem::AuditUnavailable)
    );
    assert_eq!(desktop.secret(), None);
}

#[tokio::test]
async fn spec_acctkey_018_a_list_of_people_is_not_told_after_signing_out() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let id = laptop.new_key().await.key.key;
    laptop.sign_out_at_next_read();
    assert_eq!(
        laptop.keys().people_with_key(&id).await,
        Err(AccountKeyProblem::NotConnected)
    );
}

#[tokio::test]
async fn spec_acctkey_020_a_key_for_copies_never_opens_as_a_key_for_a_page() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let keys = laptop.keys();
    let (copy, page) = (support::key_id(), support::key_id());
    laptop.key(&copy).await.unwrap();
    keys.artifact_key_for(order_by(keys, Initiator::Upkeep), &page, KeyUse::Page)
        .await
        .unwrap();
    let refused = Some(AccountKeyProblem::NotTrusted);
    assert_eq!(laptop.key(&page).await.err(), refused);
    assert_eq!(
        keys.open_artifact_key(&laptop.account, &copy, KeyUse::Page, None)
            .await
            .err(),
        refused
    );
    let mut told = cloud.service.versions(&copy).pop().unwrap();
    told.r#use = KeyUse::Page;
    laptop.directory.tell(Lie::ArtifactKey(Box::new(told)));
    assert_eq!(
        keys.open_artifact_key(&laptop.account, &copy, KeyUse::Page, None)
            .await
            .err(),
        refused
    );
    laptop.directory.tell(Lie::None);
    let first = cloud.service.versions(&page)[0].key.clone();
    cloud.service.use_versions(vec![first]);
    keys.remove_device(order(keys), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    assert_eq!(keys.keep_up().await, Ok(Upkept::Resting));
    let versions = cloud.service.versions(&page);
    assert_eq!(versions.len(), 2);
    assert!(versions.iter().all(|one| one.r#use == KeyUse::Page));
}

#[tokio::test]
async fn spec_acctkey_032_a_links_key_stays_the_same_and_goes_to_no_server() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let friend = cloud.first_device(2, 7, 2).await;
    let keys = laptop.keys();
    let id = format!("{LINK_KEY_START}{}", "0".repeat(28));
    let access = async |to| {
        keys.set_server_access(order(keys), to).await.unwrap();
        assert_eq!(keys.keep_up().await, Ok(Upkept::Resting));
    };
    access(true).await;
    let first = keys
        .artifact_key_for(order(keys), &id, KeyUse::Page)
        .await
        .unwrap();
    keys.share_artifact_key(order(keys), &id, &friend.account)
        .await
        .unwrap();
    for number in 2..=4 {
        let removed = cloud.next_device(&laptop, number).await;
        keys.remove_device(order(keys), &removed.name, Some("code 1"))
            .await
            .unwrap();
        assert_eq!(keys.keep_up().await, Ok(Upkept::Resting));
        access(false).await;
        access(true).await;
        let versions = cloud.service.versions(&id);
        assert_eq!(versions.len(), 1);
        assert_eq!(versions[0].key, first.key);
        assert!(!has_servers(&cloud, &id));
        for device in [&laptop, &friend] {
            let opened = device
                .keys()
                .open_artifact_key(&laptop.account, &id, KeyUse::Page, Some(1))
                .await
                .unwrap();
            assert_eq!(opened.secret.expose(), first.secret.expose());
        }
    }
}

#[tokio::test]
async fn spec_acctkey_032_a_removed_device_can_not_choose_a_links_key() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let thief = cloud.next_device(&laptop, 2).await;
    let id = format!("{LINK_KEY_START}{}", "0".repeat(28));
    let theirs = thief
        .keys()
        .artifact_key_for(order(thief.keys()), &id, KeyUse::Page)
        .await
        .unwrap();
    let forged = cloud.service.versions(&id);
    cloud.service.replace_key(&id, Vec::new());
    let keys = laptop.keys();
    keys.remove_device(order(keys), &thief.name, Some("code 1"))
        .await
        .unwrap();
    assert_eq!(keys.keep_up().await, Ok(Upkept::Resting));
    cloud.service.replace_key(&id, forged);
    let made = async || keys.artifact_key_for(order(keys), &id, KeyUse::Page).await;
    assert_eq!(made().await.err(), Some(AccountKeyProblem::KeyChanging));
    assert_eq!(keys.keep_up().await, Ok(Upkept::Resting));
    let mine = made().await.unwrap();
    assert_ne!(mine.secret.expose(), theirs.secret.expose());
}

#[tokio::test]
async fn spec_acctkey_019_open_work_is_told_when_its_key_is_replaced_on_every_device() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    let phone = cloud.next_device(&laptop, 3).await;
    let id = support::key_id();
    laptop.key(&id).await.unwrap();
    for device in [&laptop, &desktop] {
        device.keys().keep_up().await.unwrap();
    }
    let mut told: Vec<_> = [&laptop, &desktop]
        .map(|device| device.keys().keys_replaced())
        .into();
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
        .await
        .unwrap();
    for (device, told) in [&laptop, &desktop].into_iter().zip(&mut told) {
        assert!(!told.has_changed().unwrap());
        device.keys().keep_up().await.unwrap();
        assert!(told.has_changed().unwrap());
        told.mark_unchanged();
        assert_eq!(device.key(&id).await.unwrap().key.version, 2);
        device.keys().keep_up().await.unwrap();
        assert!(!told.has_changed().unwrap());
    }
}

#[tokio::test]
async fn spec_acctkey_019_a_key_made_while_access_was_on_for_a_moment_leaves_the_servers() {
    for on_this_device in [false, true] {
        let cloud = Cloud::new();
        let laptop = cloud.first_device(1, 1, 1).await;
        let desktop = cloud.next_device(&laptop, 2).await;
        for one in [&laptop, &desktop] {
            while one.keys().keep_up().await != Ok(Upkept::Resting) {}
        }
        let turns = async |on| {
            let keys = laptop.keys();
            keys.set_server_access(order(keys), on).await.unwrap();
        };
        turns(true).await;
        let key = laptop.new_key().await;
        turns(false).await;
        let finishes = if on_this_device { &laptop } else { &desktop };
        while finishes.keys().keep_up().await != Ok(Upkept::Resting) {}
        let newest = cloud.service.versions(&key.key.key).pop().unwrap();
        assert_eq!(newest.key.version, 2);
        let mut holders = newest.holders.iter();
        assert!(!holders.any(|one| matches!(one.holder, KeyHolder::Server { .. })));
    }
}
