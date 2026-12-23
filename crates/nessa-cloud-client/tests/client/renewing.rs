use std::time::Duration;

use nessa_cloud_client::{
    contract::RenewedToken,
    stand_in::{success, Fault},
    CallProblem, SignIn, SignedInClient, Target,
};

use crate::support::{card, World, ANN, DAY};

async fn read(client: &SignedInClient) -> Result<String, CallProblem> {
    client
        .read(Target::of(&["notes"]).unwrap())
        .await
        .map_err(|error| error.into_problem())
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_008_a_renewal_that_hangs_holds_nothing_up() {
    let world = World::new();
    let (_, ann) = world.ann();
    tokio::time::advance(DAY * 31).await;
    world.cloud.next([Fault::Hangs]);
    let began = tokio::time::Instant::now();
    let beside = async {
        let kept = read(&ann).await;
        (kept, began.elapsed())
    };
    let (renewing, (beside, beside_took)) = tokio::join!(read(&ann), beside);
    assert_eq!((renewing, beside), (Ok("kept".into()), Ok("kept".into())));
    assert_eq!(beside_took, Duration::ZERO);
    assert_eq!(began.elapsed().as_secs(), 10);
}

fn renewals(world: &World) -> usize {
    let sent = world.cloud.sent();
    sent.iter()
        .filter(|one| one.target.ends_with("/devices/me/token"))
        .count()
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_008_an_old_token_is_renewed_before_anything_else_and_once() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    let first = sign_in.token();
    tokio::time::advance(DAY * 30 - Duration::from_secs(1)).await;
    read(&ann).await.unwrap();
    assert_eq!(renewals(&world), 0);
    tokio::time::advance(Duration::from_secs(1)).await;
    let (one, two, three) = tokio::join!(read(&ann), read(&ann), read(&ann));
    assert!(one.is_ok() && two.is_ok() && three.is_ok());
    assert_eq!(renewals(&world), 1);
    assert!(world.cloud.sent()[1].target.ends_with("/token"));
    let renewed = sign_in.token();
    assert_eq!(renewed.sign_in(), first.sign_in());
    assert_eq!(
        renewed.issued_at_ms(),
        first.issued_at_ms() + 30 * 86_400_000
    );
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_008_a_renewal_that_fails_holds_nothing_up() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    let first = sign_in.token();
    tokio::time::advance(DAY * 31).await;
    world.cloud.next([Fault::LosesTheAnswer]);
    assert_eq!(read(&ann).await.unwrap(), "kept");
    assert_eq!(read(&ann).await.unwrap(), "kept");
    assert_eq!(renewals(&world), 1);
    assert_eq!(sign_in.token(), first);
    tokio::time::advance(Duration::from_secs(3_600)).await;
    assert_eq!(read(&ann).await.unwrap(), "kept");
    assert_eq!(renewals(&world), 2);
    assert_ne!(sign_in.token(), first);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_008_a_token_for_another_sign_in_is_not_kept() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    let first = sign_in.token();
    tokio::time::advance(DAY * 31).await;
    let other = world.cloud.sign_in(ANN, &card(3));
    world.cloud.next([Fault::Says(success(&RenewedToken {
        token: other.as_str().to_owned(),
    }))]);
    assert_eq!(read(&ann).await.unwrap(), "kept");
    assert_eq!(sign_in.token(), first);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_008_a_token_that_cannot_be_kept_holds_nothing_up() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    sign_in.stop_keeping();
    tokio::time::advance(DAY * 31).await;
    assert_eq!(read(&ann).await.unwrap(), "kept");
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_008_a_removed_device_hears_it_from_the_renewal() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    tokio::time::advance(DAY * 31).await;
    world.cloud.remove(sign_in.token().sign_in());
    assert_eq!(read(&ann).await, Err(CallProblem::SignInRequired));
    assert_eq!(world.cloud.sent().len(), 1);
    assert_eq!(sign_in.refusals(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_008_a_wrong_clock_does_not_renew_forever() {
    let world = World::new();
    let (_, ann) = world.ann();
    world.clock.run_ahead_by(400 * 86_400_000);
    for _ in 0..5 {
        read(&ann).await.unwrap();
    }
    assert_eq!(renewals(&world), 2);
    assert_eq!(world.cloud.done().len(), 6);
}
