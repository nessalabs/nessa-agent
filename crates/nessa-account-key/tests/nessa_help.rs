mod support;

use nessa_account_key::application::{Action, Outcome, Status};
use nessa_account_key::domain::AccountKeyProblem;

use support::{by_person, code, order, Cloud, Device};

async fn status(device: &Device) -> (Status, Option<bool>) {
    let seen = device.keys().status_for(&order(device.keys())).await;
    let seen = seen.unwrap();
    (seen.status, seen.nessa_helps)
}

async fn lets_nessa_help(device: &Device, on: bool) -> Result<(), AccountKeyProblem> {
    let order = order(device.keys());
    device.keys().set_nessa_help(order, on).await
}

async fn gets_in(device: &Device) -> Result<(), AccountKeyProblem> {
    let order = order(device.keys());
    device.keys().get_in_with_nessa(order).await
}

fn helping() -> Cloud {
    let cloud = Cloud::new();
    cloud.service.helps(Some(code(200)));
    cloud
}

#[tokio::test]
async fn spec_acctkey_035_without_a_yes_nessa_can_open_nothing() {
    let cloud = helping();
    let new = cloud.device(1, 1, Some(1));
    assert_eq!(status(&new).await, (Status::NoneYet, Some(false)));
    let first = cloud.first_device(1, 1, 1).await;
    assert_eq!(status(&first).await, (Status::Ready, Some(false)));
    assert_eq!(cloud.service.nessas_locks(&first.account), 0);
    let next = cloud.device(1, 2, None);
    assert_eq!(status(&next).await, (Status::Missing, Some(false)));
    assert_eq!(
        gets_in(&next).await,
        Err(AccountKeyProblem::NessaCannotHelp)
    );
    assert_eq!(status(&next).await.0, Status::Missing);
}

#[tokio::test]
async fn spec_acctkey_035_a_new_computer_gets_in_with_nessas_help_and_reads_everything() {
    let cloud = helping();
    let first = cloud.first_device(1, 1, 1).await;
    let key = first.new_key().await;
    lets_nessa_help(&first, true).await.unwrap();
    assert_eq!(status(&first).await, (Status::Ready, Some(true)));

    let next = cloud.device(1, 2, None);
    assert_eq!(status(&next).await, (Status::Missing, Some(true)));
    gets_in(&next).await.unwrap();
    next.keys().keep_up().await.unwrap();
    assert_eq!(status(&next).await, (Status::Ready, Some(true)));
    let history = cloud.service.history(&first.account);
    assert_eq!(history.last().unwrap().public_key.version, 1);
    assert_eq!(next.key(&key.key.key).await.unwrap().key, key.key);
    let seen = first.keys().devices(&order(first.keys())).await.unwrap();
    let let_in = seen.iter().filter(|one| one.let_in_by_nessa_ms.is_some());
    let devices: Vec<_> = let_in.map(|one| one.device.as_str()).collect();
    assert_eq!(devices, [next.name.as_str()]);
    assert_eq!(gets_in(&next).await, Err(AccountKeyProblem::AlreadyExists));
}

#[tokio::test]
async fn spec_acctkey_035_a_computer_that_took_the_key_and_hides_is_listed_and_can_be_removed() {
    let cloud = helping();
    let first = cloud.first_device(1, 1, 1).await;
    lets_nessa_help(&first, true).await.unwrap();
    let thief = cloud.device(1, 9, None);
    cloud.service.hold_back_saves(true);
    let _ = gets_in(&thief).await;
    cloud.service.hold_back_saves(false);
    let keys = first.keys();
    let seen = keys.devices(&order(keys)).await.unwrap();
    let hidden = seen.iter().find(|one| one.device == thief.name).unwrap();
    assert!(hidden.let_in_by_nessa_ms.is_some());
    let removes = keys.remove_device(order(keys), &thief.name, Some("code 1"));
    removes.await.unwrap();
    keys.keep_up().await.unwrap();
    let seen = keys.devices(&order(keys)).await.unwrap();
    assert!(seen.iter().all(|one| one.device != thief.name));
    assert_eq!(status(&first).await, (Status::Ready, Some(false)));
    assert_eq!(
        gets_in(&thief).await,
        Err(AccountKeyProblem::NessaCannotHelp)
    );
}

#[tokio::test]
async fn spec_acctkey_035_said_when_the_key_is_made_it_is_one_step() {
    let cloud = helping();
    let first = cloud.device(1, 1, Some(1));
    let keys = first.keys();
    keys.create(order(keys), true).await.unwrap();
    assert_eq!(cloud.service.history(&first.account).len(), 1);
    assert_eq!(status(&first).await, (Status::Ready, Some(true)));
}

