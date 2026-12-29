use std::collections::BTreeSet;
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Bytes;
use axum::http::{HeaderMap, StatusCode};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use nessa_contract_desk::methods::{LocalPagesRead, LocalPagesRequest};
use nessa_gateway_desk::{LocalPagesArea, NoPlace, StartsIn, TerminalPlaces};
use nessa_gateway_frame::testing::{ask, owner_on, person, Happened, Said, StandInConnection};
use nessa_gateway_frame::{Caller, ConnectionIds, OnConnection, UntilItEnds};
#[cfg(unix)]
use nessa_local_pages::ThisProcess;
use nessa_local_pages::{
    LocalPages, LoopbackPages, NoAnswer, OwnPorts, PageAnswer, PageRequest, LONGEST_BODY,
};
use nessa_timer::clock;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const PROJECT: &str = "default";
const PLAIN: &[u8] = b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nhi";

struct Projects;

#[async_trait]
impl TerminalPlaces for Projects {
    async fn folder(&self, _: &Caller, _: &str, starts_in: StartsIn) -> Result<PathBuf, NoPlace> {
        match starts_in {
            StartsIn::Channel(Some(project)) if project == PROJECT => Ok(PathBuf::from("/")),
            _ => Err(NoPlace::ChannelNotFound),
        }
    }
}

struct Listening(Option<BTreeSet<u16>>);

impl OwnPorts for Listening {
    fn listening(&self) -> io::Result<BTreeSet<u16>> {
        self.0.clone().ok_or_else(|| io::Error::other("no list"))
    }
}

struct Page {
    port: u16,
    heard: Arc<Mutex<Vec<String>>>,
}

impl Page {
    fn heard(&self) -> Vec<String> {
        self.heard.lock().unwrap().clone()
    }
}

async fn page(says: impl Into<Vec<u8>>) -> Page {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    page_on(listener, says, false)
}

fn page_on(listener: TcpListener, says: impl Into<Vec<u8>>, stays: bool) -> Page {
    let port = listener.local_addr().unwrap().port();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let (says, hears) = (says.into(), heard.clone());
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let asked = head(&mut stream).await;
            hears.lock().unwrap().push(asked);
            let _ = stream.write_all(&says).await;
            if stays {
                std::future::pending::<()>().await;
            }
        }
    });
    Page { port, heard }
}

async fn head(stream: &mut TcpStream) -> String {
    let mut read = Vec::new();
    while !read.windows(4).any(|end| end == b"\r\n\r\n") {
        let mut some = [0; 1024];
        match stream.read(&mut some).await {
            Ok(0) | Err(_) => break,
            Ok(length) => read.extend_from_slice(&some[..length]),
        }
    }
    String::from_utf8(read).unwrap()
}

struct Desk {
    area: Arc<LocalPagesArea>,
    phone: StandInConnection,
    until_it_ends: Option<UntilItEnds>,
    ids: ConnectionIds,
}

fn desk() -> Desk {
    with(LoopbackPages::new(Arc::new(Listening(Some(
        BTreeSet::new(),
    )))))
}

fn with(pages: impl LocalPages + 'static) -> Desk {
    let area = LocalPagesArea::new(Arc::new(pages), Arc::new(Projects));
    let ids = ConnectionIds::default();
    let phone = StandInConnection::with_room_for(1, &ids);
    let until_it_ends = Some(area.opened(phone.opened("ada", "acme")));
    Desk {
        area,
        phone,
        until_it_ends,
        ids,
    }
}

impl Desk {
    async fn request(&self, port: u16, more: Value) -> Result<Value, Said> {
        self.request_on(&self.phone, port, more).await
    }

    async fn request_on(
        &self,
        phone: &StandInConnection,
        port: u16,
        more: Value,
    ) -> Result<Value, Said> {
        let mut params = json!({
            "requestId": "ask-1", "projectId": PROJECT, "port": port, "method": "GET", "path": "/", "headers": [],
        });
        let more = more.as_object().unwrap().clone();
        params.as_object_mut().unwrap().extend(more);
        let caller = owner_on(phone, person("ada", "acme"));
        ask::<LocalPagesRequest>(&*self.area, &caller, params).await
    }

    async fn page(&self, port: u16) -> Value {
        self.request(port, json!({})).await.unwrap()
    }

    async fn refusal(&self, port: u16) -> (Happened, &'static str) {
        let (happened, code, _) = self.request(port, json!({})).await.unwrap_err();
        (happened, code)
    }

