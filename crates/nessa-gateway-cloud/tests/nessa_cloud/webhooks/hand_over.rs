use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use std::time::Duration;

use nessa_auth_ports::application::ports::Clock;

use super::world::{badly_signed, github, person, waits_until, World};
use crate::nessa_cloud::{
    application::{CloudAuditEvent, CloudConnectionWatcher},
    webhooks::{
        application::{InvitationNews, NoTurn, NotOpened, RingAbout},
        domain::{DeadLetterReason, HooksStreamState, HOOK_MAX_TURNS_PER_WINDOW},
    },
};

const HOUR: Duration = Duration::from_secs(60 * 60);

fn reasons(world: &World) -> Vec<DeadLetterReason> {
    let saved = world.vault.saved();
    saved.dead_letters.iter().map(|one| one.reason()).collect()
}

fn a_mixed_morning() -> World {
    let (world, hook) = World::with_a_hook();
    world.cloud.gives_up_through(2);
    world.cloud.receives(&hook, github(Some("one"), "one"));
    world.cloud.receives(&hook, badly_signed());
    world.cloud.receives(&hook, github(None, "two"));
    world
        .cloud
        .receives("hook_nobody-knows", github(None, "lost"));
    world.cloud.receives(&hook, Err(NotOpened::Locked));
    world.cloud.receives(&hook, github(Some("three"), "three"));
    world
}

fn is_whole_after(world: &World, stops: &str) {
    world.lives(None, async |_life| world.settles().await);
    let saved = world.vault.saved();
    assert_eq!(saved.place.after(), 8, "{stops}");
    let told = |reason| {
        let of_it = saved
            .dead_letters
            .iter()
            .filter(|one| one.reason() == reason);
        of_it.map(|one| one.count()).sum::<u64>()
    };
    assert_eq!(told(DeadLetterReason::GivenUp), 2, "{stops}");
    assert_eq!(told(DeadLetterReason::InvalidSignature), 1, "{stops}");
    assert_eq!(told(DeadLetterReason::UnknownHook), 1, "{stops}");
    assert_eq!(told(DeadLetterReason::CannotBeOpened), 1, "{stops}");
    let titles: Vec<String> = world.chats.texts();
    for order in [3, 5, 8] {
        let id = format!("webhook_{order:032x}");
        let action =
            ["one", "two", "three"][[3, 5, 8].iter().position(|one| *one == order).unwrap()];
        let started = titles.iter().filter(|text| text.ends_with(action)).count();
        let aside = saved.dead_letters.iter().find(|one| one.id() == id);
        assert!(started <= 1, "{stops}: {action} started {started} times");
        match aside {
            Some(aside) => assert_eq!(aside.reason(), DeadLetterReason::TurnUnconfirmed, "{stops}"),
            None => assert_eq!(started, 1, "{stops}: {action} is lost"),
        }
    }
    let mut in_order = titles.clone();
    in_order.sort_by_key(|text| {
        ["one", "two", "three"]
            .iter()
            .position(|one| text.ends_with(one))
    });
    assert_eq!(titles, in_order, "{stops}");
}

#[test]
fn spec_nchook_004_a_stop_at_every_step_loses_nothing() {
    for first in 0.. {
        let world = a_mixed_morning();
        let has_stopped = world.lives(Some(first), async |_life| world.settles().await);
        if !has_stopped {
            assert!(first > 30, "only {first} steps");
            is_whole_after(&world, "no stop");
            assert_eq!(world.chats.turns().len(), 3);
            return;
        }
        is_whole_after(&world, &format!("a stop at {first}"));
    }
}

fn stops_again_at_every_step_after(first: usize) -> bool {
    for second in 0.. {
        let world = a_mixed_morning();
        if !world.lives(Some(first), async |_life| world.settles().await) {
            return false;
        }
        if !world.lives(Some(second), async |_life| world.settles().await) {
            break;
        }
        is_whole_after(&world, &format!("stops at {first} and {second}"));
    }
    true
}

