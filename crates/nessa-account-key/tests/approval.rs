mod support;

use nessa_account_key::application::{Action, Outcome, Status, Upkept};
use nessa_account_key::domain::{AccountKeyProblem, KeyServiceProblem};
use nessa_account_key::infrastructure::stand_in::{keys_of, Fault, Lie};
use nessa_cloud_contract::{AccountKeyHalves, Approval, ApprovalAnswer, ApprovalShown};
use nessa_cloud_sealing::{
    public_half, signing_half, to_text, AccountKeys as KeyPairs, AccountSecret,
};
use support::{account, by_person, lets_in, numbers, order, Cloud, OsEntropy};

const TEN_MINUTES_MS: u64 = 10 * 60 * 1000;

#[tokio::test]
async fn spec_acctkey_011_both_devices_show_the_same_number_and_the_new_one_gets_in() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.device(1, 2, None);
    assert_eq!(
        desktop.keys().status().await.unwrap().status,
        Status::Missing
    );
    let (approval, here, there) = numbers(&laptop, &desktop).await;
    assert_eq!(here, there);
    assert_eq!(here.len(), 6);
    assert!(here.bytes().all(|digit| digit.is_ascii_digit()));
    laptop
        .keys()
        .let_in(order(laptop.keys()), &approval, &here)
        .await
        .unwrap();
    assert_eq!(
        desktop.keys().status().await.unwrap().status,
        Status::Waiting
    );
    assert_eq!(desktop.secret(), None);
    desktop
        .keys()
        .confirm_number(order(desktop.keys()), &approval, &there)
        .await
        .unwrap();
    assert_eq!(
        desktop.keys().status().await.unwrap().status,
        Status::Changing
    );
    assert_eq!(desktop.keys().keep_up().await, Ok(Upkept::Resting));
    assert_eq!(desktop.keys().status().await.unwrap().status, Status::Ready);
    assert_eq!(laptop.secret(), desktop.secret());
    assert_eq!(
        desktop
            .keys()
            .devices(&order(desktop.keys()))
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn spec_acctkey_011_a_wrong_number_lets_nobody_in() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.device(1, 2, None);
    let (approval, here, _) = numbers(&laptop, &desktop).await;
    let wrong = if here == "000000" { "000001" } else { "000000" };
    assert_eq!(
        laptop
            .keys()
            .let_in(order(laptop.keys()), &approval, wrong)
            .await,
        Err(AccountKeyProblem::ApprovalNumberWrong)
    );
    assert_eq!(
        desktop
            .keys()
            .confirm_number(order(desktop.keys()), &approval, wrong)
            .await,
        Err(AccountKeyProblem::ApprovalNumberWrong)
    );
    assert_eq!(cloud.service.history(&account(1)).len(), 1);
    assert!(matches!(
        laptop.audit.outcomes().last(),
        Some(Outcome::Failed {
            cause: "approval_number_wrong"
        })
    ));
}

#[tokio::test]
async fn spec_acctkey_011_an_approval_ends_after_ten_minutes() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.device(1, 2, None);
    let (approval, here, there) = numbers(&laptop, &desktop).await;
    cloud.clock.pass_ms(TEN_MINUTES_MS);
    assert_eq!(
        laptop
            .keys()
            .let_in(order(laptop.keys()), &approval, &here)
            .await,
        Err(AccountKeyProblem::ApprovalNotFound)
    );
    assert_eq!(
        desktop
            .keys()
            .confirm_number(order(desktop.keys()), &approval, &there)
            .await,
        Err(AccountKeyProblem::ApprovalNotFound)
    );
    assert!(laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        desktop.keys().status().await.unwrap().status,
        Status::Missing
    );
}