    async fn read(&self, from: &StandInConnection, answer: &Value, at: u64) -> Result<Value, Said> {
        let caller = owner_on(from, person("ada", "acme"));
        let params = json!({ "answerId": answer["answerId"], "offset": at });
        ask::<LocalPagesRead>(&*self.area, &caller, params).await
    }
}

fn body(answer: &Value) -> Vec<u8> {
    STANDARD.decode(answer["body"].as_str().unwrap()).unwrap()
}

fn header<'a>(answer: &'a Value, name: &str) -> Option<&'a str> {
    let headers = answer["headers"].as_array().unwrap();
    let found = headers.iter().find(|header| header["name"] == name)?;
    found["value"].as_str()
}

fn long(status: &str, length: usize) -> Vec<u8> {
    let mut says = format!("HTTP/1.1 {status}\r\ncontent-length: {length}\r\n\r\n").into_bytes();
    says.extend((0..length).map(|at| at as u8));
    says
}

#[tokio::test]
async fn spec_localpages_001_a_page_answers() {
    let page = page(PLAIN).await;
    let answer = desk().page(page.port).await;
    assert_eq!(answer["status"], 200);
    assert_eq!(answer["size"], 2);
    assert_eq!(answer["truncated"], false);
    assert_eq!(answer.get("answerId"), None);
    assert_eq!(body(&answer), b"hi");
    let heard = page.heard();
    let expected = format!("host: localhost:{}\r\n", page.port);
    assert!(heard[0].starts_with("GET / HTTP/1.1\r\n"));
    assert!(heard[0].contains(&expected));
}

#[tokio::test]
async fn spec_localpages_001_only_on_the_second_address() {
    let Ok(listener) = TcpListener::bind((Ipv6Addr::LOCALHOST, 0)).await else {
        eprintln!("this computer has no ::1");
        return;
    };
    let page = page_on(listener, PLAIN, false);
    assert_eq!(body(&desk().page(page.port).await), b"hi");
}

#[tokio::test]
async fn spec_localpages_001_a_path_that_names_another_computer() {
    let page = page(PLAIN).await;
    let desk = desk();
    let path = json!({ "path": "//example.com/a?b=c" });
    desk.request(page.port, path).await.unwrap();
    assert!(page.heard()[0].starts_with("GET //example.com/a?b=c HTTP/1.1\r\n"));
    for id in ["", &"i".repeat(257)] {
        let refused = desk.request(page.port, json!({ "requestId": id })).await;
        assert_eq!(refused.unwrap_err().1, "invalid_request");
    }
    for path in ["http://example.com/", "@example.com"] {
        let refused = desk.request(page.port, json!({ "path": path })).await;
        assert_eq!(refused.unwrap_err().1, "invalid_request");
    }
    assert_eq!(page.heard().len(), 1);
}

#[tokio::test]
async fn spec_localpages_002_a_port_of_the_gateway() {
    let page = page(PLAIN).await;
    let own = Listening(Some(BTreeSet::from([page.port])));
    let refused = with(LoopbackPages::new(Arc::new(own)))
        .refusal(page.port)
        .await;
    assert_eq!(refused, (Happened::Nothing, "local_page_port_refused"));
    assert!(page.heard().is_empty());
}

struct ListensLater(AtomicBool, u16);

impl OwnPorts for ListensLater {
    fn listening(&self) -> io::Result<BTreeSet<u16>> {
        let later = self.0.swap(true, Ordering::SeqCst);
        Ok(later.then_some(self.1).into_iter().collect())
    }
}

#[tokio::test]
async fn spec_localpages_002_a_port_taken_while_connecting() {
    let page = page(PLAIN).await;
    let own = ListensLater(AtomicBool::new(false), page.port);
    let refused = with(LoopbackPages::new(Arc::new(own)))
        .refusal(page.port)
        .await;
    assert_eq!(refused, (Happened::Nothing, "local_page_port_refused"));
    assert!(page.heard().iter().all(String::is_empty));
}

