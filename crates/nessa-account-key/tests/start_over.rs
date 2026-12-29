mod support;

use std::sync::{atomic::Ordering, Arc};

use nessa_account_key::application::{Action, LockedThing, Outcome, Status};
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_account_key::infrastructure::stand_in::Fault;
use tokio::sync::Notify;

use support::{by_person, lets_in, order, Cloud, Device};

async fn starts_over(device: &Device) -> Result<(), AccountKeyProblem> {
    let seen = device.keys().status_for(&order(device.keys())).await;
    let version = seen.ok().and_then(|seen| seen.closed_version).unwrap_or(1);
    device
        .keys()
        .start_over(order(device.keys()), version)
        .await
}

async fn status(device: &Device) -> Status {
    let order = order(device.keys());
    device.keys().status_for(&order).await.unwrap().status
}

#[tokio::test]
async fn spec_acctkey_034_starting_over_gives_a_new_key_with_every_device_and_code_lost() {
    let cloud = Cloud::new();
    let lost = cloud.first_device(1, 1, 1).await;
    let old = lost.new_key().await;
    cloud.copies.put("report", &old, 1);
    cloud.service.use_versions(vec![old.key.clone()]);

    let new = cloud.device(1, 2, Some(2));
    assert_eq!(status(&new).await, Status::Missing);
    starts_over(&new).await.unwrap();
    assert_eq!(status(&new).await, Status::Ready);
    assert!(cloud.copies.stored.lock().unwrap().is_empty());
    let history = cloud.service.history(&new.account);
    let made = history.last().unwrap();
    assert_eq!(made.public_key.version, 2);
    assert!(made.earlier.is_empty());
    new.new_key().await;
    assert_eq!(cloud.service.history(&new.account).len(), 2);
}

#[tokio::test]
async fn spec_acctkey_034_the_new_code_opens_and_the_old_one_does_not() {
    let cloud = Cloud::new();
    cloud.first_device(1, 1, 1).await;
    let new = cloud.device(1, 2, Some(2));
    starts_over(&new).await.unwrap();

    let next = cloud.device(1, 3, None);
    let recovers = |code: &'static str| next.keys().recover(order(next.keys()), code);
    assert_eq!(
        recovers("code 1").await,
        Err(AccountKeyProblem::RecoveryCodeWrong)
    );
    recovers("code 2").await.unwrap();
    next.keys().keep_up().await.unwrap();
    assert_eq!(status(&next).await, Status::Ready);
}

#[tokio::test]
async fn spec_acctkey_034_nothing_is_removed_while_this_device_is_in_or_has_no_code() {
    let cloud = Cloud::new();
    let first = cloud.first_device(1, 1, 1).await;
    let key = first.new_key().await;
    cloud.copies.put("report", &key, 1);
    assert_eq!(
        starts_over(&first).await,
        Err(AccountKeyProblem::AlreadyExists)
    );
    let codeless = cloud.device(1, 2, None);
    assert_eq!(
        starts_over(&codeless).await,
        Err(AccountKeyProblem::RecoveryCodeMissing)
    );
    let nobody = cloud.device(2, 3, Some(3));
    assert_eq!(starts_over(&nobody).await, Err(AccountKeyProblem::Missing));
    assert_eq!(cloud.copies.stored.lock().unwrap().len(), 1);
    assert_eq!(cloud.service.history(&first.account).len(), 1);
}

#[tokio::test]
async fn spec_acctkey_034_a_try_that_stopped_halfway_goes_on() {
    let cloud = Cloud::new();
    let lost = cloud.first_device(1, 1, 1).await;
    let key = lost.new_key().await;
    cloud.copies.put("report", &key, 1);
    let new = cloud.device(1, 2, Some(2));
    cloud.copies.fail.store(true, Ordering::SeqCst);
    let failed = AccountKeyProblem::Service(KeyServiceProblem::Unavailable);
    assert_eq!(starts_over(&new).await, Err(failed));
    assert_eq!(cloud.service.history(&new.account).len(), 1);
    cloud.copies.fail.store(false, Ordering::SeqCst);
    starts_over(&new).await.unwrap();
    assert_eq!(status(&new).await, Status::Ready);
}

#[tokio::test]
async fn spec_acctkey_034_another_device_asks_and_gets_in_again_with_the_number() {
    let cloud = Cloud::new();
    let other = cloud.first_device(1, 1, 1).await;
    let new = cloud.device(1, 2, Some(2));
    starts_over(&new).await.unwrap();
    assert_eq!(status(&other).await, Status::Replaced { version: 2 });
    let yes = other.keys().accept_replaced(order(other.keys()), 2);
    yes.await.unwrap();
    assert_eq!(status(&other).await, Status::Missing);
    lets_in(&new, &other).await;
    other.keys().keep_up().await.unwrap();
    assert_eq!(status(&other).await, Status::Ready);
}

