use crate::outsider::{all_the_same, Outsider};
use crate::world::{World, PAGE};
use nessa_cloud_contract::{EndReason, Mode};
use nessa_docs::application::LiveEvent;
use nessa_docs::domain::{AuthorKind, PersonId, WriterId};
use nessa_docs_core::edits::Splice;
use nessa_shared_docs::application::Carried;
use nessa_shared_docs::stand_ins::Fault;
use nessa_timer::clock;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

const BOTH: [Mode; 2] = [Mode::Private, Mode::Public];

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_005_both_sides_type() {
    for mode in BOTH {
        let world = World::shared(mode, "one").await;
        let mut ana = world.window().await;
        let mut zoe = Outsider::invited(&world, "zoe", 1).await;
        let mut max = Outsider::invited(&world, "max", 2).await;
        assert_eq!(zoe.copy.text(), "one");
        zoe.adds(" zoe").await;
        ana.adds(&world, " ana").await;
        max.adds(" max").await;
        let text = all_the_same(&world, &mut [&mut zoe, &mut max]).await;
        assert_eq!(text.len(), "one zoe ana max".len());
        ana.hears().await;
        assert_eq!(ana.copy.text(), text);
        zoe.splice(0, 3, "").await;
        ana.adds(&world, "!").await;
        let text = all_the_same(&world, &mut [&mut zoe, &mut max]).await;
        assert!(!text.contains("one") && text.contains('!'), "{text}");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_005_connection_lost_before_the_answer() {
    for mode in BOTH {
        let world = World::shared(mode, "one").await;
        let mut ana = world.window().await;
        let mut zoe = Outsider::invited(&world, "zoe", 1).await;
        world.live.cut_after_placing();
        ana.adds(&world, " two").await;
        assert_eq!(all_the_same(&world, &mut [&mut zoe]).await, "one two");
        let placed = world.live.head(&world.room);
        world.live.cut(&world.room);
        ana.adds(&world, " three").await;
        let text = all_the_same(&world, &mut [&mut zoe]).await;
        assert_eq!(text, "one two three");
        assert_eq!(world.live.head(&world.room), placed + 1);
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_005_gateway_stops() {
    for mode in BOTH {
        let mut world = World::shared(mode, "one").await;
        let mut zoe = Outsider::invited(&world, "zoe", 1).await;
        zoe.adds(" zoe").await;
        world.stop().await;
        world.window().await.adds(&world, " ana").await;
        zoe.adds(" again").await;
        world.restart().await;
        let text = all_the_same(&world, &mut [&mut zoe]).await;
        for word in ["one", "zoe", "ana", "again"] {
            assert!(text.contains(word), "{text}");
        }
        let changes = world.live.head(&world.room);
        world.restart().await;
        world.in_step().await;
        assert_eq!(world.live.head(&world.room), changes);
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_005_content_replaced_elsewhere() {
    let world = World::shared(Mode::Private, "one").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    zoe.adds(" zoe").await;
    all_the_same(&world, &mut [&mut zoe]).await;
    world.live.end(&world.room, EndReason::Replaced);
    zoe.stays().await;
    zoe.adds(" more").await;
    let text = all_the_same(&world, &mut [&mut zoe]).await;
    assert_eq!(text, "one zoe more");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_005_unsaved_content_comes_back() {
    for mode in BOTH {
        let world = World::shared(mode, "one").await;
        let mut zoe = Outsider::invited(&world, "zoe", 1).await;
        zoe.adds(" zoe").await;
        all_the_same(&world, &mut [&mut zoe]).await;
        assert_eq!(world.live.saved_through(&world.room), None);
        world.live.put_back_unsaved(&world.room);
        zoe.stays().await;
        zoe.adds(" more").await;
        let text = all_the_same(&world, &mut [&mut zoe]).await;
        assert_eq!(text, "one zoe more");
        let mut max = Outsider::invited(&world, "max", 2).await;
        assert_eq!(all_the_same(&world, &mut [&mut zoe, &mut max]).await, text);
    }
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        usize::try_from((self.0 >> 33) % below as u64).unwrap()
    }

    fn splice(&mut self, text: &str) -> (usize, usize) {
        let at = self.roll(text.len() + 1);
        (at, self.roll((text.len() - at).min(3) + 1))
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_005_random_edits() {
    for seed in 0..24 {
        let mut dice = Dice(seed * 7_919 + 1);
        let mode = BOTH[dice.roll(2)];
        let mut world = World::shared(mode, "a document").await;
        let mut ana = world.window().await;
        let mut zoe = Outsider::invited(&world, "zoe", 1).await;
        let mut max = Outsider::invited(&world, "max", 2).await;
        for step in 0..60 {
            let letters = ["x", "yz", "", "w\n"][dice.roll(4)];
            match dice.roll(10) {
                0..3 => {
                    ana.hears().await;
                    let (at, delete) = dice.splice(&ana.copy.text());
                    ana.splice(&world.docs, at, delete, letters).await;
                }
                3..5 => {
                    let (at, delete) = dice.splice(&zoe.copy.text());
                    zoe.splice(at, delete, letters).await;
                }
                5..7 => {
                    let (at, delete) = dice.splice(&max.copy.text());
                    max.splice(at, delete, letters).await;
                    max.stays().await;
                }
                7 => world.live.cut(&world.room),
                8 => world.live.cut_after_placing(),
                _ if step % 3 == 0 => {
                    world.restart().await;
                    ana = world.window().await;
                }
                _ => {
                    world.live.ask_for_a_copy(&world.room);
                    zoe.stays().await;
                }
            }
        }
        let text = all_the_same(&world, &mut [&mut zoe, &mut max]).await;
        let mut late = Outsider::invited(&world, "late", 3).await;
        late.hears().await;
        assert_eq!(late.copy.text(), text, "seed {seed}");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_006_outside_person_is_the_author() {
    let world = World::shared(Mode::Private, "one").await;
    let mut ana = world.window().await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    zoe.adds(" zoe").await;
    all_the_same(&world, &mut [&mut zoe]).await;
    let heard = ana.hears().await;
    let by = heard.iter().find_map(|event| match event {
        LiveEvent::Changed { by, .. } => Some(by),
        _ => None,
    });
    assert_eq!(by.unwrap().kind, AuthorKind::Outside);
    assert_eq!(by.unwrap().person, PersonId::new("nessa-account:zoe"));
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_006_another_persons_number() {
    let world = World::shared(Mode::Private, "one").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    zoe.adds(" zoe").await;
    all_the_same(&world, &mut [&mut zoe]).await;
    let mut max = Outsider::invited(&world, "max", 2).await;
    let mut as_zoe = world.merge().open(WriterId::new((1 << 31) + 1)).unwrap();
    as_zoe.merge(&max.copy.lacking(None).unwrap()).unwrap();
    let forged = Splice {
        at: 0,
        delete: 0,
        insert: "forged ".into(),
    };
    max.raw(&as_zoe.splice(&[forged]).unwrap().unwrap()).await;
    world.in_step().await;
    assert_eq!(world.text().await, "one zoe");
    let mut late = Outsider::invited(&world, "late", 3).await;
    assert_eq!(all_the_same(&world, &mut [&mut late]).await, "one zoe");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_006_owner_may_no_longer_edit() {
    let world = World::shared(Mode::Private, "one").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    let doc = &world.shared.doc;
    world.access.allow(doc, &PersonId::new("ana"), None);
    zoe.adds(" zoe").await;
    let resting = Carried::Resting(nessa_shared_docs::domain::Rest::NotAllowed);
    world.becomes(resting).await;
    world.access.allow(
        doc,
        &PersonId::new("ana"),
        Some(nessa_docs::application::AccessAsk::Write),
    );
    assert_eq!(world.text().await, "one");
    world.carrying.look_again(Some(PAGE));
    assert_eq!(all_the_same(&world, &mut [&mut zoe]).await, "one zoe");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_007_broken_changes() {
    for mode in BOTH {
        for between in [false, true] {
            let world = World::shared(mode, "one").await;
            let mut zoe = Outsider::invited(&world, "zoe", 1).await;
            if between {
                zoe.adds(" two").await;
            }
            zoe.raw(b"not a change").await;
            if between {
                zoe.adds(" three").await;
            }
            let wanted = if between { "one two three" } else { "one" };
            for _ in 0..100 {
                world.in_step().await;
                zoe.stays().await;
            }
            assert_eq!(all_the_same(&world, &mut [&mut zoe]).await, wanted);
            assert_eq!(world.live.times_replaced(), 1);
            let mut late = Outsider::invited(&world, "late", 3).await;
            assert_eq!(all_the_same(&world, &mut [&mut late]).await, wanted);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_007_replaced_while_someone_types() {
    let world = World::shared(Mode::Private, "one").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    let mut max = Outsider::invited(&world, "max", 2).await;
    for round in 0..40 {
        if round % 5 == 0 {
            zoe.raw(b"not a change").await;
        }
        max.splice(0, 0, "m").await;
        max.stays().await;
        zoe.stays().await;
    }
    let text = all_the_same(&world, &mut [&mut zoe, &mut max]).await;
    assert_eq!(text, format!("{}one", "m".repeat(40)));
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_007_waits_longer_each_time() {
    let world = World::shared(Mode::Public, "one").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    let started = clock::now();
    for _ in 0..3_600 {
        zoe.stays().await;
        zoe.raw(b"not a change").await;
        clock::sleep(Duration::from_secs(1)).await;
    }
    assert!((clock::now() - started).as_secs() >= 3_600);
    let replaced = world.live.times_replaced();
    assert!((3..=6).contains(&replaced), "replaced {replaced} times");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_005_cursors_go_both_ways() {
    let world = World::shared(Mode::Private, "one").await;
    let mut ana = world.window().await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    world.in_step().await;
    zoe.points(Some(vec![7, 7])).await;
    world.in_step().await;
    let seen = ana.hears().await;
    let person = seen.iter().find_map(|event| match event {
        LiveEvent::Presence { by, data, .. } => Some((by.person.clone(), data.clone())),
        _ => None,
    });
    let wanted = (PersonId::new("nessa-account:zoe"), Some(vec![7, 7]));
    assert_eq!(person, Some(wanted));
    world.live.remove(PAGE, "zoe");
    world.in_step().await;
    let gone = ana.hears().await;
    assert!(gone
        .iter()
        .any(|event| matches!(event, LiveEvent::Presence { data: None, .. })));
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_005_a_saved_copy_carries_everything() {
    let world = World::shared(Mode::Private, "one").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    zoe.adds(" two").await;
    all_the_same(&world, &mut [&mut zoe]).await;
    let head = world.live.head(&world.room);
    world.live.ask_for_a_copy(&world.room);
    world.in_step().await;
    assert_eq!(world.live.saved_through(&world.room), Some(head));
    let mut late = Outsider::invited(&world, "late", 3).await;
    assert_eq!(all_the_same(&world, &mut [&mut late]).await, "one two");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_002_nothing_stored_can_be_read() {
    let world = World::shared(Mode::Private, "a secret plan").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    zoe.adds(" from zoe").await;
    all_the_same(&world, &mut [&mut zoe]).await;
    world.live.ask_for_a_copy(&world.room);
    world.in_step().await;
    let stored = world.live.everything_stored();
    assert!(!stored.is_empty());
    for bytes in stored {
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("secret") && !text.contains("from"));
    }
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_007_saved_copy_with_other_text() {
    let mut world = World::shared(Mode::Private, "one").await;
    let mut max = Outsider::invited(&world, "max", 2).await;
    all_the_same(&world, &mut [&mut max]).await;
    let mut forged = world.merge().open(WriterId::new((1 << 31) + 2)).unwrap();
    forged.merge(&max.copy.lacking(None).unwrap()).unwrap();
    max.adds("AAA").await;
    all_the_same(&world, &mut [&mut max]).await;
    world.stop().await;
    clock::sleep(Duration::from_secs(1)).await;
    let other = Splice {
        at: 3,
        delete: 0,
        insert: "BBB".into(),
    };
    forged.splice(&[other]).unwrap().unwrap();
    let head = world.live.head(&world.room);
    max.saves(&forged.lacking(None).unwrap(), head).await;
    world.restart().await;
    clock::sleep(Duration::from_secs(60)).await;
    assert_eq!(world.live.times_replaced(), 1);
    assert!(world.live.head(&world.room) < head + 5);
    let mut zoe = Outsider::invited(&world, "zoe", 3).await;
    assert_eq!(all_the_same(&world, &mut [&mut zoe]).await, "oneAAA");
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_007_a_failed_replacement_is_not_counted() {
    let world = World::shared(Mode::Private, "one").await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    for _ in 0..3 {
        world.live.fail_next(Fault::Offline);
    }
    let started = clock::now();
    zoe.raw(b"not a change").await;
    zoe.adds(" two").await;
    all_the_same(&world, &mut [&mut zoe]).await;
    assert_eq!(world.live.times_replaced(), 1);
    assert!((clock::now() - started).as_secs() < 30);
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_005_cursors_leave_with_the_connection() {
    let world = World::shared(Mode::Private, "one").await;
    let mut ana = world.window().await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    world.in_step().await;
    zoe.points(Some(vec![7])).await;
    world.in_step().await;
    ana.hears().await;
    world.live.remove(PAGE, "zoe");
    world.live.cut(&world.room);
    world.in_step().await;
    world.docs.tick().await;
    let gone = ana.hears().await;
    assert!(gone
        .iter()
        .any(|event| matches!(event, LiveEvent::Presence { data: None, .. })));
}

#[tokio::test(start_paused = true)]
async fn spec_shareddoc_018_typing_goes_on_during_a_slow_copy() {
    let world = World::shared(Mode::Private, "one").await;
    let mut ana = world.window().await;
    let mut zoe = Outsider::invited(&world, "zoe", 1).await;
    zoe.adds(" zoe").await;
    all_the_same(&world, &mut [&mut zoe]).await;
    let gate = Arc::new(Semaphore::new(0));
    world.live.fail_next(Fault::Slow(gate.clone()));
    let through = world.live.head(&world.room);
    world.live.ask_for_a_copy(&world.room);
    clock::sleep(Duration::from_secs(1)).await;
    ana.adds(&world, " ana").await;
    zoe.adds(" more").await;
    clock::sleep(Duration::from_secs(5)).await;
    zoe.hears().await;
    assert!(zoe.copy.text().contains("ana"), "{}", zoe.copy.text());
    assert!(world.text().await.contains("more"));
    assert_eq!(world.live.saved_through(&world.room), None);
    gate.add_permits(1);
    clock::sleep(Duration::from_secs(1)).await;
    assert_eq!(world.live.saved_through(&world.room), Some(through));
    let mut max = Outsider::invited(&world, "max", 2).await;
    all_the_same(&world, &mut [&mut zoe, &mut max]).await;
}
