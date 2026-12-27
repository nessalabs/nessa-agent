use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use nessa_browser_sessions::served_origin::ServedOrigin;
use nessa_contract_machines::methods::SimulatorsWatch;
use nessa_gateway_frame::{
    testing::{person, StandInStanding},
    Feeds, LiveSource, Standing,
};
use nessa_gateway_live::live_route;
use tokio::sync::watch;
use tokio_tungstenite::{
    connect_async,
    tungstenite::{client::IntoClientRequest, Error, Message as Told},
    MaybeTlsStream, WebSocketStream,
};

const SAID_WITHIN: Duration = Duration::from_millis(300);

type Reader = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

struct Numbers {
    next: u8,
    last: u8,
    waits: bool,
}

#[async_trait]
impl LiveSource for Numbers {
    async fn next(&mut self) -> Option<Vec<u8>> {
        if self.next == self.last {
            if self.waits {
                std::future::pending::<()>().await;
            }
            return None;
        }
        self.next += 1;
        Some(vec![self.next; 300_000])
    }
}

struct Served {
    feeds: Arc<Feeds>,
    closes: watch::Sender<bool>,
    rights: Arc<StandInStanding>,
    address: String,
}

async fn served() -> Served {
    let (closes, gateway_closes) = watch::channel(false);
    let feeds = Feeds::new(gateway_closes);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("ws://{}/live", listener.local_addr().unwrap());
    let route = live_route(feeds.clone(), ServedOrigin::Loopback, SAID_WITHIN);
    tokio::spawn(async move { axum::serve(listener, route).await.unwrap() });
    Served {
        feeds,
        closes,
        rights: Arc::default(),
        address,
    }
}

impl Served {
    fn ticket(&self, last: u8, waits: bool) -> String {
        let standing = Standing::new(person("kai", "home"), self.rights.clone());
        let Ok(place) = self.feeds.place::<SimulatorsWatch>(standing) else {
            panic!("there is no place");
        };
        let source = Numbers {
            next: 0,
            last,
            waits,
        };
        self.feeds.open(place, Box::new(source)).to_string()
    }

    async fn reads(&self, first: &str) -> Reader {
        let (mut reader, _) = connect_async(&self.address).await.unwrap();
        reader.send(Told::text(first)).await.unwrap();
        reader
    }
}

async fn heard(reader: &mut Reader) -> Told {
    let next = tokio::time::timeout(Duration::from_secs(10), reader.next());
    next.await.unwrap().unwrap().unwrap()
}

async fn why(reader: &mut Reader) -> String {
    match heard(reader).await {
        Told::Close(Some(last)) => {
            assert_eq!(u16::from(last.code), 4000);
            last.reason.to_string()
        }
        other => panic!("{} bytes came instead of an end", other.len()),
    }
}

#[tokio::test]
async fn spec_feed_001_only_an_unused_ticket_opens_a_feed() {
    let served = served().await;
    let ticket = served.ticket(1, true);
    let mut reader = served.reads(&ticket).await;
    assert_eq!(heard(&mut reader).await.len(), 300_000);
    for wrong in [
        ticket.as_str(),
        "nothing",
        "00000000-0000-4000-8000-000000000000",
    ] {
        assert_eq!(why(&mut served.reads(wrong).await).await, "not_found");
    }
}

#[tokio::test]
async fn spec_feed_002_packets_reach_the_reader_whole_until_the_source_ends() {
    let served = served().await;
    let mut reader = served.reads(&served.ticket(6, false)).await;
    for number in 1..=6 {
        assert_eq!(
            heard(&mut reader).await,
            Told::binary(vec![number; 300_000])
        );
        reader.send(Told::text("took")).await.unwrap();
    }
    assert_eq!(why(&mut reader).await, "ended");
}

#[tokio::test]
async fn spec_feed_003_a_fourth_packet_waits_until_one_is_taken() {
    let served = served().await;
    let mut reader = served.reads(&served.ticket(9, false)).await;
    for _ in 0..3 {
        heard(&mut reader).await;
    }
    let more = tokio::time::timeout(Duration::from_millis(200), reader.next());
    assert!(more.await.is_err());
    reader.send(Told::text("took")).await.unwrap();
    assert_eq!(heard(&mut reader).await, Told::binary(vec![4; 300_000]));
}

#[tokio::test]
async fn spec_feed_004_a_feed_ends_when_the_right_is_taken_and_when_the_gateway_closes() {
    let served = served().await;
    let mut reader = served.reads(&served.ticket(1, true)).await;
    heard(&mut reader).await;
    served.rights.is_lost();
    assert_eq!(why(&mut reader).await, "not_allowed");
    let served = self::served().await;
    let mut reader = served.reads(&served.ticket(1, true)).await;
    heard(&mut reader).await;
    served.closes.send_replace(true);
    assert_eq!(why(&mut reader).await, "closing");
}

#[tokio::test]
async fn spec_feed_006_a_page_from_elsewhere_opens_no_feed() {
    let served = served().await;
    let mut asked = served.address.as_str().into_client_request().unwrap();
    asked
        .headers_mut()
        .insert("origin", "https://elsewhere.example".parse().unwrap());
    let Err(Error::Http(refused)) = connect_async(asked).await else {
        panic!("it was opened");
    };
    assert_eq!(refused.status(), 403);
}

#[tokio::test]
async fn spec_feed_001_one_that_says_nothing_is_let_go() {
    let served = served().await;
    let (mut reader, _) = connect_async(&served.address).await.unwrap();
    assert_eq!(why(&mut reader).await, "not_found");
}
