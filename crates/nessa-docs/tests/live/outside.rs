use crate::world::{all_agree, World};
use nessa_docs::application::{AccessAsk, DocMerge, LiveEvent, Outside, OutsidePresence};
use nessa_docs::domain::{Author, AuthorKind, ConnectionEnd, DocRefusal, PersonId, WriterId};
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs::stand_ins::Fault;
use nessa_docs_core::edits::Splice;
use nessa_docs_core::version_timer::VERSION_AFTER_MS;
use nessa_sync::shared_log::application::Merged;

const FIRST_OUTSIDE: u32 = 1 << 31;

fn mia() -> Outside {
    Outside::Person(PersonId::new("mia"))
}

fn page(room: Option<Vec<u8>>) -> Outside {
    Outside::Several {
        person: PersonId::new("page"),
        room,
    }
}

async fn typed(world: &World, writer: u32, text: &str) -> Vec<u8> {
    let carrier = world.carrier().await;
    let mut copy = YrsMerge.open(WriterId::new(writer)).unwrap();
    copy.merge(&carrier.joined.change).unwrap();
    world.live.leave(carrier.live()).await;
    let splice = Splice {
        at: copy.text().len(),
        delete: 0,
        insert: text.into(),
    };
    copy.splice(&[splice]).unwrap().unwrap()
}

#[tokio::test]
async fn spec_shareddoc_006_outside_person_is_the_author() {
    let mut world = World::new("text");
    let change = typed(&world, FIRST_OUTSIDE, " mine").await;
    let carrier = world.carrier().await;
    let mut ben = world.join("ben").await;
    let live = &world.live;
    live.carry(carrier.live(), &mia(), &change).await.unwrap();
    live.carry(carrier.live(), &mia(), &change).await.unwrap();
    let Some(LiveEvent::Changed { by, change, .. }) = ben.event().await else {
        panic!("ben was not shown the change");
    };
    let author = Author {
        kind: AuthorKind::Outside {
            name: None,
            agent: false,
        },
        person: PersonId::new("mia"),
        surface: "nessa_page".into(),
    };
    assert_eq!(by.as_ref(), Some(&author));
    ben.copy.merge(&change).unwrap();
    assert_eq!(ben.event().await, None);
    assert_eq!(all_agree(&world, &mut [&mut ben]).await, "text mine");
    live.done(ben.live()).await.unwrap();
    world.restart().await;
    assert_eq!(world.text().await, "text mine");
    let made = world.versions.recorded(&world.doc);
    assert_eq!(made.last().unwrap().contributors, [author]);
}

#[tokio::test]
async fn spec_shareddoc_006_another_persons_number() {
    let world = World::new("text");
    let first = typed(&world, FIRST_OUTSIDE, " one").await;
    let carrier = world.carrier().await;
    let zoe = Outside::Person(PersonId::new("zoe"));
    let live = &world.live;
    live.carry(carrier.live(), &mia(), &first).await.unwrap();

    let second = typed(&world, FIRST_OUTSIDE, " two").await;
    let theirs = live.carry(carrier.live(), &zoe, &second).await;
    let inside = typed(&world, 900, " three").await;
    let ours = live.carry(carrier.live(), &mia(), &inside).await;
    let there = world.carrier().await.joined.change;
    let several = page(Some(there));
    let ben = world.join("ben").await;
    let in_use = typed(&world, ben.live().writer.get(), " four").await;
    let packed = live.carry(carrier.live(), &several, &in_use).await;
    for refused in [theirs, ours, packed] {
        assert_eq!(refused, Err(DocRefusal::InvalidChange));
    }
    let window = world.send(&carrier, &second).await;
    assert_eq!(window, Err(DocRefusal::InvalidChange));
    assert_eq!(world.text().await, "text one");
}

#[tokio::test]
async fn spec_shareddoc_019_a_packed_copy_brings_back_what_was_lost_here() {
    let world = World::new("text");
    let lost = typed(&world, 900, " lost").await;
    let carrier = world.carrier().await;
    let several = page(Some(carrier.joined.change.clone()));
    let live = &world.live;
    let back = live.carry(carrier.live(), &several, &lost).await;
    assert!(back.is_ok());
    assert_eq!(world.text().await, "text lost");
}

#[tokio::test]
async fn spec_shareddoc_006_a_refused_change_ties_no_number_to_anyone() {
    let world = World::sized("text", 512);
    let long = typed(&world, FIRST_OUTSIDE, &"x".repeat(600)).await;
    let short = typed(&world, FIRST_OUTSIDE, " zoe").await;
    let carrier = world.carrier().await;
    let zoe = Outside::Person(PersonId::new("zoe"));
    let live = &world.live;
    let refused = live.carry(carrier.live(), &mia(), &long).await;
    assert_eq!(refused, Err(DocRefusal::TooLarge));
    live.carry(carrier.live(), &zoe, &short).await.unwrap();
    assert_eq!(world.text().await, "text zoe");
}

