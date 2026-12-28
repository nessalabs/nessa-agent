use std::sync::atomic::Ordering;

use super::world::{caller, github, hmac_hex, World, CHAT_A, CHAT_B, SENDER_SECRET, START_SECONDS};
use crate::nessa_cloud::{
    application::CloudConnectionWatcher,
    webhooks::{
        application::{CannotTake, HooksListView, NewHook, NoTurn, WebhookRequest},
        domain::{DeadLetterReason, HookProvider, LONGEST_HOLD_SECONDS},
    },
};

fn set_aside(world: &World) -> Vec<(DeadLetterReason, Option<String>)> {
    let saved = world.vault.saved();
    let entries = saved.dead_letters.iter();
    entries
        .map(|one| (one.reason(), one.conversation_id().map(str::to_owned)))
        .collect()
}

fn after_one_answer(answer: NoTurn) -> World {
    let (world, hook) = World::with_a_hook();
    world.chats.answers.lock().unwrap().push_back(answer);
    world.cloud.receives(&hook, github(None, "one"));
    world.cloud.receives(&hook, github(None, "two"));
    world.lives(None, async |_life| world.settles().await);
    assert_eq!(world.chats.turns().len(), 1);
    assert!(world.chats.texts()[0].ends_with("two"));
    world
}

#[test]
fn spec_nchook_010_a_stop_while_the_turn_starts_holds_nothing_back() {
    let mut stopped_while_starting = 0;
    for step in 0.. {
        let (world, hook) = World::with_a_hook();
        world.cloud.receives(&hook, github(None, "one"));
        world.cloud.receives(&hook, github(None, "two"));
        let has_stopped = world.lives(Some(step), async |_life| world.settles().await);
        world.lives(None, async |_life| world.settles().await);
        assert!(world.chats.texts().last().unwrap().ends_with("two") || step > 10);
        for (reason, chat) in set_aside(&world) {
            stopped_while_starting += 1;
            assert_eq!(reason, DeadLetterReason::TurnUnconfirmed);
            assert_eq!(chat.as_deref(), Some(CHAT_A));
        }
        if !has_stopped {
            assert!(stopped_while_starting >= 4);
            return;
        }
    }
}

#[test]
fn spec_nchook_010_each_refusal_is_set_aside_with_its_chat() {
    for (answer, reason) in [
        (NoTurn::Refused, DeadLetterReason::TurnRefused),
        (NoTurn::Unconfirmed, DeadLetterReason::TurnUnconfirmed),
        (NoTurn::EventIdReused, DeadLetterReason::EventIdReused),
        (
            NoTurn::UnauthorizedCreator,
            DeadLetterReason::UnauthorizedCreator,
        ),
    ] {
        let world = after_one_answer(answer);
        assert_eq!(set_aside(&world), [(reason, Some(CHAT_A.to_owned()))]);
    }
}

