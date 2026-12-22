use crate::world::{agent, edit, fails_after, merges, person, whole, World, CAP};
use async_trait::async_trait;
use nessa_docs::application::{
    DocMerge, DocVersions, LiveDocs, NewVersion, NewestVersion, VersionRefusal, VersionsLeft,
};
use nessa_docs::domain::{ConnectionEnd, DocId, DocRefusal, NoRoom, ThreadId};
use nessa_docs::stand_ins::{Fault, MemoryVersions};
use nessa_docs_core::saved_log::VersionBy;
use nessa_docs_core::version_timer::VERSION_AFTER_MS;
use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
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
        assert_eq!(made[0].by, VersionBy::Typing);
    }
}

#[tokio::test]
async fn spec_livedoc_008_who_typed_last_is_last() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        let mut ben = world.join("ben").await;
        world.types(&mut ana, "one", " two").await;
        ben.catch_up().await;
        world.types(&mut ben, "two", " three").await;
        ana.catch_up().await;
        world.types(&mut ana, "three", " four").await;
        assert_eq!(world.live.done(ana.live()).await, Ok(2));
        let made = world.versions.recorded(&world.doc);
        assert_eq!(made[0].contributors, [person("ben"), person("ana")]);
    }
}

#[tokio::test]
async fn spec_livedoc_008_an_emptied_document_at_the_cap() {
    for merge in merges() {
        let world = one_version_left(merge).await;
        let mut ana = world.join("ana").await;
        let clear = ana.splice(0, 2, "").unwrap();
        world.send(&ana, &clear).await.unwrap();
        let version = u32::try_from(CAP).unwrap();
        assert_eq!(world.live.done(ana.live()).await, Ok(version));
        for (cut, text) in [(0, "x"), (1, "")] {
            let typed = ana.splice(0, cut, text).unwrap();
            world.send(&ana, &typed).await.unwrap();
        }
        assert_eq!(world.live.done(ana.live()).await, Ok(version));
        assert_eq!(world.versions.texts(&world.doc).len(), CAP);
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
        assert_eq!(made[1].by, VersionBy::Edit);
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
        assert_eq!(refused, Err(DocRefusal::NoRoom(NoRoom::Versions)));
        assert_eq!(world.text().await, "n7");
        world.types(&mut ana, "n7", " typed").await;
        assert_eq!(
            world.live.done(ana.live()).await,
            Err(DocRefusal::NoRoom(NoRoom::Versions))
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

async fn one_version_left(merge: Arc<dyn DocMerge>) -> World {
    let world = World::new(merge, "n0");
    for made in 1..CAP - 1 {
        world.versions.publish(&world.doc, &format!("n{made}"));
    }
    world
}

async fn last_version_goes<T: Send + 'static>(
    world: &World,
    asks: usize,
    call: impl Future<Output = T> + Send + 'static,
) -> T {
    let open = Arc::new(Semaphore::new(asks));
    for _ in 0..asks {
        world.versions.faults.push(Fault::Slow(open.clone()));
    }
    let gate = Arc::new(Semaphore::new(0));
    world.versions.faults.push(Fault::Slow(gate.clone()));
    let call = tokio::spawn(call);
    while !world.versions.faults.is_empty() {
        tokio::task::yield_now().await;
    }
    world.versions.publish(&world.doc, "elsewhere");
    gate.add_permits(1);
    call.await.unwrap()
}

#[tokio::test]
async fn spec_livedoc_008_the_cap_reached_by_someone_else() {
    for merge in merges() {
        let mut world = one_version_left(merge).await;
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "n6", " typed").await;
        let (live, id) = (world.live.clone(), ana.live().clone());
        let done = async move { live.done(&id).await };
        let capped = Err(DocRefusal::NoRoom(NoRoom::Versions));
        assert_eq!(last_version_goes(&world, 1, done).await, capped);
        assert_eq!(world.live.done(ana.live()).await, capped);
        let mut ben = world.join("ben").await;
        assert_eq!(ben.text(), "n6 typed");
        world.clock.advance(VERSION_AFTER_MS);
        world.types(&mut ben, "typed", " on").await;
        assert_eq!(world.versions.texts(&world.doc).len(), CAP);

        world.versions.raise_cap(CAP + 2);
        world.live.tick().await;
        let made = world.versions.recorded(&world.doc);
        assert_eq!(made[0].contributors, [person("ana"), person("ben")]);
        assert_eq!(&*made[0].text, "n6 typed on");
        world.restart().await;
        assert_eq!(world.join("ben").await.text(), "n6 typed on");
    }
}

#[tokio::test]
async fn spec_livedoc_008_the_cap_and_a_restart() {
    for merge in merges() {
        let mut world = one_version_left(merge).await;
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "n6", " typed").await;
        let (live, id) = (world.live.clone(), ana.live().clone());
        let done = async move { live.done(&id).await };
        assert!(last_version_goes(&world, 1, done).await.is_err());
        world.restart().await;
        assert_eq!(world.join("ben").await.text(), "n6 typed");
        world.versions.raise_cap(CAP + 1);
        world.restart().await;
        let made = world.versions.recorded(&world.doc);
        assert_eq!(made[0].contributors, [person("ana")]);
    }
}