#[tokio::test]
async fn spec_localpages_002_own_ports_unknown() {
    let page = page(PLAIN).await;
    let refused = with(LoopbackPages::new(Arc::new(Listening(None))))
        .refusal(page.port)
        .await;
    assert_eq!(refused, (Happened::Nothing, "unavailable"));
    assert!(page.heard().is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn spec_localpages_002_what_this_process_listens_on() {
    let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let everywhere = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).await.unwrap();
    let port = |listener: &TcpListener| listener.local_addr().unwrap().port();
    let client = TcpStream::connect(v4.local_addr().unwrap()).await.unwrap();
    let listening = ThisProcess.listening().unwrap();
    assert!(listening.contains(&port(&v4)));
    assert!(listening.contains(&port(&everywhere)));
    assert!(!listening.contains(&client.local_addr().unwrap().port()));
    let refused = with(LoopbackPages::new(Arc::new(ThisProcess)))
        .refusal(port(&everywhere))
        .await;
    assert_eq!(refused, (Happened::Nothing, "local_page_port_refused"));
    let closed = port(&v4);
    drop(v4);
    assert!(!ThisProcess.listening().unwrap().contains(&closed));
}

#[tokio::test]
async fn spec_localpages_003_a_redirect() {
    let elsewhere = page(PLAIN).await;
    let says = format!(
        "HTTP/1.1 302 Found\r\nlocation: http://127.0.0.1:{}/\r\ncontent-length: 0\r\n\r\n",
        elsewhere.port
    );
    let page = page(says).await;
    let answer = desk().page(page.port).await;
    assert_eq!(answer["status"], 302);
    assert!(header(&answer, "location").is_some());
    assert!(elsewhere.heard().is_empty());
}

#[tokio::test]
async fn spec_localpages_003_headers_of_one_connection() {
    let says = "HTTP/1.1 200 OK\r\nconnection: x-hop\r\nx-hop: 1\r\nx-kept: 2\r\n\
        transfer-encoding: chunked\r\n\r\n2\r\nhi\r\n0\r\n\r\n";
    let page = page(says).await;
    let headers = json!({ "headers": [
        { "name": "Connection", "value": "x-mine" }, { "name": "x-mine", "value": "1" },
        { "name": "Upgrade", "value": "websocket" }, { "name": "x-theirs", "value": "1" },
    ] });
    let answer = desk().request(page.port, headers).await.unwrap();
    assert_eq!(body(&answer), b"hi");
    assert_eq!(header(&answer, "x-kept"), Some("2"));
    for dropped in ["connection", "x-hop", "transfer-encoding"] {
        assert_eq!(header(&answer, dropped), None);
    }
    let heard = page.heard().remove(0);
    assert!(heard.contains("x-theirs: 1\r\n"));
    assert!(!heard.contains("x-mine") && !heard.contains("upgrade"));
}

#[tokio::test]
async fn spec_localpages_004_a_project_the_caller_may_not_use() {
    let page = page(PLAIN).await;
    let other = json!({ "projectId": "somebody-elses" });
    let refused = desk().request(page.port, other).await.unwrap_err();
    assert_eq!(
        (refused.0, refused.1),
        (Happened::Nothing, "project_not_found")
    );
    assert!(page.heard().is_empty());
}

#[tokio::test]
async fn spec_localpages_005_a_body_that_is_too_long() {
    let page = page(long("200 OK", LONGEST_BODY + 1)).await;
    let answer = desk().page(page.port).await;
    assert_eq!(answer["size"], LONGEST_BODY);
    assert_eq!(answer["truncated"], true);
}

#[tokio::test]
async fn spec_localpages_005_a_stream_of_events() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let says =
        "HTTP/1.1 200 OK\r\ncontent-type: Text/Event-Stream; charset=utf-8\r\n\r\ndata: 1\n\n";
    let page = page_on(listener, says, true);
    let answer = desk().page(page.port).await;
    assert_eq!(
        (&answer["size"], &answer["truncated"]),
        (&json!(0), &json!(true))
    );
}

#[tokio::test]
async fn spec_localpages_006_nothing_there() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let refused = desk().refusal(port).await;
    assert_eq!(refused, (Happened::Nothing, "local_page_unreachable"));
}