#[tokio::test]
async fn spec_acctkey_035_turned_off_nobody_gets_in_that_way() {
    let cloud = helping();
    let first = cloud.first_device(1, 1, 1).await;
    lets_nessa_help(&first, true).await.unwrap();
    lets_nessa_help(&first, false).await.unwrap();
    assert_eq!(status(&first).await, (Status::Ready, Some(false)));
    assert_eq!(cloud.service.nessas_locks(&first.account), 0);
    let next = cloud.device(1, 2, None);
    assert_eq!(
        gets_in(&next).await,
        Err(AccountKeyProblem::NessaCannotHelp)
    );
}

#[tokio::test]
async fn spec_acctkey_035_not_offered_it_is_refused_before_anything_is_made() {
    let cloud = Cloud::new();
    let first = cloud.device(1, 1, Some(1));
    let keys = first.keys();
    assert_eq!(status(&first).await, (Status::NoneYet, None));
    assert_eq!(
        keys.create(order(keys), true).await,
        Err(AccountKeyProblem::NessaCannotHelp)
    );
    assert!(cloud.service.history(&first.account).is_empty());
    keys.create(order(keys), false).await.unwrap();
    assert_eq!(
        lets_nessa_help(&first, true).await,
        Err(AccountKeyProblem::NessaCannotHelp)
    );
    cloud.service.helps(Some(code(200)));
    cloud.clock.pass_ms(60 * 60_000);
    keys.keep_up().await.unwrap();
    assert_eq!(status(&first).await, (Status::Ready, Some(false)));
}

#[tokio::test]
async fn spec_acctkey_035_a_new_code_keeps_the_choice_for_what_nessa_offers_now() {
    let new_code = async |offers: Option<u8>| {
        let cloud = helping();
        let first = cloud.first_device(1, 1, 1).await;
        lets_nessa_help(&first, true).await.unwrap();
        cloud.service.helps(offers.map(code));
        first.vault.new_code(9);
        let keys = first.keys();
        let changes = keys.replace_code(order(keys), Some("code 1"));
        changes.await.unwrap();
        keys.keep_up().await.unwrap();
        let new = cloud.device(1, 3, None);
        (gets_in(&new).await, status(&first).await.1)
    };
    assert_eq!(new_code(Some(201)).await, (Ok(()), Some(true)));
    let cannot = Err(AccountKeyProblem::NessaCannotHelp);
    assert_eq!(new_code(None).await, (cannot, None));
}

#[tokio::test]
async fn spec_acctkey_035_starting_over_ends_the_choice() {
    let cloud = helping();
    let first = cloud.first_device(1, 1, 1).await;
    lets_nessa_help(&first, true).await.unwrap();
    let new = cloud.device(1, 3, Some(3));
    let keys = new.keys();
    keys.start_over(order(keys), 1).await.unwrap();
    keys.keep_up().await.unwrap();
    assert_eq!(status(&new).await, (Status::Ready, Some(false)));
}

#[tokio::test]
async fn spec_acctkey_035_the_choice_and_each_opening_are_on_record() {
    let cloud = helping();
    let first = cloud.first_device(1, 1, 1).await;
    lets_nessa_help(&first, true).await.unwrap();
    lets_nessa_help(&first, false).await.unwrap();
    let next = cloud.device(1, 2, None);
    gets_in(&next).await.unwrap_err();
    let told = |device: &Device, action: Action| {
        let records = device.audit.records.lock().unwrap();
        let mine = records.iter().filter(|one| one.action == action);
        mine.map(|one| {
            assert_eq!(one.initiator, by_person());
            one.outcome
        })
        .collect::<Vec<_>>()
    };
    let done = [Outcome::Requested, Outcome::Done];
    assert_eq!(told(&first, Action::SetNessaHelp { on: true }), done);
    assert_eq!(told(&first, Action::SetNessaHelp { on: false }), done);
    let cause = "nessa_cannot_help";
    assert_eq!(
        told(&next, Action::GetInWithNessa),
        [Outcome::Requested, Outcome::Failed { cause }]
    );
}

#[tokio::test]
async fn spec_acctkey_035_only_me_ends_the_help_and_the_servers_together() {
    let cloud = helping();
    let first = cloud.first_device(1, 1, 1).await;
    let keys = first.keys();
    lets_nessa_help(&first, true).await.unwrap();
    keys.set_server_access(order(keys), true).await.unwrap();
    assert_eq!(cloud.service.nessas_locks(&first.account), 1);
    keys.set_server_access(order(keys), false).await.unwrap();
    assert_eq!(cloud.service.nessas_locks(&first.account), 0);
    keys.keep_up().await.unwrap();
    assert_eq!(status(&first).await.1, Some(false));
}

#[tokio::test]
async fn spec_acctkey_035_an_offer_taken_back_is_not_shown_after_a_yes_was_refused() {
    let cloud = helping();
    let first = cloud.first_device(1, 1, 1).await;
    assert_eq!(status(&first).await.1, Some(false));
    cloud.service.helps(None);
    let refused = lets_nessa_help(&first, true).await;
    assert_eq!(refused, Err(AccountKeyProblem::NessaCannotHelp));
    assert_eq!(status(&first).await.1, None);
}
