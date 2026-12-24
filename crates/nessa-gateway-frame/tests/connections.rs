use std::sync::{Arc, Mutex};
use std::time::Duration;

use nessa_gateway_frame::testing::{tell_contract, StandInConnection};
use nessa_gateway_frame::{
    ConnectionGone, ConnectionId, ConnectionIds, Event, OnConnection, OnConnections, Opened,
    PerConnection, UntilItEnds,
};
use serde_json::json;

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
        let Opened {
            id,
            organization,
            principal,
            credential: _,
            tell: _,
        } = connection;
        self.heard.lock().unwrap().push((
            id,
            organization.as_str().to_owned(),
            principal.as_str().to_owned(),
        ));
        self.kept.keep(
            id,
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
    let connection = StandInConnection::with_room_for(1, &ConnectionIds::default());
    let _until_it_ends = notes.opened(connection.opened("ana", "acme"));
    assert_eq!(
        *notes.heard.lock().unwrap(),
        [(connection.id(), "acme".to_owned(), "ana".to_owned())]
    );
}

#[test]
fn spec_connwork_009_all_areas() {
    let (first, second) = (Arc::new(Notes::default()), Arc::new(Notes::default()));
    let connection = StandInConnection::with_room_for(1, &ConnectionIds::default());
    let areas = OnConnections::default()
        .and("first", first.clone())
        .and("second", second.clone());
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
    let connection = StandInConnection::with_room_for(1, &ConnectionIds::default());
    let breaks = Arc::new(Breaks { at_the_start: true });
    let _until_it_ends = OnConnections::default()
        .and("breaks", breaks)
        .and("notes", notes.clone())
        .opened(connection.opened("ana", "acme"));
    assert!(notes.kept.find(connection.id()).is_some());
}

#[test]
fn spec_connwork_009_one_breaks_at_the_end() {
    let notes = Arc::new(Notes::default());
    let connection = StandInConnection::with_room_for(1, &ConnectionIds::default());
    let breaks = || {
        Arc::new(Breaks {
            at_the_start: false,
        })
    };
    let until_it_ends = OnConnections::default()
        .and("breaks", breaks())
        .and("breaks too", breaks())
        .and("notes", notes.clone())
        .opened(connection.opened("ana", "acme"));
    drop(until_it_ends);
    assert!(notes.kept.find(connection.id()).is_none());
}

#[tokio::test(start_paused = true)]
async fn spec_connwork_004_a_full_connection_makes_its_area_wait() {
    tell_contract::a_full_connection_makes_its_area_wait(&StandInConnection::with_room_for(
        3,
        &ConnectionIds::default(),
    ))
    .await;
}

#[tokio::test(start_paused = true)]
async fn spec_connwork_008_ends_while_waiting_for_room() {
    tell_contract::ends_while_waiting_for_room(&StandInConnection::with_room_for(
        1,
        &ConnectionIds::default(),
    ))
    .await;
}

#[tokio::test]
async fn spec_connwork_008_told_after_the_end() {
    tell_contract::told_after_the_end(&StandInConnection::with_room_for(
        1,
        &ConnectionIds::default(),
    ))
    .await;
}

#[tokio::test]
async fn a_dropped_stand_in_has_ended() {
    let connection = StandInConnection::with_room_for(1, &ConnectionIds::default());
    let tell = connection.opened("ana", "acme").tell;
    drop(connection);
    let said = Event {
        name: "note.said",
        payload: json!({}),
    };
    assert_eq!(tell.tell(said).await, Err(ConnectionGone));
}

struct LooksBack {
    kept: Arc<PerConnection<LooksBack>>,
    id: ConnectionId,
    found: Arc<Mutex<Option<bool>>>,
}

impl Drop for LooksBack {
    fn drop(&mut self) {
        *self.found.lock().unwrap() = Some(self.kept.find(self.id).is_some());
    }
}

#[test]
fn what_is_kept_may_ask_its_keeper_while_it_goes() {
    let kept = Arc::new(PerConnection::default());
    let id = ConnectionIds::default().next();
    let found = Arc::default();
    let what = LooksBack {
        kept: kept.clone(),
        id,
        found: Arc::clone(&found),
    };
    let until_it_ends = kept.keep(id, what);
    let (told, hears) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        drop(until_it_ends);
        told.send(()).unwrap();
    });
    hears
        .recv_timeout(Duration::from_secs(10))
        .expect("letting go does not wait for itself");
    assert_eq!(*found.lock().unwrap(), Some(false));
}