#[test]
fn spec_nchook_004_a_second_stop_at_every_step_loses_nothing() {
    const AT_ONCE: usize = 8;
    std::thread::scope(|scope| {
        for start in 0..AT_ONCE {
            scope.spawn(move || {
                let firsts = (start..).step_by(AT_ONCE);
                let stopped = firsts.take_while(|first| stops_again_at_every_step_after(*first));
                assert!(stopped.count() > 2);
            });
        }
    });
}

#[test]
fn spec_nchook_004_a_place_from_an_older_copy_is_made_good() {
    let (world, hook) = World::with_a_hook();
    let older = world.vault.saved();
    world.cloud.receives(&hook, github(Some("one"), "one"));
    world.cloud.receives(&hook, github(Some("two"), "two"));
    world.lives(None, async |_life| world.settles().await);
    world.vault.puts_back(older);
    world.cloud.receives(&hook, github(Some("three"), "three"));
    world.lives(None, async |_life| world.settles().await);
    assert_eq!(world.chats.turns().len(), 3);
    let saved = world.vault.saved();
    assert_eq!(saved.dead_letters[0].reason(), DeadLetterReason::GivenUp);
    assert_eq!(saved.dead_letters[0].count(), 2);
    assert_eq!(saved.place.after(), 3);
}

#[test]
fn spec_nchook_004_another_inbox_starts_from_its_beginning() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives(&hook, github(Some("one"), "one"));
    world.lives(None, async |_life| world.settles().await);
    {
        let mut state = world.cloud.state();
        state.inbox = format!("inbox_{:032x}", 2);
        state.last = 0;
    }
    world.cloud.receives(&hook, github(Some("two"), "two"));
    world.lives(None, async |_life| world.settles().await);
    assert_eq!(world.chats.turns().len(), 2);
    assert!(reasons(&world).is_empty());
}

#[test]
fn spec_nchook_005_a_lost_ring_is_made_good() {
    let (world, hook) = World::with_a_hook();
    world.lives(None, async |life| {
        waits_until("it listens", || {
            life.hooks.stream_state() == HooksStreamState::Live
        })
        .await;
        tokio::time::sleep(Duration::from_secs(10)).await;
        world.cloud.receives_quietly(&hook, github(None, "quiet"));
        tokio::time::sleep(Duration::from_secs(60)).await;
        assert!(world.chats.turns().is_empty());
        tokio::time::sleep(Duration::from_secs(300)).await;
        assert_eq!(world.chats.turns().len(), 1);
        world.cloud.receives(&hook, github(None, "loud"));
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(world.chats.turns().len(), 2);
    });
}

#[test]
fn spec_nchook_005_a_service_that_is_away_is_asked_less_and_less() {
    let (world, hook) = World::with_a_hook();
    world.cloud.state().is_away = true;
    world.cloud.receives_quietly(&hook, github(None, "patient"));
    world.lives(None, async |life| {
        tokio::time::sleep(HOUR).await;
        assert_eq!(life.hooks.stream_state(), HooksStreamState::Reconnecting);
        assert!(world.chats.turns().is_empty());
        world.cloud.state().is_away = false;
        tokio::time::sleep(Duration::from_secs(301)).await;
        assert_eq!(world.chats.turns().len(), 1);
        assert_eq!(life.hooks.stream_state(), HooksStreamState::Live);
    });
}

#[test]
fn spec_nchook_005_a_locked_vault_holds_everything() {
    let (world, hook) = World::with_a_hook();
    world.lives(None, async |life| {
        waits_until("it listens", || {
            life.hooks.stream_state() == HooksStreamState::Live
        })
        .await;
        world.vault.opens(None);
        life.sign_ins.opens(None);
        life.signed_in.changes();
        world.cloud.receives(&hook, github(None, "held"));
        tokio::time::sleep(HOUR).await;
        assert_eq!(world.cloud.state().confirmed, Vec::<u64>::new());
        assert_eq!(life.hooks.stream_state(), HooksStreamState::Idle);
        world.vault.opens(Some(2));
        life.sign_ins.opens(Some(2));
        life.signed_in.changes();
        world.settles().await;
    });
    assert_eq!(world.chats.turns().len(), 1);
    assert!(reasons(&world).is_empty());
}

