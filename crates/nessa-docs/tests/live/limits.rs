use crate::world::{calls, merges, person, Window, World};
use nessa_docs::application::{DocMerge, LiveEvent, MergeRefusal, Piece};
use nessa_docs::domain::{ConnectionEnd, DocRefusal, WriterId};
use nessa_docs::infrastructure::YrsMerge;
use nessa_docs_core::admission::{
    MAX_CONNECTIONS, MAX_PRESENCE_BYTES, MAX_WAITING_EVENTS, STATE_PER_DOCUMENT,
};
use std::sync::Arc;
use yrs::{Doc, ReadTxn, StateVector, Text, Transact};

const LIMIT: usize = 4096;

async fn refused(world: &World, change: &[u8], refusal: DocRefusal) {
    let ana = world.join("ana").await;
    let mut ben = world.join("ben").await;
    let before = world.text().await;
    assert_eq!(ben.catch_up().await, None);
    assert_eq!(world.send(&ana, change).await, Err(refusal));
    assert_eq!(world.text().await, before);
    assert_eq!(ben.event().await, None);
}

#[tokio::test]
async fn spec_livedoc_010_malformed() {
    for merge in merges() {
        let world = World::new(merge, "text");
        for change in [&b""[..], b"\xff\xff\xff\xff\xff\xff", b"\x80", &[1, 1, 1]] {
            refused(&world, change, DocRefusal::InvalidChange).await;
        }
    }
}

#[test]
fn prop_no_bytes_break_the_yrs_merge() {
    let mut window = YrsMerge.open(WriterId::new(7)).unwrap();
    let splice = |at, insert: &str| nessa_docs_core::edits::Splice {
        at,
        delete: 0,
        insert: insert.into(),
    };
    let first = window.splice(&[splice(0, "hello 😀")]).unwrap().unwrap();
    let second = window.splice(&[splice(3, "é")]).unwrap().unwrap();
    for change in [&first, &second] {
        for at in 0..change.len() {
            for byte in 0..=u8::MAX {
                let mut bent = change.clone();
                bent[at] = byte;
                let mut server = YrsMerge.open(WriterId::new(1)).unwrap();
                if std::ptr::eq(change, &second) {
                    server.merge(&first).unwrap();
                }
                let before = server.text();
                match server.merge(&bent) {
                    Ok(_) => {
                        server.lacking(None).unwrap();
                    }
                    Err(refusal) => {
                        assert_ne!(refusal, MergeRefusal::Broken, "{at} {byte}");
                        assert_eq!(server.text(), before);
                    }
                }
            }
            let mut server = YrsMerge.open(WriterId::new(1)).unwrap();
            assert!(server.merge(&change[..at]).is_err());
        }
    }
}

#[tokio::test]
async fn spec_livedoc_010_too_large() {
    let world = World::sized(Arc::new(YrsMerge), &"x".repeat(LIMIT - 4), LIMIT);
    let mut ana = world.join("ana").await;
    let change = ana.splice(0, 0, "12345").unwrap();
    refused(&world, &change, DocRefusal::TooLarge).await;
    let grown = world.agent("r1", &[]).await;
    assert!(grown.is_err());
    let mut ben = world.join("ben").await;
    let shorter = ben.splice(0, 100, "").unwrap();
    world.send(&ben, &shorter).await.unwrap();
    let longer = ben.splice(0, 0, &"y".repeat(50)).unwrap();
    world.send(&ben, &longer).await.unwrap();
    let data = vec![0; 2 * LIMIT];
    let piece = |at| Piece {
        at,
        data: &data,
        more: true,
    };
    assert_eq!(world.live.change(ben.live(), piece(0)).await, Ok(None));
    let over = world.live.change(ben.live(), piece(1)).await;
    assert_eq!(over, Err(DocRefusal::TooLarge));
    world
        .live
        .presence(ben.live(), Some(vec![0; MAX_PRESENCE_BYTES]))
        .await
        .unwrap();
    let presence = world
        .live
        .presence(ben.live(), Some(vec![0; MAX_PRESENCE_BYTES + 1]));
    assert_eq!(presence.await, Err(DocRefusal::TooLarge));
}