#[tokio::test]
async fn spec_acctkey_011_either_side_can_stop() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.device(1, 2, None);
    let (approval, ..) = numbers(&laptop, &desktop).await;
    laptop
        .keys()
        .turn_away(order(laptop.keys()), &approval)
        .await
        .unwrap();
    assert_eq!(
        desktop.keys().status().await.unwrap().status,
        Status::Missing
    );
    numbers(&laptop, &desktop).await;
    desktop
        .keys()
        .stop_asking(order(desktop.keys()))
        .await
        .unwrap();
    assert!(laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn spec_acctkey_011_restarts_and_lost_answers_do_not_break_an_approval() {
    let cloud = Cloud::new();
    let mut laptop = cloud.first_device(1, 1, 1).await;
    let mut desktop = cloud.device(1, 2, None);
    desktop
        .directory
        .fail_next([Fault::AnswerLost, Fault::AnswerLost]);
    assert!(desktop
        .keys()
        .ask_to_be_let_in(order(desktop.keys()))
        .await
        .is_err());
    let asked = loop {
        desktop.restart();
        if let Ok(asked) = desktop.keys().ask_to_be_let_in(order(desktop.keys())).await {
            break asked;
        }
    };
    laptop.directory.fail_next([
        Fault::SlowDown,
        Fault::Offline,
        Fault::AnswerLost,
        Fault::AnswerLost,
        Fault::AnswerLost,
    ]);
    let mut listed = laptop.keys().approvals(&order(laptop.keys())).await;
    while listed.is_err() {
        laptop.restart();
        listed = laptop.keys().approvals(&order(laptop.keys())).await;
    }
    desktop.restart();
    let mut number = None;
    desktop
        .directory
        .fail_next([Fault::AnswerLost, Fault::AnswerLost, Fault::AnswerLost]);
    while number.is_none() {
        desktop.restart();
        if let Ok(now) = desktop.keys().status().await {
            number = now.joining.unwrap().number;
        }
    }
    let number = number.unwrap();
    laptop.restart();
    let listed = laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].approval, asked.approval);
    assert_eq!(listed[0].number.as_ref(), Some(&number));
    desktop
        .keys()
        .confirm_number(order(desktop.keys()), &asked.approval, &number)
        .await
        .unwrap();
    laptop
        .directory
        .fail_next([Fault::AnswerLost, Fault::Offline]);
    while laptop
        .keys()
        .let_in(order(laptop.keys()), &asked.approval, &number)
        .await
        .is_err()
    {
        laptop.restart();
    }
    desktop.restart();
    assert_eq!(
        desktop.keys().status().await.unwrap().status,
        Status::Changing
    );
    assert_eq!(desktop.keys().keep_up().await, Ok(Upkept::Resting));
    assert_eq!(desktop.keys().status().await.unwrap().status, Status::Ready);
}

#[tokio::test]
async fn spec_acctkey_012_a_swapped_key_changes_the_number() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.device(1, 2, None);
    let asked = desktop
        .keys()
        .ask_to_be_let_in(order(desktop.keys()))
        .await
        .unwrap();
    laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    let theirs = KeyPairs::of(&AccountSecret::random(&OsEntropy).unwrap())
        .unwrap()
        .halves();
    desktop.directory.tell(Lie::Answer(ApprovalAnswer {
        by: laptop.name.clone(),
        signing: to_text(&support::half(8)),
        nonce: to_text(&[7; 32]),
        account_key: AccountKeyHalves {
            version: 1,
            sealing: to_text(&theirs.sealing),
            signing: to_text(&theirs.signing),
        },
    }));
    let joining = desktop.keys().status().await.unwrap().joining.unwrap();
    desktop.directory.tell(Lie::None);
    let listed = laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    let there = listed[0].number.clone().unwrap();
    assert_ne!(joining.number.as_ref(), Some(&there));
    assert_eq!(
        laptop
            .keys()
            .let_in(
                order(laptop.keys()),
                &asked.approval,
                &joining.number.unwrap()
            )
            .await,
        Err(AccountKeyProblem::ApprovalNumberWrong)
    );
}

#[tokio::test]
async fn spec_acctkey_012_a_swapped_signing_key_changes_the_number_or_shows_none() {
    let other = to_text(&support::half(8));
    for (swaps_answer, swaps_shown) in [(false, false), (true, false), (false, true)] {
        let cloud = Cloud::new();
        let laptop = cloud.first_device(1, 1, 1).await;
        let desktop = cloud.device(1, 2, None);
        desktop
            .keys()
            .ask_to_be_let_in(order(desktop.keys()))
            .await
            .unwrap();
        laptop
            .keys()
            .approvals(&order(laptop.keys()))
            .await
            .unwrap();
        let sent = laptop.vault.kept(&laptop.account).letting_in[0]
            .answer
            .clone();
        let mut answer = ApprovalAnswer {
            by: sent.by,
            signing: to_text(&sent.signing),
            nonce: to_text(&sent.nonce),
            account_key: AccountKeyHalves {
                version: sent.version,
                sealing: to_text(&sent.halves.sealing),
                signing: to_text(&sent.halves.signing),
            },
        };
        if swaps_answer {
            answer.signing.clone_from(&other);
        }
        desktop.directory.tell(Lie::Answer(answer));
        let here = desktop.keys().status().await.unwrap().joining.unwrap();
        let joining = desktop.vault.kept(&desktop.account);
        let mut shown = ApprovalShown {
            sealing: to_text(&public_half(&keys_of(&desktop.name).sealing).unwrap()),
            signing: to_text(&signing_half(&keys_of(&desktop.name).signing)),
            nonce: to_text(joining.joining.unwrap().nonce.expose()),
        };
        if swaps_shown {
            shown.signing.clone_from(&other);
        }
        laptop.directory.tell(Lie::Shown(shown));
        let listed = laptop
            .keys()
            .approvals(&order(laptop.keys()))
            .await
            .unwrap();
        let there = listed.into_iter().find_map(|one| one.number);
        assert_eq!(there.is_none(), swaps_shown);
        assert_eq!(here.number == there, !swaps_answer && !swaps_shown);
    }
}

