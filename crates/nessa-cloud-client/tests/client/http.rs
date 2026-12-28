use std::{sync::Arc, time::Duration};

use axum::{
    body::{to_bytes, Body},
    extract::{
        ws::{CloseFrame, Message as WsMessage, WebSocket, WebSocketUpgrade},
        Request, State,
    },
    http::StatusCode,
    response::{IntoResponse, Response},
    Router,
};
use futures_util::{stream, StreamExt};
use nessa_cloud_client::{
    stand_in::{StandInCloud, StandInSignIn},
    Arrival, Clock, CloudClient, CloudRequest, HttpLimits, HttpTransport, Line, LineEnd, Method,
    Opened, Outgoing, ServiceAddress, SignedSocket, SocketClosed, SystemClock, Target, Transport,
    Undelivered,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpSocket, TcpStream},
};
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use zeroize::Zeroizing;

use crate::support::{card, key, serves, ANN};

async fn pass_on(State(cloud): State<Arc<StandInCloud>>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let header = |name: &str| {
        let value = parts.headers.get(name)?;
        Some(value.to_str().ok()?.to_owned())
    };
    let token =
        header("authorization").and_then(|value| Some(value.strip_prefix("Bearer ")?.to_owned()));
    let proof = header("nessa-proof");
    let method = match parts.method.as_str() {
        "GET" => Method::Get,
        "POST" => Method::Post,
        "PUT" => Method::Put,
        _ => Method::Delete,
    };
    let target = parts.uri.path_and_query().unwrap().to_string();
    let body = to_bytes(body, usize::MAX).await.unwrap();
    let Arrival { status, body } = cloud
        .send(Outgoing {
            method,
            url: format!("https://any.example{target}").parse().unwrap(),
            token: token.map(Zeroizing::new),
            proof,
            content_type: None,
            body,
            answers_within: Duration::from_secs(5),
            arrives_within: Duration::from_secs(5),
            most_answer_bytes: usize::MAX,
        })
        .await
        .unwrap();
    (StatusCode::from_u16(status).unwrap(), body).into_response()
}