#[tokio::test]
async fn spec_shareddoc_006_a_packed_copy_ties_no_number_to_anyone() {
    let world = World::new("text");
    let first = typed(&world, FIRST_OUTSIDE, " one").await;
    let carrier = world.carrier().await;
    let several = page(None);
    let live = &world.live;
    live.carry(carrier.live(), &several, &first).await.unwrap();
    let all = live.read_with(carrier.live(), |doc| Ok(doc.lacking(None)?));
    let all = all.await.unwrap().unwrap();
    let mut copy = YrsMerge.open(WriterId::new(FIRST_OUTSIDE)).unwrap();
    copy.merge(&all).unwrap();
    let more = Splice {
        at: copy.text().len(),
        delete: 0,
        insert: " two".into(),
    };
    let more = copy.splice(&[more]).unwrap().unwrap();
    live.carry(carrier.live(), &mia(), &more).await.unwrap();
    assert_eq!(world.text().await, "text one two");
}

#[tokio::test]
async fn spec_shareddoc_006_owner_may_no_longer_edit() {
    let world = World::new("text");
    let change = typed(&world, FIRST_OUTSIDE, " mine").await;
    let mut carrier = world.carrier().await;
    let ana = PersonId::new("ana");
    world.access.allow(&world.doc, &ana, Some(AccessAsk::Read));
    let refused = world.live.carry(carrier.live(), &mia(), &change).await;
    assert_eq!(refused, Err(DocRefusal::ReadOnly));
    assert_eq!(carrier.catch_up().await, Some(ConnectionEnd::Reload));
    assert_eq!(world.text().await, "text");
}

#[tokio::test]
async fn spec_shareddoc_005_a_change_whose_save_failed_is_carried_again() {
    for fault in [Fault::Offline, Fault::AnswerLost] {
        let world = World::new("text");
        let change = typed(&world, FIRST_OUTSIDE, " mine").await;
        let carrier = world.carrier().await;
        for fault in [Fault::Slow(tokio::sync::Semaphore::new(1).into()), fault] {
            world.log.faults.push(fault);
        }
        let failed = world.live.carry(carrier.live(), &mia(), &change).await;
        assert!(failed.is_err());
        world.log.faults.clear();
        let carrier = world.carrier().await;
        let live = &world.live;
        live.carry(carrier.live(), &mia(), &change).await.unwrap();
        assert_eq!(world.text().await, "text mine");
    }
}

#[tokio::test]
async fn spec_shareddoc_005_outside_cursors_are_shown_and_not_kept() {
    let world = World::new("text");
    let carrier = world.carrier().await;
    let mut ben = world.join("ben").await;
    let shown = |writer, data| OutsidePresence {
        person: PersonId::new("mia"),
        writer: WriterId::new(writer),
        name: Some("Mia".into()),
        agent: false,
        data,
    };
    let live = &world.live;
    let cursor = shown(FIRST_OUTSIDE, Some(vec![1]));
    live.show_outside(carrier.live(), cursor).await.unwrap();
    let Some(LiveEvent::Presence { by, here, data, .. }) = ben.event().await else {
        panic!("ben was not shown the cursor");
    };
    assert_eq!(
        (by.kind, here),
        (
            AuthorKind::Outside {
                name: Some("Mia".into()),
                agent: false,
            },
            true
        )
    );
    assert_eq!(data, Some(vec![1]));
    let inside = live.show_outside(carrier.live(), shown(5, None)).await;
    assert_eq!(inside, Err(DocRefusal::InvalidChange));
    let large = shown(FIRST_OUTSIDE, Some(vec![0; 1025]));
    let large = live.show_outside(carrier.live(), large).await;
    assert_eq!(large, Err(DocRefusal::TooLarge));
    live.leave(carrier.live()).await;
    let Some(LiveEvent::Presence { writer, here, .. }) = ben.event().await else {
        panic!("the cursor stayed");
    };
    assert_eq!((writer.get(), here), (FIRST_OUTSIDE, false));
    assert_eq!(ben.event().await, None);
}

#[tokio::test]
async fn spec_livedoc_008_the_last_person_here_leaves_a_shared_document() {
    let world = World::new("text");
    let carrier = world.carrier().await;
    let mut ana = world.join("ana").await;
    world.types(&mut ana, "text", " here").await;
    world.live.tick().await;
    assert_eq!(world.versions.texts(&world.doc), ["text"]);
    world.live.leave(ana.live()).await;
    assert_eq!(world.versions.texts(&world.doc), ["text", "text here"]);

    let change = typed(&world, FIRST_OUTSIDE, " outside").await;
    let carried = world.live.carry(carrier.live(), &mia(), &change).await;
    assert_eq!(carried, Ok(Some(3)));
    world.live.tick().await;
    assert_eq!(world.versions.texts(&world.doc).len(), 2);
    world.clock.advance(VERSION_AFTER_MS);
    world.live.tick().await;
    let made = world.versions.texts(&world.doc);
    assert_eq!(made[2..], ["text here outside"]);
}

#[tokio::test]
async fn spec_livedoc_008_the_carrier_leaves_once_there_is_room_again() {
    let world = World::new("text");
    let carrier = world.carrier().await;
    let mut ana = world.join("ana").await;
    world.types(&mut ana, "text", " here").await;
    world.versions.leave_bytes(0);
    world.live.leave(ana.live()).await;
    let change = typed(&world, FIRST_OUTSIDE, " outside").await;
    let carried = world.live.carry(carrier.live(), &mia(), &change).await;
    assert_eq!(carried, Ok(Some(3)));
    assert_eq!(world.versions.texts(&world.doc), ["text"]);
    world.versions.leave_bytes(1024);
    world.live.leave(carrier.live()).await;
    let made = world.versions.texts(&world.doc);
    assert_eq!(made, ["text", "text here outside"]);
}