#[tokio::test]
async fn spec_acctkey_012_a_key_that_breaks_its_promise_is_never_shown_a_number() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.device(1, 2, None);
    let asked = desktop
        .keys()
        .ask_to_be_let_in(order(desktop.keys()))
        .await
        .unwrap();
    laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    desktop.keys().status().await.unwrap();
    laptop.directory.tell(Lie::Shown(ApprovalShown {
        sealing: to_text(&support::half(9)),
        signing: to_text(&support::half(8)),
        nonce: to_text(&[9; 32]),
    }));
    let listed = laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    assert!(listed.iter().all(|one| one.number.is_none()));
    assert_eq!(
        laptop
            .keys()
            .let_in(order(laptop.keys()), &asked.approval, "000000")
            .await,
        Err(AccountKeyProblem::ApprovalNumberWrong)
    );
    laptop.directory.tell(Lie::None);
    let listed = laptop
        .keys()
        .approvals(&order(laptop.keys()))
        .await
        .unwrap();
    let joining = desktop.keys().status().await.unwrap().joining.unwrap();
    assert!(joining.number.is_some());
    assert_eq!(listed[0].number, joining.number);
}

#[tokio::test]
async fn spec_acctkey_012_a_strangers_account_is_refused_after_the_numbers_matched() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let elsewhere = Cloud::new();
    let stranger = elsewhere.first_device(1, 3, 1).await;
    let desktop = cloud.device(1, 2, None);
    let (approval, here, there) = numbers(&laptop, &desktop).await;
    laptop
        .keys()
        .let_in(order(laptop.keys()), &approval, &here)
        .await
        .unwrap();
    let theirs = elsewhere.service.history(&stranger.account).pop().unwrap();
    desktop.directory.tell(Lie::AccountKey(Box::new(theirs)));
    assert_eq!(
        desktop
            .keys()
            .confirm_number(order(desktop.keys()), &approval, &there)
            .await,
        Err(AccountKeyProblem::NotTrusted)
    );
    assert_eq!(desktop.secret(), None);
    desktop.directory.tell(Lie::None);
    assert_eq!(
        desktop.keys().status().await.unwrap().status,
        Status::Changing
    );
    assert_eq!(desktop.keys().keep_up().await, Ok(Upkept::Resting));
    assert_eq!(desktop.keys().status().await.unwrap().status, Status::Ready);
    assert_eq!(desktop.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_acctkey_011_a_device_let_in_twice_or_again_keeps_working() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.next_device(&laptop, 2).await;
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &desktop.name, Some("code 1"))
        .await
        .unwrap();
    assert_eq!(
        desktop.keys().status().await.unwrap().status,
        Status::Missing
    );
    assert_eq!(desktop.secret(), None);
    lets_in(&laptop, &desktop).await;
    assert_eq!(desktop.secret(), laptop.secret());
    assert_eq!(
        desktop.keys().ask_to_be_let_in(order(desktop.keys())).await,
        Err(AccountKeyProblem::AlreadyExists)
    );
}

#[tokio::test]
async fn spec_acctkey_018_nothing_happens_while_locked_signed_out_or_unaudited() {
    let cloud = Cloud::new();
    let laptop = cloud.device(1, 1, Some(1));
    let earlier = order(laptop.keys());
    laptop.vault.lock(true);
    assert_eq!(
        laptop.keys().create(earlier, false).await,
        Err(AccountKeyProblem::VaultLocked)
    );
    let admitted = laptop.keys().admits(by_person()).await;
    assert_eq!(admitted.err(), Some(AccountKeyProblem::VaultLocked));
    laptop.vault.lock(false);
    laptop
        .audit
        .full
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        laptop.keys().create(order(laptop.keys()), false).await,
        Err(AccountKeyProblem::AuditUnavailable)
    );
    laptop
        .audit
        .full
        .store(false, std::sync::atomic::Ordering::SeqCst);
    assert!(cloud.service.history(&account(1)).is_empty());
    laptop.directory.fail_next([Fault::SignedOut]);
    assert_eq!(
        laptop.keys().status().await,
        Err(AccountKeyProblem::Service(
            KeyServiceProblem::SignInRequired
        ))
    );
    laptop.sign_out();
    assert_eq!(
        laptop.keys().status().await,
        Err(AccountKeyProblem::NotConnected)
    );
}

