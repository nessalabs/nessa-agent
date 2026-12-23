use super::*;
use std::time::Duration;

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_004_signing_out_ends_it_at_the_service() {
    let mut world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.phone.sign_out().unwrap();
    assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
    assert_eq!(world.phone.devices().await, Err(CloudFailure::SignedOut));
    assert_eq!(world.rows(ANN).len(), 1);
    world.phone.finish_signing_out().await.unwrap();
    assert_eq!(world.rows(ANN), Vec::<String>::new());
    world.restart();
    assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_004_signing_out_without_network_is_asked_again() {
    let mut world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.phone.sign_out().unwrap();
    world.service.next(vec![Fault::NeverLeaves; 20]);
    let unreachable = Err(CloudFailure::Unreachable);
    assert_eq!(world.phone.finish_signing_out().await, unreachable);
    assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
    world.restart();
    while world.phone.finish_signing_out().await == unreachable {}
    assert_eq!(world.rows(ANN), Vec::<String>::new());
    let sent = world.sent();
    world.phone.finish_signing_out().await.unwrap();
    assert_eq!(world.sent(), sent);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_004_another_person_ends_the_first_ones_sign_in() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.sign_in(BEN).await.unwrap();
    assert_eq!(world.phone.account().unwrap(), signed_in(BEN));
    world.phone.finish_signing_out().await.unwrap();
    assert_eq!(world.rows(ANN), Vec::<String>::new());
    assert_eq!(world.rows(BEN).len(), 1);
    let sent = world.sent();
    world.sign_in(BEN).await.unwrap();
    world.phone.finish_signing_out().await.unwrap();
    assert_eq!(world.sent(), sent + 1);
    assert_eq!(world.phone.devices().await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_004_a_sign_in_that_cannot_be_kept_is_ended() {
    let world = World::new();
    world.keychain.fails_on.store(2, Ordering::SeqCst);
    assert_eq!(world.sign_in(ANN).await, Err(CloudFailure::Store));
    assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
    assert_eq!(world.rows(ANN).len(), 1);
    world.keychain.is_full.store(true, Ordering::SeqCst);
    assert_eq!(
        world.phone.finish_signing_out().await,
        Err(CloudFailure::Store)
    );
    assert_eq!(world.rows(ANN), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_004_signed_out_sends_nothing_else() {
    let world = World::new();
    assert_eq!(world.phone.devices().await, Err(CloudFailure::SignedOut));
    assert_eq!(
        world.phone.remove_device("sign_in_1").await,
        Err(CloudFailure::SignedOut)
    );
    world.phone.sign_out().unwrap();
    world.phone.finish_signing_out().await.unwrap();
    assert_eq!(world.sent(), 0);
    assert_eq!(world.keychain.saves.load(Ordering::SeqCst), 0);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_005_a_removed_phone_says_so_after_a_restart_too() {
    let mut world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.service.remove(&world.rows(ANN)[0]);
    assert_eq!(
        world.phone.devices().await,
        Err(CloudFailure::EndedElsewhere)
    );
    assert_eq!(world.phone.account().unwrap(), ended(ANN));
    world.restart();
    assert_eq!(world.phone.account().unwrap(), ended(ANN));
    let sent = world.sent();
    assert_eq!(
        world.phone.devices().await,
        Err(CloudFailure::EndedElsewhere)
    );
    assert_eq!(world.sent(), sent);
    world.phone.sign_out().unwrap();
    assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
    world.phone.finish_signing_out().await.unwrap();
    assert_eq!(world.sent(), sent);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_005_a_removal_that_cannot_be_saved_is_still_told() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.service.remove(&world.rows(ANN)[0]);
    world.keychain.is_full.store(true, Ordering::SeqCst);
    assert_eq!(
        world.phone.devices().await,
        Err(CloudFailure::EndedElsewhere)
    );
    assert_eq!(world.phone.account().unwrap(), ended(ANN));
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_005_a_late_refusal_does_not_end_a_later_sign_in() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.service.next([Fault::Hangs]);
    let phone = world.phone.clone();
    let earlier = tokio::spawn(async move { phone.devices().await });
    let sent = world.sent();
    while world.sent() == sent {
        tokio::task::yield_now().await;
    }
    world.sign_in(BEN).await.unwrap();
    assert_eq!(earlier.await.unwrap(), Err(CloudFailure::Superseded));
    world.service.deliver_what_is_late();
    assert_eq!(world.phone.account().unwrap(), signed_in(BEN));
    assert_eq!(world.phone.devices().await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_005_a_refusal_while_finishing_is_not_from_elsewhere() {
    for is_saved in [true, false] {
        let world = World::new();
        world.sign_in(ANN).await.unwrap();
        let sheet = world.says_yes(ANN);
        world.service.next([Fault::LosesTheAnswer]);
        let finishing = world.phone.sign_in(&sheet, "iPhone");
        tokio::pin!(finishing);
        let sent = world.sent();
        while world.sent() == sent {
            tokio::select! {
                biased;
                _ = &mut finishing => panic!("the first answer is lost"),
                () = tokio::task::yield_now() => {}
            }
        }
        assert_eq!(world.phone.devices().await, Err(CloudFailure::SignedOut));
        world.keychain.is_full.store(!is_saved, Ordering::SeqCst);
        if is_saved {
            assert_eq!(finishing.await, Ok(signed_in(ANN)));
            assert_eq!(world.phone.devices().await.unwrap().len(), 1);
        } else {
            assert_eq!(finishing.await, Err(CloudFailure::Store));
            assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_005_a_lost_answer_is_not_from_elsewhere() {
    let mut world = World::new();
    world.sign_in(ANN).await.unwrap();
    let first = world.rows(ANN);
    world.service.next(vec![Fault::LosesTheAnswer; 4]);
    assert_eq!(world.sign_in(ANN).await, Err(CloudFailure::Unreachable));
    assert_ne!(world.rows(ANN), first);
    world.restart();
    assert_eq!(world.phone.account().unwrap(), signed_in(ANN));
    assert_eq!(world.phone.devices().await, Err(CloudFailure::SignedOut));
    assert_eq!(world.phone.account().unwrap(), CloudAccount::SignedOut);
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_005_a_sign_in_that_was_refused_replaces_nothing() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.service.next([Fault::Says(refusal(404, not_found()))]);
    assert_eq!(world.sign_in(ANN).await, Err(CloudFailure::TooLate));
    world.service.remove(&world.rows(ANN)[0]);
    assert_eq!(
        world.phone.devices().await,
        Err(CloudFailure::EndedElsewhere)
    );
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_005_a_later_refusal_does_not_undo_a_lost_answer() {
    let world = World::new();
    world.sign_in(ANN).await.unwrap();
    world.service.next(vec![Fault::LosesTheAnswer; 4]);
    assert_eq!(world.sign_in(ANN).await, Err(CloudFailure::Unreachable));
    world.service.next([Fault::Says(refusal(404, not_found()))]);
    assert_eq!(world.sign_in(ANN).await, Err(CloudFailure::TooLate));
    assert_eq!(world.phone.devices().await, Err(CloudFailure::SignedOut));
}

async fn signs_in_while_another_is_on_its_way(world: &World, after: Duration) {
    world.sign_in(ANN).await.unwrap();
    world.service.next(vec![Fault::ArrivesLate; 4]);
    assert_eq!(world.sign_in(ANN).await, Err(CloudFailure::Unreachable));
    tokio::time::advance(after).await;
    world.sign_in(ANN).await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_005_a_request_that_arrives_late_is_not_from_elsewhere() {
    let mut world = World::new();
    signs_in_while_another_is_on_its_way(&world, Duration::ZERO).await;
    let kept = world.rows(ANN);
    world.service.deliver_what_is_late();
    assert_ne!(world.rows(ANN), kept);
    world.restart();
    assert_eq!(world.phone.devices().await, Err(CloudFailure::SignedOut));
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_005_a_request_that_is_too_late_leaves_no_doubt() {
    let world = World::new();
    signs_in_while_another_is_on_its_way(&world, Duration::from_secs(60)).await;
    let kept = world.rows(ANN);
    world.service.deliver_what_is_late();
    assert_eq!(world.rows(ANN), kept);
    world.service.remove(&kept[0]);
    assert_eq!(
        world.phone.devices().await,
        Err(CloudFailure::EndedElsewhere)
    );
}

#[tokio::test(start_paused = true)]
async fn spec_phonecloud_005_a_wrong_clock_does_not_change_the_reason() {
    const TEN_MINUTES: i64 = 10 * 60_000;
    for ahead_ms in [-TEN_MINUTES, TEN_MINUTES] {
        for restarts in [false, true] {
            for is_late in [false, true] {
                let mut world = World::with_clock_ahead(ahead_ms);
                world.sign_in(ANN).await.unwrap();
                if restarts {
                    world.phone.devices().await.unwrap();
                }
                world.service.next(vec![Fault::ArrivesLate; 4]);
                assert_eq!(world.sign_in(ANN).await, Err(CloudFailure::Unreachable));
                if restarts {
                    world.restart();
                } else {
                    world.phone.devices().await.unwrap();
                }
                if is_late {
                    tokio::time::advance(Duration::from_secs(61)).await;
                }
                world.sign_in(ANN).await.unwrap();
                world.service.deliver_what_is_late();
                if is_late {
                    world.service.remove(&world.rows(ANN)[0]);
                }
                let reason = if is_late {
                    CloudFailure::EndedElsewhere
                } else {
                    CloudFailure::SignedOut
                };
                assert_eq!(world.phone.devices().await, Err(reason));
            }
        }
    }
}