#[test]
fn spec_nchook_010_a_chat_that_is_gone_before_the_first_try_is_never_tried() {
    for (cannot, reason) in [
        (
            CannotTake::ConversationUnavailable,
            DeadLetterReason::ConversationUnavailable,
        ),
        (
            CannotTake::UnauthorizedCreator,
            DeadLetterReason::UnauthorizedCreator,
        ),
    ] {
        let (world, hook) = World::with_a_hook();
        *world.chats.cannot_take.lock().unwrap() = Some(cannot);
        for _ in 0..100 {
            world.cloud.receives(&hook, github(None, "one"));
        }
        world.lives(None, async |_life| world.settles().await);
        assert_eq!(set_aside(&world), [(reason, Some(CHAT_A.to_owned()))]);
        assert_eq!(world.chats.asked.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn spec_nchook_010_the_same_event_sent_again_starts_nothing_and_says_nothing() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives(&hook, github(Some("one"), "one"));
    world.cloud.receives(&hook, github(Some("one"), "one"));
    world.lives(None, async |_life| world.settles().await);
    assert_eq!(world.chats.turns().len(), 1);
    assert!(set_aside(&world).is_empty());
}

#[test]
fn spec_nchook_010_after_an_earlier_try_only_a_refused_turn_surely_did_not_start() {
    for (answer, reason) in [
        (NoTurn::Refused, DeadLetterReason::TurnRefused),
        (NoTurn::EventIdReused, DeadLetterReason::TurnUnconfirmed),
        (
            NoTurn::UnauthorizedCreator,
            DeadLetterReason::TurnUnconfirmed,
        ),
    ] {
        let (world, hook) = World::with_a_hook();
        world
            .chats
            .answers
            .lock()
            .unwrap()
            .extend([NoTurn::Later, answer]);
        world.cloud.receives(&hook, github(None, "one"));
        world.lives(None, async |_life| world.settles().await);
        assert_eq!(set_aside(&world), [(reason, Some(CHAT_A.to_owned()))]);
    }
}

#[test]
fn spec_nchook_010_an_address_removed_after_an_earlier_try_leaves_its_chat() {
    let (world, hook) = World::with_a_hook();
    world
        .chats
        .answers
        .lock()
        .unwrap()
        .extend([NoTurn::Later; 2]);
    world.cloud.receives(&hook, github(None, "one"));
    world.lives(None, async |life| {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        life.hooks.revoke_hook(caller(), hook).await.unwrap();
        life.hooks
            .create_hook(caller(), super::world::github_hook())
            .await
            .unwrap();
        world.settles().await;
    });
    let aside = [(DeadLetterReason::TurnUnconfirmed, Some(CHAT_A.to_owned()))];
    assert_eq!(set_aside(&world), aside);
}

#[test]
fn spec_nchook_010_the_issue_moves_between_two_tries() {
    let (world, hook) = World::with_a_hook();
    *world.chats.issue_is_in.lock().unwrap() = Some(CHAT_B.to_owned());
    world
        .chats
        .answers
        .lock()
        .unwrap()
        .extend([NoTurn::Later; 2]);
    world.cloud.receives(&hook, github(None, "one"));
    world.lives(None, async |_life| {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        assert!(world.chats.turns().is_empty());
        *world.chats.issue_is_in.lock().unwrap() = None;
        world.settles().await;
    });
    let turns = world.chats.turns();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].chat, CHAT_B);
}

#[test]
fn spec_nchook_010_a_used_event_id_with_another_message_is_set_aside() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives(&hook, github(None, "one"));
    world.lives(None, async |_life| world.settles().await);
    let used = world.chats.turns()[0].event_id.clone();
    world.cloud.receives(&hook, github(Some(&used), "other"));
    world.lives(None, async |_life| world.settles().await);
    assert_eq!(world.chats.turns().len(), 1);
    assert_eq!(set_aside(&world)[0].0, DeadLetterReason::EventIdReused);
}

#[test]
fn spec_nchook_010_a_repeat_without_an_event_id_starts_one_turn() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives(&hook, github(None, "one"));
    world.lives(None, async |_life| {
        *world.audit.refuses.lock().unwrap() = Some(|_| true);
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        *world.audit.refuses.lock().unwrap() = None;
        world.settles().await;
    });
    assert!(world.chats.asked.load(std::sync::atomic::Ordering::SeqCst) > 1);
    let turns = world.chats.turns();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].event_id, format!("webhook_{:032x}", 1));
}

#[test]
fn spec_nchook_010_a_chat_that_stays_away_holds_for_one_day_at_most() {
    let (world, hook) = World::with_a_hook();
    *world.chats.always.lock().unwrap() = Some(NoTurn::Later);
    world.cloud.receives(&hook, github(None, "one"));
    world.lives(None, async |_life| {
        let five_minutes = std::time::Duration::from_secs(300);
        for _ in 0..LONGEST_HOLD_SECONDS / 300 - 2 {
            world.clock.goes_on(300);
            tokio::time::sleep(five_minutes).await;
        }
        assert!(set_aside(&world).is_empty());
        for _ in 0..4 {
            world.clock.goes_on(300);
            tokio::time::sleep(five_minutes).await;
        }
        assert!(world.is_settled());
    });
    let aside = [(DeadLetterReason::TurnUnconfirmed, Some(CHAT_A.to_owned()))];
    assert_eq!(set_aside(&world), aside);
}