#[tokio::test]
async fn spec_acctkey_018_signing_out_while_waiting_keeps_nothing_for_the_next_person() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let before = laptop.vault.kept(&laptop.account).keys_left();
    let held = laptop.directory.hold_answers().await;
    let ((), changed) = tokio::join!(
        async {
            laptop.directory.somebody_waits().await;
            laptop.sign_out();
            drop(held);
        },
        laptop.keys().set_server_access(order(laptop.keys()), true)
    );
    assert_eq!(changed, Err(AccountKeyProblem::NotConnected));
    assert_eq!(laptop.vault.kept(&laptop.account).keys_left(), before);
    assert_eq!(cloud.service.history(&laptop.account).len(), 1);
}

#[tokio::test]
async fn spec_acctkey_012_a_promise_or_name_of_another_shape_is_not_kept() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let desktop = cloud.device(1, 2, None);
    desktop
        .keys()
        .ask_to_be_let_in(order(desktop.keys()))
        .await
        .unwrap();
    laptop.directory.tell(Lie::Promise("x".repeat(1024 * 1024)));
    assert_eq!(
        laptop.keys().approvals(&order(laptop.keys())).await,
        Err(AccountKeyProblem::Service(KeyServiceProblem::Malformed))
    );
    assert!(laptop.vault.kept(&laptop.account).letting_in.is_empty());
    laptop.directory.tell(Lie::None);
    assert_eq!(
        laptop
            .keys()
            .approvals(&order(laptop.keys()))
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        laptop
            .keys()
            .let_in(order(laptop.keys()), &support::key_id(), "000000")
            .await,
        Err(AccountKeyProblem::ApprovalNotFound)
    );
    assert!(matches!(
        laptop.audit.outcomes().last(),
        Some(Outcome::Failed {
            cause: "approval_not_found"
        })
    ));
}

#[tokio::test]
async fn spec_acctkey_022_ending_approvals_early_gives_the_service_no_more_guesses() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let mut answers = 0;
    for round in 0..5_u64 {
        for gone in [true, false] {
            let asked: Vec<_> = (0..20)
                .map(|number| Approval::Asked {
                    approval: format!(
                        "approval_{:032x}",
                        round * 100 + number + u64::from(gone) * 50
                    ),
                    device: support::device(2),
                    revision: 1,
                    expires_at_ms: support::START_MS + 30_000,
                    promise: format!("sha256:{}", "ab".repeat(32)),
                })
                .collect();
            laptop.directory.tell(Lie::Approvals(asked.clone()));
            let _ = laptop.keys().approvals(&order(laptop.keys())).await;
            let over = asked
                .into_iter()
                .map(|one| match one {
                    Approval::Asked {
                        approval, device, ..
                    } => Approval::Closed {
                        approval,
                        device,
                        revision: 2,
                        expires_at_ms: support::START_MS + 30_000,
                    },
                    other => other,
                })
                .collect();
            laptop.directory.tell(Lie::Approvals(over));
            let _ = laptop.keys().approvals(&order(laptop.keys())).await;
            answers = laptop.directory.answers_given();
        }
        cloud.clock.pass_ms(1000);
    }
    assert_eq!(answers, 8);
    cloud.clock.pass_ms(TEN_MINUTES_MS);
    laptop.directory.tell(Lie::None);
    let desktop = cloud.device(1, 2, None);
    lets_in(&laptop, &desktop).await;
}

#[tokio::test]
async fn spec_acctkey_012_a_finished_approval_is_not_trusted_a_second_time() {
    for writes in 0..6 {
        let cloud = Cloud::new();
        let laptop = cloud.first_device(1, 1, 1).await;
        let desktop = cloud.device(1, 2, None);
        let (approval, here, there) = numbers(&laptop, &desktop).await;
        laptop
            .keys()
            .let_in(order(laptop.keys()), &approval, &here)
            .await
            .unwrap();
        desktop.vault.fail_after(Some(writes));
        let _ = desktop
            .keys()
            .confirm_number(order(desktop.keys()), &approval, &there)
            .await;
        desktop.vault.fail_after(None);
        let _ = desktop
            .keys()
            .confirm_number(order(desktop.keys()), &approval, &there)
            .await;
        desktop.keys().status().await.unwrap();
        let spare = cloud.device(1, 3, None);
        lets_in(&laptop, &spare).await;
        desktop.keys().status().await.unwrap();
        let newest = desktop.vault.kept(&desktop.account).newest;
        desktop.directory.tell(Lie::OldAccountKey(2));
        assert!(desktop.keys().status().await.is_err());
        assert_eq!(desktop.vault.kept(&desktop.account).newest, newest);
        assert!(desktop.vault.kept(&desktop.account).joining.is_none());
    }
}