#[test]
fn spec_nchook_005_a_start_with_a_locked_vault_goes_on_after_it_opens() {
    let (world, hook) = World::with_a_hook();
    world.vault.opens(None);
    world.cloud.receives(&hook, github(None, "held"));
    world.lives(None, async |life| {
        tokio::time::sleep(HOUR).await;
        world.vault.opens(Some(1));
        life.sign_ins.opens(Some(1));
        life.signed_in.changes();
        tokio::time::sleep(Duration::from_secs(310)).await;
        assert_eq!(world.chats.turns().len(), 1);
    });
}

#[test]
fn spec_nchook_005_a_vault_that_cannot_be_read_for_a_while_ends_nothing() {
    let (world, hook) = World::with_a_hook();
    world.lives(None, async |_life| {
        tokio::time::sleep(Duration::from_secs(1)).await;
        world.vault.cannot_be_read.store(true, Ordering::SeqCst);
        world.cloud.receives(&hook, github(None, "held"));
        tokio::time::sleep(HOUR).await;
        assert!(world.chats.turns().is_empty());
        world.vault.cannot_be_read.store(false, Ordering::SeqCst);
        world.settles().await;
    });
    assert_eq!(world.chats.turns().len(), 1);
}

#[test]
fn spec_nchook_005_a_vault_that_cannot_be_read_at_the_start_ends_nothing() {
    let (world, hook) = World::with_a_hook();
    world.vault.cannot_be_read.store(true, Ordering::SeqCst);
    world.cloud.receives(&hook, github(None, "held"));
    world.lives(None, async |_life| {
        tokio::time::sleep(HOUR).await;
        world.vault.cannot_be_read.store(false, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_secs(301)).await;
        assert_eq!(world.chats.turns().len(), 1);
    });
}

#[test]
fn spec_nchook_004_missing_twice_in_one_inbox_is_told_twice() {
    let (world, hook) = World::with_a_hook();
    for order in [2, 5] {
        world.cloud.gives_up_through(order);
        world.lives(None, async |_life| {
            waits_until("told", || world.vault.saved().place.after() >= order).await;
        });
    }
    let missed = |first, through| CloudAuditEvent::HookDeliveriesMissed { first, through };
    assert_eq!(
        *world.audit.told.lock().unwrap(),
        [missed(1, 2), missed(3, 5)]
    );
    let counts = world.vault.saved().dead_letters;
    assert_eq!(counts.iter().map(|one| one.count()).sum::<u64>(), 5);
    world.cloud.receives(&hook, github(None, "after"));
    world.lives(None, async |_life| world.settles().await);
    assert_eq!(world.chats.turns().len(), 1);
}

#[test]
fn spec_nchook_006_a_flood_of_unsigned_webhooks_takes_one_line() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives(&hook, Err(NotOpened::Locked));
    for _ in 0..500 {
        world.cloud.receives(&hook, badly_signed());
    }
    world.cloud.receives(&hook, github(None, "good"));
    world.lives(None, async |_life| world.settles().await);
    assert_eq!(
        reasons(&world),
        [
            DeadLetterReason::CannotBeOpened,
            DeadLetterReason::InvalidSignature
        ]
    );
    let line = &world.vault.saved().dead_letters[1];
    assert_eq!(line.count(), 500);
    assert_eq!(line.id(), format!("webhook_{:032x}", 2));
    assert_eq!(world.chats.turns().len(), 1);
}

#[test]
fn spec_nchook_006_a_flood_hides_no_unconfirmed_turn() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives(&hook, github(None, "maybe"));
    world.lives(None, async |_life| {
        *world.chats.always.lock().unwrap() = Some(NoTurn::Unconfirmed);
        world.settles().await;
        *world.chats.always.lock().unwrap() = None;
        for sender in 100..400 {
            let elsewhere = format!("hook_{sender:032x}");
            world.cloud.receives(&elsewhere, github(None, "lost"));
        }
        world.settles().await;
    });
    let lines = world.vault.saved().dead_letters;
    let maybe = &lines[0];
    assert_eq!(maybe.reason(), DeadLetterReason::TurnUnconfirmed);
    assert!(maybe.hook().is_some() && maybe.conversation_id().is_some());
    let several: Vec<_> = lines.iter().filter(|one| one.hook().is_none()).collect();
    assert_eq!(several.len(), 1);
    assert_eq!(lines.iter().map(|one| one.count()).sum::<u64>(), 301);
}

