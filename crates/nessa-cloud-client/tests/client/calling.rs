use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};

use nessa_cloud_client::{
    contract::Refusal,
    stand_in::{refusal, success, Fault, StandInCloud, StandInSignIn},
    Applied, Arrival, CallProblem, CloudClient, CloudRequest, DeviceToken, Method, ServiceAddress,
    SetupError, SignIn, Target,
};

use crate::support::{card, key, TestClock, World, ANN, BEN, DAY};

fn notes() -> Target {
    Target::of(&["notes"]).unwrap()
}

fn says(status: u16, body: &str) -> Fault {
    Fault::Says(Arrival {
        status,
        body: body.as_bytes().to_vec(),
    })
}

fn slow_down(seconds: u32) -> Fault {
    Fault::Says(refusal(
        429,
        Refusal::SlowDown {
            message: "later".to_owned(),
            retry_after_seconds: seconds,
        },
    ))
}

fn unavailable() -> Arrival {
    refusal(
        503,
        Refusal::TemporarilyUnavailable {
            message: "later".to_owned(),
        },
    )
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_002_a_lost_answer_is_asked_for_again_with_the_same_change() {
    let world = World::new();
    let (_, ann) = world.ann();
    world.cloud.next([
        Fault::LosesTheAnswer,
        Fault::NeverLeaves,
        Fault::SaysAfterDoing(unavailable()),
    ]);
    let answer: String = ann
        .change(Method::Post, notes(), &world.note())
        .await
        .unwrap();
    assert_eq!(answer, "kept");
    let sent = world.cloud.sent();
    assert_eq!(sent.len(), 3);
    assert!(sent.iter().all(|one| one == &sent[0]));
    assert_eq!(world.cloud.done().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_002_no_network_ends_soon_and_did_nothing() {
    let world = World::new();
    let (_, ann) = world.ann();
    let began = tokio::time::Instant::now();
    world.cloud.next(vec![Fault::NeverLeaves; 9]);
    let error = ann.read::<String>(notes()).await.unwrap_err();
    assert_eq!(*error.problem(), CallProblem::NotReached);
    assert_eq!(error.applied(), Applied::No);
    assert!(began.elapsed() < Duration::from_secs(20));
    assert!(world.cloud.sent().is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_002_a_day_without_network_needs_no_new_sign_in() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    for _ in 0..24 {
        world.cloud.next(vec![Fault::NeverLeaves; 4]);
        assert!(ann.read::<String>(notes()).await.is_err());
        tokio::time::advance(DAY / 24).await;
    }
    assert_eq!(ann.read::<String>(notes()).await.unwrap(), "kept");
    assert_eq!(sign_in.refusals(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_002_slow_down_waits_as_long_as_the_service_says() {
    let world = World::new();
    let (_, ann) = world.ann();
    world.cloud.next([slow_down(30)]);
    let began = tokio::time::Instant::now();
    assert_eq!(ann.read::<String>(notes()).await.unwrap(), "kept");
    assert_eq!(began.elapsed().as_secs(), 30);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_002_a_wait_that_is_too_long_is_told_at_once() {
    let world = World::new();
    let (_, ann) = world.ann();
    world.cloud.next([slow_down(3_600)]);
    let began = tokio::time::Instant::now();
    let error = ann.read::<String>(notes()).await.unwrap_err();
    assert_eq!(
        *error.problem(),
        CallProblem::SlowDown {
            retry_after: Duration::from_secs(3_600)
        }
    );
    assert_eq!(error.applied(), Applied::No);
    assert_eq!(began.elapsed(), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_003_a_wrong_clock_is_set_once_and_stays_set() {
    for ahead in [-86_400_000, -120_001, 120_001, 3_000_000_000] {
        let world = World::new();
        let (sign_in, ann) = world.ann();
        world.clock.run_ahead_by(ahead);
        assert_eq!(ann.read::<String>(notes()).await.unwrap(), "kept");
        let asked = world.cloud.sent().len();
        assert_eq!(ann.read::<String>(notes()).await.unwrap(), "kept");
        assert_eq!(world.cloud.sent().len(), asked + 1);
        world.clock.run_ahead_by(0);
        assert_eq!(ann.read::<String>(notes()).await.unwrap(), "kept");
        assert_eq!(sign_in.refusals(), 0);
    }
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_003_a_service_that_never_agrees_ends_the_call() {
    let world = World::new();
    let (_, ann) = world.ann();
    let off = Fault::Says(refusal(
        401,
        Refusal::ClockOff {
            message: "off".to_owned(),
            now_ms: 5,
        },
    ));
    world.cloud.next(vec![off; 9]);
    let error = ann.read::<String>(notes()).await.unwrap_err();
    assert_eq!(*error.problem(), CallProblem::ClockOff);
    assert_eq!(world.cloud.sent().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_004_a_refusal_says_if_an_earlier_try_can_still_count() {
    let world = World::new();
    let (_, ann) = world.ann();
    let forbidden = || {
        Fault::Says(refusal(
            403,
            Refusal::Forbidden {
                message: "no".to_owned(),
            },
        ))
    };
    world.cloud.next([forbidden()]);
    let error = ann.read::<String>(notes()).await.unwrap_err();
    assert!(matches!(error.refusal(), Some(Refusal::Forbidden { .. })));
    assert_eq!(error.applied(), Applied::No);
    world.cloud.next([Fault::ArrivesLate, forbidden()]);
    let error = ann.read::<String>(notes()).await.unwrap_err();
    assert!(matches!(error.refusal(), Some(Refusal::Forbidden { .. })));
    assert_eq!(error.applied(), Applied::Unknown);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_004_answers_outside_the_contract_are_never_guessed() {
    let world = World::new();
    let (_, ann) = world.ann();
    for (fault, problem, applied, tries) in [
        (
            says(403, r#"{"error":{"code":"brand_new","message":"x"}}"#),
            CallProblem::RefusedWithUnknownCode("brand_new".to_owned()),
            Applied::No,
            1,
        ),
        (
            says(403, "<html>"),
            CallProblem::AnswerNotUnderstood,
            Applied::Unknown,
            1,
        ),
        (
            says(302, ""),
            CallProblem::AnswerNotUnderstood,
            Applied::Unknown,
            1,
        ),
        (
            says(200, "<html>"),
            CallProblem::AnswerNotUnderstood,
            Applied::Unknown,
            1,
        ),
        (
            Fault::AnswerTooLarge,
            CallProblem::AnswerTooLarge,
            Applied::Unknown,
            1,
        ),
        (
            says(502, "<html>"),
            CallProblem::Unavailable,
            Applied::Unknown,
            4,
        ),
        (
            says(504, r#"{"error":{"code":"504","message":"x"}}"#),
            CallProblem::Unavailable,
            Applied::Unknown,
            4,
        ),
        (
            says(500, r#"{"error":{"code":"forbidden","message":"x"}}"#),
            CallProblem::Unavailable,
            Applied::Unknown,
            4,
        ),
        (
            says(
                429,
                r#"{"error":{"code":"slow_down","message":"x","retryAfterSeconds":1.5}}"#,
            ),
            CallProblem::Unavailable,
            Applied::Unknown,
            4,
        ),
        (
            says(401, r#"{"error":{"code":"sign_in_required"}}"#),
            CallProblem::SignInRequired,
            Applied::No,
            1,
        ),
        (
            says(429, "busy"),
            CallProblem::Unavailable,
            Applied::Unknown,
            4,
        ),
    ] {
        let before = world.cloud.sent().len();
        world.cloud.next(vec![fault.clone(); tries]);
        let error = ann.read::<String>(notes()).await.unwrap_err();
        assert_eq!(*error.problem(), problem, "{fault:?}");
        assert_eq!(error.applied(), applied, "{fault:?}");
        assert_eq!(world.cloud.sent().len(), before + tries, "{fault:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_005_nothing_is_sent_after_the_sign_in_ended() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    sign_in.end();
    let error = ann.read::<String>(notes()).await.unwrap_err();
    assert_eq!(*error.problem(), CallProblem::SignInEnded);
    assert_eq!(error.applied(), Applied::No);
    assert!(world.cloud.sent().is_empty());
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_005_a_sign_in_that_ends_ends_its_upload() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    world.cloud.next([Fault::Hangs]);
    let file = CloudRequest::put_bytes(notes(), vec![7; 1_000]);
    let upload = tokio::spawn(async move { ann.send(&file).await });
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(world.cloud.sent().len(), 1);
    sign_in.end();
    let ended = tokio::time::Instant::now();
    let error = upload.await.unwrap().unwrap_err();
    assert_eq!(ended.elapsed(), Duration::ZERO);
    assert_eq!(*error.problem(), CallProblem::SignInEnded);
    assert_eq!(error.applied(), Applied::Unknown);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_005_an_answer_that_comes_as_the_sign_in_ends_is_not_told() {
    let clock = TestClock::new();
    let address = ServiceAddress::read("https://cloud.example").unwrap();
    let ends = Arc::new(OnceLock::<StandInSignIn>::new());
    let (now, at_the_answer) = (clock.clone(), Arc::clone(&ends));
    let cloud = StandInCloud::new(
        address.clone(),
        move || now.true_ms(),
        move |_| {
            at_the_answer.get().unwrap().end();
            success(&"kept")
        },
    );
    let sign_in = StandInSignIn::new(cloud.sign_in(ANN, &card(2)), key(2));
    assert!(ends.set(sign_in.clone()).is_ok());
    let client = CloudClient::builder(address, cloud.clone())
        .clock(clock)
        .build()
        .unwrap();
    let error = client
        .signed_in(sign_in)
        .read::<String>(notes())
        .await
        .unwrap_err();
    assert_eq!(*error.problem(), CallProblem::SignInEnded);
    assert_eq!(error.applied(), Applied::Unknown);
    assert_eq!(cloud.done().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_005_a_later_try_is_never_made_as_somebody_else() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    let ben = world
        .cloud
        .sign_in(crate::support::BEN, &crate::support::card(3));
    world.cloud.next([slow_down(5)]);
    let call = tokio::spawn(async move { ann.read::<String>(notes()).await });
    tokio::time::sleep(Duration::from_secs(1)).await;
    sign_in.hand_over_to(ben);
    let error = call.await.unwrap().unwrap_err();
    assert_eq!(*error.problem(), CallProblem::SignInEnded);
    assert!(world.cloud.sent().iter().all(|one| one.account == ANN));
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_005_a_removed_device_hears_it_once_and_its_owner_is_told() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    world
        .cloud
        .remove(ann.devices().await.unwrap().devices[0].sign_in.as_str());
    let error = ann.read::<String>(notes()).await.unwrap_err();
    assert_eq!(*error.problem(), CallProblem::SignInRequired);
    assert_eq!(error.applied(), Applied::No);
    assert_eq!(sign_in.refusals(), 1);
    assert_eq!(world.cloud.sent().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_005_the_owner_is_told_once_for_calls_at_the_same_time() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    world.cloud.remove(sign_in.token().sign_in());
    let one = || ann.read::<String>(notes());
    let (first, second, third) = tokio::join!(one(), one(), one());
    for error in [first, second, third] {
        assert_eq!(*error.unwrap_err().problem(), CallProblem::SignInRequired);
    }
    assert_eq!(sign_in.refusals(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_005_another_sign_in_in_its_place_ends_the_call() {
    let not_known = || {
        refusal(
            401,
            Refusal::SignInRequired {
                message: "gone".to_owned(),
            },
        )
    };
    for answer in [success(&"kept"), not_known()] {
        let clock = TestClock::new();
        let address = ServiceAddress::read("https://cloud.example").unwrap();
        let place = Arc::new(OnceLock::<(StandInSignIn, DeviceToken)>::new());
        let (now, at_the_answer) = (clock.clone(), Arc::clone(&place));
        let cloud = StandInCloud::new(
            address.clone(),
            move || now.true_ms(),
            move |_| {
                let (sign_in, ben) = at_the_answer.get().unwrap();
                sign_in.hand_over_to(ben.clone());
                answer.clone()
            },
        );
        let sign_in = StandInSignIn::new(cloud.sign_in(ANN, &card(2)), key(2));
        let ben = cloud.sign_in(BEN, &card(3));
        assert!(place.set((sign_in.clone(), ben.clone())).is_ok());
        let client = CloudClient::builder(address, cloud)
            .clock(clock)
            .build()
            .unwrap()
            .signed_in(sign_in.clone());
        let error = client.read::<String>(notes()).await.unwrap_err();
        assert_eq!(*error.problem(), CallProblem::SignInEnded);
        assert_eq!((sign_in.refusals(), sign_in.token()), (0, ben));
    }
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_003_a_clock_before_1970_is_set_too() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    world.clock.run_ahead_by(i64::MIN);
    assert_eq!(ann.read::<String>(notes()).await.unwrap(), "kept");
    assert_eq!(sign_in.refusals(), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_002_a_transport_without_limits_still_ends() {
    let world = World::new();
    let (_, ann) = world.ann();
    world.cloud.next([Fault::Hangs]);
    let error = ann.read::<String>(notes()).await.unwrap_err();
    assert_eq!(*error.problem(), CallProblem::NoAnswer);
    assert_eq!(error.applied(), Applied::Unknown);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_002_a_long_upload_is_tried_again_too() {
    let world = World::new();
    let (_, ann) = world.ann();
    world.cloud.next([Fault::Hangs]);
    let file = CloudRequest::put_bytes(notes(), vec![7; 10 * 1024 * 1024]).answered_by_at_most(100);
    ann.send(&file).await.unwrap();
    assert_eq!(world.cloud.sent().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_002_a_long_download_has_time_for_another_try() {
    let world = World::new();
    let (_, ann) = world.ann();
    world.cloud.next([slow_down(300)]);
    let file = CloudRequest::get(notes()).answered_by_at_most(50 * 1024 * 1024);
    ann.send(&file).await.unwrap();
    assert_eq!(world.cloud.sent().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_004_an_answer_without_a_body_is_a_success() {
    let world = World::new();
    let (_, ann) = world.ann();
    world.cloud.next([says(204, ""), says(204, "")]);
    let note = world.note();
    let nothing = ann.change::<_, ()>(Method::Post, notes(), &note).await;
    assert!(nothing.is_ok());
    let error = ann.read::<String>(notes()).await.unwrap_err();
    assert_eq!(*error.problem(), CallProblem::AnswerNotUnderstood);
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_001_nothing_is_sent_without_the_devices_key() {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    sign_in.lose_the_key();
    let error = ann.read::<String>(notes()).await.unwrap_err();
    assert_eq!(*error.problem(), CallProblem::KeyUnavailable);
    assert_eq!(error.applied(), Applied::No);
    assert!(world.cloud.sent().is_empty());
}

#[tokio::test]
async fn spec_cloudcall_002_a_client_that_may_not_try_is_not_made() {
    let world = World::new();
    for tries in [0, u8::MAX] {
        let address = ServiceAddress::read("https://cloud.example").unwrap();
        let built = CloudClient::builder(address, world.cloud.clone())
            .tries(tries)
            .build();
        assert_eq!(built.err(), Some(SetupError::NoTries));
    }
}
