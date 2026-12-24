use async_trait::async_trait;
use nessa_contract_people::methods::{
    GroupsList, GroupsListError, GroupsListMembers, GroupsListMembersError,
};
use nessa_contract_people::shapes::{
    GroupsListMembersParams, GroupsListMembersResult, GroupsListResult,
};
use nessa_gateway_frame::testing::{tell_contract, LiveConnection};
use nessa_gateway_frame::{
    Caller, ConnectionId, Event, Handle, OnConnection, OnConnections, Opened, Refused, Routes,
    Tell, UntilItEnds,
};
use nessa_product_values::NoParams;
use tokio::sync::Notify;

use super::*;

const NOTE: &str = "note.said";

#[derive(Default)]
struct Area {
    opened: std::sync::Mutex<Vec<Opened>>,
    asked_by: std::sync::Mutex<Vec<(ConnectionId, Option<String>)>>,
    ended: Arc<Notify>,
    holding: Notify,
}

struct SaysItEnded(Arc<Notify>);

impl Drop for SaysItEnded {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}

impl OnConnection for Area {
    fn opened(&self, connection: Opened) -> UntilItEnds {
        self.opened.lock().unwrap().push(connection);
        Box::new(SaysItEnded(self.ended.clone()))
    }
}

#[async_trait]
impl Handle<GroupsList> for Area {
    async fn handle(
        &self,
        caller: &Caller,
        _: NoParams,
    ) -> Result<GroupsListResult, Refused<GroupsListError>> {
        let client = caller.client().map(str::to_owned);
        let asked = (caller.connection(), client);
        self.asked_by.lock().unwrap().push(asked);
        Ok(GroupsListResult {
            revision: 1,
            items: vec![],
        })
    }
}

#[async_trait]
impl Handle<GroupsListMembers> for Area {
    async fn handle(
        &self,
        _: &Caller,
        _: GroupsListMembersParams,
    ) -> Result<GroupsListMembersResult, Refused<GroupsListMembersError>> {
        let tell = self.opened.lock().unwrap()[0].tell.clone();
        self.holding.notify_one();
        std::future::pending::<()>().await;
        drop(tell);
        unreachable!()
    }
}

struct Connected {
    area: Arc<Area>,
    tell: Arc<dyn Tell>,
    peer: tokio::sync::Mutex<Option<TestPeer>>,
    stalled: std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
    task: tokio::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
}

