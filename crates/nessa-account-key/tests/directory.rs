mod support;

use std::sync::Arc;

use nessa_account_key::application::{Initiator, KeyDirectory, Status, Upkept};
use nessa_account_key::domain::{AccountKeyProblem, Kept, KeyServiceProblem, OwnKey};
use nessa_account_key::infrastructure::stand_in::{
    signs_in_at, Fault, StandInDirectory, SLOWED_SECONDS,
};
use nessa_cloud_client::{stand_in::Fault as CloudFault, Arrival};
use nessa_cloud_contract::{
    AccountKeyHalves, AnswerApprovalRequest, Approval, ApprovalAnswer, ApprovalShown,
    AskForApprovalRequest, ChangeArtifactKeyRequest, CloseApprovalRequest, KeyRef, KeyUse,
    LockForServersRequest, MakeArtifactKeyRequest, RemoveArtifactKeyRequest, SaveAccountKeyRequest,
    ShowApprovalRequest,
};
use nessa_cloud_sealing::{approval_promise, to_text, AccountSecret, ApprovalNonce, Asking};
use support::served::{cloud, over, served};
use support::{account, device, order, order_by, Cloud, OsEntropy};

fn request(number: u8) -> String {
    format!("request_{number:032x}")
}

fn both(stand_in: Arc<StandInDirectory>) -> [Arc<dyn KeyDirectory>; 2] {
    [stand_in.clone(), served(stand_in)]
}

#[tokio::test]
async fn an_account_key_is_stored_once_and_changed_by_revision() {
    for at in 0..2 {
        let cloud = Cloud::new();
        let laptop = cloud.device(1, 1, Some(1));
        let to = &both(laptop.directory.clone())[at];
        assert_eq!(to.account_key().await, Ok(None));
        assert_eq!(to.account_public_key(&account(1), None).await, Ok(None));
        let keys = laptop.keys_over(to.clone());
        keys.create(order(&keys), false).await.unwrap();
        let stored = to.account_key().await.unwrap().unwrap();
        assert_eq!(
            to.account_public_key(&account(1), Some(1)).await,
            Ok(Some(stored.public_key.clone()))
        );
        assert_eq!(to.account_public_key(&account(1), Some(2)).await, Ok(None));
        let mut save = SaveAccountKeyRequest {
            request_id: request(1),
            revision: None,
            public_key: stored.public_key.clone(),
            server_access: stored.server_access,
            earlier: stored.earlier.clone(),
            locks: stored.locks.clone(),
            signature: stored.signature.clone(),
        };
        assert_eq!(
            to.save_account_key(&save).await,
            Err(KeyServiceProblem::Changed { current: 1 })
        );
        save.revision = Some(1);
        assert_eq!(
            to.save_account_key(&save).await,
            Err(KeyServiceProblem::ProofRefused)
        );
    }
}

#[tokio::test]
async fn an_approval_goes_asked_answered_shown_and_closed() {
    for at in 0..2 {
        let cloud = Cloud::new();
        let to = &both(cloud.service.directory(&account(1)))[at];
        let nonce = ApprovalNonce::random(&OsEntropy).unwrap();
        let sealing = support::half(3);
        let ask = AskForApprovalRequest {
            request_id: request(1),
            device: device(2),
            promise: approval_promise(Asking {
                account: &account(1),
                device: &device(2),
                sealing: &sealing,
                signing: &support::half(6),
                nonce: &nonce,
            }),
        };
        let asked = to.ask_for_approval(&ask).await.unwrap();
        assert_eq!(to.ask_for_approval(&ask).await.unwrap(), asked);
        let reused = AskForApprovalRequest {
            device: device(3),
            ..ask.clone()
        };
        assert_eq!(
            to.ask_for_approval(&reused).await,
            Err(KeyServiceProblem::RequestReused)
        );
        let Approval::Asked { approval, .. } = &asked else {
            panic!("a new approval is asked");
        };
        let show = |number, nonce: &[u8; 32]| ShowApprovalRequest {
            request_id: request(number),
            revision: 2,
            shown: ApprovalShown {
                sealing: to_text(&sealing),
                signing: to_text(&support::half(6)),
                nonce: to_text(nonce),
            },
        };
        assert_eq!(
            to.show_approval(approval, &show(2, nonce.expose())).await,
            Err(KeyServiceProblem::Changed { current: 1 })
        );
        let answer = |by, number| AnswerApprovalRequest {
            request_id: request(number),
            revision: 1,
            answer: ApprovalAnswer {
                by,
                signing: to_text(&support::half(7)),
                nonce: to_text(&[5; 32]),
                account_key: AccountKeyHalves {
                    version: 1,
                    sealing: to_text(&support::half(4)),
                    signing: to_text(&support::half(5)),
                },
            },
        };
        assert_eq!(
            to.answer_approval(approval, &answer(device(2), 3)).await,
            Err(KeyServiceProblem::Forbidden)
        );
        to.answer_approval(approval, &answer(device(1), 4))
            .await
            .unwrap();
        assert_eq!(
            to.show_approval(approval, &show(5, &[1; 32])).await,
            Err(KeyServiceProblem::ProofRefused)
        );
        let shown = to
            .show_approval(approval, &show(6, nonce.expose()))
            .await
            .unwrap();
        assert!(matches!(shown, Approval::Shown { .. }));
        assert_eq!(to.approval(approval).await, Ok(Some(shown.clone())));
        assert_eq!(to.approvals().await, Ok(vec![shown]));
        let close = CloseApprovalRequest {
            request_id: request(7),
            revision: 3,
        };
        to.close_approval(approval, &close).await.unwrap();
        assert!(matches!(
            to.approval(approval).await,
            Ok(Some(Approval::Closed { .. }))
        ));
        cloud.clock.pass_ms(10 * 60 * 1000);
        assert_eq!(to.approval(approval).await, Ok(None));
        assert_eq!(to.approvals().await, Ok(Vec::new()));
    }
}

