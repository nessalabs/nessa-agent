use crate::world::{calls, person, whole, World};
use nessa_docs::application::{AccessAsk, DocMerge, LiveEvent, MAX_KEPT_NUMBERS};
use nessa_docs::domain::{ConnectionEnd, DocId, DocRefusal, PersonId};
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs::stand_ins::Fault;
use std::{collections::BTreeSet, sync::Arc};
use tokio::sync::Semaphore;

#[tokio::test]
async fn spec_livedoc_007_read_only_cannot_change() {
    let world = World::new("text");
    let mut rae = world.join("rae").await;
    assert!(!rae.joined.can_write);
    let change = rae.writes("text", "!");
    assert_eq!(world.send(&rae, &change).await, Err(DocRefusal::ReadOnly));
    assert_eq!(world.live.done(rae.live()).await, Err(DocRefusal::ReadOnly));
    assert_eq!(
        world.try_join("zed").await.err(),
        Some(DocRefusal::NotFound)
    );
    assert_eq!(world.text().await, "text");
}

#[tokio::test]
async fn spec_livedoc_007_access_ends_at_once() {
    let world = World::new("text");
    let mut ana = world.join("ana").await;
    let mut ben = world.join("ben").await;
    world.types(&mut ana, "text", " one").await;
    let ben_id = PersonId::new("ben");
    world.access.allow(&world.doc, &ben_id, None);
    world
        .live
        .access_changed(Some(&world.doc), Some(&ben_id))
        .await;
    let ended = LiveEvent::Ended(ConnectionEnd::AccessEnded);
    assert_eq!(ben.event().await, Some(ended));
    assert_eq!(ben.event().await, None);
    let change = ben.writes("text", " mine");
    assert_eq!(world.send(&ben, &change).await, Err(DocRefusal::Ended));
    assert_eq!(world.text().await, "text one");

    let mut ben = {
        world
            .access
            .allow(&world.doc, &ben_id, Some(AccessAsk::Write));
        world.join("ben").await
    };
    world.access.allow(&world.doc, &ben_id, None);
    let change = ben.writes("text", " mine");
    assert_eq!(world.send(&ben, &change).await, Err(DocRefusal::ReadOnly));
    assert_eq!(ben.catch_up().await, Some(ConnectionEnd::AccessEnded));
    assert_eq!(world.text().await, "text one");
}

#[tokio::test]
async fn spec_livedoc_007_unknown_access_changes_nothing() {
    let world = World::new("text");
    let mut ana = world.join("ana").await;
    let change = ana.writes("text", "!");
    world.access.faults.push(Fault::Offline);
    assert_eq!(
        world.send(&ana, &change).await,
        Err(DocRefusal::Unavailable)
    );
    assert_eq!(world.text().await, "text");
    world.send(&ana, &change).await.unwrap();
    assert_eq!(world.text().await, "text!");
}

#[tokio::test]
async fn spec_livedoc_007_another_writers_number() {
    let world = World::new("text");
    let ana = world.join("ana").await;
    let mut ben = world.join("ben").await;
    ben.copy = YrsMerge.open(ana.live().writer).unwrap();
    ben.copy.merge(&ben.joined.change).unwrap();
    let change = ben.writes("text", " as ana");
    assert_eq!(
        world.send(&ben, &change).await,
        Err(DocRefusal::InvalidChange)
    );
    assert_eq!(world.text().await, "text");
}

#[tokio::test]
async fn spec_livedoc_011_deleted_while_open() {
    let mut world = World::new("text");
    let mut ana = world.join("ana").await;
    let mut ben = world.join("ben").await;
    let gate = Arc::new(Semaphore::new(0));
    world.log.faults.push(Fault::Slow(gate.clone()));
    let change = ana.writes("text", " late");
    let late = {
        let (live, id) = (world.live.clone(), ana.live().clone());
        tokio::spawn(async move { live.change(&id, whole(&change)).await })
    };
    tokio::task::yield_now().await;
    world.versions.delete(&world.doc);
    let removed = {
        let (live, doc) = (world.live.clone(), world.doc.clone());
        tokio::spawn(async move { live.removed(&doc).await })
    };
    gate.add_permits(1);
    late.await.unwrap().unwrap();
    removed.await.unwrap().unwrap();
    assert_eq!(ben.catch_up().await, Some(ConnectionEnd::Removed));
    assert_eq!(ana.catch_up().await, Some(ConnectionEnd::Removed));
    world.restart().await;
    assert_eq!(
        world.try_join("ana").await.err(),
        Some(DocRefusal::NotFound)
    );
    assert_eq!(world.versions.texts(&world.doc), ["text"]);
}

