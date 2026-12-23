use std::sync::{Arc, Mutex};
use std::time::Duration;

use nessa_gateway_frame::testing::StandInConnection;
use nessa_gateway_frame::{
    ConnectionGone, ConnectionId, ConnectionIds, Event, OnConnection, OnConnections, Opened,
    PerConnection, UntilItEnds,
};
use serde_json::json;

fn event(number: u64) -> Event {
    Event {
        name: "note.said",
        payload: json!({ "number": number }),
    }
}

#[derive(Default)]
struct Notes {
    kept: PerConnection<Note>,
    heard: Mutex<Vec<(ConnectionId, String, String)>>,
}

struct Note {
    ended: Arc<Mutex<u32>>,
}

impl Drop for Note {
    fn drop(&mut self) {
        *self.ended.lock().unwrap() += 1;
    }
}

impl OnConnection for Notes {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        self.heard.lock().unwrap().push((
            connection.id,
            connection.organization.as_str().to_owned(),
            connection.principal.as_str().to_owned(),
        ));
        self.kept.keep(
            connection.id,
            Note {
                ended: Arc::default(),
            },
        )
    }
}

struct Breaks {
    at_the_start: bool,
}

struct BreaksAtTheEnd;

impl Drop for BreaksAtTheEnd {
    fn drop(&mut self) {
        panic!("this area breaks when it lets go");
    }
}

impl OnConnection for Breaks {
    fn opened(&self, _: Opened) -> UntilItEnds {
        assert!(!self.at_the_start, "this area breaks when it is told");
        Box::new(BreaksAtTheEnd)
    }
}

#[test]
fn spec_connwork_002_ids_differ() {
    let ids = ConnectionIds::default();
    let first = ids.next();
    let second = ids.next();
    assert_ne!(first, second);
    assert_ne!(second, ids.next());
}

#[test]
fn spec_connwork_006_ends_idle() {
    let ids = ConnectionIds::default();
    let (id, other) = (ids.next(), ids.next());
    let kept = PerConnection::default();
    let ended = Arc::new(Mutex::new(0));
    let note = || Note {
        ended: ended.clone(),
    };
    let until_it_ends = kept.keep(id, note());
    let _other = kept.keep(other, note());
    assert!(kept.find(id).is_some());
    drop(until_it_ends);
    assert_eq!(*ended.lock().unwrap(), 1);
    assert!(kept.find(id).is_none());
    assert!(kept.find(other).is_some());
}

#[test]
fn spec_connwork_006_ends_while_handlers_hold() {
    let kept = PerConnection::default();
    let id = ConnectionIds::default().next();
    let ended = Arc::new(Mutex::new(0));
    let until_it_ends = kept.keep(
        id,
        Note {
            ended: ended.clone(),
        },
    );
    let first = kept.find(id).unwrap();
    let last = kept.find(id).unwrap();
    drop(until_it_ends);
    drop(first);
    assert_eq!(*ended.lock().unwrap(), 0, "the last handler still holds it");
    drop(last);
    assert_eq!(*ended.lock().unwrap(), 1);
}

#[test]
fn spec_connwork_006_starts_after_the_end() {
    let kept = PerConnection::default();
    let id = ConnectionIds::default().next();
    drop(kept.keep(id, 7));
    assert_eq!(kept.find(id), None);
}

#[test]
fn an_older_keeper_does_not_take_what_replaced_it() {
    let kept = PerConnection::default();
    let id = ConnectionIds::default().next();
    let older = kept.keep(id, 1);
    let _newer = kept.keep(id, 2);
    drop(older);
    assert_eq!(kept.find(id).as_deref(), Some(&2));
}

#[test]
fn spec_connwork_007_facts_only() {
    let notes = Notes::default();
    let connection = StandInConnection::with_room_for(1);
    let _until_it_ends = notes.opened(connection.opened("ana", "acme"));
    assert_eq!(
        *notes.heard.lock().unwrap(),
        [(connection.id(), "acme".to_owned(), "ana".to_owned())]
    );
}

#[test]
fn spec_connwork_009_all_areas() {
    let (first, second) = (Arc::new(Notes::default()), Arc::new(Notes::default()));
    let connection = StandInConnection::with_room_for(1);
    let areas = OnConnections::new(vec![first.clone(), second.clone()]);
    let until_it_ends = areas.opened(connection.opened("ana", "acme"));
    for area in [&first, &second] {
        assert!(area.kept.find(connection.id()).is_some());
    }
    drop(until_it_ends);
    for area in [&first, &second] {
        assert!(area.kept.find(connection.id()).is_none());
    }
}

#[test]
fn spec_connwork_009_one_breaks_at_the_start() {
    let notes = Arc::new(Notes::default());
    let connection = StandInConnection::with_room_for(1);
    let breaks = Arc::new(Breaks { at_the_start: true });
    let _until_it_ends =
        OnConnections::new(vec![breaks, notes.clone()]).opened(connection.opened("ana", "acme"));
    assert!(notes.kept.find(connection.id()).is_some());
}

#[test]
fn spec_connwork_009_one_breaks_at_the_end() {
    let notes = Arc::new(Notes::default());
    let connection = StandInConnection::with_room_for(1);
    let breaks = || {
        Arc::new(Breaks {
            at_the_start: false,
        })
    };
    let until_it_ends = OnConnections::new(vec![breaks(), breaks(), notes.clone()])
        .opened(connection.opened("ana", "acme"));
    drop(until_it_ends);
    assert!(notes.kept.find(connection.id()).is_none());
}

#[tokio::test(start_paused = true)]
async fn spec_connwork_004_a_full_connection_makes_its_area_wait() {
    let connection = StandInConnection::with_room_for(1);
    let tell = connection.opened("ana", "acme").tell;
    tell.tell(event(1)).await.unwrap();
    let mut second = tokio::spawn(async move { tell.tell(event(2)).await });
    let waited = tokio::time::timeout(Duration::from_secs(1), &mut second).await;
    assert!(waited.is_err());
    assert_eq!(connection.write(), Some(event(1)));
    assert_eq!(second.await.unwrap(), Ok(()));
    assert_eq!(connection.write(), Some(event(2)));
    assert_eq!(connection.write(), None);
}

#[tokio::test(start_paused = true)]
async fn spec_connwork_008_ends_while_waiting_for_room() {
    let connection = StandInConnection::with_room_for(1);
    let tell = connection.opened("ana", "acme").tell;
    tell.tell(event(1)).await.unwrap();
    let waits = tokio::spawn({
        let tell = tell.clone();
        async move { tell.tell(event(2)).await }
    });
    tokio::task::yield_now().await;
    connection.end();
    assert_eq!(waits.await.unwrap(), Err(ConnectionGone));
    assert_eq!(connection.write(), None);
}

#[tokio::test]
async fn spec_connwork_008_told_after_the_end() {
    let connection = StandInConnection::with_room_for(1);
    let tell = connection.opened("ana", "acme").tell;
    connection.end();
    assert_eq!(tell.tell(event(1)).await, Err(ConnectionGone));
    assert_eq!(connection.write(), None);
}