#[tokio::test]
async fn artifact_keys_are_listed_in_pages_and_change_by_revision() {
    for at in 0..2 {
        let cloud = Cloud::new();
        let laptop = cloud.first_device(1, 1, 1).await;
        let to = &both(laptop.directory.clone())[at];
        let mut made = Vec::new();
        for _ in 0..5 {
            made.push(
                laptop
                    .keys()
                    .artifact_key_for(
                        order_by(laptop.keys(), Initiator::Upkeep),
                        &support::key_id(),
                        KeyUse::Copy,
                    )
                    .await
                    .unwrap()
                    .key,
            );
        }
        let mut listed = Vec::new();
        let mut after = None;
        loop {
            let page = to.artifact_keys(after.as_deref()).await.unwrap();
            listed.extend(page.items.into_iter().map(|one| one.key));
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        made.sort_by(|one, other| one.key.cmp(&other.key));
        assert_eq!(listed, made);
        let key = made[0].clone();
        let record = to.artifact_key(&key.key, None).await.unwrap().unwrap();
        assert_eq!(
            to.artifact_key(&key.key, Some(1)).await,
            Ok(Some(record.clone()))
        );
        assert_eq!(to.artifact_key(&key.key, Some(2)).await, Ok(None));
        let change = ChangeArtifactKeyRequest {
            request_id: request(1),
            revision: 9,
            holders: record.holders.clone(),
            signature: record.signature.clone(),
        };
        assert_eq!(
            to.change_artifact_key(&key, &change).await,
            Err(KeyServiceProblem::Changed { current: 1 })
        );
        let make = MakeArtifactKeyRequest {
            request_id: request(2),
            key: KeyRef {
                key: format!("key_{:032x}", 1),
                version: 1,
            },
            r#use: KeyUse::Copy,
            previous_revision: None,
            holders: record.holders,
            signature: record.signature,
        };
        assert_eq!(
            to.make_artifact_key(&make).await,
            Err(KeyServiceProblem::ProofRefused)
        );
        let remove = RemoveArtifactKeyRequest {
            request_id: request(3),
            revision: 1,
        };
        to.remove_artifact_key(&key, &remove).await.unwrap();
        assert_eq!(to.artifact_key(&key.key, None).await, Ok(None));
        let to_account = to.account_key().await.unwrap().unwrap();
        let lock = LockForServersRequest {
            key: made[1].clone(),
            secret: to_text(&[1; 32]),
            signing: to_account.public_key.signing,
        };
        assert!(to.lock_for_servers(&lock).await.is_ok());
    }
}

#[tokio::test]
async fn every_failure_reads_the_same_over_the_network() {
    let cloud = Cloud::new();
    let stand_in = cloud.service.directory(&account(1));
    for to in both(stand_in.clone()) {
        for (fault, problem) in [
            (Fault::Offline, KeyServiceProblem::Unavailable),
            (Fault::AnswerLost, KeyServiceProblem::Unavailable),
            (Fault::Malformed, KeyServiceProblem::Malformed),
            (
                Fault::SlowDown,
                KeyServiceProblem::SlowDown {
                    seconds: SLOWED_SECONDS,
                },
            ),
            (Fault::SignedOut, KeyServiceProblem::SignInRequired),
        ] {
            stand_in.fail_next([fault]);
            assert_eq!(to.account_key().await, Err(problem));
        }
    }
}

#[tokio::test]
async fn an_answer_that_is_not_the_services_is_refused() {
    let laptop = Cloud::new().device(1, 1, Some(1));
    let cloud = cloud(laptop.directory.clone());
    let to = over(&cloud, signs_in_at(&cloud, &account(1), &device(1)));
    let page = |status| {
        CloudFault::Says(Arrival {
            status,
            body: b"<html></html>".to_vec(),
        })
    };
    for (fault, problem) in [
        (CloudFault::AnswerTooLarge, KeyServiceProblem::Malformed),
        (page(200), KeyServiceProblem::Malformed),
        (page(302), KeyServiceProblem::Malformed),
        (page(502), KeyServiceProblem::Unavailable),
        (CloudFault::NeverLeaves, KeyServiceProblem::Unavailable),
    ] {
        cloud.next([fault]);
        assert_eq!(to.account_key().await, Err(problem));
    }
}

#[tokio::test]
async fn an_ended_sign_in_or_a_path_in_an_id_goes_nowhere() {
    let laptop = Cloud::new().first_device(1, 1, 1).await;
    let cloud = cloud(laptop.directory.clone());
    let sign_in = signs_in_at(&cloud, &account(1), &device(1));
    let to = over(&cloud, sign_in.clone());
    assert_eq!(
        to.account_public_key("..", None).await,
        Err(KeyServiceProblem::Refused)
    );
    assert_eq!(to.account_public_key("../account", None).await, Ok(None));
    cloud.remove(sign_in.token.sign_in());
    assert_eq!(
        to.account_key().await,
        Err(KeyServiceProblem::SignInRequired)
    );
}

#[tokio::test]
async fn a_whole_life_runs_over_the_network() {
    let cloud = Cloud::new();
    let laptop = cloud.device(1, 1, Some(1));
    let desktop = cloud.device(1, 2, None);
    let here = laptop.keys_over(served(laptop.directory.clone()));
    let there = desktop.keys_over(served(desktop.directory.clone()));
    here.create(order(&here), false).await.unwrap();
    let key = here
        .artifact_key_for(
            order_by(&here, Initiator::Upkeep),
            &support::key_id(),
            KeyUse::Copy,
        )
        .await
        .unwrap();
    let asked = there.ask_to_be_let_in(order(&there)).await.unwrap();
    here.approvals(&order(&here)).await.unwrap();
    let number = there
        .status()
        .await
        .unwrap()
        .joining
        .unwrap()
        .number
        .unwrap();
    here.approvals(&order(&here)).await.unwrap();
    here.let_in(order(&here), &asked.approval, &number)
        .await
        .unwrap();
    there
        .confirm_number(order(&there), &asked.approval, &number)
        .await
        .unwrap();
    assert_eq!(there.keep_up().await, Ok(Upkept::Resting));
    assert_eq!(there.status().await.unwrap().status, Status::Ready);
    there
        .remove_device(order(&there), &laptop.name, Some("code 1"))
        .await
        .unwrap();
    assert_eq!(there.keep_up().await, Ok(Upkept::Resting));
    assert_eq!(here.status().await.unwrap().status, Status::Missing);
    let opened = there
        .open_artifact_key(&account(1), &key.key.key, KeyUse::Copy, None)
        .await
        .unwrap();
    assert_eq!(opened.key.version, 2);
}

#[test]
fn no_secret_is_printed() {
    let mut next = Kept::default();
    let secret = AccountSecret::from_bytes(zeroize::Zeroizing::new([171; 32]));
    next.starts_with(OwnKey {
        version: 1,
        secret,
        code: support::halves(1),
        earlier: Vec::new(),
    });
    assert!(!format!("{next:?}").contains("171"));
}

#[tokio::test]
async fn spec_acctkey_035_nessas_help_runs_over_the_network() {
    let cloud = Cloud::new();
    let laptop = cloud.device(1, 1, Some(1));
    let desktop = cloud.device(1, 2, None);
    let here = laptop.keys_over(served(laptop.directory.clone()));
    let there = desktop.keys_over(served(desktop.directory.clone()));
    assert_eq!(
        here.create(order(&here), true).await.unwrap_err(),
        AccountKeyProblem::NessaCannotHelp
    );
    cloud.service.helps(Some(support::code(200)));
    let here = laptop.keys_over(served(laptop.directory.clone()));
    here.create(order(&here), true).await.unwrap();
    there.get_in_with_nessa(order(&there)).await.unwrap();
    assert_eq!(there.keep_up().await, Ok(Upkept::Resting));
    assert_eq!(there.status().await.unwrap().status, Status::Ready);
    let devices = here.devices(&order(&here)).await.unwrap();
    let let_in = devices
        .iter()
        .filter(|device| device.let_in_by_nessa_ms.is_some());
    assert_eq!(let_in.count(), 1);
}