async fn served(router: impl FnOnce(ServiceAddress) -> Router) -> ServiceAddress {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address =
        ServiceAddress::read(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    let router = router(address.clone());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    address
}

fn outgoing(address: &ServiceAddress, most_answer_bytes: usize, within: Duration) -> Outgoing {
    Outgoing {
        method: Method::Get,
        url: address.as_str().parse().unwrap(),
        token: None,
        proof: None,
        content_type: None,
        body: Vec::new().into(),
        answers_within: within,
        arrives_within: within,
        most_answer_bytes,
    }
}

#[tokio::test]
async fn spec_cloudcall_001_what_is_sent_over_http_is_what_was_signed() {
    let clock = SystemClock::default();
    let mut cloud = None;
    let address = served(|address| {
        let made = StandInCloud::new(address, move || clock.wall_ms(), serves);
        cloud = Some(made.clone());
        Router::new().fallback(pass_on).with_state(Arc::new(made))
    })
    .await;
    let cloud = cloud.unwrap();
    let client = CloudClient::builder(address, HttpTransport::new("nessa-test").unwrap())
        .build()
        .unwrap();
    let ann = client.signed_in(StandInSignIn::new(cloud.sign_in(ANN, &card(2)), key(2)));
    let target = Target::with_query(
        &["notes", "a/b ?#ü%;:@"],
        &[("after", "x y&z=+ü"), ("limit", "2")],
    )
    .unwrap();
    assert_eq!(ann.read::<String>(target.clone()).await.unwrap(), "kept");
    for request in [
        CloudRequest::put_bytes(target.clone(), vec![0u8; 3 * 1024 * 1024]),
        CloudRequest::put_bytes(target.clone(), Vec::new()),
        CloudRequest::delete(target.clone()),
        CloudRequest::post(target, &"text").unwrap(),
    ] {
        ann.send(&request).await.unwrap();
    }
    assert_eq!(cloud.done().len(), 5);
}

#[tokio::test]
async fn spec_cloudcall_004_the_transport_says_whether_a_request_left() {
    let transport = HttpTransport::new("nessa-test").unwrap();
    let soon = Duration::from_millis(300);
    let closed = {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        ServiceAddress::read(&format!("http://{}", listener.local_addr().unwrap())).unwrap()
    };
    assert_eq!(
        transport.send(outgoing(&closed, 10, soon)).await,
        Err(Undelivered::NeverLeft)
    );
    let silent = served(|_| {
        Router::new().fallback(|| async { std::future::pending::<&'static str>().await })
    })
    .await;
    assert_eq!(
        transport.send(outgoing(&silent, 10, soon)).await,
        Err(Undelivered::NoAnswer)
    );
    let cut_off = served(|_| {
        Router::new().fallback(|| async {
            Response::builder()
                .header("content-length", "10")
                .body(Body::from_stream(futures_util::stream::iter([
                    Ok("half"),
                    Err(std::io::Error::other("gone")),
                ])))
                .unwrap()
        })
    })
    .await;
    assert_eq!(
        transport.send(outgoing(&cut_off, 10, soon)).await,
        Err(Undelivered::NoAnswer)
    );
    let large = served(|_| Router::new().fallback(|| async { "eleven bytes".to_owned() })).await;
    assert_eq!(
        transport.send(outgoing(&large, 11, soon)).await,
        Err(Undelivered::AnswerTooLarge)
    );
    assert_eq!(
        transport
            .send(outgoing(&large, 12, soon))
            .await
            .unwrap()
            .body,
        b"eleven bytes"
    );
}

#[tokio::test]
async fn spec_cloudcall_001_a_redirect_is_never_followed() {
    let transport = HttpTransport::new("nessa-test").unwrap();
    let address = served(|_| {
        Router::new().fallback(|| async {
            (
                StatusCode::FOUND,
                [("location", "https://elsewhere.example/")],
            )
                .into_response()
        })
    })
    .await;
    let answer = transport
        .send(outgoing(&address, 10, Duration::from_secs(5)))
        .await
        .unwrap();
    assert_eq!(answer.status, 302);
}

#[tokio::test]
async fn spec_cloudcall_001_a_proxy_never_sees_a_request_to_this_computer() {
    let proxy = served(|_| Router::new().fallback(|| async { "seen by the proxy" })).await;
    let service = served(|_| Router::new().fallback(|| async { "seen" })).await;
    std::env::remove_var("no_proxy");
    std::env::remove_var("NO_PROXY");
    std::env::set_var("http_proxy", proxy.as_str());
    let transport = HttpTransport::new("nessa-test").unwrap();
    std::env::remove_var("http_proxy");
    let answer = transport.send(outgoing(&service, 100, Duration::from_secs(5)));
    assert_eq!(answer.await.unwrap().body, b"seen");
}

#[tokio::test]
async fn spec_cloudcall_002_a_silent_network_ends_a_try() {
    let soon = Duration::from_millis(200);
    let limits = HttpLimits {
        connects_within: soon,
        longest_silence: soon,
    };
    let transport = HttpTransport::with_limits("nessa-test", limits).unwrap();
    let long = Duration::from_secs(60);
    let began = tokio::time::Instant::now();
    let stops_half_way = served(|_| {
        Router::new().fallback(|| async {
            let half = stream::iter([Ok::<_, std::io::Error>("half")]);
            Body::from_stream(half.chain(stream::pending()))
        })
    })
    .await;
    assert_eq!(
        transport.send(outgoing(&stops_half_way, 10, long)).await,
        Err(Undelivered::NoAnswer)
    );
    let socket = TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let full = socket.listen(1).unwrap();
    let at = full.local_addr().unwrap();
    let mut waiting = Vec::new();
    while let Ok(Ok(one)) = tokio::time::timeout(soon, TcpStream::connect(at)).await {
        waiting.push(one);
    }
    let address = ServiceAddress::read(&format!("http://{at}")).unwrap();
    assert_eq!(
        transport.send(outgoing(&address, 10, long)).await,
        Err(Undelivered::NeverLeft)
    );
    assert!(began.elapsed() < Duration::from_secs(20));
}

async fn talks(mut socket: WebSocket) {
    while let Some(Ok(message)) = socket.recv().await {
        let WsMessage::Text(text) = message else {
            continue;
        };
        let answer = match text.as_str() {
            "ping" => WsMessage::Text("pong".into()),
            "bytes" => WsMessage::Binary(vec![1, 2].into()),
            "long" => WsMessage::Text("a".repeat(101).into()),
            "close" => WsMessage::Close(Some(CloseFrame {
                code: 4_001,
                reason: "".into(),
            })),
            "break" => return,
            other => WsMessage::Text(other.to_uppercase().into()),
        };
        let _ = socket.send(WsMessage::Ping(vec![7].into())).await;
        let _ = socket.send(answer).await;
    }
}

async fn socket_service() -> (ServiceAddress, StandInCloud) {
    let clock = SystemClock::default();
    let mut cloud = None;
    let address = served(|address| {
        let made = StandInCloud::new(address, move || clock.wall_ms(), serves);
        cloud = Some(made.clone());
        let opens = |State(cloud): State<Arc<StandInCloud>>, socket, request: Request| async move {
            let agreed = pass_on(State(cloud), request).await;
            let socket: Result<WebSocketUpgrade, _> = socket;
            match (agreed.status(), socket) {
                (StatusCode::OK, Ok(socket)) => socket.on_upgrade(talks),
                _ => agreed,
            }
        };
        Router::new().fallback(opens).with_state(Arc::new(made))
    })
    .await;
    (address, cloud.unwrap())
}

#[tokio::test]
async fn spec_cloudcall_009_a_socket_works_over_a_real_connection() {
    let (address, cloud) = socket_service().await;
    let client = CloudClient::builder(address, HttpTransport::new("nessa-test").unwrap())
        .build()
        .unwrap();
    let ann = client.signed_in(StandInSignIn::new(cloud.sign_in(ANN, &card(2)), key(2)));
    let target = || Target::with_query(&["notes", "a b"], &[("after", "x y")]).unwrap();
    for (says, why) in [
        ("bytes", SocketClosed::NotUnderstood),
        ("long", SocketClosed::NotUnderstood),
        ("close", SocketClosed::ByService { code: Some(4_001) }),
        ("break", SocketClosed::Lost),
    ] {
        let mut socket = ann.open_socket(target(), 100).await.unwrap();
        for text in ["hello", "again"] {
            socket.send(text.to_owned()).await.unwrap();
            assert_eq!(socket.next().await.unwrap(), text.to_uppercase());
        }
        socket.send(says.to_owned()).await.unwrap();
        assert_eq!(socket.next().await, Err(why), "{says}");
    }
    let nowhere = Target::of(&["nowhere"]).unwrap();
    let refused = ann.open_socket(nowhere, 100).await.unwrap_err();
    assert!(refused.refusal().is_some());
    assert_eq!(cloud.done().len(), 4);
}

#[tokio::test]
async fn spec_cloudcall_009_only_a_real_agreement_opens_a_socket() {
    let transport = HttpTransport::new("nessa-test").unwrap();
    let soon = Duration::from_secs(5);
    for (answers, status) in [(Some("not the key we asked with"), 101), (None, 101)] {
        let address = served(move |_| {
            Router::new().fallback(move || async move {
                let mut agreed = Response::builder()
                    .status(StatusCode::SWITCHING_PROTOCOLS)
                    .header("connection", "upgrade")
                    .header("upgrade", "websocket");
                if let Some(key) = answers {
                    agreed = agreed.header("sec-websocket-accept", key);
                }
                agreed.body(Body::empty()).unwrap()
            })
        })
        .await;
        let opened = transport.open(outgoing(&address, 10, soon)).await.unwrap();
        assert!(matches!(opened, Opened::Refused(arrival) if arrival.status == status));
    }
    let ignores = served(|_| Router::new().fallback(|| async { "just a page" })).await;
    let ignored = transport.open(outgoing(&ignores, 10, soon)).await.unwrap();
    assert!(matches!(ignored, Opened::Refused(arrival) if arrival.status == 200));
}

async fn first_bytes(opens: bool) -> Vec<u8> {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address =
        ServiceAddress::read(&format!("https://{}", listener.local_addr().unwrap())).unwrap();
    let asks = async {
        let transport = HttpTransport::new("nessa-test").unwrap();
        let request = outgoing(&address, 10, Duration::from_secs(5));
        if opens {
            transport.open(request).await.unwrap_err()
        } else {
            transport.send(request).await.unwrap_err()
        }
    };
    let hears = async {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut bytes = vec![0; 4_096];
        let read = stream.read(&mut bytes).await.unwrap();
        bytes.truncate(read);
        bytes
    };
    tokio::join!(asks, hears).1
}

#[tokio::test]
async fn spec_cloudcall_009_a_socket_never_asks_for_http_2() {
    let offers_http_2 = |bytes: &[u8]| bytes.windows(3).any(|part| part == [2, b'h', b'2']);
    assert!(offers_http_2(&first_bytes(false).await));
    assert!(!offers_http_2(&first_bytes(true).await));
}

async fn listens() -> (TcpListener, ServiceAddress) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    (listener, ServiceAddress::read(&address).unwrap())
}

async fn agrees(listener: &TcpListener) -> TcpStream {
    let (mut stream, _) = listener.accept().await.unwrap();
    let mut asked = vec![0; 4_096];
    let read = stream.read(&mut asked).await.unwrap();
    let asked = String::from_utf8(asked[..read].to_vec()).unwrap();
    let key = asked
        .lines()
        .find_map(|line| line.strip_prefix("sec-websocket-key: "))
        .unwrap();
    let accept = derive_accept_key(key.as_bytes());
    let agrees = format!(
        "HTTP/1.1 101 Switching Protocols\r\nconnection: Upgrade\r\nupgrade: websocket\r\nsec-websocket-accept: {accept}\r\n\r\n"
    );
    stream.write_all(agrees.as_bytes()).await.unwrap();
    stream
}

async fn agreeing() -> (Box<dyn Line>, TcpStream) {
    let (listener, address) = listens().await;
    let transport = HttpTransport::new("nessa-test").unwrap();
    let request = outgoing(&address, 100, Duration::from_secs(5));
    let (opened, stream) = tokio::join!(transport.open(request), agrees(&listener));
    match opened.unwrap() {
        Opened::Line(line) => (line, stream),
        Opened::Refused(_) => panic!("the service agreed"),
    }
}

async fn next(line: &mut dyn Line) -> Result<String, LineEnd> {
    std::future::poll_fn(|cx| line.poll_next(cx)).await
}

#[tokio::test]
async fn spec_cloudcall_009_a_message_that_arrives_slowly_is_waited_for() {
    let (mut line, mut stream) = agreeing().await;
    let says = async {
        stream.write_all(&[0x81, 100]).await.unwrap();
        for _ in 0..100 {
            tokio::time::sleep(Duration::from_millis(10)).await;
            stream.write_all(b"a").await.unwrap();
        }
    };
    let mut heard = 0;
    let mut steps = 0;
    let hears = std::future::poll_fn(|cx| {
        let polled = line.poll_next(cx);
        steps += u32::from(line.heard_bytes() > heard);
        heard = line.heard_bytes();
        polled
    });
    let (text, ()) = tokio::join!(hears, says);
    assert_eq!(text.unwrap(), "a".repeat(100));
    assert!(steps > 10, "{steps}");
}

#[tokio::test]
async fn spec_cloudcall_009_a_pong_that_cannot_leave_hides_nothing() {
    let (mut line, mut stream) = agreeing().await;
    let ping = [0x89, 0];
    let close = [0x88, 2, 0x0f, 0xa1];
    let mut says = Vec::new();
    says.extend(ping);
    says.extend([0x81, 3]);
    says.extend(b"one");
    says.extend(ping);
    says.extend([0x81, 3]);
    says.extend(b"two");
    says.extend(ping);
    says.extend(close);
    line.start("never read".to_owned());
    std::future::poll_fn(|cx| line.poll_sent(cx)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    stream.write_all(&says).await.unwrap();
    drop(stream);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(next(line.as_mut()).await.unwrap(), "one");
    assert_eq!(next(line.as_mut()).await.unwrap(), "two");
    let why = LineEnd::ByService { code: Some(4_001) };
    assert_eq!(next(line.as_mut()).await, Err(why));
}

#[tokio::test]
async fn spec_cloudcall_009_a_goodbye_is_answered() {
    let (mut line, mut stream) = agreeing().await;
    stream.write_all(&[0x88, 2, 0x0f, 0xa1]).await.unwrap();
    let why = LineEnd::ByService { code: Some(4_001) };
    assert_eq!(next(line.as_mut()).await, Err(why));
    drop(line);
    let mut answered = Vec::new();
    stream.read_to_end(&mut answered).await.unwrap();
    assert_eq!(answered[..2], [0x88, 0x82]);
}

async fn agreeing_with_ann() -> (SignedSocket, TcpStream) {
    let (listener, address) = listens().await;
    let clock = SystemClock::default();
    let cloud = StandInCloud::new(address.clone(), move || clock.wall_ms(), serves);
    let transport = HttpTransport::new("nessa-test").unwrap();
    let client = CloudClient::builder(address, transport).build().unwrap();
    let ann = client.signed_in(StandInSignIn::new(cloud.sign_in(ANN, &card(2)), key(2)));
    let target = Target::of(&["notes", "live"]).unwrap();
    let (socket, stream) = tokio::join!(ann.open_socket(target, 1_024), agrees(&listener));
    (socket.unwrap(), stream)
}

#[tokio::test]
async fn spec_cloudcall_009_what_arrived_is_told_although_the_connection_was_reset() {
    let (mut socket, mut stream) = agreeing_with_ann().await;
    socket.send("never read".to_owned()).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    stream
        .write_all(b"\x81\x04last\x88\x02\x0f\xa1")
        .await
        .unwrap();
    drop(stream);
    let _ = socket.send("too late".to_owned()).await;
    assert_eq!(socket.next().await.unwrap(), "last");
    let why = SocketClosed::ByService { code: Some(4_001) };
    assert_eq!(socket.next().await, Err(why));
}

#[tokio::test]
async fn spec_cloudcall_009_closing_cuts_nothing_off() {
    let (mut socket, mut stream) = agreeing_with_ann().await;
    let large = 1_500_000;
    stream.write_all(b"\x81\x04tick").await.unwrap();
    socket.send("a".repeat(large)).await.unwrap();
    let service = async {
        tokio::time::sleep(Duration::from_millis(200)).await;
        let mut heard = 0;
        let mut into = vec![0; 64 * 1024];
        while heard < large + 14 + 6 {
            stream.write_all(b"\x81\x04tick").await.unwrap();
            let read = stream.read(&mut into).await.unwrap();
            assert!(read > 0, "{heard}");
            heard += read;
        }
        drop(stream);
    };
    tokio::join!(socket.close(), service);
}

#[tokio::test]
async fn spec_cloudcall_009_a_flood_of_messages_does_not_hold_back_what_is_sent() {
    let (mut socket, stream) = agreeing_with_ann().await;
    let (mut reads, mut writes) = stream.into_split();
    let floods = tokio::spawn(async move {
        let ticks = b"\x81\x04tick".repeat(1_000);
        while writes.write_all(&ticks).await.is_ok() {}
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    socket.send("important".to_owned()).await.unwrap();
    let service = async move {
        let mut heard = [0; 15 + 6];
        reads.read_exact(&mut heard).await.unwrap();
        assert_eq!((heard[0], heard[15]), (0x81, 0x88));
        floods.abort();
    };
    let both = async { tokio::join!(socket.close(), service) };
    let done = tokio::time::timeout(Duration::from_secs(3), both).await;
    assert!(done.is_ok());
}
