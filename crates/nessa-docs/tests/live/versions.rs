use crate::world::{agent, merges, person, World, CAP};
use nessa_docs::domain::DocRefusal;
use nessa_docs_core::saved_log::VersionBy;
use nessa_docs_core::version_timer::VERSION_AFTER_MS;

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

        world.live.leave(ana.live()).await;
        world.versions.publish(&world.doc, "one 2 two");
        world.restart().await;
        world.rejoin(&mut ana).await;
        assert_eq!(ana.text(), "one 2 two");
        assert_eq!(world.agent("r1", &[("2", "3")]).await, Ok(5));
    }
}
