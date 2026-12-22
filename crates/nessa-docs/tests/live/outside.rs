use crate::world::{all_agree, merges, World};
use nessa_docs::application::{AccessAsk, LiveEvent, Outside, OutsidePresence};
use nessa_docs::domain::{Author, AuthorKind, ConnectionEnd, DocRefusal, PersonId, WriterId};
use nessa_docs::stand_ins::Fault;
use nessa_docs_core::edits::Splice;

const FIRST_OUTSIDE: u32 = 1 << 31;

fn mia() -> Outside {
    Outside::Person(PersonId::new("mia"))
}

async fn typed(world: &World, writer: u32, text: &str) -> Vec<u8> {
    let carrier = world.join("ana").await;
    let mut copy = world.ports.merge.open(WriterId::new(writer)).unwrap();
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
    for merge in merges() {
        let mut world = World::new(merge, "text");
        let change = typed(&world, FIRST_OUTSIDE, " mine").await;
        let carrier = world.join("ana").await;
        let mut ben = world.join("ben").await;
        let live = &world.live;
        live.carry(carrier.live(), &mia(), &change).await.unwrap();
        live.carry(carrier.live(), &mia(), &change).await.unwrap();
        let Some(LiveEvent::Changed { by, change, .. }) = ben.event().await else {
            panic!("ben was not shown the change");
        };
        let author = Author {
            kind: AuthorKind::Outside,
            person: PersonId::new("mia"),
            surface: "nessa_page".into(),
        };
        assert_eq!(by, author);
        ben.copy.merge(&change).unwrap();
        assert_eq!(ben.event().await, None);
        assert_eq!(all_agree(&world, &mut [&mut ben]).await, "text mine");
        live.done(ben.live()).await.unwrap();
        world.restart().await;
        assert_eq!(world.text().await, "text mine");
        let made = world.versions.recorded(&world.doc);
        assert_eq!(made.last().unwrap().contributors, [author]);
    }
}

#[tokio::test]
async fn spec_shareddoc_006_another_persons_number() {
    for merge in merges() {
        let world = World::new(merge, "text");
        let first = typed(&world, FIRST_OUTSIDE, " one").await;
        let carrier = world.join("ana").await;
        let zoe = Outside::Person(PersonId::new("zoe"));
        let live = &world.live;
        live.carry(carrier.live(), &mia(), &first).await.unwrap();

        let second = typed(&world, FIRST_OUTSIDE, " two").await;
        let theirs = live.carry(carrier.live(), &zoe, &second).await;
        let inside = typed(&world, 900, " three").await;
        let ours = live.carry(carrier.live(), &mia(), &inside).await;
        let several = Outside::Several(PersonId::new("page"));
        let packed = live.carry(carrier.live(), &several, &inside).await;
        for refused in [theirs, ours, packed] {
            assert_eq!(refused, Err(DocRefusal::InvalidChange));
        }
        let window = world.send(&carrier, &second).await;
        assert_eq!(window, Err(DocRefusal::InvalidChange));
        assert_eq!(world.text().await, "text one");
    }
}

#[tokio::test]
async fn spec_shareddoc_006_a_refused_change_ties_no_number_to_anyone() {
    for merge in merges() {
        let mut world = World::new(merge, "text");
        world.ports.document_bytes = 32;
        world.restart().await;
        let long = typed(&world, FIRST_OUTSIDE, &"x".repeat(64)).await;
        let short = typed(&world, FIRST_OUTSIDE, " zoe").await;
        let carrier = world.join("ana").await;
        let zoe = Outside::Person(PersonId::new("zoe"));
        let live = &world.live;
        let refused = live.carry(carrier.live(), &mia(), &long).await;
        assert_eq!(refused, Err(DocRefusal::TooLarge));
        live.carry(carrier.live(), &zoe, &short).await.unwrap();
        assert_eq!(world.text().await, "text zoe");
    }
}

#[tokio::test]
async fn spec_shareddoc_006_a_packed_copy_ties_no_number_to_anyone() {
    for merge in merges() {
        let world = World::new(merge, "text");
        let first = typed(&world, FIRST_OUTSIDE, " one").await;
        let carrier = world.join("ana").await;
        let several = Outside::Several(PersonId::new("page"));
        let live = &world.live;
        live.carry(carrier.live(), &several, &first).await.unwrap();
        let have = world.ports.merge.open(WriterId::new(7)).unwrap().state();
        let all = live.lacking(carrier.live(), &have).await.unwrap();
        let mut copy = world
            .ports
            .merge
            .open(WriterId::new(FIRST_OUTSIDE))
            .unwrap();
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
}

#[tokio::test]
async fn spec_shareddoc_006_owner_may_no_longer_edit() {
    for merge in merges() {
        let world = World::new(merge, "text");
        let change = typed(&world, FIRST_OUTSIDE, " mine").await;
        let mut carrier = world.join("ana").await;
        let ana = PersonId::new("ana");
        world.access.allow(&world.doc, &ana, Some(AccessAsk::Read));
        let refused = world.live.carry(carrier.live(), &mia(), &change).await;
        assert_eq!(refused, Err(DocRefusal::ReadOnly));
        assert_eq!(carrier.catch_up().await, Some(ConnectionEnd::Reload));
        assert_eq!(world.text().await, "text");
    }
}

#[tokio::test]
async fn spec_shareddoc_005_a_change_whose_save_failed_is_carried_again() {
    for merge in merges() {
        for fault in [Fault::Offline, Fault::AnswerLost] {
            let world = World::new(merge.clone(), "text");
            let change = typed(&world, FIRST_OUTSIDE, " mine").await;
            let carrier = world.join("ana").await;
            for fault in [Fault::Slow(tokio::sync::Semaphore::new(1).into()), fault] {
                world.log.faults.push(fault);
            }
            let failed = world.live.carry(carrier.live(), &mia(), &change).await;
            assert!(failed.is_err());
            world.log.faults.clear();
            let carrier = world.join("ana").await;
            let live = &world.live;
            live.carry(carrier.live(), &mia(), &change).await.unwrap();
            assert_eq!(world.text().await, "text mine");
        }
    }
}

#[tokio::test]
async fn spec_shareddoc_005_outside_cursors_are_shown_and_not_kept() {
    for merge in merges() {
        let world = World::new(merge, "text");
        let carrier = world.join("ana").await;
        let mut ben = world.join("ben").await;
        let shown = |writer, data| OutsidePresence {
            person: PersonId::new("mia"),
            writer: WriterId::new(writer),
            data,
        };
        let live = &world.live;
        let cursor = shown(FIRST_OUTSIDE, Some(vec![1]));
        live.show_outside(carrier.live(), cursor).await.unwrap();
        let Some(LiveEvent::Presence { by, data, .. }) = ben.event().await else {
            panic!("ben was not shown the cursor");
        };
        assert_eq!((by.kind, data), (AuthorKind::Outside, Some(vec![1])));
        let inside = live.show_outside(carrier.live(), shown(5, None)).await;
        assert_eq!(inside, Err(DocRefusal::InvalidChange));
        let large = shown(FIRST_OUTSIDE, Some(vec![0; 1025]));
        let large = live.show_outside(carrier.live(), large).await;
        assert_eq!(large, Err(DocRefusal::TooLarge));
        live.leave(carrier.live()).await;
        let Some(LiveEvent::Presence { writer, data, .. }) = ben.event().await else {
            panic!("the cursor stayed");
        };
        assert_eq!((writer.get(), data), (FIRST_OUTSIDE, None));
    }
}
