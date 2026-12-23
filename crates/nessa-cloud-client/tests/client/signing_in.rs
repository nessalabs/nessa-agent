use std::time::Duration;

use async_trait::async_trait;
use nessa_cloud_client::{
    contract::{DeviceSignedIn, Refusal},
    stand_in::{success, Fault},
    CallProblem, DeviceKey, FinishSignInError, KeyUnavailable, SignInPageProblem, SystemEntropy,
};
use url::Url;

use crate::support::{card, key, World, ANN, BEN};

fn page() -> Url {
    Url::parse("https://cloud.example/device").unwrap()
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_006_a_person_signs_a_device_in() {
    let world = World::new();
    let pending = world.client.begin_sign_in(card(2)).unwrap();
    let return_to = Url::parse("http://127.0.0.1:4100/nessa-cloud/callback").unwrap();
    let page = pending.page(&page(), Some(&return_to));
    let mut names: Vec<_> = page
        .query_pairs()
        .map(|(name, _)| name.to_string())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "answerSealing",
            "device",
            "kind",
            "name",
            "returnTo",
            "sealing",
            "signing",
            "state"
        ]
    );
    let (state, answer) = world.cloud.answer_page(ANN, &page, &SystemEntropy);
    let code = pending.open(&state, &answer).unwrap();
    world.cloud.next([Fault::LosesTheAnswer]);
    let signed_in = world
        .client
        .finish_sign_in(&pending, &code, &key(2))
        .await
        .unwrap();
    assert_eq!(signed_in.token.account(), ANN);
    assert_eq!(signed_in.device.name, "Ann’s laptop");
    assert_eq!(world.cloud.devices_of(ANN).len(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_006_a_pasted_answer_works_without_a_return_address() {
    let world = World::new();
    let pending = world.client.begin_sign_in(card(2)).unwrap();
    let page = pending.page(&page(), None);
    assert!(page.query_pairs().all(|(name, _)| name != "returnTo"));
    let (_, answer) = world.cloud.answer_page(ANN, &page, &SystemEntropy);
    let code = pending.open_pasted(&format!(" {answer}\n")).unwrap();
    assert!(!format!("{code:?}").contains(&answer));
    let signed_in = world.client.finish_sign_in(&pending, &code, &key(2)).await;
    assert!(signed_in.is_ok());
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_006_another_attempts_answer_is_refused() {
    let world = World::new();
    let first = world.client.begin_sign_in(card(2)).unwrap();
    let second = world.client.begin_sign_in(card(2)).unwrap();
    let (state, answer) = world
        .cloud
        .answer_page(BEN, &second.page(&page(), None), &SystemEntropy);
    assert_eq!(
        first.open(&state, &answer).err(),
        Some(SignInPageProblem::AnotherSignIn)
    );
    assert_eq!(
        first.open(first.state(), &answer).err(),
        Some(SignInPageProblem::CannotOpen)
    );
    assert_eq!(
        first.open_pasted(&answer).err(),
        Some(SignInPageProblem::CannotOpen)
    );
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_006_a_late_or_wrongly_signed_code_is_not_found() {
    let world = World::new();
    let pending = world.client.begin_sign_in(card(2)).unwrap();
    let page = pending.page(&page(), None);
    let (_, answer) = world.cloud.answer_page(ANN, &page, &SystemEntropy);
    let code = pending.open_pasted(&answer).unwrap();
    for wrong_key in [true, false] {
        let signer = if wrong_key { key(3) } else { key(2) };
        if !wrong_key {
            tokio::time::advance(Duration::from_secs(61)).await;
        }
        let error = world
            .client
            .finish_sign_in(&pending, &code, &signer)
            .await
            .unwrap_err();
        let FinishSignInError::Call(error) = error else {
            panic!("the service refuses it");
        };
        assert!(matches!(error.refusal(), Some(Refusal::NotFound { .. })));
    }
    assert!(world.cloud.devices_of(ANN).is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_006_an_answer_for_another_device_is_not_believed() {
    let world = World::new();
    let pending = world.client.begin_sign_in(card(2)).unwrap();
    let (_, answer) = world
        .cloud
        .answer_page(ANN, &pending.page(&page(), None), &SystemEntropy);
    let code = pending.open_pasted(&answer).unwrap();
    let other = world.cloud.sign_in(ANN, &card(3));
    let device = world.cloud.devices_of(ANN)[0].clone();
    let claimed = DeviceSignedIn {
        token: other.as_str().to_owned(),
        account: ANN.to_owned(),
        device,
    };
    let ours = DeviceSignedIn {
        token: world.cloud.sign_in(ANN, &card(2)).as_str().to_owned(),
        account: ANN.to_owned(),
        device: world.cloud.devices_of(ANN)[1].clone(),
    };
    let of_ben = DeviceSignedIn {
        account: BEN.to_owned(),
        ..ours.clone()
    };
    let mut of_an_earlier_sign_in = ours.clone();
    of_an_earlier_sign_in.device.sign_in = other.sign_in().to_owned();
    let with_another_token = DeviceSignedIn {
        token: other.as_str().to_owned(),
        ..ours.clone()
    };
    for claimed in [claimed, of_ben, of_an_earlier_sign_in, with_another_token] {
        world.cloud.next([Fault::Says(success(&claimed))]);
        let finishing = world.client.finish_sign_in(&pending, &code, &key(2)).await;
        assert_eq!(
            finishing.unwrap_err(),
            FinishSignInError::AnswerIsForAnother
        );
    }
    world.cloud.next([Fault::Says(success(&ours))]);
    let finishing = world.client.finish_sign_in(&pending, &code, &key(2)).await;
    assert_eq!(finishing.unwrap().token.as_str(), ours.token);
    world.cloud.next(vec![Fault::NeverLeaves; 4]);
    let error = world
        .client
        .finish_sign_in(&pending, &code, &key(2))
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        FinishSignInError::Call(error) if *error.problem() == CallProblem::NotReached
    ));
}

struct SilentKey;

#[async_trait]
impl DeviceKey for SilentKey {
    async fn sign(&self, _: &[u8]) -> Result<[u8; 64], KeyUnavailable> {
        std::future::pending().await
    }
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_006_a_key_that_never_answers_ends_the_sign_in() {
    let world = World::new();
    let pending = world.client.begin_sign_in(card(2)).unwrap();
    let page = pending.page(&page(), None);
    let (_, answer) = world.cloud.answer_page(ANN, &page, &SystemEntropy);
    let code = pending.open_pasted(&answer).unwrap();
    let finishing = world.client.finish_sign_in(&pending, &code, &SilentKey);
    let ended = tokio::time::timeout(Duration::from_secs(60), finishing).await;
    let Err(FinishSignInError::Call(error)) = ended.unwrap() else {
        panic!("it needs the key");
    };
    assert_eq!(*error.problem(), CallProblem::KeyUnavailable);
}
