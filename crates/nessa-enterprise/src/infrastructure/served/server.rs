use super::tls::{self, Accepting};
use crate::application::{Answer, AuthorityCalls, CallerCheck, CallerRefused, ErrorCode};
use crate::domain::Digest;
use crate::infrastructure::wire::{decode_request, encode_response, Response};
use http::{header, Method, Request, Response as HttpResponse, StatusCode};
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use nessa_auth::application::ports::Clock;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio_rustls::TlsAcceptor;

const MAX_REQUEST_BYTES: usize = 32 * 1024 * 1024;

pub struct ServedEndpoint {
    pub checker: Arc<dyn CallerCheck>,
    pub calls: Arc<AuthorityCalls>,
    pub clock: Arc<dyn Clock>,
    pub leading: Arc<dyn Fn() -> bool + Send + Sync>,
    #[cfg(feature = "eval")]
    pub eval_boot: Option<String>,
}

const HANDSHAKE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const ACCEPT_BACKOFF: std::time::Duration = std::time::Duration::from_millis(50);

pub async fn serve_on(
    listener: TcpListener,
    accepting: Accepting,
    endpoint: Arc<ServedEndpoint>,
    mut shutdown: oneshot::Receiver<()>,
) {
    let acceptor = TlsAcceptor::from(accepting.config);
    loop {
        tokio::select! {
            biased;
            _ = &mut shutdown => break,
            accepted = listener.accept() => {
                let (stream, _) = match accepted {
                    Ok(pair) => pair,
                    Err(error) => {
                        tracing::warn!(%error, "enterprise authority accept error");
                        nessa_timer::clock::sleep(ACCEPT_BACKOFF).await;
                        continue;
                    }
                };
                if !(endpoint.leading)() {
                    drop(stream);
                    break;
                }
                let acceptor = acceptor.clone();
                let endpoint = endpoint.clone();
                tokio::spawn(async move {
                    let Ok(Ok(tls)) = nessa_timer::clock::timeout(
                        HANDSHAKE_TIMEOUT,
                        acceptor.accept(stream),
                    )
                    .await
                    else {
                        return;
                    };
                    let Some(channel) = tls::leaf_spki_sha256(tls.get_ref().1) else {
                        return;
                    };
                    let service = service_fn(move |req: Request<Incoming>| {
                        let endpoint = endpoint.clone();
                        async move { Ok::<_, hyper::Error>(handle_request(endpoint, channel, req).await) }
                    });
                    let _ = http1::Builder::new()
                        .serve_connection(TokioIo::new(tls), service)
                        .await;
                });
            }
        }
    }
}

fn plain(status: StatusCode, body: &'static str) -> HttpResponse<Full<Bytes>> {
    HttpResponse::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(Full::new(Bytes::from_static(body.as_bytes())))
        .expect("static plain-text response builds")
}

async fn handle_request(
    endpoint: Arc<ServedEndpoint>,
    channel: Digest,
    req: Request<Incoming>,
) -> HttpResponse<Full<Bytes>> {
    if req.method() != Method::POST || req.uri().path() != "/call" {
        return plain(StatusCode::NOT_FOUND, "not found");
    }
    let Ok(collected) = Limited::new(req.into_body(), MAX_REQUEST_BYTES)
        .collect()
        .await
    else {
        return plain(
            StatusCode::BAD_REQUEST,
            "request body unreadable or too large",
        );
    };
    let Ok(text) = String::from_utf8(collected.to_bytes().to_vec()) else {
        return plain(StatusCode::BAD_REQUEST, "request body is not utf-8");
    };
    let decoded = match decode_request(&text) {
        Ok(decoded) => decoded,
        Err(_) => return plain(StatusCode::BAD_REQUEST, "malformed request frame"),
    };
    let now_ms = endpoint.clock.unix_milliseconds();
    let answer = if !(endpoint.leading)() {
        Answer::Error {
            code: ErrorCode::Unavailable,
            message: "this replica no longer leads".to_owned(),
        }
    } else {
        match endpoint
            .checker
            .check(&channel, &decoded.frame, now_ms)
            .await
        {
            Ok(caller) => {
                if !(endpoint.leading)() {
                    Answer::Error {
                        code: ErrorCode::Unavailable,
                        message: "this replica no longer leads".to_owned(),
                    }
                } else {
                    let answered = endpoint
                        .calls
                        .answer(&caller, decoded.frame.call, now_ms)
                        .await;
                    if !(endpoint.leading)() {
                        Answer::Error {
                            code: ErrorCode::Unavailable,
                            message: "this replica no longer leads".to_owned(),
                        }
                    } else {
                        answered
                    }
                }
            }
            Err(CallerRefused::Unauthenticated) => Answer::Error {
                code: ErrorCode::Unauthenticated,
                message: "caller proof refused".to_owned(),
            },
            Err(CallerRefused::SessionInvalid) => Answer::Error {
                code: ErrorCode::SessionInvalid,
                message: "admin session refused".to_owned(),
            },
            Err(CallerRefused::Unavailable) => Answer::Error {
                code: ErrorCode::Unavailable,
                message: "caller verification unavailable".to_owned(),
            },
        }
    };
    let response = Response {
        id: decoded.id,
        answer,
    };
    let Ok(encoded) = encode_response(&response) else {
        return plain(
            StatusCode::INTERNAL_SERVER_ERROR,
            "response could not be encoded",
        );
    };
    let builder = HttpResponse::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json");
    #[cfg(feature = "eval")]
    let builder = match &endpoint.eval_boot {
        Some(boot) => builder.header("x-nessa-eval-boot", boot.as_str()),
        None => builder,
    };
    builder
        .body(Full::new(Bytes::from(encoded.to_string())))
        .expect("json response builds")
}