#[tokio::test]
async fn spec_localpages_006_heard_and_not_answered() {
    let broken = (Happened::Unknown, "local_page_unreachable");
    let cut = "HTTP/1.1 200 OK\r\ncontent-length: 9\r\n\r\nhi";
    let large = format!("HTTP/1.1 200 OK\r\nx: {}\r\n\r\n", "a".repeat(20 * 1024));
    for says in ["", "SSH-2.0-OpenSSH_9.6\r\n", cut, &large] {
        let page = page(says).await;
        assert_eq!(desk().refusal(page.port).await, broken, "{says:.40}");
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let page = page_on(listener, "", true);
    let own = Arc::new(Listening(Some(BTreeSet::new())));
    let desk = with(LoopbackPages::within(own, Duration::from_millis(50)));
    let late = (Happened::Unknown, "local_page_timeout");
    assert_eq!(desk.refusal(page.port).await, late);
}

#[tokio::test]
async fn spec_localpages_007_in_parts() {
    const LENGTH: usize = 200_000;
    let page = page(long("404 Not Found", LENGTH)).await;
    let desk = desk();
    let answer = desk.page(page.port).await;
    assert_eq!(
        (&answer["status"], &answer["size"]),
        (&json!(404), &json!(LENGTH))
    );
    let mut whole = body(&answer);
    assert!(whole.len() < LENGTH);
    while whole.len() < LENGTH {
        let at = whole.len() as u64;
        whole.extend(body(&desk.read(&desk.phone, &answer, at).await.unwrap()));
    }
    assert!(whole.iter().enumerate().all(|(at, byte)| *byte == at as u8));
    let again = desk.read(&desk.phone, &answer, 0).await.unwrap_err();
    assert_eq!(again.1, "local_page_answer_gone");
}

#[tokio::test]
async fn spec_localpages_007_another_connection() {
    let page = page(long("200 OK", 200_000)).await;
    let mut desk = desk();
    let answer = desk.page(page.port).await;
    let at = body(&answer).len() as u64;
    let other = StandInConnection::with_room_for(1, &desk.ids);
    let _other = desk.area.opened(other.opened("ada", "acme"));
    let gone = desk.read(&other, &answer, at).await.unwrap_err();
    assert_eq!(gone.1, "local_page_answer_gone");
    let unread = desk.read(&desk.phone, &answer, at + 1).await.unwrap_err();
    assert_eq!(unread.1, "invalid_request");
    desk.read(&desk.phone, &answer, at).await.unwrap();
    drop(desk.until_it_ends.take());
    let gone = desk.read(&desk.phone, &answer, at).await.unwrap_err();
    assert_eq!(gone.1, "local_page_answer_gone");
}

struct Never;

#[async_trait]
impl LocalPages for Never {
    async fn ask(&self, _: PageRequest) -> Result<PageAnswer, NoAnswer> {
        std::future::pending().await
    }
}

struct Large;

#[async_trait]
impl LocalPages for Large {
    async fn ask(&self, _: PageRequest) -> Result<PageAnswer, NoAnswer> {
        let body = Bytes::from(vec![0; 200_000]);
        Ok(PageAnswer::new(StatusCode::OK, HeaderMap::new(), body, false).unwrap())
    }
}

#[tokio::test(start_paused = true)]
async fn spec_localpages_008_the_ninth_waits_and_is_told_the_gateway_is_busy() {
    let desk = with(Large);
    let answers = futures_util::future::join_all((0..8).map(|_| desk.page(1))).await;
    assert_eq!(desk.refusal(1).await, (Happened::Nothing, "busy"));
    let waits = async {
        clock::sleep(Duration::from_secs(1)).await;
        for at in 1.. {
            let at = at * body(&answers[0]).len() as u64;
            if at >= 200_000 {
                return;
            }
            desk.read(&desk.phone, &answers[0], at).await.unwrap();
        }
    };
    let (ninth, ()) = tokio::join!(desk.request(1, json!({})), waits);
    assert_eq!(ninth.unwrap()["size"], 200_000);
}

#[tokio::test(start_paused = true)]
async fn spec_localpages_008_a_connection_that_ends_leaves_its_places() {
    let desk = with(Never);
    for _ in 0..5 {
        let phone = StandInConnection::with_room_for(1, &desk.ids);
        let open = desk.area.opened(phone.opened("ada", "acme"));
        let asked = (0..12).map(|_| desk.request_on(&phone, 1, json!({})));
        let ends = async {
            clock::sleep(Duration::from_secs(1)).await;
            drop(open);
        };
        let started = clock::now();
        let (told, ()) = tokio::join!(futures_util::future::join_all(asked), ends);
        assert_eq!(clock::now() - started, Duration::from_secs(1));
        let heard = told.into_iter().map(|told| told.unwrap_err().0);
        let may_have = heard.filter(|happened| *happened == Happened::Unknown);
        assert_eq!(may_have.count(), 8);
    }
}

#[tokio::test(start_paused = true)]
async fn spec_localpages_008_too_many_wait() {
    let desk = with(Large);
    let answers = futures_util::future::join_all((0..8).map(|_| desk.page(1))).await;
    let started = clock::now();
    let asked = (0..6).map(|_| desk.refusal(1));
    let reads = async {
        tokio::task::yield_now().await;
        let at = body(&answers[0]).len() as u64;
        desk.read(&desk.phone, &answers[0], at).await.unwrap();
        assert_eq!(clock::now(), started);
    };
    let sixth = async {
        tokio::task::yield_now().await;
        assert_eq!(desk.refusal(1).await, (Happened::Nothing, "busy"));
        assert_eq!(clock::now(), started);
    };
    let (told, (), ()) = tokio::join!(futures_util::future::join_all(asked), reads, sixth);
    assert!(told.iter().all(|told| *told == (Happened::Nothing, "busy")));
}
