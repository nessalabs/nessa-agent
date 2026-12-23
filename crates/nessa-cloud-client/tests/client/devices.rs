use nessa_cloud_client::{
    contract::Refusal, is_reach_of, stand_in::Fault, CallProblem, ReachClaim,
};

use crate::support::{card, World, ANN};

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_007_a_device_says_where_it_is_reached_and_others_can_check_it() {
    let world = World::new();
    let (_, ann) = world.ann();
    let claim = ReachClaim {
        relay: "wss://relay.example/r",
        native_key: &[4; 32],
        sequence: 1,
    };
    let reach = ann.signed_reach(claim).await.unwrap();
    let request = world.client.request_id().unwrap();
    let device = ann
        .describe_device(request, 1, "Desk", Some(reach))
        .await
        .unwrap();
    assert_eq!((device.name.as_str(), device.revision), ("Desk", 2));
    let list = ann.devices().await.unwrap();
    assert_eq!(list.account, ANN);
    let told = list.devices[0].reach.as_ref().unwrap();
    assert!(is_reach_of(ANN, &card(2).device, &card(2).signing, told));

    let request = world.client.request_id().unwrap();
    let error = ann
        .describe_device(request, 1, "Late", None)
        .await
        .unwrap_err();
    assert!(matches!(
        error.refusal(),
        Some(Refusal::Changed { current: 2, .. })
    ));
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_007_signing_out_is_done_also_when_its_answer_was_lost() {
    let world = World::new();
    let (_, ann) = world.ann();
    world.cloud.next([Fault::LosesTheAnswer]);
    ann.sign_out(false).await.unwrap();
    assert!(world.cloud.devices_of(ANN).is_empty());
    ann.sign_out(false).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_007_signing_out_without_network_is_told() {
    let world = World::new();
    let (_, ann) = world.ann();
    world.cloud.next(vec![Fault::NeverLeaves; 4]);
    let error = ann.sign_out(false).await.unwrap_err();
    assert_eq!(*error.problem(), CallProblem::NotReached);
    assert_eq!(world.cloud.devices_of(ANN).len(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_007_a_device_removes_another_one_by_its_sign_in() {
    let world = World::new();
    let (_, ann) = world.ann();
    let phone = world.cloud.sign_in(ANN, &card(3));
    let ended = ann.end_sign_in(phone.sign_in(), true).await.unwrap();
    assert_eq!(ended.sign_in, phone.sign_in());
    assert_eq!(world.cloud.devices_of(ANN).len(), 1);
}