#[test]
fn spec_nchook_005_a_full_disk_holds_everything() {
    let (world, hook) = World::with_a_hook();
    world.vault.is_full.store(true, Ordering::SeqCst);
    world.cloud.receives(&hook, github(None, "held"));
    world.lives(None, async |_life| {
        tokio::time::sleep(HOUR).await;
        assert!(world.chats.turns().is_empty());
        assert!(world.cloud.state().confirmed.is_empty());
        world.vault.is_full.store(false, Ordering::SeqCst);
        world.settles().await;
    });
    assert_eq!(world.chats.turns().len(), 1);
}

#[test]
fn spec_nchook_005_a_later_webhook_never_overtakes() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives(&hook, badly_signed());
    world.cloud.receives(&hook, github(None, "first"));
    world.cloud.receives(&hook, github(None, "second"));
    world.lives(None, async |_life| {
        *world.chats.always.lock().unwrap() = Some(NoTurn::Later);
        tokio::time::sleep(HOUR).await;
        assert!(world.chats.asked.load(Ordering::SeqCst) < 40);
        assert_eq!(world.cloud.state().confirmed, vec![1]);
        *world.chats.always.lock().unwrap() = None;
        world.settles().await;
    });
    let texts = world.chats.texts();
    assert_eq!(texts.len(), 2);
    assert!(texts[0].ends_with("first") && texts[1].ends_with("second"));
}

#[test]
fn spec_nchook_006_a_damaged_webhook_holds_nothing_back() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives(&hook, Err(NotOpened::Locked));
    world.cloud.receives(&hook, Err(NotOpened::Unreadable));
    world
        .cloud
        .receives("hook_nobody-knows", github(None, "lost"));
    let elsewhere = format!("hook_{:032x}", 99);
    world.cloud.receives(&elsewhere, github(None, "lost"));
    world.cloud.receives(&hook, github(None, "good"));
    world.lives(None, async |_life| world.settles().await);
    assert_eq!(
        reasons(&world),
        [
            DeadLetterReason::CannotBeOpened,
            DeadLetterReason::Unreadable,
            DeadLetterReason::UnknownHook,
            DeadLetterReason::UnknownHook,
        ]
    );
    let saved = world.vault.saved();
    assert!(saved.dead_letters[2].hook().is_none());
    let named = saved.dead_letters[3].hook().unwrap();
    assert_eq!(named.hook_id.as_str(), elsewhere);
    assert_eq!(world.chats.turns().len(), 1);
}

#[test]
fn spec_nchook_007_missed_webhooks_are_told_once() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives(&hook, github(None, "one"));
    world.lives(None, async |_life| world.settles().await);
    world.clock.goes_on(20 * 86_400);
    world.cloud.gives_up_through(5);
    for _ in 0..3 {
        world.lives(None, async |_life| tokio::time::sleep(HOUR).await);
    }
    let saved = world.vault.saved();
    assert_eq!(reasons(&world), [DeadLetterReason::GivenUp]);
    assert_eq!(saved.dead_letters[0].count(), 4);
    let now = world.clock.unix_milliseconds() / 1_000;
    assert_eq!(saved.dead_letters[0].at_seconds(), now);
    assert_eq!(saved.place.after(), 5);
}

#[test]
fn spec_nchook_002_a_hook_starts_ten_turns_in_fifteen_minutes() {
    let (world, hook) = World::with_a_hook();
    for number in 0..HOOK_MAX_TURNS_PER_WINDOW + 2 {
        let action = format!("run-{number}");
        world.cloud.receives(&hook, github(None, &action));
    }
    world.lives(None, async |_life| {
        world.settles().await;
        assert_eq!(world.chats.turns().len(), HOOK_MAX_TURNS_PER_WINDOW);
        assert_eq!(reasons(&world), [DeadLetterReason::BudgetExceeded]);
        assert_eq!(world.vault.saved().dead_letters[0].count(), 2);
        world.clock.goes_on(901);
        world.cloud.receives(&hook, github(None, "later"));
        world.settles().await;
    });
    assert_eq!(world.chats.turns().len(), HOOK_MAX_TURNS_PER_WINDOW + 1);
}