#[tokio::test]
async fn spec_livedoc_011_deleted_while_closed() {
    let mut world = World::new("text");
    let mut ana = world.join("ana").await;
    world.types(&mut ana, "text", " more").await;
    world.versions.delete(&world.doc);
    world.restart().await;
    let logged = world.ports.log.docs(None, 10).await.unwrap();
    assert_eq!(logged, []);
    assert!(world.ports.log.claim(&world.doc).await.is_err());
    assert_eq!(
        world.agent("r1", &[("text", "x")]).await,
        Err(DocRefusal::NotFound)
    );
}

#[tokio::test]
async fn spec_livedoc_007_a_stranger_opens_nothing() {
    let world = World::new("text");
    assert_eq!(
        world.try_join("zed").await.err(),
        Some(DocRefusal::NotFound)
    );
    assert_eq!(world.ports.log.docs(None, 10).await, Ok(Vec::new()));
}

#[tokio::test]
async fn spec_livedoc_007_a_stuck_document_holds_up_no_other() {
    let world = World::new("text");
    let other = DocId::new("doc-2");
    world.versions.publish(&other, "text");
    let ben = PersonId::new("ben");
    world.access.allow(&other, &ben, Some(AccessAsk::Read));
    let mut ana = world.join("ana").await;
    let mut open = world
        .live
        .join(&other, calls(person("ben")), None)
        .await
        .unwrap();
    world
        .log
        .faults
        .push(Fault::Slow(Arc::new(Semaphore::new(0))));
    let change = ana.writes("text", "!");
    let (live, id) = (world.live.clone(), ana.live().clone());
    let _stuck = tokio::spawn(async move { live.change(&id, whole(&change)).await });
    tokio::task::yield_now().await;
    world.access.allow(&other, &ben, None);
    let live = world.live.clone();
    let _waits = tokio::spawn(async move { live.access_changed(None, None).await });
    let ended = LiveEvent::Ended(ConnectionEnd::AccessEnded);
    assert_eq!(open.events.next().await, Some(ended));
}

#[tokio::test]
async fn spec_livedoc_022_spare_numbers() {
    let mut world = World::new("text");
    let mut ana = world.join("ana").await;
    let mut ben = world.join("ben").await;
    while ana.event().await.is_some() {}
    while ben.event().await.is_some() {}
    let ask = |numbers| world.live.keep(&world.doc, calls(person("ana")), numbers);
    let first = ask(3).await.unwrap();
    let more = ask(100).await.unwrap();
    assert!(first.can_write && more.can_write);
    assert_eq!(
        (first.writers.len(), more.writers.len()),
        (3, MAX_KEPT_NUMBERS)
    );
    let mut all = [first.writers.clone(), more.writers.clone()].concat();
    all.extend([ana.live().writer, ben.live().writer]);
    let given: BTreeSet<_> = all.iter().map(|writer| writer.get()).collect();
    assert_eq!(given.len(), all.len());
    assert!(ben.event().await.is_none());
    assert!(ana.event().await.is_none());

    let spare = first.writers[0];
    ana.copy = YrsMerge.open(spare).unwrap();
    ana.copy.merge(&ana.joined.change).unwrap();
    let offline = ana.writes("text", " offline");
    world.restart().await;
    let later = world.join("ana").await;
    assert_ne!(later.live().writer, spare);
    world.send(&later, &offline).await.unwrap();
    assert_eq!(world.text().await, "text offline");
}

#[tokio::test]
async fn spec_livedoc_022_spare_numbers_read_only() {
    let world = World::new("text");
    let ask = |name| world.live.keep(&world.doc, calls(person(name)), 4);
    let reads = ask("rae").await.unwrap();
    assert_eq!((reads.can_write, reads.writers.len()), (false, 0));
    assert_eq!(ask("zed").await.err(), Some(DocRefusal::NotFound));
    world.versions.delete(&world.doc);
    assert_eq!(ask("ana").await.err(), Some(DocRefusal::NotFound));
}

#[tokio::test]
async fn spec_livedoc_022_spare_numbers_somebody_else() {
    let world = World::new("text");
    let kept = world.live.keep(&world.doc, calls(person("ana")), 1).await;
    let spare = kept.unwrap().writers[0];
    let mut ben = world.join("ben").await;
    ben.copy = YrsMerge.open(spare).unwrap();
    ben.copy.merge(&ben.joined.change).unwrap();
    let change = ben.writes("text", " as ana");
    assert_eq!(
        world.send(&ben, &change).await,
        Err(DocRefusal::InvalidChange)
    );
    assert_eq!(world.text().await, "text");
}
