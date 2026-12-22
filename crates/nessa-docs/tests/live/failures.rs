use crate::world::{all_agree, merges, person, whole, World};
use nessa_docs::application::LiveEvent;
use nessa_docs::domain::{ConnectionEnd, DocRefusal};
use nessa_docs::stand_ins::Fault;
use std::sync::Arc;
use tokio::sync::Semaphore;

async fn saved_once_after_rejoining(fault: Fault) {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        let mut ben = world.join("ben").await;
        let change = ana.writes("one", " two");
        world.log.faults.push(fault.clone());
        assert_eq!(world.send(&ana, &change).await, Err(DocRefusal::Ended));
        let reload = Some(LiveEvent::Ended(ConnectionEnd::Reload));
        assert_eq!(ana.event().await, reload);
        assert_eq!(ben.event().await, reload);
        world.rejoin(&mut ben).await;
        world.rejoin(&mut ana).await;
        let text = all_agree(&world, &mut [&mut ana, &mut ben]).await;
        assert_eq!(text, "one two");
    }
}

#[tokio::test]
async fn spec_livedoc_009_save_fails() {
    saved_once_after_rejoining(Fault::Offline).await;
    saved_once_after_rejoining(Fault::Malformed).await;
}

#[tokio::test]
async fn spec_livedoc_009_answer_lost() {
    saved_once_after_rejoining(Fault::AnswerLost).await;
}

#[tokio::test]
async fn spec_livedoc_009_caller_gone() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        let mut ben = world.join("ben").await;
        let change = ana.writes("one", " two");
        let gate = Arc::new(Semaphore::new(0));
        world.log.faults.push(Fault::Slow(gate));
        let caller = {
            let (live, id) = (world.live.clone(), ana.live().clone());
            tokio::spawn(async move { live.change(&id, whole(&change)).await })
        };
        tokio::task::yield_now().await;
        caller.abort();
        assert!(caller.await.is_err());
        assert_eq!(world.text().await, "one");
        assert_eq!(ben.catch_up().await, Some(ConnectionEnd::Reload));
        assert_eq!(ben.text(), "one");
        world.rejoin(&mut ben).await;
        world.rejoin(&mut ana).await;
        let text = all_agree(&world, &mut [&mut ana, &mut ben]).await;
        assert_eq!(text, "one two");
    }
}

#[tokio::test]
async fn spec_livedoc_009_owed_after_restart() {
    for fault in [Fault::Offline, Fault::AnswerLost] {
        for merge in merges() {
            let mut world = World::new(merge, "one");
            let mut ana = world.join("ana").await;
            world.types(&mut ana, "one", " two").await;
            world
                .versions
                .faults
                .push(Fault::Slow(Arc::new(Semaphore::new(1))));
            world.versions.faults.push(fault.clone());
            let edited = world.agent("r1", &[("two", "2")]).await;
            assert_eq!(edited, Err(DocRefusal::Unavailable));
            world.restart().await;
            assert_eq!(
                world.versions.texts(&world.doc),
                ["one", "one two", "one 2"]
            );
            assert_eq!(world.agent("r1", &[("two", "2")]).await, Ok(3));
            assert_eq!(world.text().await, "one 2");
        }
    }
}

#[tokio::test]
async fn spec_livedoc_009_a_copy_keeps_the_text() {
    for merge in merges() {
        let mut world = World::new(merge, "x");
        let mut ana = world.join("ana").await;
        for _ in 0..600 {
            world.types(&mut ana, "x", "y").await;
        }
        world.live.tick().await;
        let claimed = world.ports.log.claim(&world.doc).await.unwrap();
        assert_eq!(claimed.changes.len(), 1);
        assert_eq!(claimed.changes[0].author, Some(person("ana")));
        world.restart().await;
        world.rejoin(&mut ana).await;
        world.types(&mut ana, "x", "z").await;
        let text = all_agree(&world, &mut [&mut ana]).await;
        assert_eq!(text, format!("xz{}", "y".repeat(600)));
    }
}

#[tokio::test]
async fn spec_livedoc_009_a_copy_keeps_who_typed() {
    for merge in merges() {
        let mut world = World::new(merge, "x");
        let mut ana = world.join("ana").await;
        let mut ben = world.join("ben").await;
        world.types(&mut ben, "x", "b").await;
        for _ in 0..600 {
            world.types(&mut ana, "x", "a").await;
        }
        world.live.tick().await;
        world.restart().await;
        world.live.tick().await;
        let made = world.versions.recorded(&world.doc);
        assert_eq!(made[0].contributors, [person("ben"), person("ana")]);
    }
}

#[tokio::test]
async fn spec_livedoc_009_an_old_live_id_names_nobody() {
    for merge in merges() {
        let mut world = World::new(merge, "x");
        let ana = world.join("ana").await;
        world.restart().await;
        let mut ben = world.join("ben").await;
        world.live.leave(ana.live()).await;
        assert_eq!(ben.catch_up().await, None);
        world.types(&mut ben, "x", "y").await;
    }
}
