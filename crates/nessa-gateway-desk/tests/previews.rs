use std::io;
use std::net::SocketAddr;
use std::num::NonZeroU16;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_auth::application::session::AuthenticatedSession;
use nessa_gateway_desk::previews::{
    AttachedWorkers, ConnectedPeer, Held, MayPreview, NoPreview, NotShown, PreviewArea,
    PreviewConnections, PreviewStream, Previews, StreamPlace,
};
use nessa_gateway_frame::testing::{connected, person, KeptEnds, StandInGate, StandInWire, Told};
use nessa_gateway_frame::{Happened, LaneSizes, Lanes, NotAdmitted, WayIn};
use nessa_session_view::domain::ConversationId;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;
use uuid::Uuid;

const CHAT: &str = "0b8f0a1e-6f0f-4c59-9d3a-1f2e3d4c5b6a";

struct Standing(AtomicBool);

#[async_trait]
impl MayPreview for Standing {
    async fn still(&self, _: &AuthenticatedSession) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

struct Workers(Mutex<Option<watch::Sender<u32>>>);

#[async_trait]
impl AttachedWorkers for Workers {
    async fn of(
        &self,
        _: &AuthenticatedSession,
        _: &ConversationId,
    ) -> Option<watch::Receiver<u32>> {
        self.0
            .lock()
            .unwrap()
            .as_ref()
            .map(watch::Sender::subscribe)
    }
}

struct Service {
    says: &'static [u8],
    owned: bool,
}

#[async_trait]
impl PreviewConnections for Service {
    async fn connect(&self, target: SocketAddr) -> io::Result<ConnectedPeer> {
        let (ours, mut theirs) = tokio::io::duplex(256);
        let says = self.says;
        tokio::spawn(async move {
            let mut asked = [0; 256];
            while let Ok(read) = theirs.read(&mut asked).await {
                if read == 0 || theirs.write_all(says).await.is_err() {
                    return;
                }
            }
        });
        Ok(ConnectedPeer {
            stream: Box::new(ours),
            service: target,
            client: "127.0.0.1:45678".parse().unwrap(),
        })
    }

    async fn held_by(&self, _: u32, _: SocketAddr, _: SocketAddr) -> io::Result<bool> {
        Ok(self.owned)
    }
}

struct Setup {
    previews: Arc<Previews>,
    standing: Arc<Standing>,
    workers: Arc<Workers>,
    gateway_closes: watch::Sender<bool>,
}

fn setup() -> Setup {
    with(Service {
        says: b"HTTP/1.1 200 OK\r\n\r\n",
        owned: true,
    })
}

fn with(service: Service) -> Setup {
    let standing = Arc::new(Standing(AtomicBool::new(true)));
    let workers = Arc::new(Workers(Mutex::new(Some(watch::Sender::new(33)))));
    let gateway_closes = watch::Sender::new(false);
    Setup {
        previews: Previews::new(
            standing.clone(),
            workers.clone(),
            Arc::new(service),
            gateway_closes.subscribe(),
        ),
        standing,
        workers,
        gateway_closes,
    }
}

impl Setup {
    async fn open(&self) -> Result<Uuid, NoPreview> {
        let session = connected(person("ada", "acme")).session;
        let chat = ConversationId::new(CHAT).unwrap();
        let port = NonZeroU16::new(3000).unwrap();
        self.previews.open(&session, chat, port).await
    }

    async fn held(&self) -> (Uuid, Held) {
        let ticket = self.open().await.unwrap();
        (ticket, self.previews.hold(ticket).await.ok().unwrap())
    }

    async fn connect(
        &self,
        ticket: Uuid,
    ) -> Result<(Box<dyn PreviewStream>, StreamPlace), NotShown> {
        self.previews.connect(ticket).await
    }

    async fn refused(&self, ticket: Uuid) -> NotShown {
        self.connect(ticket)
            .await
            .err()
            .expect("the preview is over")
    }

