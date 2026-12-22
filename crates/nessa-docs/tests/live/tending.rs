use crate::world::{fails_after, merges, whole, Window, World};
use nessa_docs::application::{keep_tended, AccessAsk, LiveDocs, TEND_EVERY};
use nessa_docs::domain::{ConnectionEnd, DocId, DocRefusal, PersonId};
use nessa_docs::stand_ins::Fault;
use nessa_docs_core::version_timer::VERSION_AFTER_MS;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

const MOMENT: Duration = Duration::from_millis(1);
const A_MINUTE: Duration = Duration::from_secs(60);

async fn passes(world: &World, time: Duration) {
    let mut left = time;
    while !left.is_zero() {
        let step = left.min(TEND_EVERY);
        world.clock.advance(step.as_millis() as u64);
        tokio::time::sleep(step).await;
        left -= step;
    }
    tokio::time::sleep(MOMENT).await;
}

async fn ticks(world: &World, time: Duration) {
    let mut left = time;
    while !left.is_zero() {
        world.live.tick().await;
        tokio::time::sleep(TEND_EVERY).await;
        left -= TEND_EVERY;
    }
    world.live.tick().await;
}

async fn typed_then_restarted() -> World {
    let [yrs, _] = merges();
    let mut world = World::new(yrs, "one");
    let mut ana = world.join("ana").await;
    world.types(&mut ana, "one", " two").await;
    world.live = Arc::new(LiveDocs::new(world.ports.clone()));
    world
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_015_open_documents_are_asked_again() {
    let [yrs, _] = merges();
    let world = World::new(yrs, "text");
    let mut ana = world.join("ana").await;
    let mut ben = world.join("ben").await;
    let tended = tokio::spawn(keep_tended(world.live.clone()));
    let nobody = PersonId::new("ben");
    world.access.allow(&world.doc, &nobody, None);
    passes(&world, A_MINUTE + TEND_EVERY).await;
    assert_eq!(ben.catch_up().await, Some(ConnectionEnd::AccessEnded));
    world.types(&mut ana, "text", " on").await;
    assert_eq!(world.text().await, "text on");
    tended.abort();
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_011_a_deleted_document_is_noticed() {
    for asked in [false, true] {
        let [yrs, _] = merges();
        let world = World::new(yrs, "text");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "text", " on").await;
        world.versions.delete(&world.doc);
        world.access.allow(&world.doc, &PersonId::new("ana"), None);
        let tended = tokio::spawn(keep_tended(world.live.clone()));
        match asked {
            true => world.live.access_changed(None, None).await,
            false => passes(&world, A_MINUTE).await,
        }
        passes(&world, TEND_EVERY).await;
        assert_eq!(ana.catch_up().await, Some(ConnectionEnd::Removed));
        assert!(world.ports.log.docs(None, 1).await.unwrap().is_empty());
        tended.abort();
    }
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_016_recovery_is_tried_again() {
    let mut hit = [0, 0];
    for (port, hit) in hit.iter_mut().enumerate() {
        for calls in 0..12 {
            let world = typed_then_restarted().await;
            let faults = [&world.log.faults, &world.versions.faults][port];
            fails_after(faults, calls);
            let tended = tokio::spawn(keep_tended(world.live.clone()));
            passes(&world, TEND_EVERY).await;
            *hit += usize::from(faults.is_empty());
            passes(&world, A_MINUTE + TEND_EVERY).await;
            let made = ["one", "one two"];
            assert_eq!(world.versions.texts(&world.doc), made, "{port} {calls}");
            tended.abort();
        }
    }
    assert!(hit.iter().all(|hit| *hit > 2), "{hit:?}");
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_016_typing_nobody_comes_back_to() {
    let [yrs, _] = merges();
    let world = World::new(yrs, "one");
    let mut ana = world.join("ana").await;
    world.types(&mut ana, "one", " two").await;
    let tended = tokio::spawn(keep_tended(world.live.clone()));
    passes(&world, TEND_EVERY).await;
    world.log.faults.push(Fault::Offline);
    let lost = ana.writes("two", " three");
    assert!(world.send(&ana, &lost).await.is_err());
    passes(&world, A_MINUTE + TEND_EVERY).await;
    assert_eq!(world.versions.texts(&world.doc), ["one", "one two"]);
    tended.abort();
}

async fn typed(world: &mut World, doc: &str) -> Window {
    world.doc = DocId::new(doc);
    world.versions.publish(&world.doc, "one");
    let writes = Some(AccessAsk::Write);
    world
        .access
        .allow(&world.doc, &PersonId::new("ana"), writes);
    let mut ana = world.join("ana").await;
    world.types(&mut ana, "one", " two").await;
    ana
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_016_a_stuck_document_holds_up_no_other() {
    let documents = 200;
    for at_start in [true, false] {
        let [_, plain] = merges();
        let mut world = World::new(plain, "");
        let mut windows = Vec::new();
        for number in 0..documents {
            windows.push(typed(&mut world, &format!("many-{number:03}")).await);
        }
        if at_start {
            world.live = Arc::new(LiveDocs::new(world.ports.clone()));
        }
        let stuck = Arc::new(Semaphore::new(0));
        let fault = Fault::Slow(stuck.clone());
        if at_start {
            world.versions.faults.push(fault.clone());
        }
        let tended = tokio::spawn(keep_tended(world.live.clone()));
        if !at_start {
            passes(&world, TEND_EVERY).await;
            world.versions.faults.push(fault);
        }
        world.clock.advance(VERSION_AFTER_MS);
        passes(&world, TEND_EVERY + TEND_EVERY).await;
        let made = || {
            let docs = (0..documents).map(|number| DocId::new(format!("many-{number:03}")));
            docs.filter(|doc| world.versions.texts(doc).len() == 2)
                .count()
        };
        assert_eq!(made(), documents - 1);
        let _later = typed(&mut world.clone(), "later").await;
        passes(&world, Duration::from_millis(VERSION_AFTER_MS)).await;
        let later = world.versions.texts(&DocId::new("later"));
        assert_eq!(later, ["one", "one two"]);
        assert_eq!(made(), documents - 1);
        stuck.add_permits(1);
        passes(&world, A_MINUTE).await;
        assert_eq!(made(), documents);
        tended.abort();
    }
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_015_a_stuck_version_does_not_stop_access_checks() {
    let [yrs, _] = merges();
    let world = World::new(yrs, "one");
    let mut ana = world.join("ana").await;
    let mut ben = world.join("ben").await;
    world.types(&mut ana, "one", " two").await;
    fails_after(&world.versions.faults, 1);
    let first = world.live.done(ana.live()).await;
    assert_eq!(first, Err(DocRefusal::Unavailable));
    let stuck = Arc::new(Semaphore::new(0));
    world.versions.faults.push(Fault::Slow(stuck.clone()));
    let tended = tokio::spawn(keep_tended(world.live.clone()));
    passes(&world, TEND_EVERY + TEND_EVERY).await;
    assert!(world.versions.faults.is_empty());
    let nobody = PersonId::new("ben");
    world.access.allow(&world.doc, &nobody, None);
    passes(&world, A_MINUTE + TEND_EVERY).await;
    assert_eq!(ben.catch_up().await, Some(ConnectionEnd::AccessEnded));
    assert_eq!(world.versions.texts(&world.doc), ["one"]);
    stuck.add_permits(1);
    passes(&world, TEND_EVERY).await;
    assert_eq!(world.versions.texts(&world.doc), ["one", "one two"]);
    tended.abort();
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_016_a_document_that_cannot_be_opened_is_left_alone() {
    for was_open in [false, true] {
        let [yrs, _] = merges();
        let world = World::sized(yrs, "one", 1024);
        if was_open {
            let mut ana = world.join("ana").await;
            let change = ana.writes("one", "!");
            world.log.faults.push(Fault::Offline);
            assert!(world.send(&ana, &change).await.is_err());
        }
        world.versions.publish(&world.doc, &"too long".repeat(200));
        if !was_open {
            let refused = world.try_join("ana").await.err();
            assert_eq!(refused, Some(DocRefusal::TooLarge));
        }
        ticks(&world, A_MINUTE + TEND_EVERY).await;
        world.versions.faults.push(Fault::Offline);
        ticks(&world, A_MINUTE + A_MINUTE).await;
        assert!(!world.versions.faults.is_empty(), "{was_open}");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_011_a_deletion_met_by_someone_joining() {
    for log_fails in [false, true] {
        let [yrs, _] = merges();
        let world = World::new(yrs, "text");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "text", " on").await;
        world.versions.delete(&world.doc);
        world.access.allow(&world.doc, &PersonId::new("ana"), None);
        world.live.access_changed(None, None).await;
        if log_fails {
            world.log.faults.push(Fault::Offline);
        }
        assert!(world.try_join("ben").await.is_err());
        assert_eq!(ana.catch_up().await, Some(ConnectionEnd::Removed));
        ticks(&world, A_MINUTE + TEND_EVERY).await;
        assert!(world.ports.log.docs(None, 1).await.unwrap().is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_011_a_deletion_the_store_could_not_confirm() {
    for (typed, access_fails) in [(false, false), (false, true), (true, false), (true, true)] {
        let [yrs, _] = merges();
        let world = World::new(yrs, "text");
        let mut ana = world.join("ana").await;
        if typed {
            world.types(&mut ana, "text", " on").await;
        }
        world.versions.delete(&world.doc);
        world.access.allow(&world.doc, &PersonId::new("ana"), None);
        let faults = match access_fails {
            true => &world.access.faults,
            false => &world.versions.faults,
        };
        faults.push(Fault::Offline);
        world.live.access_changed(None, None).await;
        assert!(ana.catch_up().await.is_some());
        ticks(&world, A_MINUTE + TEND_EVERY).await;
        let kept = world.ports.log.docs(None, 1).await.unwrap();
        assert!(kept.is_empty(), "{typed} {access_fails}");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_011_a_deletion_as_everyone_leaves() {
    for typed in [false, true] {
        let [yrs, _] = merges();
        let world = World::new(yrs, "text");
        let mut ana = world.join("ana").await;
        if typed {
            world.types(&mut ana, "text", " on").await;
        }
        world.versions.delete(&world.doc);
        world.live.leave(ana.live()).await;
        ticks(&world, A_MINUTE + TEND_EVERY).await;
        let kept = world.ports.log.docs(None, 1).await.unwrap();
        assert!(kept.is_empty(), "{typed}");
    }
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_008_an_edit_whose_session_is_lost_before_its_version() {
    for edit in [("one", "two"), ("one", "one")] {
        let [yrs, _] = merges();
        let world = World::new(yrs, "one");
        let mut ana = world.join("ana").await;
        if edit.0 == edit.1 {
            world.types(&mut ana, "one", " more").await;
        }
        let saving = Arc::new(Semaphore::new(0));
        let edited = {
            let world = world.clone();
            world
                .log
                .faults
                .push(Fault::Slow(Arc::new(Semaphore::new(1))));
            world.log.faults.push(Fault::Slow(saving.clone()));
            world.log.faults.push(Fault::Offline);
            tokio::spawn(async move { world.agent("r1", &[edit]).await })
        };
        tokio::time::sleep(MOMENT).await;
        let change = ana.writes("one", "!");
        let typed = {
            let (world, live) = (world.clone(), ana.live().clone());
            tokio::spawn(async move { world.live.change(&live, whole(&change)).await })
        };
        tokio::time::sleep(MOMENT).await;
        let tick = {
            let world = world.clone();
            tokio::spawn(async move { world.live.tick().await })
        };
        tokio::time::sleep(MOMENT).await;
        saving.add_permits(1);
        assert!(typed.await.unwrap().is_err());
        tick.await.unwrap();
        assert_eq!(edited.await.unwrap(), Ok(2));
    }
}

#[tokio::test]
async fn spec_livedoc_011_a_closed_document_found_gone_leaves_the_log() {
    let [yrs, _] = merges();
    let world = World::new(yrs, "text");
    let ana = world.join("ana").await;
    world.live.leave(ana.live()).await;
    world.versions.delete(&world.doc);
    let gone = world.try_join("ana").await.err();
    assert_eq!(gone, Some(DocRefusal::NotFound));
    assert!(world.ports.log.docs(None, 1).await.unwrap().is_empty());
}