#[tokio::test]
async fn spec_acctkey_012_an_approval_that_met_a_stranger_ends_by_itself() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let elsewhere = Cloud::new();
    let stranger = elsewhere.first_device(1, 3, 1).await;
    let desktop = cloud.device(1, 2, None);
    let (approval, _, there) = numbers(&laptop, &desktop).await;
    let theirs = elsewhere.service.history(&stranger.account).pop().unwrap();
    desktop.directory.tell(Lie::AccountKey(Box::new(theirs)));
    assert!(desktop
        .keys()
        .confirm_number(order(desktop.keys()), &approval, &there)
        .await
        .is_err());
    cloud.clock.pass_ms(2 * TEN_MINUTES_MS);
    assert_eq!(
        desktop.keys().status().await.unwrap().status,
        Status::Missing
    );
}

#[tokio::test]
async fn spec_acctkey_023_a_device_turned_away_after_a_failed_yes_stays_out() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.device(1, 2, None);
    let (approval, here, there) = numbers(&laptop, &phone).await;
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
    let held = cloud.service.held_back().pop().unwrap();
    let away = laptop
        .keys()
        .turn_away(order(laptop.keys()), &approval)
        .await;
    assert_eq!(away, Err(AccountKeyProblem::RecoveryCodeNeeded));
    let listed = laptop.keys().devices(&order(laptop.keys())).await.unwrap();
    let coming = listed.iter().find(|one| !one.this).unwrap();
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &coming.device, Some("code 1"))
        .await
        .unwrap();
    phone.directory.tell(Lie::AccountKey(Box::new(held)));
    let _ = phone.keys().status().await;
    assert_ne!(phone.secret(), laptop.secret());
    assert_eq!(
        laptop
            .keys()
            .devices(&order(laptop.keys()))
            .await
            .unwrap()
            .len(),
        1
    );
    phone.directory.tell(Lie::None);
    laptop
        .keys()
        .set_server_access(order(laptop.keys()), true)
        .await
        .unwrap();
    phone.keys().status().await.unwrap();
    assert_eq!(phone.secret(), None);
}

#[tokio::test]
async fn spec_acctkey_016_a_device_that_joins_again_does_not_start_from_an_older_record() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 2).await;
    laptop
        .keys()
        .remove_device(order(laptop.keys()), &phone.name, Some("code 1"))
        .await
        .unwrap();
    phone.keys().status().await.unwrap();
    let (approval, here, there) = numbers(&laptop, &phone).await;
    laptop
        .keys()
        .let_in(order(laptop.keys()), &approval, &here)
        .await
        .unwrap();
    phone.directory.tell(Lie::OldAccountKey(2));
    let _ = phone
        .keys()
        .confirm_number(order(phone.keys()), &approval, &there)
        .await;
    assert_eq!(phone.secret(), None);
    phone.directory.tell(Lie::None);
    phone.keys().status().await.unwrap();
    assert_eq!(phone.secret(), laptop.secret());
}

#[tokio::test]
async fn spec_keyrun_013_a_change_that_waited_its_turn_is_on_record() {
    let cloud = Cloud::new();
    let laptop = cloud.first_device(1, 1, 1).await;
    let phone = cloud.next_device(&laptop, 2).await;
    let (first, second) = (order(laptop.keys()), order(laptop.keys()));
    let held = laptop.directory.hold_answers().await;
    let (made, waited, ()) = tokio::join!(
        laptop.keys().set_server_access(first, true),
        laptop
            .keys()
            .remove_device(second, &phone.name, Some("code 1")),
        async {
            laptop.directory.somebody_waits().await;
            laptop.sign_out();
            drop(held);
        }
    );
    let nobody = Err(AccountKeyProblem::NotConnected);
    assert_eq!((made, waited), (nobody.clone(), nobody));
    let records = laptop.audit.records.lock().unwrap();
    let last = records.iter().rfind(|one| {
        let device = phone.name.clone();
        one.action == Action::RemoveDevice { device }
    });
    let last = last.unwrap();
    assert_eq!(last.account, laptop.account);
    assert_eq!(last.initiator, by_person());
    let cause = "not_connected";
    assert_eq!(last.outcome, Outcome::Failed { cause });
}