async fn connect(role: MembershipRole) -> Connected {
    let (state, _) = fixture(role);
    let area = Arc::new(Area::default());
    let state = state
        .with_areas(
            Routes::new()
                .on::<GroupsList, _>(&area)
                .on::<GroupsListMembers, _>(&area),
        )
        .with_connection_work(OnConnections::default().and("notes", area.clone()));
    let session = authenticate(&state).await;
    let (stalled, gate) = tokio::sync::oneshot::channel();
    let (socket, peer) = test_socket(Some(gate));
    let task = tokio::spawn(run_authenticated(socket, state, session));
    let tell = timeout(Duration::from_secs(10), async {
        loop {
            if let Some(opened) = area.opened.lock().unwrap().first() {
                return opened.tell.clone();
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the area hears of the connection");
    Connected {
        area,
        tell,
        peer: tokio::sync::Mutex::new(Some(peer)),
        stalled: std::sync::Mutex::new(Some(stalled)),
        task: tokio::sync::Mutex::new(Some(task)),
    }
}

impl Connected {
    async fn ask(&self, method: &str, params: Value) {
        let ask = json!({ "type": "req", "id": "1", "method": method, "params": params });
        let sent = Message::Text(ask.to_string().into());
        let peer = self.peer.lock().await;
        peer.as_ref().unwrap().input.send(Ok(sent)).unwrap();
    }

    fn flows(&self) {
        if let Some(stalled) = self.stalled.lock().unwrap().take() {
            let _ = stalled.send(());
        }
    }

    async fn next(&self) -> Option<Value> {
        self.flows();
        let mut peer = self.peer.lock().await;
        let next = peer.as_mut()?.output.recv();
        match timeout(Duration::from_secs(10), next).await.ok()?? {
            Message::Text(text) => serde_json::from_str(&text).ok(),
            _ => None,
        }
    }
}

#[async_trait]
impl LiveConnection for Connected {
    fn tell(&self) -> Arc<dyn Tell> {
        self.tell.clone()
    }

    async fn write(&self) -> Option<Event> {
        loop {
            let mut message = self.next().await?;
            if message["event"] == NOTE {
                return Some(Event {
                    name: NOTE,
                    payload: message["payload"].take(),
                });
            }
        }
    }

    async fn end(&self) {
        let ended = self.area.ended.clone();
        let peer = self.peer.lock().await.take();
        let TestPeer { input, output, .. } = peer.expect("one end");
        drop(input);
        ended.notified().await;
        self.flows();
        drop(output);
        let task = self.task.lock().await.take().expect("one end");
        timeout(Duration::from_secs(10), task)
            .await
            .expect("the socket lets go")
            .unwrap();
    }
}

#[tokio::test]
async fn spec_connwork_004_a_slow_window_makes_its_area_wait() {
    let connection = connect(MembershipRole::Admin).await;
    tell_contract::a_full_connection_makes_its_area_wait(&connection).await;
}

#[tokio::test]
async fn spec_connwork_008_a_window_that_goes_while_an_area_waits() {
    let connection = connect(MembershipRole::Admin).await;
    tell_contract::ends_while_waiting_for_room(&connection).await;
}

#[tokio::test]
async fn spec_connwork_008_a_window_that_has_gone_is_told_nothing() {
    let connection = connect(MembershipRole::Admin).await;
    tell_contract::told_after_the_end(&connection).await;
}

#[tokio::test]
async fn spec_connwork_009_the_id_it_heard_of() {
    let connection = connect(MembershipRole::Admin).await;
    connection.ask("groups.list", json!({})).await;
    loop {
        let message = connection.next().await.expect("an answer");
        if message["groupId"] == "1" {
            assert_eq!(message["ok"], true, "{message}");
            break;
        }
    }
    let heard = connection.area.opened.lock().unwrap()[0].id;
    let asked_by = connection.area.asked_by.lock().unwrap();
    assert_eq!(asked_by.len(), 1);
    assert_eq!(asked_by[0].0, heard);
    assert!(asked_by[0].1.is_some());
}

#[tokio::test]
async fn spec_connwork_008_closes_while_a_handler_holds() {
    let connection = connect(MembershipRole::Admin).await;
    let params = json!({ "groupId": "group" });
    connection.ask("groups.listMembers", params).await;
    timeout(Duration::from_secs(10), connection.area.holding.notified())
        .await
        .expect("the handler runs");
    connection.end().await;
}

#[tokio::test]
async fn spec_connwork_011_events_leave_room_for_answers() {
    let (state, _) = fixture(MembershipRole::Member);
    let session = authenticate(&state).await;
    let area = Arc::new(Area::default());
    let work = connection_work::ConnectionWork::of(
        OnConnections::default()
            .and("notes", area.clone())
            .and("more notes", area.clone()),
    );
    let (lane, mut queue) = mpsc::channel(16);
    let _open = work.open(work.next(), &session, lane.downgrade());
    let tells: Vec<_> = area
        .opened
        .lock()
        .unwrap()
        .iter()
        .map(|one| one.tell.clone())
        .collect();
    for tell in tells.iter().cycle().take(8) {
        let tell = tell.clone();
        let event = Event {
            name: NOTE,
            payload: json!({}),
        };
        tokio::spawn(async move { tell.tell(event).await });
    }
    for _ in 0..8 {
        for _ in 0..64 {
            tokio::task::yield_now().await;
        }
        assert!(
            queue.len() <= crate::product::operational_limits::EVENT_SLOTS,
            "{} wait",
            queue.len()
        );
        drop(queue.recv().await.unwrap());
    }
}
