use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use super::*;
use nessa_auth_ports::application::{ports::AccessError, session::AuthenticatedSession};

use crate::testing::{person, StandInStanding};
use nessa_product_values::{ErrorCode, Method, ProductLane, TimeLimit};

struct Watch;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Never {}

impl ErrorCode for Never {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

impl Method for Watch {
    const NAME: &'static str = "things.watch";
    const CHANGES: bool = false;
    const LANE: ProductLane = ProductLane::Requests;
    const GRANT: Option<&'static str> = None;
    const ANSWERED_WITHIN: TimeLimit = TimeLimit::Always(Duration::from_secs(5));
    type Params = ();
    type Answer = ();
    type Error = Never;
}

#[derive(Default)]
struct Told {
    asked: AtomicUsize,
    let_go: AtomicUsize,
}

struct Packets {
    from: mpsc::UnboundedReceiver<Vec<u8>>,
    told: Arc<Told>,
    stops: watch::Receiver<bool>,
}

impl Drop for Packets {
    fn drop(&mut self) {
        self.told.let_go.fetch_add(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl LiveSource for Packets {
    async fn next(&mut self) -> Option<Vec<u8>> {
        self.told.asked.fetch_add(1, Ordering::SeqCst);
        self.from.recv().await
    }

    fn stopped(&self) -> BoxFuture<'static, ()> {
        let mut stops = self.stops.clone();
        Box::pin(async move { closing(&mut stops).await })
    }
}

struct Page {
    shown: mpsc::UnboundedSender<Vec<u8>>,
    took: mpsc::UnboundedReceiver<()>,
}

#[async_trait]
impl LiveReader for Page {
    async fn send(&mut self, packet: Vec<u8>) -> bool {
        self.shown.send(packet).is_ok()
    }

    async fn took(&mut self) -> bool {
        self.took.recv().await.is_some()
    }
}

struct Scene {
    feeds: Arc<Feeds>,
    closes: watch::Sender<bool>,
    stops: watch::Sender<bool>,
    standing: Arc<StandInStanding>,
    asks: Arc<dyn crate::AskAgain>,
    told: Arc<Told>,
}

struct Running {
    shown: mpsc::UnboundedReceiver<Vec<u8>>,
    took: mpsc::UnboundedSender<()>,
    end: JoinHandle<Option<LiveFeedEnd>>,
}

impl Scene {
    fn new() -> Self {
        let (closes, gateway_closes) = watch::channel(false);
        let standing = Arc::<StandInStanding>::default();
        Self {
            feeds: Feeds::new(gateway_closes),
            closes,
            stops: watch::Sender::new(false),
            asks: standing.clone(),
            standing,
            told: Arc::default(),
        }
    }

    fn open(&self, who: &str) -> Result<(Uuid, mpsc::UnboundedSender<Vec<u8>>), TooManyFeeds> {
        let (packets, from) = mpsc::unbounded_channel();
        let standing = Standing::new(person(who, "home"), self.asks.clone());
        let place = self.feeds.place::<Watch>(standing)?;
        let source = Box::new(Packets {
            from,
            told: self.told.clone(),
            stops: self.stops.subscribe(),
        });
        let ticket = self.feeds.open(place, source);
        Ok((ticket, packets))
    }

    fn run(&self) -> (Running, mpsc::UnboundedSender<Vec<u8>>) {
        let (ticket, packets) = self.open("kai").unwrap();
        let feed = self.feeds.take(ticket).unwrap();
        let (show, shown) = mpsc::unbounded_channel();
        let (took, taken) = mpsc::unbounded_channel();
        let mut page = Page {
            shown: show,
            took: taken,
        };
        let end = tokio::spawn(async move { feed.run(&mut page).await });
        (Running { shown, took, end }, packets)
    }

    fn let_go(&self) -> usize {
        self.told.let_go.load(Ordering::SeqCst)
    }
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(5)).await;
}

#[tokio::test(start_paused = true)]
async fn spec_feed_001_a_ticket_opens_its_feed_once_and_in_time() {
    let scene = Scene::new();
    let (ticket, _packets) = scene.open("kai").unwrap();
    assert!(scene.feeds.take(Uuid::new_v4()).is_none());
    assert!(scene.feeds.take(ticket).is_some());
    assert!(scene.feeds.take(ticket).is_none());
    let (late, _packets) = scene.open("kai").unwrap();
    let let_go = scene.let_go();
    tokio::time::sleep(Duration::from_secs(16)).await;
    assert!(scene.feeds.take(late).is_none());
    assert_eq!(scene.let_go(), let_go + 1);
}

#[tokio::test(start_paused = true)]
async fn spec_feed_002_packets_arrive_whole_and_in_order() {
    let scene = Scene::new();
    let (mut page, packets) = scene.run();
    let sent: Vec<Vec<u8>> = (0..20u8).map(|n| vec![n; usize::from(n) * 1000]).collect();
    for packet in &sent {
        packets.send(packet.clone()).unwrap();
    }
    for packet in &sent {
        assert_eq!(page.shown.recv().await.as_ref(), Some(packet));
        page.took.send(()).unwrap();
    }
}

#[tokio::test(start_paused = true)]
async fn spec_feed_003_three_packets_wait_and_no_more_are_asked_for() {
    let scene = Scene::new();
    let (mut page, packets) = scene.run();
    for n in 0..5 {
        packets.send(vec![n]).unwrap();
    }
    settle().await;
    assert_eq!(page.shown.len(), 3);
    assert_eq!(scene.told.asked.load(Ordering::SeqCst), 3);
    page.took.send(()).unwrap();
    settle().await;
    assert_eq!(page.shown.len(), 4);
    assert_eq!(page.shown.recv().await, Some(vec![0]));
}

#[tokio::test(start_paused = true)]
async fn spec_feed_003_a_reader_that_takes_nothing_is_let_go() {
    let scene = Scene::new();
    let (page, packets) = scene.run();
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert!(!page.end.is_finished());
    packets.send(vec![1]).unwrap();
    tokio::time::sleep(Duration::from_secs(29)).await;
    assert!(!page.end.is_finished());
    assert_eq!(page.end.await.unwrap(), Some(LiveFeedEnd::TooSlow));
    assert_eq!(scene.let_go(), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_feed_004_every_end_is_named_and_lets_the_source_go() {
    let scene = Scene::new();
    let (page, packets) = scene.run();
    drop(packets);
    assert_eq!(page.end.await.unwrap(), Some(LiveFeedEnd::Ended));

    let (page, _packets) = scene.run();
    drop(page.took);
    assert_eq!(page.end.await.unwrap(), None);

    let (page, _packets) = scene.run();
    settle().await;
    scene.standing.is_lost();
    let asked = clock::now();
    assert_eq!(page.end.await.unwrap(), Some(LiveFeedEnd::NotAllowed));
    assert!(clock::now() - asked <= Duration::from_secs(1));
    assert!(scene
        .standing
        .asked()
        .iter()
        .all(|method| *method == "things.watch"));

    let scene_closing = Scene::new();
    let (page, _packets) = scene_closing.run();
    scene_closing.closes.send_replace(true);
    assert_eq!(page.end.await.unwrap(), Some(LiveFeedEnd::Closing));
    assert_eq!((scene.let_go(), scene_closing.let_go()), (3, 1));
}

#[tokio::test(start_paused = true)]
async fn spec_feed_004_a_lost_right_ends_a_feed_whose_reader_is_stuck() {
    struct Stuck;
    #[async_trait]
    impl LiveReader for Stuck {
        async fn send(&mut self, _: Vec<u8>) -> bool {
            std::future::pending().await
        }
        async fn took(&mut self) -> bool {
            std::future::pending().await
        }
    }
    let scene = Scene::new();
    let (ticket, packets) = scene.open("kai").unwrap();
    packets.send(vec![1]).unwrap();
    let feed = scene.feeds.take(ticket).unwrap();
    let end = tokio::spawn(async move { feed.run(&mut Stuck).await });
    settle().await;
    scene.standing.is_lost();
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(end.is_finished());
    assert_eq!(end.await.unwrap(), Some(LiveFeedEnd::NotAllowed));
}

#[tokio::test(start_paused = true)]
async fn spec_feed_005_one_caller_and_everyone_have_a_limit() {
    let scene = Scene::new();
    let mut open = Vec::new();
    for _ in 0..8 {
        open.push(scene.open("kai").unwrap());
    }
    assert_eq!(scene.open("kai").unwrap_err(), TooManyFeeds);
    drop(scene.feeds.take(open[0].0));
    open.push(scene.open("kai").unwrap());
    for who in ["ana", "bo", "cy"] {
        for _ in 0..8 {
            open.push(scene.open(who).unwrap());
        }
    }
    assert_eq!(scene.open("dee").unwrap_err(), TooManyFeeds);
    tokio::time::sleep(Duration::from_secs(16)).await;
    assert!(scene.open("dee").is_ok());
}

#[tokio::test(start_paused = true)]
async fn spec_feed_004_a_source_that_is_stopped_ends_its_feed_though_packets_wait() {
    let scene = Scene::new();
    let (page, packets) = scene.run();
    for n in 0..4 {
        packets.send(vec![n]).unwrap();
    }
    settle().await;
    assert_eq!(page.shown.len(), 3);
    let (waiting, _packets) = scene.open("kai").unwrap();
    let stopped = clock::now();
    scene.stops.send_replace(true);
    assert_eq!(page.end.await.unwrap(), Some(LiveFeedEnd::Ended));
    settle().await;
    assert!(clock::now() - stopped < Duration::from_secs(1));
    assert!(scene.feeds.take(waiting).is_none());
    assert_eq!(scene.let_go(), 2);
}

#[tokio::test(start_paused = true)]
async fn spec_feed_004_a_ticket_that_waits_is_let_go_when_the_gateway_closes() {
    let scene = Scene::new();
    let (ticket, _packets) = scene.open("kai").unwrap();
    scene.closes.send_replace(true);
    settle().await;
    assert!(scene.feeds.take(ticket).is_none());
    assert_eq!(scene.let_go(), 1);
}

#[tokio::test]
async fn spec_feed_004_a_ticket_that_waits_does_not_keep_the_gateways_feeds() {
    let Scene { feeds, told, .. } = {
        let scene = Scene::new();
        scene.open("kai").unwrap();
        scene
    };
    drop(feeds);
    assert_eq!(told.let_go.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn spec_feed_004_closing_is_heard_while_the_right_is_asked() {
    struct Slow;
    #[async_trait]
    impl crate::AskAgain for Slow {
        async fn may_call(
            &self,
            _: &AuthenticatedSession,
            _: &'static str,
        ) -> Result<bool, AccessError> {
            pending().await
        }
        async fn may_reach(&self, _: &'static str, _: &str) -> Result<bool, AccessError> {
            pending().await
        }
    }
    let mut scene = Scene::new();
    scene.asks = Arc::new(Slow);
    let (page, _packets) = scene.run();
    settle().await;
    scene.closes.send_replace(true);
    settle().await;
    assert!(page.end.is_finished());
    assert_eq!(page.end.await.unwrap(), Some(LiveFeedEnd::Closing));
}