#[tokio::test]
async fn spec_livedoc_008_an_edit_saved_without_a_version() {
    for merge in merges() {
        let world = one_version_left(merge).await;
        let mut ana = world.join("ana").await;
        let (live, doc) = (world.live.clone(), world.doc.clone());
        let ask = || edit("r1", &[("n6", "n6 more")]);
        let asked = ask();
        let call = async move { live.save(&doc, &asked).await };
        let saved = Err(DocRefusal::SavedWithoutVersion);
        assert_eq!(last_version_goes(&world, 2, call).await, saved);
        assert_eq!(world.live.save(&world.doc, &ask()).await, saved);
        ana.catch_up().await;
        assert_eq!(ana.text(), "n6 more");
        world.versions.raise_cap(CAP + 1);
        let version = u32::try_from(CAP).unwrap() + 1;
        assert_eq!(world.live.done(ana.live()).await, Ok(version));
        assert_eq!(world.live.save(&world.doc, &ask()).await, Ok(version));
        assert_eq!(world.text().await, "n6 more");
    }
}

#[tokio::test]
async fn spec_livedoc_008_an_edit_that_changes_nothing_and_the_last_version() {
    for merge in merges() {
        let world = one_version_left(merge).await;
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "n6", " typed").await;
        let (live, doc) = (world.live.clone(), world.doc.clone());
        let asked = edit("r1", &[("n6", "n6")]);
        let call = async move { live.save(&doc, &asked).await };
        let saved = Err(DocRefusal::SavedWithoutVersion);
        assert_eq!(last_version_goes(&world, 1, call).await, saved);
    }
}

#[tokio::test]
async fn spec_livedoc_008_a_repeated_edit_whose_version_no_longer_fits() {
    let mut live_already = 0;
    for merge in merges() {
        for calls in 0..8 {
            let world = one_version_left(merge.clone()).await;
            fails_after(&world.versions.faults, calls);
            let first = world.agent("r1", &[("n6", "n6 more")]).await;
            if first != Err(DocRefusal::Unavailable) || world.text().await != "n6 more" {
                continue;
            }
            live_already += 1;
            world.versions.publish(&world.doc, "elsewhere");
            let again = world.agent("r1", &[("n6", "n6 more")]).await;
            assert_eq!(again, Err(DocRefusal::SavedWithoutVersion), "{calls}");
        }
    }
    assert!(live_already > 1);
}

#[tokio::test]
async fn spec_livedoc_008_an_unchanged_text_at_the_cap() {
    for merge in merges() {
        let world = one_version_left(merge).await;
        world.versions.publish(&world.doc, "last");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "last", "!").await;
        let undo = ana.splice(4, 1, "").unwrap();
        world.send(&ana, &undo).await.unwrap();
        let version = u32::try_from(CAP).unwrap();
        assert_eq!(world.live.done(ana.live()).await, Ok(version));
        assert_eq!(world.versions.texts(&world.doc).len(), CAP);
    }
}

