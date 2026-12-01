//! Substitute only the two OS operations. The gateway's real ownership and
//! lifetime decisions still run against the same connected pair of addresses.
use super::*;
use tokio::sync::{mpsc, oneshot};

enum Call {
    Dial(SocketAddr, oneshot::Sender<io::Result<ConnectedPeer>>),
    Own(
        u32,
        SocketAddr,
        SocketAddr,
        oneshot::Sender<io::Result<bool>>,
    ),
}

struct Connections(mpsc::UnboundedSender<Call>);

#[async_trait]
impl PreviewConnections for Connections {
    async fn connect(&self, target: SocketAddr) -> io::Result<ConnectedPeer> {
        let (answer, result) = oneshot::channel();
        self.0.send(Call::Dial(target, answer)).ok().unwrap();
        result.await.unwrap()
    }

    async fn held_by(
        &self,
        group: u32,
        service: SocketAddr,
        client: SocketAddr,
    ) -> io::Result<bool> {
        let (answer, result) = oneshot::channel();
        self.0
            .send(Call::Own(group, service, client, answer))
            .ok()
            .unwrap();
        result.await.unwrap()
    }
}

struct Fixture {
    calls: mpsc::UnboundedReceiver<Call>,
    worker: watch::Sender<u32>,
    opening: tokio::task::JoinHandle<Option<Box<dyn PreviewStream>>>,
}

impl Fixture {
    fn start() -> Self {
        let (sender, calls) = mpsc::unbounded_channel();
        let (worker, lifetime) = watch::channel(33);
        let opening =
            tokio::spawn(async move { connect_owned(&Connections(sender), 3000, &lifetime).await });
        Self {
            calls,
            worker,
            opening,
        }
    }

    async fn dial(&mut self, address: &str) -> oneshot::Sender<io::Result<ConnectedPeer>> {
        let Some(Call::Dial(target, answer)) = self.calls.recv().await else {
            panic!("expected a dial")
        };
        assert_eq!(target, address.parse().unwrap());
        answer
    }

    async fn ownership(&mut self) -> oneshot::Sender<io::Result<bool>> {
        let service = "127.0.0.1:3000".parse().unwrap();
        let client = "127.0.0.1:45678".parse().unwrap();
        let (stream, _peer) = tokio::io::duplex(32);
        self.dial("127.0.0.1:3000")
            .await
            .send(Ok(ConnectedPeer {
                service,
                client,
                stream: Box::new(stream),
            }))
            .ok()
            .unwrap();
        let Some(Call::Own(group, target, socket, answer)) = self.calls.recv().await else {
            panic!("expected ownership lookup")
        };
        assert_eq!((group, target, socket), (33, service, client));
        answer
    }
}

#[tokio::test]
async fn only_the_proven_connection_is_returned() {
    let mut fixture = Fixture::start();
    fixture.ownership().await.send(Ok(true)).unwrap();
    assert!(fixture.opening.await.unwrap().is_some());
}

#[tokio::test]
async fn inaccessible_process_table_refuses_the_stream() {
    let mut fixture = Fixture::start();
    fixture
        .ownership()
        .await
        .send(Err(io::ErrorKind::PermissionDenied.into()))
        .unwrap();
    fixture
        .dial("[::1]:3000")
        .await
        .send(Err(io::ErrorKind::ConnectionRefused.into()))
        .ok()
        .unwrap();
    assert!(fixture.opening.await.unwrap().is_none());
}

#[tokio::test(start_paused = true)]
async fn a_socket_never_held_by_the_worker_is_refused() {
    let mut fixture = Fixture::start();
    fixture.ownership().await.send(Ok(false)).unwrap();
    for _ in 1..8 {
        let Some(Call::Own(33, _, _, answer)) = fixture.calls.recv().await else {
            panic!("expected another ownership lookup")
        };
        answer.send(Ok(false)).unwrap();
    }
    fixture
        .dial("[::1]:3000")
        .await
        .send(Err(io::ErrorKind::ConnectionRefused.into()))
        .ok()
        .unwrap();
    assert!(fixture.opening.await.unwrap().is_none());
}

#[tokio::test]
async fn worker_exit_cancels_a_delayed_dial() {
    let mut fixture = Fixture::start();
    let answer = fixture.dial("127.0.0.1:3000").await;
    drop(fixture.worker);
    assert!(fixture.opening.await.unwrap().is_none());
    assert!(answer.is_closed());
}

#[tokio::test]
async fn worker_replacement_invalidates_a_delayed_ownership_result() {
    let mut fixture = Fixture::start();
    let answer = fixture.ownership().await;
    fixture.worker.send_replace(44);
    // The substituted inspector and the lifetime can both be ready together.
    let _ = answer.send(Ok(true));
    assert!(fixture.opening.await.unwrap().is_none());
}
