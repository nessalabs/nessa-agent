//! Hyper frames the browser request and its body. Each accepted connection
//! owns one HTTP exchange, with a duplex tunnel only for a WebSocket handshake.
use super::{channel, Socket};
use futures_util::{SinkExt, StreamExt};
use http_body_util::{combinators::UnsyncBoxBody, BodyExt, Empty};
use hyper::{
    body::{Bytes, Incoming},
    client::conn::http1 as upstream,
    header,
    server::conn::http1 as downstream,
    service::service_fn,
    Method, Request, Response, StatusCode,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::{
    convert::Infallible,
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::Url;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, DuplexStream},
    net::TcpStream,
    task::JoinSet,
};
use tokio_tungstenite::tungstenite::Message;

type Body = UnsyncBoxBody<Bytes, hyper::Error>;
type Children = Arc<Mutex<JoinSet<()>>>;

fn empty(status: StatusCode) -> Response<Body> {
    let mut response = Response::new(Empty::new().map_err(|never| match never {}).boxed_unsync());
    *response.status_mut() = status;
    close_after_response(&mut response);
    response
}

// Set this per HTTP response. Disabling persistence on the whole Hyper
// connection also overwrites the mandatory Connection: Upgrade on a 101.
fn close_after_response<T>(response: &mut Response<T>) {
    response.headers_mut().insert(
        header::CONNECTION,
        header::HeaderValue::from_static("close"),
    );
}

pub(super) async fn client(stream: TcpStream, endpoint: Url, ticket: String, local: u16) {
    let children = Children::default();
    let service = service_fn(|request| async {
        Ok::<_, Infallible>(exchange(request, &endpoint, &ticket, local, &children).await)
    });
    let _ = downstream::Builder::new()
        .max_buf_size(16_384)
        .timer(TokioTimer::new())
        .header_read_timeout(Duration::from_secs(5))
        .serve_connection(TokioIo::new(stream), service)
        .with_upgrades()
        .await;
    // Retain upgraded streams in the listener's bounded client set. Dropping
    // this future drops its JoinSet and cancels even a blocked read or write.
    let mut tasks = std::mem::take(&mut *children.lock().unwrap_or_else(|e| e.into_inner()));
    while tasks.join_next().await.is_some() {}
}

// URL serialization omits the default HTTP port in both browser headers.
fn browser_authority(port: u16) -> String {
    if port == 80 {
        "127.0.0.1".to_owned()
    } else {
        format!("127.0.0.1:{port}")
    }
}

async fn exchange(
    mut request: Request<Incoming>,
    endpoint: &Url,
    ticket: &str,
    local: u16,
    children: &Children,
) -> Response<Body> {
    let headers = request.headers();
    let authority = browser_authority(local);
    let origin = format!("http://{authority}");
    let valid = request.method() != Method::CONNECT
        && request.uri().authority().is_none()
        && request.uri().path().starts_with('/')
        && !request.uri().path().starts_with("//")
        && headers
            .get_all(header::HOST)
            .iter()
            .map(|h| h.as_bytes())
            .eq([authority.as_bytes()])
        && headers
            .get_all(header::ORIGIN)
            .iter()
            .all(|h| h.as_bytes() == origin.as_bytes())
        && headers
            .get_all("sec-fetch-site")
            .iter()
            .all(|h| h.as_bytes() != b"cross-site");
    if !valid {
        return empty(StatusCode::FORBIDDEN);
    }
    let upgrade = headers.contains_key(header::UPGRADE);
    if upgrade
        && (request.method() != Method::GET
            || !headers
                .get_all(header::UPGRADE)
                .iter()
                .map(|h| h.as_bytes().eq_ignore_ascii_case(b"websocket"))
                .eq([true]))
    {
        return empty(StatusCode::BAD_REQUEST);
    }
    let browser_upgrade = upgrade.then(|| hyper::upgrade::on(&mut request));
    if !upgrade {
        request.headers_mut().insert(
            header::CONNECTION,
            header::HeaderValue::from_static("close"),
        );
    }
    let Ok(socket) = channel(endpoint, ticket, "stream").await else {
        return empty(StatusCode::BAD_GATEWAY);
    };
    let (http, wire) = tokio::io::duplex(32768);
    let Ok((mut sender, connection)) = upstream::handshake(TokioIo::new(http)).await else {
        return empty(StatusCode::BAD_GATEWAY);
    };
    {
        let mut tasks = children.lock().unwrap_or_else(|e| e.into_inner());
        tasks.spawn(bridge(socket, wire));
        tasks.spawn(async move {
            let _ = connection.with_upgrades().await;
        });
    }
    let Ok(Ok(mut response)) =
        nessa_timer::clock::timeout(Duration::from_secs(30), sender.send_request(request)).await
    else {
        return empty(StatusCode::BAD_GATEWAY);
    };
    if response.status() == StatusCode::SWITCHING_PROTOCOLS {
        let Some(browser) = browser_upgrade else {
            return empty(StatusCode::BAD_GATEWAY);
        };
        if !response
            .headers()
            .get(header::UPGRADE)
            .is_some_and(|h| h.as_bytes().eq_ignore_ascii_case(b"websocket"))
        {
            return empty(StatusCode::BAD_GATEWAY);
        }
        let remote = hyper::upgrade::on(&mut response);
        children
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .spawn(async move {
                if let Ok((local, upstream)) = tokio::try_join!(browser, remote) {
                    let _ = tokio::io::copy_bidirectional(
                        &mut TokioIo::new(local),
                        &mut TokioIo::new(upstream),
                    )
                    .await;
                }
            });
    } else {
        close_after_response(&mut response);
    }
    response.map(|body| body.boxed_unsync())
}

async fn bridge(socket: Socket, wire: DuplexStream) {
    let (mut send, mut receive) = socket.split();
    let (mut input, mut output) = tokio::io::split(wire);
    let upload = async {
        let mut buf = [0; 16384];
        while let Ok(n) = input.read(&mut buf).await {
            if n == 0
                || send
                    .send(Message::Binary(buf[..n].to_vec().into()))
                    .await
                    .is_err()
            {
                break;
            }
        }
    };
    let download = async {
        while let Some(Ok(frame)) = receive.next().await {
            match frame {
                Message::Binary(bytes) => {
                    if output.write_all(&bytes).await.is_err() {
                        break;
                    }
                }
                Message::Ping(_) | Message::Pong(_) => {}
                _ => break,
            }
        }
    };
    tokio::select! {_=upload=>{},_=download=>{}}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listener_authority_matches_http_url_serialization() {
        for port in [80, 3000] {
            let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
            assert_eq!(
                format!("http://{}", browser_authority(port)),
                url.origin().ascii_serialization()
            );
        }
    }
}