struct StorageFull {
    versions: MemoryVersions,
    says_so: bool,
    asked: AtomicUsize,
    read: AtomicUsize,
}

#[async_trait]
impl DocVersions for StorageFull {
    async fn newest(&self, doc: &DocId) -> Result<NewestVersion, VersionRefusal> {
        self.read.fetch_add(1, Ordering::SeqCst);
        self.versions.newest(doc).await
    }

    async fn left(&self, doc: &DocId) -> Result<VersionsLeft, VersionRefusal> {
        let left = self.versions.left(doc).await?;
        if !self.says_so {
            return Ok(left);
        }
        self.asked.fetch_add(1, Ordering::SeqCst);
        Ok(VersionsLeft { bytes: 0, ..left })
    }

    async fn has_thread(&self, doc: &DocId, thread: &ThreadId) -> Result<bool, VersionRefusal> {
        self.versions.has_thread(doc, thread).await
    }

    async fn record(&self, _: &DocId, _: NewVersion) -> Result<u32, VersionRefusal> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Err(VersionRefusal::NoRoom(NoRoom::Versions))
    }
}

#[tokio::test]
async fn spec_livedoc_008_no_storage_left_is_asked_once() {
    for (merge, says_so) in merges()
        .into_iter()
        .flat_map(|m| [(m.clone(), false), (m, true)])
    {
        let mut world = World::new(merge, "one");
        let full = Arc::new(StorageFull {
            versions: world.versions.clone(),
            says_so,
            asked: AtomicUsize::new(0),
            read: AtomicUsize::new(0),
        });
        world.ports.versions = full.clone();
        world.live = Arc::new(LiveDocs::new(world.ports.clone()));
        let asked = || full.asked.load(Ordering::SeqCst);
        let mut ana = world.join("ana").await;
        let _rae = world.join("rae").await;
        world.types(&mut ana, "one", " two").await;
        for (minutes, times) in [(4, 0), (1, 1), (1, 1), (4, 2)] {
            world.types(&mut ana, "two", "!").await;
            world.clock.advance(minutes * VERSION_AFTER_MS / 5);
            world.live.tick().await;
            assert_eq!(asked(), times);
        }
        world.live.leave(ana.live()).await;
        let read = full.read.load(Ordering::SeqCst);
        for _ in 0..3 {
            world.live.tick().await;
        }
        assert_eq!(asked(), 3);
        assert_eq!(full.read.load(Ordering::SeqCst), read);
        assert_eq!(world.text().await, "one two!!!!");
        let refused = match says_so {
            true => DocRefusal::NoRoom(NoRoom::Versions),
            false => DocRefusal::SavedWithoutVersion,
        };
        for _ in 0..2 {
            assert_eq!(world.agent("r1", &[("one", "1")]).await, Err(refused));
        }
    }
}

#[tokio::test]
async fn spec_livedoc_008_an_edit_without_storage_changes_nothing() {
    for merge in merges() {
        let world = World::new(merge, "one");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "one", " two").await;
        let (typed, edited) = ("one two".len() as u64, "1 two".len() as u64);
        for left in [0, typed, typed + edited - 1] {
            world.versions.leave_bytes(left);
            let refused = world.agent("r1", &[("one", "1")]).await;
            assert_eq!(
                refused,
                Err(DocRefusal::NoRoom(NoRoom::Storage)),
                "{left} bytes left"
            );
            assert_eq!(world.text().await, "one two");
            assert_eq!(world.versions.texts(&world.doc), ["one"]);
        }
        world.versions.leave_bytes(typed + edited);
        assert_eq!(world.agent("r1", &[("one", "1")]).await, Ok(3));
        assert_eq!(world.versions.texts(&world.doc).pop().unwrap(), "1 two");
    }
}