#[test]
fn spec_nchook_010_a_day_with_the_computer_off_does_not_count_as_trying() {
    let (world, hook) = World::with_a_hook();
    world
        .chats
        .answers
        .lock()
        .unwrap()
        .extend([NoTurn::Later; 3]);
    world.cloud.receives(&hook, github(None, "one"));
    world.lives(None, async |_life| {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    });
    world.clock.goes_on(3 * LONGEST_HOLD_SECONDS);
    world.lives(None, async |_life| world.settles().await);
    assert_eq!(world.chats.turns().len(), 1);
    assert!(set_aside(&world).is_empty());
}

#[test]
fn spec_nchook_010_a_day_with_the_vault_locked_does_not_count_as_trying() {
    let (world, hook) = World::with_a_hook();
    world
        .chats
        .answers
        .lock()
        .unwrap()
        .extend([NoTurn::Later; 3]);
    world.cloud.receives(&hook, github(None, "one"));
    world.lives(None, async |life| {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        world.vault.opens(None);
        world.clock.goes_on(2 * LONGEST_HOLD_SECONDS);
        tokio::time::sleep(std::time::Duration::from_secs(3_600)).await;
        world.vault.opens(Some(2));
        life.sign_ins.opens(Some(2));
        life.signed_in.changes();
        life.hooks.connection_changed();
        world.settles().await;
    });
    assert_eq!(world.chats.turns().len(), 1);
    assert!(set_aside(&world).is_empty());
}

#[test]
fn spec_nchook_010_a_gateway_that_never_runs_long_still_gives_up_in_the_end() {
    let (world, hook) = World::with_a_hook();
    *world.chats.always.lock().unwrap() = Some(NoTurn::Later);
    world.cloud.receives(&hook, github(None, "one"));
    let mut lives = 0;
    while set_aside(&world).is_empty() {
        lives += 1;
        assert!(lives < 100, "still waiting after {lives} short lives");
        world.lives(None, async |_life| {
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        });
        world.clock.goes_on(3 * 3_600);
    }
    assert!(lives > 8);
}

#[test]
fn spec_nchook_010_a_clock_that_is_set_back_does_not_make_the_day_longer() {
    let (world, hook) = World::with_a_hook();
    *world.chats.always.lock().unwrap() = Some(NoTurn::Later);
    world.clock.goes_on(10 * LONGEST_HOLD_SECONDS);
    world.cloud.receives(&hook, github(None, "one"));
    world.lives(None, async |_life| {
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        world.clock.goes_back(10 * LONGEST_HOLD_SECONDS);
        for _ in 0..LONGEST_HOLD_SECONDS / 300 + 2 {
            tokio::time::sleep(std::time::Duration::from_secs(300)).await;
            world.clock.goes_on(300);
        }
        tokio::time::sleep(std::time::Duration::from_secs(300)).await;
        assert!(world.is_settled());
    });
}

#[test]
fn spec_nchook_009_a_stripe_secret_is_given_after_the_address_exists() {
    let world = World::new();
    world.lives(None, async |life| {
        let asked = NewHook {
            label: "Payments".to_owned(),
            provider: HookProvider::Stripe,
            conversation_id: CHAT_A.to_owned(),
        };
        let made = life.hooks.create_hook(caller(), asked).await.unwrap();
        let hook = made.hook.hook_id().as_str();
        let sent = |id: &str| {
            let body = format!(r#"{{"id":"{id}","type":"invoice.paid"}}"#).into_bytes();
            let mut signed = format!("{START_SECONDS}.").into_bytes();
            signed.extend_from_slice(&body);
            let signature = hmac_hex(SENDER_SECRET, &signed);
            let signature = format!("t={START_SECONDS},v1={signature},v0=0a1b");
            let headers = vec![("stripe-signature".to_owned(), signature.into_bytes())];
            Ok(WebhookRequest { headers, body })
        };
        world.cloud.receives(hook, sent("evt_early"));
        world.settles().await;
        assert_eq!(
            set_aside(&world),
            [(DeadLetterReason::NoSigningSecret, None)]
        );

        let secret = SENDER_SECRET.to_owned();
        let given = life.hooks.set_signing_secret(caller(), hook, secret);
        let shown = given.await.unwrap();
        assert!(matches!(shown, HooksListView::Connected { hooks, .. }
            if !hooks[0].needs_signing_secret()));
        world.cloud.receives(hook, sent("evt_1"));
        world.settles().await;
    });
    let turns = world.chats.turns();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].event_id, "evt_1");
}