    async fn ask(&self, gate: &StandInGate, params: Value) -> Told {
        let area = PreviewArea::new(self.previews.clone());
        let way_in = WayIn::new(area.routes(), StandInWire::default());
        let lanes = Lanes::new(LaneSizes {
            requests: 1,
            controls: 1,
            record_reads: 1,
            upload_begins: 1,
            artifact_reads: 1,
            change_reads: 1,
            deletions: 1,
        });
        let request = way_in
            .request(
                "preview.open",
                "frame".into(),
                params,
                connected(person("ada", "acme")),
                Arc::new(KeptEnds::default()),
            )
            .expect("the area answers the method");
        let Ok(admitted) = way_in.admit(&lanes, request) else {
            panic!("a place is free");
        };
        way_in.answer(admitted, gate).await
    }
}

fn of(port: u64) -> Value {
    json!({ "conversationId": CHAT, "port": port })
}

async fn settle() {
    for _ in 0..16 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_ticket_reaches_the_service_once_it_is_held() {
    let setup = setup();
    let Told::Answer(answer) = setup.ask(&StandInGate::default(), of(3000)).await else {
        panic!("the preview was refused");
    };
    let answer = serde_json::to_value(answer).unwrap();
    let ticket = Uuid::parse_str(answer["ticket"].as_str().unwrap()).unwrap();
    assert_eq!(setup.refused(ticket).await, NotShown::OutOfTurn);

    let _held = setup.previews.hold(ticket).await.ok().unwrap();
    let again = setup.previews.hold(ticket).await.err();
    assert_eq!(again, Some(NotShown::OutOfTurn));
    let (mut stream, _place) = setup.connect(ticket).await.ok().unwrap();
    stream.write_all(b"GET /").await.unwrap();
    let mut said = [0; 8];
    stream.read_exact(&mut said).await.unwrap();
    assert_eq!(&said, b"HTTP/1.1");
    assert_eq!(setup.refused(Uuid::new_v4()).await, NotShown::NoSuchTicket);
}

#[tokio::test(start_paused = true)]
async fn each_refusal_has_its_own_code_and_opens_nothing() {
    let mut refusing = StandInGate::default();
    refusing.refuses = Some(NotAdmitted { code: "forbidden" });
    let admits = StandInGate::default();
    let no_worker = setup();
    *no_worker.workers.0.lock().unwrap() = None;
    let not_http = with(Service {
        says: b"SSH-2.0-x",
        owned: true,
    });
    let somebody_elses = with(Service {
        says: b"HTTP/1.1 200 OK\r\n\r\n",
        owned: false,
    });
    let silent = with(Service {
        says: b"",
        owned: true,
    });
    let fine = setup();
    let not_a_chat = json!({ "conversationId": "x", "port": 3000 });
    for (setup, gate, params, code) in [
        (&fine, &refusing, of(3000), "forbidden"),
        (&fine, &admits, of(0), "invalid_request"),
        (&fine, &admits, of(65_536), "invalid_request"),
        (&fine, &admits, not_a_chat, "invalid_request"),
        (&no_worker, &admits, of(3000), "preview_unavailable"),
        (&not_http, &admits, of(3000), "preview_service_unavailable"),
        (&silent, &admits, of(3000), "preview_service_unavailable"),
        (
            &somebody_elses,
            &admits,
            of(3000),
            "preview_service_unavailable",
        ),
    ] {
        let Told::Refusal(refusal) = setup.ask(gate, params).await else {
            panic!("{code} was let in");
        };
        assert_eq!((refusal.code, refusal.happened), (code, Happened::No));
    }
}

#[tokio::test(start_paused = true)]
async fn one_worker_has_twelve_previews_and_the_gateway_thirty_two() {
    let setup = setup();
    let mut earlier = Vec::new();
    for (worker, opened) in [(1, 12), (2, 12), (3, 8)] {
        let attached = watch::Sender::new(worker);
        earlier.push(setup.workers.0.lock().unwrap().replace(attached));
        for _ in 0..opened {
            setup.open().await.unwrap();
        }
        let one_more = setup.ask(&StandInGate::default(), of(3000)).await;
        let Told::Refusal(refusal) = one_more else {
            panic!("one more of worker {worker} was let in");
        };
        assert_eq!(refusal.code, "preview_limit");
    }
}

#[tokio::test(start_paused = true)]
async fn one_preview_has_sixteen_streams_at_once() {
    let setup = setup();
    let (ticket, _held) = setup.held().await;
    let mut streams = Vec::new();
    for _ in 0..16 {
        streams.push(setup.connect(ticket).await.ok().unwrap());
    }
    assert_eq!(setup.refused(ticket).await, NotShown::TooManyStreams);
    streams.pop();
    assert!(setup.connect(ticket).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn a_ticket_nobody_holds_ends_after_fifteen_seconds() {
    let setup = setup();
    let ticket = setup.open().await.unwrap();
    tokio::time::sleep(Duration::from_secs(16)).await;
    let late = setup.previews.hold(ticket).await.err();
    assert_eq!(late, Some(NotShown::NoSuchTicket));

    let (ticket, _held) = setup.held().await;
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert!(setup.connect(ticket).await.is_ok());
}

#[tokio::test(start_paused = true)]
async fn whatever_ends_a_preview_ends_its_streams() {
    type Ends = fn(&Setup, Held) -> Option<Held>;
    let ways: [(&str, Ends); 5] = [
        ("the window lets go", |_, held| {
            drop(held);
            None
        }),
        ("the worker is replaced", |setup, held| {
            let workers = setup.workers.0.lock().unwrap();
            workers.as_ref().unwrap().send_replace(44);
            Some(held)
        }),
        ("the worker is gone", |setup, held| {
            setup.workers.0.lock().unwrap().take();
            Some(held)
        }),
        ("the person may not any more", |setup, held| {
            setup.standing.0.store(false, Ordering::SeqCst);
            Some(held)
        }),
        ("the gateway closes", |setup, held| {
            setup.gateway_closes.send_replace(true);
            Some(held)
        }),
    ];
    for (why, end) in ways {
        let setup = setup();
        let (ticket, held) = setup.held().await;
        let (_stream, mut place) = setup.connect(ticket).await.ok().unwrap();
        settle().await;
        let held = end(&setup, held);
        let ended = tokio::time::timeout(Duration::from_secs(3), place.ends()).await;
        assert!(ended.is_ok(), "{why}");
        if let Some(held) = held {
            let told = tokio::time::timeout(Duration::from_secs(3), held.closed()).await;
            assert!(told.is_ok(), "{why}");
        }
        settle().await;
        assert_eq!(setup.refused(ticket).await, NotShown::NoSuchTicket, "{why}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_person_who_may_not_any_more_is_refused_at_once() {
    let setup = setup();
    let (ticket, _held) = setup.held().await;
    settle().await;
    setup.standing.0.store(false, Ordering::SeqCst);
    assert_eq!(setup.refused(ticket).await, NotShown::NotAllowed);
}