#[tokio::test]
async fn spec_livedoc_010_in_pieces() {
    for merge in merges() {
        let world = World::new(merge, "text");
        let mut ana = world.join("ana").await;
        let change = ana.writes("text", " in pieces");
        let (first, last) = change.split_at(change.len() / 2);
        let piece = |at, data, more| Piece { at, data, more };
        let (first, middle) = (piece(0, first, true), piece(1, &[][..], true));
        let last = |at| piece(at, last, false);
        let send = |piece| world.live.change(ana.live(), piece);
        let gap = Err(DocRefusal::InvalidChange);
        assert_eq!(send(last(1)).await, gap);
        for again in [first, first, middle, middle] {
            assert_eq!(send(again).await, Ok(None));
        }
        assert_eq!(world.text().await, "text");
        assert_eq!(send(last(3)).await, gap);
        assert_eq!(send(first).await, Ok(None));
        assert_eq!(send(last(1)).await, Ok(Some(2)));
        assert_eq!(world.text().await, "text in pieces");
    }
}

#[tokio::test]
async fn spec_livedoc_010_other_content() {
    let [yrs, plain] = merges();
    let world = World::new(plain, "text");
    refused(&world, b"plain\n* 1", DocRefusal::InvalidChange).await;
    let world = World::new(yrs, "text");
    let doc = Doc::with_client_id(3);
    let other = doc.get_or_insert_text("elsewhere");
    other.insert(&mut doc.transact_mut(), 0, "hidden");
    let empty = StateVector::default();
    let elsewhere = doc.transact().encode_state_as_update_v1(&empty);
    refused(&world, &elsewhere, DocRefusal::InvalidChange).await;
    let doc = Doc::with_client_id(3);
    let text = doc.get_or_insert_text("markdown");
    let bold = [("bold".into(), true.into())].into();
    text.insert_with_attributes(&mut doc.transact_mut(), 0, "bold", bold);
    let styled = doc.transact().encode_state_as_update_v1(&empty);
    refused(&world, &styled, DocRefusal::InvalidChange).await;
}

#[tokio::test]
async fn spec_livedoc_010_missing_changes() {
    for merge in merges() {
        let world = World::new(merge, "text");
        let mut ana = world.join("ana").await;
        let first = ana.writes("text", " one");
        let second = ana.writes("one", " two");
        assert_eq!(
            world.send(&ana, &second).await,
            Err(DocRefusal::MissingChanges)
        );
        assert_eq!(world.text().await, "text");
        world.send(&ana, &first).await.unwrap();
        world.send(&ana, &second).await.unwrap();
        assert_eq!(world.text().await, "text one two");
    }
}

#[tokio::test]
async fn spec_livedoc_010_behind() {
    for merge in merges() {
        let world = World::new(merge, "x");
        let mut ana = world.join("ana").await;
        let mut slow = world.join("ben").await;
        for _ in 0..=MAX_WAITING_EVENTS {
            world.types(&mut ana, "x", "y").await;
        }
        let ended = LiveEvent::Ended(ConnectionEnd::Behind);
        assert_eq!(slow.event().await, Some(ended));
        world.rejoin(&mut slow).await;
        assert_eq!(slow.text(), world.text().await);
    }
}

#[tokio::test]
async fn spec_livedoc_010_full() {
    for merge in merges() {
        let world = World::new(merge, "x");
        let mut open = Vec::new();
        for _ in 0..MAX_CONNECTIONS {
            open.push(
                world
                    .live
                    .join(&world.doc, calls(person("ana")), None)
                    .await
                    .unwrap(),
            );
        }
        assert_eq!(world.try_join("ben").await.err(), Some(DocRefusal::Full));
        drop(open.pop());
        world.join("ben").await;
    }
}

#[tokio::test]
async fn spec_livedoc_010_who_is_here() {
    for merge in merges() {
        let world = World::new(merge, "x");
        let mut ana = world.join("ana").await;
        assert_eq!(ana.event().await, None);
        world
            .live
            .presence(ana.live(), Some(vec![7]))
            .await
            .unwrap();
        let mut ben = world.join("ben").await;
        let shown = |window: &Window, here, data| {
            Some(LiveEvent::Presence {
                writer: window.live().writer,
                by: person(&window.name),
                here,
                data,
            })
        };
        assert_eq!(ben.event().await, shown(&ana, true, Some(vec![7])));
        assert_eq!(ana.event().await, shown(&ben, true, None));
        for data in [Some(vec![1]), None] {
            let moved = world.live.presence(ben.live(), data.clone()).await;
            assert_eq!(moved, Ok(()));
            assert_eq!(ana.event().await, shown(&ben, true, data));
        }
        world.live.leave(ben.live()).await;
        assert_eq!(ana.event().await, shown(&ben, false, None));
        let rae = world.join("rae").await;
        assert_eq!(ana.event().await, shown(&rae, true, None));
        drop(rae.joined.events);
        world.live.tick().await;
        let left = ana.event().await;
        assert!(matches!(
            left,
            Some(LiveEvent::Presence { here: false, .. })
        ));
        assert_eq!(ana.event().await, None);
        assert_eq!(
            ben.event().await,
            Some(LiveEvent::Ended(ConnectionEnd::Left))
        );
    }
}

