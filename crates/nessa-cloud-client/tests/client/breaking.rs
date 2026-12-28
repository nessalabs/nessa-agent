use std::time::Duration;

use nessa_cloud_client::{
    contract::Refusal,
    stand_in::{refusal, Fault},
    Applied, CallProblem, Method, Target,
};

use crate::support::{World, ANN, BEN};

fn faults() -> Vec<Fault> {
    let message = || "x".to_owned();
    vec![
        Fault::None,
        Fault::NeverLeaves,
        Fault::LosesTheRequest,
        Fault::LosesTheAnswer,
        Fault::ArrivesLate,
        Fault::Hangs,
        Fault::Says(refusal(403, Refusal::Forbidden { message: message() })),
        Fault::Says(refusal(
            429,
            Refusal::SlowDown {
                message: message(),
                retry_after_seconds: 3,
            },
        )),
        Fault::SaysAfterDoing(refusal(
            503,
            Refusal::TemporarilyUnavailable { message: message() },
        )),
    ]
}

async fn holds_after(sequence: Vec<Fault>, ends_after_ms: Option<u64>, clock_is_off: bool) {
    let world = World::new();
    let (sign_in, ann) = world.ann();
    if clock_is_off {
        world.clock.run_ahead_by(600_000);
    }
    let what = format!("{sequence:?} {ends_after_ms:?} {clock_is_off}");
    world.cloud.next(sequence);
    let note = world.note();
    let call = ann.change::<_, String>(Method::Post, Target::of(&["notes"]).unwrap(), &note);
    tokio::pin!(call);
    let mut sent_by_the_end = usize::MAX;
    let told = match ends_after_ms {
        None => tokio::time::timeout(Duration::from_secs(1_200), &mut call)
            .await
            .unwrap_or_else(|_| panic!("a call always ends: {what}")),
        Some(ms) => match tokio::time::timeout(Duration::from_millis(ms), &mut call).await {
            Ok(told) => told,
            Err(_) => {
                sent_by_the_end = world.cloud.sent().len();
                if ms % 200 == 0 {
                    sign_in.end();
                }
                sign_in.hand_over_to(world.cloud.sign_in(BEN, &crate::support::card(3)));
                let told = call.await;
                assert_eq!(
                    *told.as_ref().unwrap_err().problem(),
                    CallProblem::SignInEnded,
                    "{what}"
                );
                told
            }
        },
    };
    let sent = world.cloud.sent();
    assert!(sent.len() <= sent_by_the_end, "{what}");
    assert!(sent.len() <= 5, "{what}");
    assert!(
        sent.iter()
            .all(|one| one.account == ANN && one.body == sent[0].body),
        "{what}"
    );
    world.cloud.deliver_what_is_late();
    let made = world.cloud.done().len();
    assert!(made <= 1, "{what}");
    match told {
        Ok(_) => assert_eq!(made, 1, "{what}"),
        Err(error) if error.applied() == Applied::No => assert_eq!(made, 0, "{what}"),
        Err(_) => {}
    }
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_004_every_way_to_fail_is_told_truly() {
    for first in faults() {
        for second in faults() {
            for third in faults() {
                for clock_is_off in [false, true] {
                    let sequence = vec![first.clone(), second.clone(), third.clone()];
                    holds_after(sequence, None, clock_is_off).await;
                }
            }
        }
    }
}

#[tokio::test(start_paused = true)]
async fn spec_cloudcall_005_a_sign_in_can_end_at_every_moment() {
    for first in faults() {
        for second in faults() {
            for ends_after_ms in [0, 1, 400, 700, 1_500, 2_500, 3_500, 6_000] {
                for clock_is_off in [false, true] {
                    let sequence = vec![first.clone(), second.clone()];
                    holds_after(sequence, Some(ends_after_ms), clock_is_off).await;
                }
            }
        }
    }
}
