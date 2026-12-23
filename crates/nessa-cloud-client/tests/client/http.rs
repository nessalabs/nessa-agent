use std::{sync::Arc, time::Duration};

use axum::{
    body::{to_bytes, Body},
    extract::{Request, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Router,
};
use futures_util::{stream, StreamExt};
use nessa_cloud_client::{
    stand_in::{StandInCloud, StandInSignIn},
    Arrival, Clock, CloudClient, CloudRequest, HttpLimits, HttpTransport, Method, Outgoing,
    ServiceAddress, SystemClock, Target, Transport, Undelivered,
};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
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