#[tokio::test]
async fn spec_livedoc_010_a_replacement_fits() {
    let world = World::sized(Arc::new(YrsMerge), &"x".repeat(3000), LIMIT);
    let mut ana = world.join("ana").await;
    let change = ana.splice(0, 3000, &"y".repeat(3000)).unwrap();
    world.send(&ana, &change).await.unwrap();
    assert_eq!(world.text().await, "y".repeat(3000));
}

#[tokio::test]
async fn spec_livedoc_010_a_resend_is_not_counted_twice() {
    let world = World::sized(Arc::new(YrsMerge), "", LIMIT);
    let mut ana = world.join("ana").await;
    let pasted = ana.splice(0, 0, &"p".repeat(2500)).unwrap();
    world.send(&ana, &pasted).await.unwrap();
    ana.splice(2500, 0, "!").unwrap();
    world.rejoin(&mut ana).await;
    assert_eq!(world.text().await.len(), 2501);
}

#[tokio::test]
async fn spec_livedoc_010_someone_behind_is_not_here() {
    for merge in merges() {
        let world = World::new(merge, "x");
        let mut slow = world.join("ben").await;
        let mut ana = world.join("ana").await;
        for _ in 1..MAX_WAITING_EVENTS {
            world.types(&mut ana, "x", "y").await;
        }
        let mut rae = world.join("rae").await;
        let ended = LiveEvent::Ended(ConnectionEnd::Behind);
        assert_eq!(slow.event().await, Some(ended));
        let here = rae.event().await;
        let first = matches!(&here, Some(LiveEvent::Presence { writer, .. }) if *writer == ana.live().writer);
        assert!(first, "{here:?}");
        assert_eq!(rae.event().await, None);
    }
}

#[tokio::test]
async fn spec_livedoc_010_a_long_history() {
    let limit = 1024;
    let mut world = World::sized(Arc::new(YrsMerge), "", limit);
    let mut ana = world.join("ana").await;
    let mut typed = 0;
    let refused = loop {
        let change = ana.splice(0, 0, "a").unwrap();
        match world.send(&ana, &change).await {
            Ok(_) => typed += 1,
            Err(refusal) => break refusal,
        }
    };
    assert_eq!(refused, DocRefusal::TooLarge);
    assert!(typed > 100 && typed < limit, "{typed}");
    let edited = world.agent("r1", &[(&"a".repeat(typed), "b")]).await;
    assert!(edited.is_ok(), "{edited:?}");
    assert_eq!(world.text().await, "b");
    let mut ana = world.join("ana").await;
    let more = ana.splice(0, 0, "more ").unwrap();
    world.send(&ana, &more).await.unwrap();
    world.restart().await;
    let joined = world.join("ben").await.joined;
    assert!(joined.change.len() <= limit * STATE_PER_DOCUMENT);
    assert_eq!(world.text().await, "more b");
}

#[tokio::test]
async fn spec_livedoc_010_a_published_version_as_large_as_the_document() {
    let world = World::sized(Arc::new(YrsMerge), &"x".repeat(LIMIT), LIMIT);
    let ana = world.join("ana").await;
    let published = "n".repeat(LIMIT);
    world.versions.publish(&world.doc, &published);
    let ben = world.join("ben").await;
    assert_eq!(ben.text(), published);
    assert!(ben.joined.change.len() <= LIMIT * STATE_PER_DOCUMENT);
    drop(ana);
}

#[tokio::test]
async fn spec_livedoc_010_many_cuts_in_one_change() {
    let limit = 4096;
    let world = World::sized(Arc::new(YrsMerge), "", limit);
    let mut ana = world.join("ana").await;
    for _ in 0..8 {
        let line = ana.splice(0, 0, &"x".repeat(limit / 8)).unwrap();
        world.send(&ana, &line).await.unwrap();
    }
    let have = ana.copy.state();
    for at in 0..limit / 5 {
        ana.splice(at + 1, 1, "").unwrap();
    }
    let cuts = ana.copy.lacking(Some(&have)).unwrap();
    let sent = world.send(&ana, &cuts).await;
    let ben = world.join("ben").await;
    assert!(ben.joined.change.len() <= limit * STATE_PER_DOCUMENT);
    assert_eq!(sent, Err(DocRefusal::TooLarge));
}