#[tokio::test]
async fn spec_acctkey_034_starting_over_is_on_record() {
    let cloud = Cloud::new();
    cloud.first_device(1, 1, 1).await;
    let new = cloud.device(1, 2, Some(2));
    let stale = new.keys().start_over(order(new.keys()), 7).await;
    assert_eq!(stale, Err(AccountKeyProblem::AlreadyExists));
    starts_over(&new).await.unwrap();
    let records = new.audit.records.lock().unwrap();
    let mine: Vec<_> = records
        .iter()
        .filter(|one| matches!(one.action, Action::StartOver { .. }))
        .collect();
    let refused = Outcome::Failed {
        cause: "account_key_exists",
    };
    assert_eq!(
        mine.iter()
            .map(|one| (one.action.clone(), one.outcome))
            .collect::<Vec<_>>(),
        [
            (Action::StartOver { version: 7 }, Outcome::Requested),
            (Action::StartOver { version: 7 }, refused),
            (Action::StartOver { version: 1 }, Outcome::Requested),
            (Action::StartOver { version: 1 }, Outcome::Done),
        ]
    );
    assert!(mine.iter().all(|one| one.initiator == by_person()));
}

#[tokio::test]
async fn spec_acctkey_034_the_record_names_each_thing_also_when_it_stops_halfway() {
    let cloud = Cloud::new();
    let lost = cloud.first_device(1, 1, 1).await;
    let key = lost.new_key().await;
    cloud.copies.put("report", &key, 1);
    let new = cloud.device(1, 2, Some(2));
    cloud.copies.fail.store(true, Ordering::SeqCst);
    starts_over(&new).await.unwrap_err();
    cloud.copies.fail.store(false, Ordering::SeqCst);
    starts_over(&new).await.unwrap();
    let report = Action::DeleteLocked {
        thing: LockedThing::Page {
            page: "report".into(),
            revision: 1,
        },
    };
    let removed = Action::RemoveArtifactKey {
        key: key.key.key.clone(),
    };
    let records = new.audit.records.lock().unwrap();
    let ends = |action: &Action| -> Vec<_> {
        let mine = records.iter().filter(|one| one.action == *action);
        assert!(mine.clone().all(|one| one.initiator == by_person()));
        mine.map(|one| one.outcome).collect()
    };
    assert_eq!(
        ends(&report),
        [
            Outcome::Requested,
            Outcome::Failed {
                cause: "unavailable"
            },
            Outcome::Requested,
            Outcome::Done
        ]
    );
    assert_eq!(ends(&removed), [Outcome::Requested, Outcome::Done]);
}

#[tokio::test]
async fn spec_acctkey_034_a_key_made_meanwhile_by_another_computer_stays() {
    let cloud = Cloud::new();
    let lost = cloud.first_device(1, 1, 1).await;
    let old = lost.new_key().await;
    for name in ["plan", "report"] {
        cloud.copies.put(name, &old, 1);
    }
    let faster = cloud.device(1, 2, Some(2));
    let slower = cloud.device(1, 3, Some(3));
    let (reached, go_on) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
    *cloud.copies.pause.lock().unwrap() = Some((reached.clone(), go_on.clone()));
    let meanwhile = async {
        reached.notified().await;
        starts_over(&faster).await.unwrap();
        let key = faster.new_key().await;
        cloud.copies.put("new", &key, 2);
        go_on.notify_one();
    };
    let (stopped, ()) = tokio::join!(starts_over(&slower), meanwhile);
    assert_eq!(stopped, Err(AccountKeyProblem::AlreadyExists));
    assert!(cloud.copies.stored.lock().unwrap().contains_key("new"));
    assert_eq!(cloud.service.history(&faster.account).len(), 2);
    assert_eq!(status(&faster).await, Status::Ready);
}

#[tokio::test]
async fn spec_acctkey_034_a_yes_counts_only_for_the_key_it_was_said_for() {
    let cloud = Cloud::new();
    let lost = cloud.first_device(1, 1, 1).await;
    let old = lost.new_key().await;
    cloud.copies.put("plan", &old, 1);
    let faster = cloud.device(1, 2, Some(2));
    let mut slower = cloud.device(1, 3, Some(3));
    cloud.copies.fail.store(true, Ordering::SeqCst);
    let first = slower.keys().start_over(order(slower.keys()), 1).await;
    assert_eq!(first, Err(KeyServiceProblem::Unavailable.into()));
    cloud.copies.fail.store(false, Ordering::SeqCst);
    starts_over(&faster).await.unwrap();
    let key = faster.new_key().await;
    cloud.copies.put("new", &key, 2);
    for restarts in [false, true] {
        if restarts {
            slower.restart();
        }
        let again = slower.keys().start_over(order(slower.keys()), 1).await;
        assert_eq!(again, Err(AccountKeyProblem::AlreadyExists));
        assert!(cloud.copies.stored.lock().unwrap().contains_key("new"));
        assert_eq!(cloud.service.history(&faster.account).len(), 2);
    }
    let seen = slower.keys().status_for(&order(slower.keys())).await;
    assert_eq!(seen.unwrap().closed_version, Some(2));
}

#[tokio::test]
async fn spec_acctkey_034_a_lost_answer_leaves_a_key_to_go_on_from() {
    for lost in 0..12 {
        let cloud = Cloud::new();
        let first = cloud.first_device(1, 1, 1).await;
        first.new_key().await;
        let mut new = cloud.device(1, 2, Some(2));
        new.directory
            .fail_next(std::iter::repeat_n(Fault::AnswerLost, lost));
        let _ = starts_over(&new).await;
        new.directory.no_more_faults();
        new.restart();
        if status(&new).await == Status::Missing {
            starts_over(&new).await.unwrap();
        }
        assert_eq!(status(&new).await, Status::Ready, "{lost} answers lost");
        assert_eq!(cloud.service.history(&new.account).len(), 2);
    }
}
