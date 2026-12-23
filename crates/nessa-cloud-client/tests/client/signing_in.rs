use std::time::Duration;

use nessa_cloud_client::{
    contract::Refusal,
    stand_in::{success, Fault},
    CallProblem, FinishSignInError, SignInPageProblem, SystemEntropy,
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
    let claimed = nessa_cloud_contract::DeviceSignedIn {
        token: other.as_str().to_owned(),
        account: ANN.to_owned(),
        device,
    };
    world.cloud.next([Fault::Says(success(&claimed))]);
    let error = world
        .client
        .finish_sign_in(&pending, &code, &key(2))
        .await
        .unwrap_err();
    assert_eq!(error, FinishSignInError::AnswerIsForAnother);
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
