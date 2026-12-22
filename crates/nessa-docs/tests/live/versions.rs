use crate::world::{agent, merges, person, whole, World, CAP};
use nessa_docs::application::LiveDocs;
use nessa_docs::domain::{ConnectionEnd, DocRefusal};
use nessa_docs::stand_ins::Fault;
use nessa_docs_core::saved_log::VersionBy;
use nessa_docs_core::version_timer::VERSION_AFTER_MS;
use std::sync::Arc;
use tokio::sync::Semaphore;

#[tokio::test]
async fn spec_livedoc_008_done() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        let mut ben = world.join("ben").await;
        world.types(&mut ana, "one", " two").await;
        ben.catch_up().await;
        world.types(&mut ben, "two", " three").await;
        assert_eq!(world.live.done(ana.live()).await, Ok(2));
        assert_eq!(world.live.done(ana.live()).await, Ok(2));
        assert_eq!(world.versions.texts(&world.doc), ["one", "one two three"]);
        let made = world.versions.recorded(&world.doc);
        assert_eq!(made[0].contributors, [person("ana"), person("ben")]);
        assert_eq!(made[0].by, VersionBy::People);
    }
}

#[tokio::test]
async fn spec_livedoc_008_last_writer_leaves() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        let ben = world.join("ben").await;
        let _rae = world.join("rae").await;
        world.types(&mut ana, "one", " two").await;
        world.live.leave(ana.live()).await;
        assert_eq!(world.versions.texts(&world.doc).len(), 1);
        world.live.leave(ben.live()).await;
        assert_eq!(world.versions.texts(&world.doc), ["one", "one two"]);
    }
}

#[tokio::test]
async fn spec_livedoc_008_five_minutes() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "one", " two").await;
        world.clock.advance(VERSION_AFTER_MS - 1);
        world.types(&mut ana, "two", " three").await;
        world.live.tick().await;
        assert_eq!(world.versions.texts(&world.doc).len(), 1);
        world.clock.advance(1);
        world.live.tick().await;
        assert_eq!(world.versions.texts(&world.doc), ["one", "one two three"]);
    }
}

#[tokio::test]
async fn spec_livedoc_008_people_first_then_agent() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "one", " two").await;
        assert_eq!(world.agent("r1", &[("two", "2")]).await, Ok(3));
        assert_eq!(world.agent("r1", &[("two", "2")]).await, Ok(3));
        assert_eq!(
            world.versions.texts(&world.doc),
            ["one", "one two", "one 2"]
        );
        let made = world.versions.recorded(&world.doc);
        assert_eq!(made[0].contributors, [person("ana")]);
        assert_eq!(made[1].contributors, [agent("ana")]);
        assert_eq!(made[1].by, VersionBy::Agent);
    }
}

#[tokio::test]
async fn spec_livedoc_008_unchanged_makes_none() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "one", "!").await;
        let undo = ana.splice(3, 1, "").unwrap();
        world.send(&ana, &undo).await.unwrap();
        assert_eq!(world.live.done(ana.live()).await, Ok(1));
        assert_eq!(world.agent("r1", &[("one", "one")]).await, Ok(1));
        assert_eq!(world.versions.texts(&world.doc), ["one"]);
    }
}

#[tokio::test]
async fn spec_livedoc_008_version_cap() {
    for merge in merges() {
        let world = World::new(merge, "n0");
        for made in 1..CAP {
            let (old, new) = (format!("n{}", made - 1), format!("n{made}"));
            let edited = world.agent(&new, &[(&old, &new)]).await;
            assert_eq!(edited, Ok(u32::try_from(made).unwrap() + 1));
        }
        let mut ana = world.join("ana").await;
        let refused = world.agent("last", &[("n7", "n8")]).await;
        assert_eq!(refused, Err(DocRefusal::VersionCap));
        assert_eq!(world.text().await, "n7");
        world.types(&mut ana, "n7", " typed").await;
        assert_eq!(
            world.live.done(ana.live()).await,
            Err(DocRefusal::VersionCap)
        );
        assert_eq!(world.text().await, "n7 typed");
        world.live.leave(ana.live()).await;
        world.live.tick().await;
        assert_eq!(world.text().await, "n7 typed");
    }
}

#[tokio::test]
async fn spec_livedoc_008_another_writers_version_is_kept() {
    for merge in merges() {
        let mut world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "one", " two").await;
        world.versions.publish(&world.doc, "elsewhere");
        assert_eq!(world.live.done(ana.live()).await, Ok(3));
        let texts = ["one", "elsewhere", "one two"];
        assert_eq!(world.versions.texts(&world.doc), texts);

        world.versions.publish(&world.doc, "one 2 two");
        let change = ana.writes("two", " typed");
        let sent = world.live.change(ana.live(), whole(&change)).await;
        assert_eq!(sent, Err(DocRefusal::Ended));
        assert_eq!(ana.catch_up().await, Some(ConnectionEnd::Reload));
        world.rejoin(&mut ana).await;
        assert_eq!(ana.text(), "one 2 two typed");
        assert_eq!(world.live.done(ana.live()).await, Ok(5));
        world.versions.publish(&world.doc, "last");
        world.restart().await;
        assert_eq!(world.agent("r1", &[("last", "end")]).await, Ok(7));
    }
}

#[tokio::test]
async fn spec_livedoc_008_contributors_after_a_restart() {
    for merge in merges() {
        let mut world = World::new(merge, "one");
        world.clock.advance(10 * VERSION_AFTER_MS);
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "one", " two").await;
        assert_eq!(world.live.done(ana.live()).await, Ok(2));
        let mut ben = world.join("ben").await;
        world.types(&mut ben, "two", " three").await;
        world.live = Arc::new(LiveDocs::new(world.ports.clone()));
        let ben = world.join("ben").await;
        world.live.tick().await;
        assert_eq!(world.versions.texts(&world.doc).len(), 2);
        assert_eq!(world.live.done(ben.live()).await, Ok(3));
        let made = world.versions.recorded(&world.doc);
        assert_eq!(made[1].contributors, [person("ben")]);
    }
}

#[tokio::test]
async fn spec_livedoc_008_the_cap_reached_by_someone_else() {
    for merge in merges() {
        let world = World::new(merge, "n0");
        for made in 1..CAP - 1 {
            world.versions.publish(&world.doc, &format!("n{made}"));
        }
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "n6", " typed").await;
        let gate = Arc::new(Semaphore::new(0));
        world
            .versions
            .faults
            .push(Fault::Slow(Arc::new(Semaphore::new(1))));
        world.versions.faults.push(Fault::Slow(gate.clone()));
        let done = {
            let (live, id) = (world.live.clone(), ana.live().clone());
            tokio::spawn(async move { live.done(&id).await })
        };
        while !world.versions.faults.is_empty() {
            tokio::task::yield_now().await;
        }
        world.versions.publish(&world.doc, "elsewhere");
        gate.add_permits(1);
        assert_eq!(done.await.unwrap(), Err(DocRefusal::VersionCap));
        assert_eq!(world.text().await, "n6 typed");
        assert_eq!(
            world.live.done(ana.live()).await,
            Err(DocRefusal::VersionCap)
        );
        assert_eq!(world.join("ben").await.text(), "n6 typed");
        world.types(&mut ana, "typed", " on").await;
        let mut world = world;
        world.restart().await;
        assert_eq!(world.join("ben").await.text(), "n6 typed on");
        let claimed = world.ports.log.claim(&world.doc).await.unwrap();
        assert!(claimed.owed.is_empty() && claimed.versioned < claimed.head);
        assert_eq!(world.versions.texts(&world.doc).len(), CAP);
    }
}
