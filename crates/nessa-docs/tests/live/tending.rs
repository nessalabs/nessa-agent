use crate::world::{merges, World};
use nessa_docs::application::{keep_tended, LiveDocs, LOOK_AGAIN_EVERY, TEND_EVERY};
use nessa_docs::domain::{ConnectionEnd, PersonId};
use nessa_docs::stand_ins::Fault;
use std::sync::Arc;
use std::time::Duration;

const MOMENT: Duration = Duration::from_millis(1);

#[tokio::test(start_paused = true)]
async fn spec_livedoc_015_open_documents_are_asked_again() {
    let [yrs, _] = merges();
    let world = World::new(yrs, "text");
    let mut ana = world.join("ana").await;
    let mut ben = world.join("ben").await;
    let tended = tokio::spawn(keep_tended(world.live.clone()));
    let nobody = PersonId::new("ben");
    world.access.allow(&world.doc, &nobody, None);
    tokio::time::sleep(LOOK_AGAIN_EVERY + MOMENT).await;
    assert_eq!(ben.catch_up().await, Some(ConnectionEnd::AccessEnded));
    world.types(&mut ana, "text", " on").await;
    assert_eq!(world.text().await, "text on");
    tended.abort();
}

#[tokio::test(start_paused = true)]
async fn spec_livedoc_016_recovery_is_tried_again() {
    for on_versions in [false, true] {
        let [yrs, _] = merges();
        let mut world = World::new(yrs, "one");
        let mut ana = world.join("ana").await;
        world.types(&mut ana, "one", " two").await;
        world.live = Arc::new(LiveDocs::new(world.ports.clone()));
        let faults = match on_versions {
            true => &world.versions.faults,
            false => &world.log.faults,
        };
        faults.push(Fault::Offline);
        let tended = tokio::spawn(keep_tended(world.live.clone()));
        tokio::time::sleep(TEND_EVERY + MOMENT).await;
        assert_eq!(world.versions.texts(&world.doc), ["one"]);
        tokio::time::sleep(LOOK_AGAIN_EVERY).await;
        assert_eq!(world.versions.texts(&world.doc), ["one", "one two"]);
        tended.abort();
    }
}