#[test]
fn spec_nchook_002_an_audit_that_cannot_be_written_holds_the_webhook() {
    let (world, hook) = World::with_a_hook();
    world.cloud.receives(&hook, github(None, "one"));
    world.cloud.receives(&hook, badly_signed());
    world.lives(None, async |_life| {
        *world.audit.refuses.lock().unwrap() = Some(|_| true);
        tokio::time::sleep(HOUR).await;
        assert!(world.cloud.state().confirmed.is_empty());
        *world.audit.refuses.lock().unwrap() = None;
        world.settles().await;
    });
    assert_eq!(world.chats.turns().len(), 1);
    assert_eq!(world.audit.told.lock().unwrap().len(), 2);
}

#[test]
fn spec_keyrun_014_signing_out_with_a_turn_under_way_saves_nothing_after_it() {
    let (world, hook) = World::with_a_hook();
    world.chats.hangs.send_replace(true);
    world.cloud.receives(&hook, github(None, "one"));
    world.lives(None, async |life| {
        waits_until("the turn is under way", || world.chats.turns().len() == 1).await;
        let began = tokio::time::Instant::now();
        life.signed_in.ends().await;
        assert!(began.elapsed() <= Duration::from_secs(15));
        world.chats.hangs.send_replace(false);
        tokio::time::sleep(HOUR).await;
        assert_eq!(world.vault.saved().place.after(), 0);
        assert!(world.cloud.state().confirmed.is_empty());
        assert_eq!(life.hooks.stream_state(), HooksStreamState::Idle);
        life.sign_ins.now(Some(person("account_1")));
        life.signed_in.changes();
        life.hooks.connection_changed();
        world.settles().await;
    });
    assert_eq!(world.chats.turns().len(), 1);
    assert!(reasons(&world).is_empty());
}

#[test]
fn spec_keyrun_014_waiting_for_a_ring_never_holds_up_signing_out() {
    let (world, _) = World::with_a_hook();
    world.lives(None, async |life| {
        waits_until("it listens", || {
            life.hooks.stream_state() == HooksStreamState::Live
        })
        .await;
        tokio::time::sleep(Duration::from_secs(10)).await;
        let began = tokio::time::Instant::now();
        life.signed_in.ends().await;
        assert_eq!(began.elapsed(), Duration::ZERO);
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(life.hooks.stream_state(), HooksStreamState::Idle);
    });
}

#[derive(Default)]
struct Told(AtomicUsize);

impl InvitationNews for Told {
    fn may_have_changed(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn spec_nchook_011_invitations_are_heard_of_also_without_an_address() {
    let world = World::new();
    world.lives(None, async |life| {
        let told = Arc::new(Told::default());
        life.hooks.tells_of_invitations(told.clone());
        waits_until("it listens", || world.cloud.is_listened_to()).await;
        for (about, times) in [
            (RingAbout::Invitations, 1),
            (RingAbout::Webhooks, 1),
            (RingAbout::Unknown, 1),
            (RingAbout::Anything, 2),
        ] {
            world.cloud.rings_about(about);
            tokio::time::sleep(Duration::from_secs(1)).await;
            assert_eq!(told.0.load(Ordering::SeqCst), times, "{about:?}");
        }
        assert_eq!(world.cloud.state().taken, 0);
    });
}

#[test]
fn spec_nchook_011_news_of_an_invitation_takes_no_webhooks() {
    let (world, _) = World::with_a_hook();
    world.lives(None, async |life| {
        let told = Arc::new(Told::default());
        life.hooks.tells_of_invitations(told.clone());
        waits_until("it listens", || world.cloud.is_listened_to()).await;
        world.settles().await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let taken = world.cloud.state().taken;
        world.cloud.rings_about(RingAbout::Invitations);
        waits_until("it is told", || told.0.load(Ordering::SeqCst) == 1).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(world.cloud.state().taken, taken);
    });
}
